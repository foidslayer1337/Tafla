#![windows_subsystem = "windows"]
use std::{
    cell::RefCell,
    fs,
    mem::zeroed,
    os::windows::ffi::{OsStrExt, OsStringExt},
    path::{Path, PathBuf},
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::{Dwm::*, Gdi::*},
    Storage::FileSystem::*,
    System::{LibraryLoader::*, SystemInformation::GetTickCount64, Threading::*},
    UI::{
        Controls::{Dialogs::*, *},
        HiDpi::*,
        Input::KeyboardAndMouse::*,
        Shell::*,
        WindowsAndMessaging::*,
    },
};
mod files;
use files::*;
mod editing;
mod ui;
fn wide(s: impl AsRef<std::ffi::OsStr>) -> Vec<u16> {
    s.as_ref().encode_wide().chain([0]).collect()
}
unsafe fn content(h: HWND) -> String {
    let mut b = vec![0u16; GetWindowTextLengthW(h) as usize + 1];
    let n = GetWindowTextW(h, b.as_mut_ptr(), b.len() as i32);
    String::from_utf16_lossy(&b[..n as usize])
}
fn home() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("Tafla")
}
fn dpi(h: HWND) -> i32 {
    unsafe { GetDpiForWindow(h).max(96) as i32 }
}
unsafe fn font(face: &str, px: i32) -> HFONT {
    CreateFontW(
        -px,
        0,
        0,
        0,
        400,
        0,
        0,
        0,
        1,
        0,
        0,
        5,
        0,
        wide(face).as_ptr(),
    )
}
// Preserve partial wheel deltas and skip RichEdit's queued smooth scrolling.
unsafe extern "system" fn editor_proc(
    h: HWND,
    m: u32,
    w: usize,
    l: isize,
    id: usize,
    data: usize,
) -> isize {
    if m == WM_NCDESTROY {
        RemoveWindowSubclass(h, Some(editor_proc), id);
    }
    if m == WM_MOUSEWHEEL && w & 0x000c == 0 {
        let mut lines = 3u32;
        SystemParametersInfoW(SPI_GETWHEELSCROLLLINES, 0, &mut lines as *mut _ as _, 0);
        let page = lines == u32::MAX;
        let delta =
            data as i32 - (w >> 16) as i16 as i32 * if page { 1 } else { lines.min(100) as i32 };
        SetWindowSubclass(h, Some(editor_proc), id, (delta % 120) as usize);
        let steps = delta / 120;
        if steps != 0 {
            if page {
                SendMessageW(
                    h,
                    EM_SCROLL,
                    if steps < 0 { SB_PAGEUP } else { SB_PAGEDOWN } as _,
                    0,
                );
            } else {
                SendMessageW(h, EM_LINESCROLL, 0, steps as isize);
            }
        }
        return 0;
    }
    DefSubclassProc(h, m, w, l)
}
unsafe fn rich(parent: HWND, multi: bool) -> HWND {
    let style = if multi {
        ES_MULTILINE | ES_WANTRETURN | ES_AUTOVSCROLL | ES_NOHIDESEL | ES_AUTOHSCROLL
    } else {
        ES_AUTOHSCROLL
    };
    let h = CreateWindowExW(
        0,
        wide("RICHEDIT50W").as_ptr(),
        null(),
        WS_CHILD | WS_TABSTOP | style as u32 | if multi { WS_VSCROLL } else { 0 },
        0,
        0,
        0,
        0,
        parent,
        null_mut(),
        GetModuleHandleW(null()),
        null(),
    );
    if h.is_null() {
        return h;
    }
    if multi {
        SetWindowSubclass(h, Some(editor_proc), 1, 0);
    }
    SetWindowTheme(h, wide("DarkMode_Explorer").as_ptr(), null());
    SendMessageW(h, WM_USER + 89, 1, 0);
    SendMessageW(h, WM_USER + 53, 0, if multi { 100_000_000 } else { 4096 });
    SendMessageW(h, WM_USER + 82, 128, 0);
    SendMessageW(h, WM_USER + 67, 0, if multi { 0x1c1b1b } else { 0x333131 });
    h
}
unsafe fn ink(h: HWND) {
    let mut cf = [0u32; 23];
    cf[0] = 92;
    cf[1] = 0x40000000;
    cf[5] = 0xf5f5f5;
    SendMessageW(h, WM_USER + 68, 0, cf.as_ptr() as _);
    SendMessageW(h, WM_USER + 68, 4, cf.as_ptr() as _);
}
struct Doc {
    h: HWND,
    path: Option<PathBuf>,
    stamp: Option<(u64, std::time::SystemTime)>,
    fmt: Format,
    dirty: bool,
    draft: PathBuf,
    num: usize,
    pending: bool,
}
struct App {
    h: HWND,
    docs: Vec<Doc>,
    panel: Option<ui::menu::Panel>,
    pinned: bool,
    jump: HWND,
    closed: Vec<PathBuf>,
    case: bool,
    cur: usize,
    count: usize,
    en: bool,
    wrap: bool,
    mono: bool,
    zoom: i32,
    mode: usize,
    bar: u8,
    query: HWND,
    repl: HWND,
    body: HFONT,
    small: HFONT,
    icons: HFONT,
    pressed: i32,
    hover: i32,
    hits: Vec<([i32; 4], i32)>,
    notice: String,
    first: usize,
    blur: bool,
}
thread_local! {static APP:RefCell<Option<App>>=const{RefCell::new(None)};}
impl App {
    fn t<'a>(&self, p: &'a str, e: &'a str) -> &'a str {
        if self.en {
            e
        } else {
            p
        }
    }
    fn doc(&self) -> &Doc {
        &self.docs[self.cur]
    }
    fn ed(&self) -> HWND {
        self.doc().h
    }
    fn name(&self, i: usize) -> String {
        let d = &self.docs[i];
        d.path
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| format!("{} {}", self.t("Notatka", "Note"), d.num))
    }
    unsafe fn init(h: HWND) -> Self {
        let _ = fs::create_dir_all(home());
        let cfg = fs::read_to_string(home().join("settings")).unwrap_or_default();
        let v: Vec<_> = cfg
            .split_whitespace()
            .filter_map(|s| s.parse::<i32>().ok())
            .collect();
        let val = |i, d| v.get(i).copied().unwrap_or(d);
        let mut a = Self {
            h,
            docs: vec![],
            panel: None,
            pinned: false,
            jump: rich(h, false),
            closed: vec![],
            case: false,
            cur: 0,
            count: 0,
            en: val(0, 0) == 1,
            wrap: val(1, 1) == 1,
            mono: val(2, 0) == 1,
            zoom: val(3, 100).clamp(50, 300),
            mode: val(4, 0).clamp(0, 3) as _,
            bar: 0,
            query: rich(h, false),
            repl: rich(h, false),
            body: null_mut(),
            small: null_mut(),
            icons: null_mut(),
            pressed: 0,
            hover: 0,
            hits: vec![],
            notice: String::new(),
            first: 0,
            blur: false,
        };
        a.style();
        a.fonts();
        a
    }
    unsafe fn style(&mut self) {
        let margins = MARGINS {
            cxLeftWidth: 0,
            cxRightWidth: 0,
            cyTopHeight: self.px(94),
            cyBottomHeight: self.px(32),
        };
        DwmExtendFrameIntoClientArea(self.h, &margins);
        let kind = [3i32, 3, 2, 1][self.mode];
        self.blur = DwmSetWindowAttribute(self.h, 38, &kind as *const _ as _, 4) >= 0 && kind != 1;
    }
    unsafe fn fonts(&mut self) {
        let old = [self.body, self.small, self.icons];
        self.body = font(if self.mono { "Consolas" } else { "Segoe UI" }, self.px(18));
        self.small = font("Segoe UI", self.px(14));
        self.icons = font("Segoe Fluent Icons", self.px(16));
        for h in [self.query, self.repl, self.jump] {
            SendMessageW(h, WM_SETFONT, self.small as _, 1);
            ink(h);
        }
        for d in &self.docs {
            self.configure(d.h)
        }
        for f in old {
            if !f.is_null() {
                DeleteObject(f);
            }
        }
    }
    unsafe fn configure(&self, h: HWND) {
        let modified = SendMessageW(h, EM_GETMODIFY, 0, 0);
        SendMessageW(h, WM_SETFONT, self.body as _, 1);
        ink(h);
        self.view(h);
        SendMessageW(h, EM_SETMODIFY, modified as _, 0);
    }
    unsafe fn view(&self, h: HWND) {
        SendMessageW(h, WM_USER + 225, self.zoom as _, 100);
        SendMessageW(h, WM_USER + 72, 0, if self.wrap { 0 } else { 1 });
        let m = self.px(25);
        SendMessageW(h, EM_SETMARGINS, 3, (m | (m << 16)) as _);
    }
    unsafe fn title(&self) {
        let s = format!(
            "{}{} — Tafla",
            if self.doc().dirty || SendMessageW(self.ed(), EM_GETMODIFY, 0, 0) != 0 {
                "● "
            } else {
                ""
            },
            self.name(self.cur)
        );
        SetWindowTextW(self.h, wide(s).as_ptr());
        self.redraw()
    }
    unsafe fn redraw(&self) {
        InvalidateRect(self.h, null(), 0);
    }
    unsafe fn select(&mut self, i: usize) {
        self.cur = i;
        self.notice.clear();
        self.layout();
        SetFocus(self.ed());
        self.title()
    }
    unsafe fn add(
        &mut self,
        path: Option<PathBuf>,
        s: &str,
        fmt: Format,
        recovery: Option<PathBuf>,
    ) {
        let h = rich(self.h, true);
        if h.is_null() {
            self.error("RichEdit");
            return;
        }
        self.configure(h);
        if !s.is_empty() && SetWindowTextW(h, wide(s).as_ptr()) == 0 {
            DestroyWindow(h);
            self.error(self.t("Nie udało się otworzyć tekstu.", "Unable to load text."));
            return;
        }
        SendMessageW(h, EM_SETMODIFY, 0, 0);
        SendMessageW(h, WM_USER + 69, 0, 0x80001);
        self.count += 1;
        let dirty = recovery.is_some();
        let draft = home().join(format!(
            "{}-{}-{}.draft",
            std::process::id(),
            unsafe { GetTickCount64() },
            self.count
        ));
        self.docs.push(Doc {
            h,
            stamp: path.as_deref().and_then(stamp),
            path,
            fmt,
            dirty,
            draft,
            num: self.count,
            pending: false,
        });
        let i = self.docs.len() - 1;
        self.select(i);
        if let Some(old) = recovery {
            if fs::rename(&old, &self.docs[i].draft).is_err() {
                self.docs[i].draft = old
            }
            self.notice = self.t("Odzyskano szkic", "Draft recovered").into()
        }
    }
    unsafe fn recover(&mut self) {
        if let Ok(entries) = fs::read_dir(home()) {
            for e in entries.flatten() {
                let p = e.path();
                if p.extension().is_none_or(|x| x != "draft") {
                    continue;
                }
                let Some(pid) = e
                    .file_name()
                    .to_string_lossy()
                    .split('-')
                    .next()
                    .and_then(|s| s.parse::<u32>().ok())
                else {
                    continue;
                };
                let proc = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
                if !proc.is_null() {
                    let mut status = 0;
                    let alive = GetExitCodeProcess(proc, &mut status) == 0 || status == 259;
                    CloseHandle(proc);
                    if alive {
                        continue;
                    }
                }
                if let Ok(s) = fs::read_to_string(&p) {
                    self.add(None, &s, Format::default(), Some(p))
                }
            }
        }
    }
    unsafe fn error(&self, msg: &str) {
        self.ask(
            self.t("Nie udało się wykonać operacji", "Operation failed"),
            msg,
            &[(IDOK, "OK")],
            IDOK,
        );
    }
    unsafe fn dialog(&self, save: bool) -> Option<PathBuf> {
        let mut b = vec![0u16; 32768];
        if save {
            if let Some(p) = &self.doc().path {
                let x = wide(p);
                if x.len() < b.len() {
                    b[..x.len()].copy_from_slice(&x)
                }
            }
        }
        let filter = wide(self.t(
            "Tekst\0*.txt;*.md;*.log;*.csv;*.json;*.rs;*.ini\0Wszystkie pliki\0*.*\0",
            "Text\0*.txt;*.md;*.log;*.csv;*.json;*.rs;*.ini\0All files\0*.*\0",
        ));
        let ext = wide("txt");
        let mut o: OPENFILENAMEW = zeroed();
        o.lStructSize = size_of::<OPENFILENAMEW>() as _;
        o.hwndOwner = self.h;
        o.lpstrFile = b.as_mut_ptr();
        o.nMaxFile = b.len() as _;
        o.lpstrFilter = filter.as_ptr();
        o.lpstrDefExt = ext.as_ptr();
        o.Flags = OFN_EXPLORER
            | OFN_NOCHANGEDIR
            | OFN_PATHMUSTEXIST
            | if save {
                OFN_OVERWRITEPROMPT
            } else {
                OFN_FILEMUSTEXIST
            };
        let ok = if save {
            GetSaveFileNameW(&mut o)
        } else {
            GetOpenFileNameW(&mut o)
        };
        (ok != 0).then(|| {
            PathBuf::from(std::ffi::OsString::from_wide(
                &b[..b.iter().position(|&x| x == 0).unwrap()],
            ))
        })
    }
    unsafe fn open(&mut self, p: PathBuf) {
        let p = std::path::absolute(&p).unwrap_or(p);
        if let Some(i) = self.docs.iter().position(|d| d.path.as_ref() == Some(&p)) {
            self.select(i);
            return;
        }
        if p.metadata().is_ok_and(|m| m.len() > 32 * 1024 * 1024) {
            self.error(self.t("Limit pliku to 32 MiB.", "File limit is 32 MiB."));
            return;
        }
        let bytes = match fs::read(&p) {
            Ok(x) => x,
            Err(e) => {
                self.error(&format!("{}\n{e}", p.display()));
                return;
            }
        };
        if let Some((s, f)) = decode(&bytes) {
            let blank = !self.docs.is_empty()
                && self.doc().path.is_none()
                && !self.doc().dirty
                && GetWindowTextLengthW(self.ed()) == 0;
            let old = self.cur;
            let n = self.docs.len();
            self.add(Some(p), &s, f, None);
            if blank && self.docs.len() > n {
                DestroyWindow(self.docs.remove(old).h);
                self.cur -= 1;
                self.redraw()
            }
        } else {
            self.error(self.t(
                "Nieobsługiwany format. Wybierz tekst UTF-8 lub UTF-16 z BOM.",
                "Unsupported file. Use UTF-8 or UTF-16 with BOM.",
            ))
        }
    }
    unsafe fn save(&mut self, as_new: bool) -> bool {
        let path = if as_new || self.doc().path.is_none() {
            let Some(p) = self.dialog(true) else {
                return false;
            };
            p
        } else {
            self.doc().path.clone().unwrap()
        };
        if self
            .docs
            .iter()
            .enumerate()
            .any(|(i, d)| i != self.cur && d.path.as_ref() == Some(&path))
        {
            self.error(self.t(
                "Plik jest otwarty w innej karcie.",
                "File open in another tab.",
            ));
            return false;
        }
        if self.doc().path.as_ref() == Some(&path)
            && self.doc().stamp != stamp(&path)
            && self.ask(
                self.t("Plik zmienił się na dysku", "File changed on disk"),
                self.t(
                    "Nadpisanie zastąpi zmiany wprowadzone poza Taflą.",
                    "Overwriting will replace changes made outside Tafla.",
                ),
                &[
                    (IDYES, self.t("Nadpisz", "Overwrite")),
                    (IDCANCEL, self.t("Anuluj", "Cancel")),
                ],
                IDCANCEL,
            ) != IDYES
        {
            return false;
        }
        let b = encode(&content(self.ed()), self.doc().fmt);
        if let Err(e) = write(&path, &b) {
            self.error(&e.to_string());
            return false;
        }
        let d = &mut self.docs[self.cur];
        d.stamp = stamp(&path);
        d.path = Some(path);
        d.dirty = false;
        d.pending = false;
        let _ = fs::remove_file(&d.draft);
        SendMessageW(d.h, EM_SETMODIFY, 0, 0);
        self.notice = self.t("Zapisano", "Saved").into();
        self.title();
        true
    }
    unsafe fn confirm_close(&mut self) -> bool {
        if self.doc().dirty || SendMessageW(self.ed(), EM_GETMODIFY, 0, 0) != 0 {
            let label = format!(
                "{}\n{}",
                self.name(self.cur),
                self.t(
                    "Jeśli nie zapiszesz zmian, utracisz je.",
                    "Discarding will permanently remove unsaved changes."
                )
            );
            self.backup();
            match self.ask(
                self.t("Zapisać zmiany?", "Save changes?"),
                &label,
                &[
                    (IDYES, self.t("Zapisz", "Save")),
                    (IDNO, self.t("Nie zapisuj", "Discard")),
                    (IDCANCEL, self.t("Anuluj", "Cancel")),
                ],
                IDYES,
            ) {
                IDNO => (),
                IDYES if self.save(false) => (),
                _ => return false,
            }
        }
        true
    }
    unsafe fn close_all(&mut self) {
        let start = self.cur;
        for offset in 0..self.docs.len() {
            let i = (start + offset) % self.docs.len();
            if !self.docs[i].dirty && SendMessageW(self.docs[i].h, EM_GETMODIFY, 0, 0) == 0 {
                continue;
            }
            if self.cur != i {
                self.select(i);
            }
            if !self.confirm_close() {
                self.redraw();
                return;
            }
        }
        // Only discard drafts after every tab has been confirmed.
        for doc in &self.docs {
            let _ = fs::remove_file(&doc.draft);
        }
        DestroyWindow(self.h);
    }
    unsafe fn close(&mut self) -> bool {
        if !self.confirm_close() {
            return false;
        }
        let d = self.docs.remove(self.cur);
        if let Some(path) = d.path {
            if self.closed.len() >= 16 {
                self.closed.remove(0);
            }
            self.closed.push(path);
        }
        let _ = fs::remove_file(d.draft);
        DestroyWindow(d.h);
        if self.docs.is_empty() {
            DestroyWindow(self.h);
        } else {
            self.select(self.cur.min(self.docs.len() - 1))
        }
        true
    }
    unsafe fn changed(&mut self, h: HWND) {
        if let Some(d) = self.docs.iter_mut().find(|d| d.h == h) {
            let clean = !d.dirty;
            d.dirty = true;
            d.pending = true;
            self.notice.clear();
            SetTimer(self.h, 7, 1800, None);
            if clean {
                self.title()
            } else {
                self.status()
            }
        }
    }
    unsafe fn backup(&mut self) {
        KillTimer(self.h, 7);
        for d in &mut self.docs {
            if d.pending {
                if write(&d.draft, content(d.h).as_bytes()).is_ok() {
                    d.pending = false
                } else {
                    self.notice = if self.en {
                        "Backup failed"
                    } else {
                        "Błąd kopii"
                    }
                    .into()
                }
            }
        }
        self.status()
    }
    unsafe fn find(&mut self, action: i32) {
        let replace = action == 32;
        let back = action == 33;
        let key = content(self.query);
        if key.is_empty() {
            SetFocus(self.query);
            return;
        }
        let h = self.ed();
        let (a, b) = selection(h);
        #[repr(C)]
        struct Find {
            start: i32,
            end: i32,
            text: *const u16,
            lo: i32,
            hi: i32,
        }
        let needle = wide(&key);
        let mut f = Find {
            start: if replace || back { a } else { b },
            end: if back { 0 } else { -1 },
            text: needle.as_ptr(),
            lo: 0,
            hi: 0,
        };
        let case = self.case;
        let search = |f: &mut Find| {
            SendMessageW(
                h,
                WM_USER + 124,
                usize::from(!back) | if case { 4 } else { 0 },
                f as *mut _ as isize,
            ) >= 0
        };
        if action == 34 {
            let original: Vec<u16> = content(h).replace("\r\n", "\r").encode_utf16().collect();
            let replacement: Vec<u16> = content(self.repl).encode_utf16().collect();
            let mut out = Vec::new();
            let mut count = 0;
            f.start = 0;
            while search(&mut f) {
                if f.lo < f.start || f.hi <= f.lo || f.hi as usize > original.len() {
                    return;
                }
                out.extend_from_slice(&original[f.start as usize..f.lo as usize]);
                out.extend_from_slice(&replacement);
                if out.len() + original.len() - f.hi as usize > 100_000_000 {
                    self.error(self.t("Wynik jest za duży.", "Result too large."));
                    return;
                }
                f.start = f.hi;
                count += 1;
            }
            if count != 0 {
                out.extend_from_slice(&original[f.start as usize..]);
                out.push(0);
                SendMessageW(h, EM_SETSEL, 0, -1);
                SendMessageW(h, EM_REPLACESEL, 1, out.as_ptr() as _);
                SendMessageW(h, EM_SETSEL, 0, 0);
                self.changed(h);
            }
            self.notice = format!("{} {}", self.t("Zamieniono", "Replaced"), count);
            self.status();
            return;
        }
        if replace && a != b && search(&mut f) && f.lo == a && f.hi == b {
            SendMessageW(h, EM_REPLACESEL, 1, wide(content(self.repl)).as_ptr() as _);
            self.changed(h);
            f.start = selection(h).1
        }
        if !search(&mut f) {
            f.start = if back { GetWindowTextLengthW(h) } else { 0 };
            if !search(&mut f) {
                self.notice = self.t("Brak wyników", "No matches").into();
                self.status();
                return;
            }
        }
        self.notice.clear();
        SendMessageW(h, EM_SETSEL, f.lo as _, f.hi as _);
        SendMessageW(h, EM_SCROLLCARET, 0, 0);
        self.status();
    }
}
unsafe fn selection(h: HWND) -> (i32, i32) {
    let (mut a, mut b) = (0i32, 0i32);
    SendMessageW(h, EM_GETSEL, &mut a as *mut _ as _, &mut b as *mut _ as _);
    (a, b)
}

