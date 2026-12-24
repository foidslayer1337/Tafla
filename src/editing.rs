use super::*;
// RichEdit counts UTF-16 units with one CR per paragraph.
#[repr(C)]
struct TextRange {
    first: i32,
    last: i32,
    dest: *mut u16,
}
unsafe fn read(h: HWND, start: usize, buf: &mut [u16]) -> usize {
    let range = TextRange {
        first: start as _,
        last: (start + buf.len() - 1) as _,
        dest: buf.as_mut_ptr(),
    };
    SendMessageW(h, WM_USER + 75, 0, &range as *const _ as _).max(0) as usize
}
pub(super) unsafe fn line_pos(h: HWND, line: usize) -> Option<usize> {
    let mut remaining = line.checked_sub(1)?;
    let mut offset = 0;
    let mut buf = [0; 8193];
    while remaining > 0 {
        let n = read(h, offset, &mut buf);
        if n == 0 {
            return None;
        }
        for (i, c) in buf[..n].iter().enumerate() {
            if *c == 13 {
                remaining -= 1;
                if remaining == 0 {
                    return Some(offset + i + 1);
                }
            }
        }
        offset += n;
    }
    Some(offset)
}
pub(super) unsafe fn duplicate(h: HWND, a: usize, b: usize) -> (usize, Vec<u16>) {
    let (mut start, mut end) = (a, b);
    if a == b {
        let mut buf = [0; 4097];
        while start > 0 {
            let size = start.min(buf.len() - 1);
            start -= size;
            let n = read(h, start, &mut buf[..=size]);
            if let Some(i) = buf[..n].iter().rposition(|c| *c == 13) {
                start += i + 1;
                break;
            }
        }
        loop {
            let n = read(h, end, &mut buf);
            if n == 0 {
                break;
            }
            if let Some(i) = buf[..n].iter().position(|c| *c == 13) {
                end += i;
                break;
            }
            end += n;
        }
    }
    let prefix = usize::from(a == b);
    let mut text = vec![0; prefix + end - start + 1];
    if prefix == 1 {
        text[0] = 13
    }
    if end > start {
        read(h, start, &mut text[prefix..]);
    }
    (end, text)
}
impl App {
    unsafe fn insert_text(&mut self, text: &[u16]) {
        let h = self.ed();
        SetFocus(h);
        SendMessageW(h, EM_REPLACESEL, 1, text.as_ptr() as _);
        SendMessageW(h, EM_SCROLLCARET, 0, 0);
        self.changed(h)
    }
    pub unsafe fn extra(&mut self, id: i32) {
        let h = self.ed();
        match id {
            60 => {
                if let Some(path) = &self.doc().path {
                    let tmp = rich(self.h, false);
                    SetWindowTextW(tmp, wide(path).as_ptr());
                    SendMessageW(tmp, EM_SETSEL, 0, -1);
                    SendMessageW(tmp, WM_COPY, 0, 0);
                    DestroyWindow(tmp);
                    self.notice = self.t("Skopiowano ścieżkę", "Path copied").into();
                    self.status()
                }
            }
            61 => {
                let (a, b) = selection(h);
                let (pos, text) = duplicate(h, a as _, b as _);
                SendMessageW(h, EM_SETSEL, pos, pos as _);
                self.insert_text(&text)
            }
            62 => {
                self.bar = 3;
                self.notice.clear();
                self.layout();
                SetFocus(self.jump);
                SendMessageW(self.jump, EM_SETSEL, 0, -1);
            }
            63 => {
                let mut t = zeroed();
                windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut t);
                self.insert_text(&wide(format!(
                    "{:04}-{:02}-{:02} {:02}:{:02}",
                    t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute
                )))
            }
            64 => {
                if SetWindowPos(
                    self.h,
                    if self.pinned {
                        HWND_NOTOPMOST
                    } else {
                        HWND_TOPMOST
                    },
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                ) != 0
                {
                    self.pinned = !self.pinned
                }
                self.redraw()
            }
            65 => {
                let text = content(h).replace("\r\n", "\r");
                let (a, b) = selection(h);
                let part = if a != b {
                    String::from_utf16_lossy(
                        &text
                            .encode_utf16()
                            .skip(a as _)
                            .take((b - a) as _)
                            .collect::<Vec<_>>(),
                    )
                } else {
                    text
                };
                let detail = format!(
                    "{} {}   ·   {} {}   ·   {} {}",
                    self.t("Znaki", "Characters"),
                    part.chars().count(),
                    self.t("Słowa", "Words"),
                    part.split_whitespace().count(),
                    self.t("Wiersze", "Lines"),
                    part.matches('\r').count() + 1
                );
                self.ask(
                    if a == b {
                        self.t("Statystyki tekstu", "Text statistics")
                    } else {
                        self.t("Zaznaczenie", "Selection")
                    },
                    &detail,
                    &[(IDOK, "OK")],
                    IDOK,
                );
            }
            66 => {
                let n = self.docs.len();
                self.add(None, &content(h), self.doc().fmt, None);
                if self.docs.len() > n {
                    self.changed(self.ed())
                }
            }
            67 => {
                let line = content(self.jump).trim().parse().unwrap_or(0);
                if let Some(pos) = line_pos(h, line) {
                    self.notice.clear();
                    self.act(30);
                    SendMessageW(h, EM_SETSEL, pos, pos as _);
                    SendMessageW(h, EM_SCROLLCARET, 0, 0);
                } else {
                    self.notice = self.t("Nie ma takiego wiersza", "Line not found").into();
                    self.status();
                    SetFocus(self.jump);
                    SendMessageW(self.jump, EM_SETSEL, 0, -1);
                }
            }
            _ => (),
        }
    }
}
