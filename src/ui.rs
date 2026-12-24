use super::*;
const TEXT: u32 = 0xf6f6f6;
const DIM: u32 = 0xbebcbc;
struct Strip {
    dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u32,
    w: i32,
    h: i32,
    dpi: i32,
}
impl Strip {
    unsafe fn new(w: i32, h: i32, dpi: i32) -> Option<Self> {
        let dc = CreateCompatibleDC(null_mut());
        let mut info: BITMAPINFO = zeroed();
        info.bmiHeader.biSize = 40;
        info.bmiHeader.biWidth = w;
        info.bmiHeader.biHeight = -h;
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        let mut bits = null_mut();
        let bmp = CreateDIBSection(dc, &info, 0, &mut bits, null_mut(), 0);
        if bmp.is_null() {
            DeleteDC(dc);
            return None;
        }
        let old = SelectObject(dc, bmp);
        SetBkMode(dc, TRANSPARENT as _);
        PatBlt(dc, 0, 0, w, h, BLACKNESS);
        Some(Self {
            dc,
            bmp,
            old,
            bits: bits.cast(),
            w,
            h,
            dpi,
        })
    }
    fn p(&self, x: i32) -> i32 {
        (x * self.dpi + 48) / 96
    }
    unsafe fn rect(&self, [x, y, w, h]: [i32; 4], c: u32) {
        let b = CreateSolidBrush(c);
        let o = SelectObject(self.dc, b);
        let pen = SelectObject(self.dc, GetStockObject(NULL_PEN));
        RoundRect(
            self.dc,
            self.p(x),
            self.p(y),
            self.p(x + w) + 1,
            self.p(y + h) + 1,
            self.p(13),
            self.p(13),
        );
        SelectObject(self.dc, o);
        SelectObject(self.dc, pen);
        DeleteObject(b);
    }
    unsafe fn text(&self, [x, y, w, h]: [i32; 4], s: &str, font: HFONT, color: u32, center: bool) {
        let mut r = RECT {
            left: self.p(x),
            top: self.p(y),
            right: self.p(x + w),
            bottom: self.p(y + h),
        };
        let old = SelectObject(self.dc, font);
        SetTextColor(self.dc, color);
        let mut b = wide(s);
        DrawTextW(
            self.dc,
            b.as_mut_ptr(),
            -1,
            &mut r,
            DT_VCENTER
                | DT_SINGLELINE
                | DT_END_ELLIPSIS
                | DT_NOPREFIX
                | if center { DT_CENTER } else { 0 },
        );
        SelectObject(self.dc, old);
    }
    unsafe fn show(&self, dc: HDC, y: i32, a: &App) {
        GdiFlush();
        let bg = if a.blur {
            [0x65080709, 0xb0080709, 0x39080709, 0xff232323][a.mode]
        } else {
            0xff232323
        };
        for p in std::slice::from_raw_parts_mut(self.bits, (self.w * self.h) as usize) {
            if *p & 0xffffff == 0 {
                *p = bg
            } else {
                *p |= 0xff000000
            }
        }
        BitBlt(dc, 0, y, self.w, self.h, self.dc, 0, 0, SRCCOPY);
    }
}
impl Drop for Strip {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.bmp);
            DeleteDC(self.dc);
        }
    }
}
impl App {
    pub fn px(&self, n: i32) -> i32 {
        (n * dpi(self.h) + 48) / 96
    }
    pub fn unit(&self, n: i32) -> i32 {
        n * 96 / dpi(self.h)
    }
    pub fn top(&self) -> i32 {
        if self.bar == 0 {
            94
        } else {
            142
        }
    }
    pub unsafe fn bounds(&self) -> RECT {
        let mut r = zeroed();
        GetClientRect(self.h, &mut r);
        r
    }
    pub unsafe fn status(&self) {
        let mut r = self.bounds();
        r.top = r.bottom - self.px(32);
        InvalidateRect(self.h, &r, 0);
    }
    pub unsafe fn layout(&self) {
        let r = self.bounds();
        if r.right < 1 || self.docs.is_empty() {
            return;
        }
        let top = self.px(self.top() + 14);
        let bottom = r.bottom - self.px(32);
        for (i, d) in self.docs.iter().enumerate() {
            if i == self.cur {
                SetWindowPos(
                    d.h,
                    null_mut(),
                    0,
                    top,
                    r.right,
                    (bottom - top).max(1),
                    SWP_NOZORDER | SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
            } else if IsWindowVisible(d.h) != 0 {
                ShowWindow(d.h, SW_HIDE);
            }
        }
        for (n, h) in [self.query, self.repl].into_iter().enumerate() {
            if self.bar == 1 {
                SetWindowPos(
                    h,
                    null_mut(),
                    self.px(48 + n as i32 * 222),
                    self.px(103),
                    self.px(169),
                    self.px(23),
                    SWP_NOZORDER | SWP_SHOWWINDOW | SWP_NOACTIVATE,
                );
            } else {
                ShowWindow(h, SW_HIDE);
            }
        }
        self.redraw()
    }
    pub fn hit(&self, x: i32, y: i32) -> i32 {
        self.hits
            .iter()
            .rev()
            .find(|([l, t, w, h], _)| x >= *l && x < l + w && y >= *t && y < t + h)
            .map_or(0, |p| p.1)
    }
    unsafe fn button(&mut self, c: &Strip, r: [i32; 4], id: i32, s: &str, on: bool) {
        if self.hover == id || on {
            c.rect(
                r,
                if id == 13 {
                    0x3424c4
                } else if on {
                    0x504d4d
                } else {
                    0x413f3f
                },
            )
        }
        self.hits.push((r, id));
        c.text(
            r,
            s,
            if s.starts_with(|x: char| x as u32 >= 0xe000) {
                self.icons
            } else {
                self.small
            },
            TEXT,
            true,
        );
    }
    pub unsafe fn paint(&mut self, dc: HDC, area: RECT) {
        let r = self.bounds();
        let w = self.unit(r.right);
        if w < 100 || self.docs.is_empty() {
            return;
        }
        if area.top < self.px(self.top() + 14) {
            let pad = RECT {
                left: 0,
                top: self.px(self.top()),
                right: r.right,
                bottom: self.px(self.top() + 14),
            };
            let brush = CreateSolidBrush(0x1c1b1b);
            FillRect(dc, &pad, brush);
            DeleteObject(brush);
            let Some(c) = Strip::new(r.right, self.px(self.top()), dpi(self.h)) else {
                return;
            };
            self.hits.clear();
            DrawIconEx(
                c.dc,
                self.px(15),
                self.px(10),
                LoadIconW(GetModuleHandleW(null()), 101usize as _),
                self.px(29),
                self.px(29),
                0,
                null_mut(),
                DI_NORMAL,
            );
            c.text([51, 0, 55, 50], "Tafla", self.small, TEXT, false);
            let space = w - 320;
            let n = self.docs.len().min((space / 144).max(1) as usize);
            let overflow = n < self.docs.len();
            self.first = self
                .first
                .min(self.cur)
                .max((self.cur + 1).saturating_sub(n))
                .min(self.docs.len() - n);
            let size = ((space - if overflow { 60 } else { 0 }) / n as i32).min(210);
            let mut x = 105;
            if overflow {
                self.button(&c, [x, 9, 28, 32], 14, "\u{e76b}", false);
                x += 30
            }
            for i in self.first..self.first + n {
                let active = self.cur == i;
                let id = 1000 + i as i32 * 2;
                let b = [x, 7, size - 4, 36];
                if active || self.hover == id || self.hover == id + 1 {
                    c.rect(b, if active { 0x464444 } else { 0x363434 })
                }
                self.hits.push((b, id));
                let s = format!(
                    "{}{}",
                    if self.docs[i].dirty { "●  " } else { "" },
                    self.name(i)
                );
                c.text(
                    [x + 12, 7, size - 49, 36],
                    &s,
                    self.small,
                    if active { TEXT } else { DIM },
                    false,
                );
                self.button(&c, [x + size - 36, 11, 28, 28], id + 1, "×", false);
                x += size
            }
            if overflow {
                self.button(&c, [x, 9, 28, 32], 15, "\u{e76c}", false);
                x += 30
            }
            self.button(&c, [x + 2, 9, 32, 32], 1, "\u{e710}", false);
            for (j, s) in [
                "\u{e921}",
                if IsZoomed(self.h) != 0 {
                    "\u{e923}"
                } else {
                    "\u{e922}"
                },
                "\u{e8bb}",
            ]
            .into_iter()
            .enumerate()
            {
                self.button(
                    &c,
                    [w - 141 + 46 * j as i32, 5, 45, 38],
                    11 + j as i32,
                    s,
                    false,
                )
            }
            for (j, s) in [
                self.t("Plik", "File"),
                self.t("Edycja", "Edit"),
                self.t("Widok", "View"),
            ]
            .into_iter()
            .enumerate()
            {
                self.button(
                    &c,
                    [12 + j as i32 * 67, 54, 64, 32],
                    20 + j as i32,
                    s,
                    false,
                )
            }
            c.text([222, 54, 12, 32], "│", self.small, 0x646363, true);
            for (j, (s, id)) in [
                ("\u{e8e5}", 2),
                ("\u{e74e}", 3),
                ("\u{e7a7}", 6),
                ("\u{e7a6}", 7),
            ]
            .into_iter()
            .enumerate()
            {
                self.button(&c, [242 + j as i32 * 39, 54, 36, 32], id, s, false)
            }
            self.button(&c, [w - 137, 54, 38, 32], 8, "\u{e721}", self.bar == 1);
            self.button(&c, [w - 94, 54, 38, 32], 9, "\u{e8c4}", self.wrap);
            self.button(&c, [w - 51, 54, 38, 32], 10, "\u{e713}", self.bar == 2);
            if self.bar == 1 {
                for x in [15, 237] {
                    c.rect([x, 96, 212, 36], 0x333131)
                }
                c.text([16, 96, 32, 36], "\u{e721}", self.icons, DIM, true);
                c.text([238, 96, 32, 36], "→", self.small, DIM, true);
                self.button(&c, [458, 97, 88, 34], 31, self.t("Znajdź", "Find"), false);
                self.button(
                    &c,
                    [550, 97, 94, 34],
                    32,
                    self.t("Zamień", "Replace"),
                    false,
                );
            } else if self.bar == 2 {
                for (i, s) in ["Glass", "Acrylic", "Mica", self.t("Pełne", "Solid")]
                    .into_iter()
                    .enumerate()
                {
                    self.button(
                        &c,
                        [15 + i as i32 * 78, 97, 74, 34],
                        40 + i as i32,
                        s,
                        self.mode == i,
                    )
                }
                self.button(
                    &c,
                    [338, 97, 96, 34],
                    44,
                    if self.mono { "Consolas" } else { "Segoe UI" },
                    true,
                );
                self.button(&c, [450, 97, 45, 34], 45, "PL", !self.en);
                self.button(&c, [498, 97, 45, 34], 46, "EN", self.en);
                self.button(&c, [553, 97, 34, 34], 47, "−", false);
                self.button(&c, [588, 97, 58, 34], 48, &format!("{}%", self.zoom), false);
                self.button(&c, [647, 97, 34, 34], 49, "+", false);
            }
            if self.bar != 0 {
                self.button(&c, [w - 48, 97, 36, 34], 30, "×", false)
            }
            c.show(dc, 0, self)
        }
        if area.bottom > r.bottom - self.px(32) {
            let Some(c) = Strip::new(r.right, self.px(32), dpi(self.h)) else {
                return;
            };
            let h = self.ed();
            let (a, b) = selection(h);
            let line = SendMessageW(h, EM_LINEFROMCHAR, a as _, 0);
            let col = a as isize - SendMessageW(h, EM_LINEINDEX, line as _, 0);
            let mut info = format!(
                "{} {}   ·   {} {}",
                self.t("Wiersz", "Ln"),
                line + 1,
                self.t("Kol.", "Col"),
                col + 1
            );
            if a != b {
                info += &format!("    ·    {} {}", self.t("Zazn.", "Sel"), b - a)
            }
            c.text([20, 0, 248, 32], &info, self.small, DIM, false);
            c.text([275, 0, w - 550, 32], &self.notice, self.small, TEXT, true);
            c.text(
                [w - 276, 0, 276, 32],
                &format!(
                    "{}%     │     {}     │     {}",
                    self.zoom,
                    if self.doc().fmt.lf { "LF" } else { "CRLF" },
                    self.doc().fmt.enc.label()
                ),
                self.small,
                DIM,
                true,
            );
            c.show(dc, r.bottom - self.px(32), self)
        }
    }
}