impl App {
    unsafe fn act(&mut self, id: i32) {
        if self.docs.is_empty() {
            return;
        }
        let h = self.ed();
        match id {
            60..=67 => self.extra(id),
            1 => self.add(None, "", Format::default(), None),
            2 => {
                if let Some(p) = self.dialog(false) {
                    self.open(p)
                }
            }
            3 | 4 => {
                self.save(id == 4);
            }
            5 => {
                self.close();
            }
            6 | 7 | 50..=53 => {
                let m = match id {
                    6 => EM_UNDO,
                    7 => WM_USER + 84,
                    50 => WM_CUT,
                    51 => WM_COPY,
                    52 => WM_PASTE,
                    _ => EM_SETSEL,
                };
                SetFocus(h);
                SendMessageW(h, m, 0, if id == 53 { -1 } else { 0 });
                if id != 51 && id != 53 && SendMessageW(h, EM_GETMODIFY, 0, 0) != 0 {
                    self.changed(h)
                }
            }
            8 | 10 | 30 => {
                let b = if id == 8 {
                    1
                } else if id == 10 {
                    2
                } else {
                    0
                };
                self.bar = if self.bar == b { 0 } else { b };
                self.layout();
                if self.bar == 1 {
                    SetFocus(self.query);
                    SendMessageW(self.query, EM_SETSEL, 0, -1);
                } else {
                    SetFocus(h);
                }
            }
            11 => {
                ShowWindow(self.h, SW_MINIMIZE);
            }
            12 => {
                ShowWindow(
                    self.h,
                    if IsZoomed(self.h) == 0 {
                        SW_MAXIMIZE
                    } else {
                        SW_RESTORE
                    },
                );
                self.layout()
            }
            13 => {
                PostMessageW(self.h, WM_CLOSE, 0, 0);
            }
            14 | 15 => {
                let n = self.docs.len();
                self.select((self.cur + if id == 14 { n - 1 } else { 1 }) % n)
            }
            20..=22 => self.menu(id, None),
            31..=34 => self.find(id),
            35 => {
                self.case = !self.case;
                self.redraw()
            }
            54 => {
                if let Some(p) = self.closed.pop() {
                    self.open(p)
                } else {
                    self.notice = self.t("Brak zamkniętych plików", "No closed files").into();
                    self.status()
                }
            }
            55 => {
                let old = self.cur;
                for i in 0..self.docs.len() {
                    if self.docs[i].dirty || SendMessageW(self.docs[i].h, EM_GETMODIFY, 0, 0) != 0 {
                        self.select(i);
                        if !self.save(false) {
                            return;
                        }
                    }
                }
                self.select(old)
            }
            101..=109 => {
                let i = if id == 109 {
                    self.docs.len() - 1
                } else {
                    (id - 101) as usize
                };
                if i < self.docs.len() {
                    self.select(i)
                }
            }
            9 | 40..=49 => {
                match id {
                    9 => self.wrap = !self.wrap,
                    40..=43 => {
                        self.mode = (id - 40) as _;
                        self.style()
                    }
                    44 => self.mono = !self.mono,
                    45 | 46 => {
                        self.en = id == 46;
                        self.notice.clear();
                    }
                    47 => self.zoom = (self.zoom - 10).max(50),
                    48 => self.zoom = 100,
                    _ => self.zoom = (self.zoom + 10).min(300),
                }
                if id == 44 {
                    self.fonts()
                } else if id == 9 || id >= 47 {
                    for d in &self.docs {
                        self.view(d.h)
                    }
                }
                let _ = fs::write(
                    home().join("settings"),
                    format!(
                        "{} {} {} {} {}",
                        self.en as i32, self.wrap as i32, self.mono as i32, self.zoom, self.mode
                    ),
                );
                self.title();
                SetFocus(h);
            }
            1000.. => {
                let n = (id - 1000) as usize / 2;
                if n < self.docs.len() {
                    self.select(n);
                    if id % 2 == 1 {
                        self.close();
                    }
                }
            }
            _ => (),
        }
    }
}
fn xy(l: isize) -> (i32, i32) {
    (l as i16 as i32, (l >> 16) as i16 as i32)
}
unsafe extern "system" fn wnd(h: HWND, m: u32, w: usize, l: isize) -> isize {
    match m {
        WM_NCCALCSIZE | WM_NCPAINT | 0x00ae | 0x00af => return 0,
        WM_NCACTIVATE => return DefWindowProcW(h, m, w, -1),
        WM_WINDOWPOSCHANGING if l != 0 => {
            // DWM can move the existing surface without repainting the editor.
            let pos = &mut *(l as *mut WINDOWPOS);
            let mask = SWP_NOSIZE | SWP_NOMOVE | SWP_FRAMECHANGED | SWP_SHOWWINDOW | SWP_HIDEWINDOW;
            if pos.flags & mask == SWP_NOSIZE && IsWindowVisible(h) != 0 && IsIconic(h) == 0 {
                pos.flags |= SWP_NOREDRAW;
            }
        }
        WM_EXITSIZEMOVE => {
            InvalidateRect(h, null(), 0);
        }
        WM_ERASEBKGND => return 1,
        WM_DESTROY => {
            PostQuitMessage(0);
            return 0;
        }
        WM_GETMINMAXINFO => {
            let mm = &mut *(l as *mut MINMAXINFO);
            let mut mi: MONITORINFO = zeroed();
            mi.cbSize = size_of::<MONITORINFO>() as _;
            if GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut mi) != 0 {
                mm.ptMaxPosition = POINT {
                    x: mi.rcWork.left - mi.rcMonitor.left,
                    y: mi.rcWork.top - mi.rcMonitor.top,
                };
                mm.ptMaxSize = POINT {
                    x: mi.rcWork.right - mi.rcWork.left,
                    y: mi.rcWork.bottom - mi.rcWork.top,
                }
            }
            mm.ptMinTrackSize = POINT {
                x: 760 * dpi(h) / 96,
                y: 410 * dpi(h) / 96,
            };
            return 0;
        }
        WM_COMMAND if (w >> 16) == EN_CHANGE as usize => {
            // Menu and search commands already mark their own edits.
            if APP.with(|cell| cell.try_borrow().is_ok()) {
                PostMessageW(h, WM_APP + 2, 0, l);
            }
            return 0;
        }
        WM_NOTIFY if l != 0 && (*(l as *const NMHDR)).code == 0x702 => {
            PostMessageW(h, WM_APP + 3, 0, 0);
            return 0;
        }
        _ => (),
    }
    let result = APP.with(|cell| {
        let mut guard = cell.try_borrow_mut().ok()?;
        let a = guard.as_mut()?;
        if a.docs.is_empty() {
            return None;
        }
        let (x, y) = xy(l);
        if a.panel.is_some() {
            match m {
                WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP | WM_RBUTTONDOWN | WM_MBUTTONDOWN => {
                    a.panel_mouse(m, x, y);
                    return Some(0);
                }
                WM_CAPTURECHANGED | WM_CANCELMODE | WM_SIZE | WM_CLOSE | WM_DPICHANGED
                | WM_NCLBUTTONDOWN => a.dismiss(),
                WM_ACTIVATE if w & 0xffff == 0 => a.dismiss(),
                WM_APP if !(20..=22).contains(&w) => a.dismiss(),
                _ => (),
            }
        }
        let hit = || a.hit(a.unit(x), a.unit(y));
        match m {
            WM_NCHITTEST => {
                let mut pt = POINT { x, y };
                ScreenToClient(h, &mut pt);
                let r = a.bounds();
                let edge = a.px(6);
                if IsZoomed(h) == 0 {
                    let hor = if pt.x < edge {
                        1
                    } else if pt.x >= r.right - edge {
                        2
                    } else {
                        0
                    };
                    let ver = if pt.y < edge {
                        1
                    } else if pt.y >= r.bottom - edge {
                        2
                    } else {
                        0
                    };
                    let ht = [
                        HTCLIENT,
                        HTLEFT,
                        HTRIGHT,
                        HTTOP,
                        HTTOPLEFT,
                        HTTOPRIGHT,
                        HTBOTTOM,
                        HTBOTTOMLEFT,
                        HTBOTTOMRIGHT,
                    ][hor + 3 * ver];
                    if ht != HTCLIENT {
                        return Some(ht as isize);
                    }
                }
                return Some(
                    if pt.y < a.px(50) && a.hit(a.unit(pt.x), a.unit(pt.y)) == 0 {
                        HTCAPTION
                    } else {
                        HTCLIENT
                    } as isize,
                );
            }
            WM_SIZE => a.layout(),
            WM_DPICHANGED => {
                let r = *(l as *const RECT);
                SetWindowPos(
                    h,
                    null_mut(),
                    r.left,
                    r.top,
                    r.right - r.left,
                    r.bottom - r.top,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
                a.style();
                a.fonts();
                a.layout()
            }
            WM_PAINT => {
                let mut ps = zeroed();
                let dc = BeginPaint(h, &mut ps);
                a.paint(dc, ps.rcPaint);
                EndPaint(h, &ps);
            }
            WM_PRINTCLIENT => a.paint(w as _, a.bounds()),
            WM_MOUSEMOVE => {
                let id = hit();
                if id != a.hover {
                    a.hover = id;
                    a.redraw();
                    let mut t = TRACKMOUSEEVENT {
                        cbSize: size_of::<TRACKMOUSEEVENT>() as _,
                        dwFlags: TME_LEAVE,
                        hwndTrack: h,
                        dwHoverTime: 0,
                    };
                    TrackMouseEvent(&mut t);
                }
            }
            0x2a3 => {
                a.hover = 0;
                a.redraw()
            }
            WM_LBUTTONDOWN => {
                a.pressed = hit();
            }
            WM_LBUTTONUP => {
                let id = hit();
                if id == a.pressed {
                    a.act(id)
                }
                a.pressed = 0;
            }
            WM_MBUTTONUP if hit() >= 1000 => a.act(hit() | 1),
            WM_CONTEXTMENU if w == h as usize && l != -1 => {
                let mut p = POINT { x, y };
                ScreenToClient(h, &mut p);
                let id = a.hit(a.unit(p.x), a.unit(p.y));
                if id >= 1000 {
                    a.select(((id - 1000) / 2) as usize);
                    a.menu(23, Some(POINT { x, y }))
                }
            }
            WM_CONTEXTMENU if w == a.ed() as usize => {
                a.menu(21, if l == -1 { None } else { Some(POINT { x, y }) })
            }
            WM_SETFOCUS => {
                SetFocus(a.ed());
            }
            WM_CLOSE => a.close_all(),
            WM_ENDSESSION if w != 0 => a.backup(),
            WM_DROPFILES => {
                let drop = w as HDROP;
                for i in 0..DragQueryFileW(drop, u32::MAX, null_mut(), 0) {
                    let n = DragQueryFileW(drop, i, null_mut(), 0);
                    let mut v = vec![0; n as usize + 1];
                    DragQueryFileW(drop, i, v.as_mut_ptr(), n + 1);
                    a.open(std::ffi::OsString::from_wide(&v[..n as usize]).into())
                }
                DragFinish(drop);
            }
            WM_TIMER if w == 7 => a.backup(),
            WM_APP => a.act(w as i32),
            x if x == WM_APP + 2 => {
                if a.docs.iter().any(|d| d.h == l as HWND)
                    && SendMessageW(l as HWND, EM_GETMODIFY, 0, 0) != 0
                {
                    a.changed(l as HWND)
                }
            }
            x if x == WM_APP + 3 => a.status(),
            _ => return None,
        }
        Some(0)
    });
    result.unwrap_or_else(|| DefWindowProcW(h, m, w, l))
}
unsafe fn key(m: &MSG) -> i32 {
    if !matches!(m.message, WM_MOUSEWHEEL | WM_KEYDOWN | WM_SYSKEYDOWN) {
        return 0;
    }
    let held = |k| GetKeyState(k as i32) < 0;
    let ctrl = held(VK_CONTROL) && !held(VK_MENU);
    let shift = held(VK_SHIFT);
    if m.message == WM_MOUSEWHEEL && ctrl {
        return if (m.wParam >> 16) as i16 > 0 { 49 } else { 47 };
    }
    if m.message != WM_KEYDOWN && m.message != WM_SYSKEYDOWN {
        return 0;
    }
    let k = m.wParam as u16;
    if APP.with(|cell| cell.borrow_mut().as_mut().is_some_and(|a| a.panel_key(k))) {
        return -1;
    }
    if k == VK_F10 && !shift {
        return 20;
    }
    if held(VK_MENU) && !held(VK_CONTROL) {
        match k {
            VK_F | VK_P => return 20,
            VK_E => return 21,
            VK_V | VK_W => return 22,
            _ => (),
        }
    }
    if k == VK_F5 {
        return 63;
    }
    if ctrl {
        return match k {
            VK_C if shift => 60,
            VK_D => 61,
            VK_G => 62,
            VK_I if shift => 65,
            VK_PRIOR => 14,
            VK_NEXT => 15,
            VK_T if shift => 54,
            VK_1..=VK_9 => 101 + i32::from(k - VK_1),
            VK_N | VK_T => 1,
            VK_O => 2,
            VK_S if shift => 4,
            VK_S => 3,
            VK_W => 5,
            VK_F | VK_H => 8,
            VK_OEM_COMMA => 10,
            VK_TAB if shift => 14,
            VK_TAB => 15,
            VK_OEM_PLUS | VK_ADD => 49,
            VK_OEM_MINUS | VK_SUBTRACT => 47,
            VK_0 => 48,
            _ => 0,
        };
    }
    if held(VK_MENU) && held(VK_CONTROL) && !held(VK_RMENU) && k == VK_S {
        return 55;
    }
    if held(VK_MENU) && !held(VK_CONTROL) && k == VK_Z {
        return 9;
    }
    APP.with(|cell| {
        let guard = cell.borrow();
        let a = guard.as_ref().unwrap();
        if m.hwnd == a.jump && k == VK_RETURN {
            return 67;
        }
        if k == VK_ESCAPE && a.bar != 0 {
            return 30;
        }
        if k == VK_F3 {
            return if a.bar == 1 {
                if shift {
                    33
                } else {
                    31
                }
            } else {
                8
            };
        }
        if a.bar == 1 && (m.hwnd == a.query || m.hwnd == a.repl) {
            if k == VK_RETURN {
                return if m.hwnd == a.query {
                    if shift {
                        33
                    } else {
                        31
                    }
                } else {
                    32
                };
            }
            if k == VK_TAB {
                SetFocus(if m.hwnd == a.query { a.repl } else { a.query });
                return -1;
            }
        }
        0
    })
}
fn main() {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        windows_sys::Win32::System::Ole::OleInitialize(null());
        if LoadLibraryExW(
            wide("Msftedit.dll").as_ptr(),
            null_mut(),
            LOAD_LIBRARY_SEARCH_SYSTEM32,
        )
        .is_null()
        {
            return;
        }
        let name = wide("TaflaEditor");
        let inst = GetModuleHandleW(null());
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wnd),
            hInstance: inst,
            hIcon: LoadIconW(inst, 101usize as _),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            lpszClassName: name.as_ptr(),
            ..zeroed()
        };
        RegisterClassW(&wc);
        ui::menu::register(inst);
        let s = GetDpiForSystem() as i32;
        let width = (1000 * s / 96).min(GetSystemMetrics(SM_CXSCREEN));
        let height = (700 * s / 96).min(GetSystemMetrics(SM_CYSCREEN));
        let h = CreateWindowExW(
            0,
            name.as_ptr(),
            wide("Tafla").as_ptr(),
            WS_POPUP
                | WS_THICKFRAME
                | WS_SYSMENU
                | WS_MINIMIZEBOX
                | WS_MAXIMIZEBOX
                | WS_CLIPCHILDREN,
            (GetSystemMetrics(SM_CXSCREEN) - width) / 2,
            (GetSystemMetrics(SM_CYSCREEN) - height) / 2,
            width,
            height,
            null_mut(),
            null_mut(),
            inst,
            null(),
        );
        if h.is_null() {
            return;
        }
        for (k, v) in [(20, 1i32), (34, -2), (33, 2)] {
            DwmSetWindowAttribute(h, k, &v as *const _ as _, 4);
        }

        SetWindowPos(
            h,
            null_mut(),
            0,
            0,
            0,
            0,
            SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
        );
        let mut a = App::init(h);
        a.recover();
        for p in std::env::args_os().skip(1) {
            a.open(p.into())
        }
        if a.docs.is_empty() {
            a.add(None, "", Format::default(), None)
        }
        if a.docs.is_empty() {
            return;
        }
        APP.with(|c| *c.borrow_mut() = Some(a));
        DragAcceptFiles(h, 1);
        ShowWindow(h, SW_SHOW);
        UpdateWindow(h);
        let mut msg = zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            let id = key(&msg);
            if id != 0 {
                if id > 0 {
                    SendMessageW(h, WM_APP, id as _, 0);
                }
                continue;
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        windows_sys::Win32::System::Ole::OleUninitialize();
    }
}
#[cfg(test)]
mod editor_tests {
    use super::*;
    #[test]
    fn native_editor_round_trip_and_undo() {
        unsafe {
            let library = LoadLibraryExW(
                wide("Msftedit.dll").as_ptr(),
                null_mut(),
                LOAD_LIBRARY_SEARCH_SYSTEM32,
            );
            assert!(!library.is_null());
            let host = CreateWindowExW(
                0,
                wide("STATIC").as_ptr(),
                null(),
                WS_POPUP,
                0,
                0,
                640,
                480,
                null_mut(),
                null_mut(),
                GetModuleHandleW(null()),
                null(),
            );
            assert!(!host.is_null());
            let h = rich(host, true);
            assert!(!h.is_null());
            let original = "Łódź ąęźż\r\n\r\n🌙 東京\r\n";
            assert_ne!(SetWindowTextW(h, wide(original).as_ptr()), 0);
            assert_eq!(encode(&content(h), Format::default()), original.as_bytes());
            SendMessageW(h, EM_SETSEL, 0, 4);
            SendMessageW(h, EM_REPLACESEL, 1, wide("Gdańsk").as_ptr() as _);
            assert!(content(h).starts_with("Gdańsk"));
            SendMessageW(h, EM_UNDO, 0, 0);
            assert_eq!(encode(&content(h), Format::default()), original.as_bytes());
            assert_eq!(editing::line_pos(h, 0), None);
            assert_eq!(editing::line_pos(h, 1), Some(0));
            assert_eq!(editing::line_pos(h, 3), Some(11));
            assert_eq!(editing::line_pos(h, 4), Some(17));
            assert_eq!(editing::line_pos(h, 5), None);
            assert_eq!(editing::duplicate(h, 13, 13), (16, wide("\r🌙 東京")));
            assert_eq!(editing::duplicate(h, 11, 13), (13, wide("🌙")));
            assert_eq!(editing::duplicate(h, 17, 17), (17, wide("\r")));
            let long = "x".repeat(12000);
            SetWindowTextW(h, wide(&long).as_ptr());
            assert_eq!(
                editing::duplicate(h, 5000, 5000),
                (12000, wide(format!("\r{long}")))
            );
            DestroyWindow(host);
            FreeLibrary(library);
        }
    }
}
