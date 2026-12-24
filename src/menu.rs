use super::*;
type Entry = (i32, &'static str, &'static str, &'static str, &'static str);
const FILE: &[Entry] = &[
    (1, "\u{e710}", "Nowa karta", "New tab", "Ctrl+N"),
    (2, "\u{e8e5}", "Otwórz…", "Open…", "Ctrl+O"),
    (
        54,
        "\u{e72c}",
        "Przywróć zamknięty plik",
        "Reopen closed file",
        "Ctrl+Shift+T",
    ),
    SEP,
    (3, "\u{e74e}", "Zapisz", "Save", "Ctrl+S"),
    (4, "\u{e792}", "Zapisz jako…", "Save as…", "Ctrl+Shift+S"),
    (55, "\u{e74e}", "Zapisz wszystkie", "Save all", "Ctrl+Alt+S"),
    SEP,
    (
        60,
        "\u{e71b}",
        "Kopiuj ścieżkę",
        "Copy file path",
        "Ctrl+Shift+C",
    ),
    (5, "\u{e8bb}", "Zamknij kartę", "Close tab", "Ctrl+W"),
];
const EDIT: &[Entry] = &[
    (6, "\u{e7a7}", "Cofnij", "Undo", "Ctrl+Z"),
    (7, "\u{e7a6}", "Ponów", "Redo", "Ctrl+Y"),
    SEP,
    (50, "\u{e8c6}", "Wytnij", "Cut", "Ctrl+X"),
    (51, "\u{e8c8}", "Kopiuj", "Copy", "Ctrl+C"),
    (52, "\u{e77f}", "Wklej", "Paste", "Ctrl+V"),
    (53, "\u{e8b3}", "Zaznacz wszystko", "Select all", "Ctrl+A"),
    (
        61,
        "\u{e8c8}",
        "Duplikuj tekst",
        "Duplicate line or selection",
        "Ctrl+D",
    ),
    SEP,
    (
        8,
        "\u{e721}",
        "Znajdź i zamień",
        "Find and replace",
        "Ctrl+F",
    ),
    (
        62,
        "\u{e751}",
        "Przejdź do wiersza…",
        "Go to line…",
        "Ctrl+G",
    ),
    (
        63,
        "\u{e823}",
        "Wstaw datę i godzinę",
        "Insert date and time",
        "F5",
    ),
];
const VIEW: &[Entry] = &[
    (9, "", "Zawijaj wiersze", "Word wrap", "Alt+Z"),
    (64, "", "Zawsze na wierzchu", "Always on top", ""),
    (
        65,
        "\u{e9d9}",
        "Statystyki tekstu",
        "Text statistics",
        "Ctrl+Shift+I",
    ),
    SEP,
    (49, "\u{e8a3}", "Powiększ", "Zoom in", "Ctrl++"),
    (47, "\u{e71f}", "Pomniejsz", "Zoom out", "Ctrl+-"),
    (
        48,
        "\u{e72c}",
        "Resetuj powiększenie",
        "Reset zoom",
        "Ctrl+0",
    ),
    SEP,
    (10, "\u{e713}", "Ustawienia", "Settings", "Ctrl+,"),
];
const TABS: &[Entry] = &[
    (66, "\u{e8c8}", "Duplikuj kartę", "Duplicate tab", ""),
    (
        60,
        "\u{e71b}",
        "Kopiuj ścieżkę",
        "Copy file path",
        "Ctrl+Shift+C",
    ),
    (
        54,
        "\u{e72c}",
        "Przywróć zamknięty plik",
        "Reopen closed file",
        "Ctrl+Shift+T",
    ),
    SEP,
    (5, "\u{e8bb}", "Zamknij kartę", "Close tab", "Ctrl+W"),
];
const SEP: Entry = (0, "", "", "", "");
const WIDTH: i32 = 356;
const ROW: i32 = 33;
fn height(e: &Entry) -> i32 {
    if e.0 == 0 {
        9
    } else {
        ROW
    }
}
pub struct Panel {
    pub window: HWND,
    pub id: i32,
    entries: &'static [Entry],
    selected: Option<usize>,
    pressed: Option<usize>,
    disabled: u32,
    context: bool,
}
impl Panel {
    fn enabled(&self, i: usize) -> bool {
        self.entries[i].0 != 0 && self.disabled & (1 << i) == 0
    }
    fn at(&self, x: i32, y: i32) -> Option<usize> {
        if !(6..WIDTH - 6).contains(&x) {
            return None;
        }
        let mut top = 6;
        for (i, e) in self.entries.iter().enumerate() {
            let end = top + height(e);
            if y >= top && y < end && self.enabled(i) {
                return Some(i);
            }
            top = end
        }
        None
    }
    fn step(&mut self, delta: i32) {
        let len = self.entries.len() as i32;
        let start = self
            .selected
            .map(|i| i as i32)
            .unwrap_or(if delta > 0 { -1 } else { 0 });
        self.selected = (1..=len)
            .map(|k| (start + delta * k).rem_euclid(len) as usize)
            .find(|i| self.enabled(*i))
    }
    unsafe fn paint(&self, a: &App, dc: HDC) {
        let mut r = zeroed();
        GetClientRect(self.window, &mut r);
        let Some(c) = Strip::new(r.right, r.bottom, dpi(a.h)) else {
            return;
        };
        let bg = CreateSolidBrush(0x282727);
        FillRect(c.dc, &r, bg);
        DeleteObject(bg);
        let mut y = 6;
        for (i, &(id, icon, pl, en, shortcut)) in self.entries.iter().enumerate() {
            if id == 0 {
                c.rect([14, y + 4, WIDTH - 28, 1], 0x403f3f);
                y += 9;
                continue;
            }
            if self.selected == Some(i) {
                c.rect(
                    [6, y, WIDTH - 12, ROW - 1],
                    if self.pressed == Some(i) {
                        0x504f4f
                    } else {
                        0x414040
                    },
                )
            }
            let live = self.enabled(i);
            let col = if live { TEXT } else { 0x8c8a8a };
            let checked = (id == 9 && a.wrap) || (id == 64 && a.pinned);
            c.text(
                [10, y, 33, ROW],
                if checked { "\u{e73e}" } else { icon },
                a.icons,
                col,
                true,
            );
            c.text([47, y, 206, ROW], a.t(pl, en), a.small, col, false);
            let old = SelectObject(c.dc, a.small);
            SetTextColor(c.dc, if live { DIM } else { 0x848282 });
            let mut area = RECT {
                left: c.p(249),
                right: c.p(WIDTH - 18),
                top: c.p(y),
                bottom: c.p(y + ROW),
            };
            DrawTextW(
                c.dc,
                wide(shortcut).as_mut_ptr(),
                -1,
                &mut area,
                DT_RIGHT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
            );
            SelectObject(c.dc, old);
            y += ROW;
        }
        c.present(dc, 0, 0xff272728);
    }
}
unsafe extern "system" fn popup_proc(h: HWND, m: u32, w: usize, l: isize) -> isize {
    match m {
        WM_MOUSEACTIVATE => return MA_NOACTIVATE as _,
        WM_ERASEBKGND => return 1,
        WM_PRINTCLIENT | WM_PAINT => {
            let mut ps = zeroed();
            let dc = if m == WM_PAINT {
                BeginPaint(h, &mut ps)
            } else {
                w as HDC
            };
            APP.with(|cell| {
                if let Ok(g) = cell.try_borrow() {
                    if let Some(a) = g.as_ref() {
                        if let Some(p) = &a.panel {
                            p.paint(a, dc)
                        }
                    }
                }
            });
            if m == WM_PAINT {
                EndPaint(h, &ps);
            }
            return 0;
        }
        _ => (),
    }
    DefWindowProcW(h, m, w, l)
}
pub unsafe fn register(inst: HINSTANCE) {
    let class = wide("TaflaMenu");
    let wc = WNDCLASSW {
        lpfnWndProc: Some(popup_proc),
        hInstance: inst,
        hCursor: LoadCursorW(null_mut(), IDC_ARROW),
        lpszClassName: class.as_ptr(),
        ..zeroed()
    };
    RegisterClassW(&wc);
}
impl App {
    pub unsafe fn dismiss(&mut self) {
        if let Some(p) = self.panel.take() {
            if GetCapture() == self.h {
                ReleaseCapture();
            }
            DestroyWindow(p.window);
            self.pressed = 0;
            self.hover = 0;
            self.redraw()
        }
    }
    pub unsafe fn menu(&mut self, id: i32, pt: Option<POINT>) {
        self.dismiss();
        let entries = match id {
            20 => FILE,
            21 => EDIT,
            22 => VIEW,
            _ => TABS,
        };
        let mut pos = POINT {
            x: self.px(12 + (id - 20) * 67),
            y: self.px(89),
        };
        ClientToScreen(self.h, &mut pos);
        let p = pt.unwrap_or(pos);
        let mut mi: MONITORINFO = zeroed();
        mi.cbSize = size_of::<MONITORINFO>() as _;
        GetMonitorInfoW(MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST), &mut mi);
        let r = mi.rcWork;
        let width = self.px(WIDTH);
        let tall = self.px(12 + entries.iter().map(height).sum::<i32>());
        let left = p.x.min(r.right - width).max(r.left);
        let top = p.y.min(r.bottom - tall).max(r.top);
        let window = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            wide("TaflaMenu").as_ptr(),
            wide("Tafla").as_ptr(),
            WS_POPUP,
            left,
            top,
            width,
            tall,
            self.h,
            null_mut(),
            GetModuleHandleW(null()),
            null(),
        );
        if window.is_null() {
            return;
        }
        for (k, v) in [(20, 1i32), (33, 2), (34, 0x535151)] {
            DwmSetWindowAttribute(window, k, &v as *const _ as _, 4);
        }
        let h = self.ed();
        let (a, b) = selection(h);
        let mut disabled = 0;
        for (i, e) in entries.iter().enumerate() {
            let enabled = match e.0 {
                54 => !self.closed.is_empty(),
                60 => self.doc().path.is_some(),
                6 => SendMessageW(h, EM_CANUNDO, 0, 0) != 0,
                7 => SendMessageW(h, WM_USER + 85, 0, 0) != 0,
                50 | 51 => a != b,
                52 => SendMessageW(h, WM_USER + 50, 0, 0) != 0,
                47 => self.zoom > 50,
                49 => self.zoom < 300,
                _ => true,
            };
            if !enabled {
                disabled |= 1 << i;
            }
        }
        self.panel = Some(Panel {
            window,
            id,
            entries,
            selected: None,
            pressed: None,
            disabled,
            context: pt.is_some(),
        });
        self.hover = if pt.is_none() { id } else { 0 };
        ShowWindow(window, SW_SHOWNOACTIVATE);
        InvalidateRect(window, null(), 0);
        SetCapture(self.h);
        self.redraw();
    }
    pub unsafe fn panel_key(&mut self, k: u16) -> bool {
        let Some(p) = self.panel.as_mut() else {
            return false;
        };
        match k {
            VK_DOWN | VK_UP | VK_TAB | VK_HOME | VK_END => {
                if k == VK_HOME || k == VK_END {
                    p.selected = None
                }
                p.step(if k == VK_UP || k == VK_END { -1 } else { 1 });
                InvalidateRect(p.window, null(), 0);
            }
            VK_LEFT | VK_RIGHT if !p.context => {
                let id = 20 + (p.id - 20 + if k == VK_RIGHT { 1 } else { 2 }) % 3;
                self.menu(id, None);
                self.panel_key(VK_DOWN);
            }
            VK_RETURN | VK_SPACE => {
                let action = p.selected.map(|i| p.entries[i].0);
                self.dismiss();
                if let Some(action) = action {
                    self.act(action)
                }
            }
            VK_ESCAPE | VK_MENU | VK_F10 => self.dismiss(),
            _ => {
                self.dismiss();
                return false;
            }
        }
        true
    }
    pub unsafe fn panel_mouse(&mut self, m: u32, x: i32, y: i32) {
        let target = self.hit(self.unit(x), self.unit(y));
        let mut loc = POINT { x, y };
        ClientToScreen(self.h, &mut loc);
        let d = dpi(self.h);
        let Some(p) = self.panel.as_mut() else { return };
        ScreenToClient(p.window, &mut loc);
        let item = p.at(loc.x * 96 / d, loc.y * 96 / d);
        if m == WM_MOUSEMOVE {
            if !p.context && (20..=22).contains(&target) && p.id != target {
                self.menu(target, None);
                return;
            }
            if p.selected != item {
                p.selected = item;
                InvalidateRect(p.window, null(), 0);
            }
        } else if m == WM_LBUTTONDOWN {
            if item.is_none()
                && loc.x >= 0
                && loc.x < WIDTH * d / 96
                && loc.y >= 0
                && loc.y < (12 + p.entries.iter().map(height).sum::<i32>()) * d / 96
            {
                return;
            }
            if item.is_none() {
                let switch = (20..=22).contains(&target) && p.id != target;
                self.dismiss();
                if switch {
                    self.menu(target, None)
                }
            } else {
                p.pressed = item;
                InvalidateRect(p.window, null(), 0);
            }
        } else if m == WM_LBUTTONUP {
            if p.pressed.is_none() {
                return;
            }
            let action = item
                .filter(|i| Some(*i) == p.pressed)
                .map(|i| p.entries[i].0);
            self.dismiss();
            if let Some(id) = action {
                self.act(id)
            }
        } else {
            self.dismiss()
        }
    }
}
