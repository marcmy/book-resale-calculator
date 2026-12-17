use book_resale_calculator::{
    calculator::{self, Inputs, ResultData},
    rates::{self, Cache, RateData},
};
use chrono::Utc;
use std::{
    cell::RefCell,
    collections::HashMap,
    path::PathBuf,
    ptr::{null, null_mut},
    sync::mpsc,
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::{Dwm::DwmSetWindowAttribute, Gdi::*},
    System::{DataExchange::*, LibraryLoader::GetModuleHandleW, Memory::*, Registry::*},
    UI::{Controls::*, HiDpi::*, WindowsAndMessaging::*},
};
const W: i32 = 760;
const H: i32 = 590;
const SELL: i32 = 101;
const MATERIALS: i32 = 102;
const PERCENT: i32 = 103;
const FIXED: i32 = 104;
const WEIGHT: i32 = 105;
const CUSTOM_COST: i32 = 106;
const BUY: i32 = 107;
const TARGET: i32 = 108;
const MEDIA: i32 = 111;
const CUSTOM: i32 = 112;
const AUTO: i32 = 201;
const LIGHT: i32 = 202;
const DARK: i32 = 203;
const COPY: i32 = 301;
const RESET: i32 = 302;
const NET: i32 = 401;
const MAX_BUY: i32 = 402;
const TOTAL: i32 = 403;
const PROFIT: i32 = 404;
const ROI: i32 = 405;
const REFERRAL: i32 = 406;
const FIXED_OUT: i32 = 407;
const MATERIALS_OUT: i32 = 408;
const SHIPPING: i32 = 409;
const DATE: i32 = 410;
const CUSTOM_LABEL: i32 = 501;
const CHECK_TIMER: usize = 1;
const FETCH_TIMER: usize = 2;
const COPY_TIMER: usize = 3;
const SMOKE_TIMER: usize = 4;
thread_local! {static APP:RefCell<Option<App>>=const{RefCell::new(None)};}
fn w(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}
const fn rgb(r: u8, g: u8, b: u8) -> u32 {
    r as u32 | ((g as u32) << 8) | ((b as u32) << 16)
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Theme {
    Auto,
    Light,
    Dark,
}
impl Theme {
    fn text(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }
    fn load(dir: Option<&std::path::Path>) -> Self {
        match dir
            .and_then(|p| std::fs::read_to_string(p.join("theme.txt")).ok())
            .as_deref()
            .map(str::trim)
        {
            Some("light") => Self::Light,
            Some("dark") => Self::Dark,
            _ => Self::Auto,
        }
    }
    fn dark(self) -> bool {
        match self {
            Self::Auto => system_dark(),
            Self::Light => false,
            Self::Dark => true,
        }
    }
}
fn system_dark() -> bool {
    let mut value = 1u32;
    let mut len = 4u32;
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize").as_ptr(),
            w("AppsUseLightTheme").as_ptr(),
            RRF_RT_REG_DWORD,
            null_mut(),
            (&mut value as *mut u32).cast(),
            &mut len,
        ) == 0
            && value == 0
    }
}
#[derive(Clone, Copy)]
struct Palette {
    bg: u32,
    panel: u32,
    field: u32,
    text: u32,
    muted: u32,
    accent: u32,
    accent_text: u32,
    line: u32,
    bad: u32,
    warn: u32,
}
impl Palette {
    fn new(dark: bool) -> Self {
        if dark {
            Self {
                bg: rgb(18, 19, 18),
                panel: rgb(29, 31, 30),
                field: rgb(17, 20, 18),
                text: rgb(244, 246, 243),
                muted: rgb(174, 184, 173),
                accent: rgb(82, 183, 136),
                accent_text: rgb(9, 38, 25),
                line: rgb(58, 64, 58),
                bad: rgb(255, 122, 144),
                warn: rgb(255, 200, 87),
            }
        } else {
            Self {
                bg: rgb(245, 247, 250),
                panel: rgb(255, 255, 255),
                field: rgb(249, 251, 253),
                text: rgb(23, 32, 51),
                muted: rgb(96, 112, 137),
                accent: rgb(22, 116, 71),
                accent_text: rgb(255, 255, 255),
                line: rgb(216, 222, 232),
                bad: rgb(180, 35, 74),
                warn: rgb(168, 95, 0),
            }
        }
    }
}
#[derive(Clone, Copy)]
enum Kind {
    Title,
    Heading,
    Label,
    Value,
    Net,
    Edit,
    Button,
    Header,
}
#[derive(Clone, Copy)]
struct Control {
    handle: HWND,
    id: i32,
    kind: Kind,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}
struct App {
    hwnd: HWND,
    controls: Vec<Control>,
    by_id: HashMap<i32, HWND>,
    fonts: [HFONT; 5],
    brushes: [HBRUSH; 3],
    dpi: u32,
    ox: i32,
    oy: i32,
    theme: Theme,
    palette: Palette,
    custom: bool,
    dir: Option<PathBuf>,
    rates: RateData,
    checked: i64,
    worker: Option<mpsc::Receiver<std::io::Result<RateData>>>,
    result: ResultData,
    smoke: bool,
}
impl App {
    unsafe fn new(hwnd: HWND, smoke: bool) -> Option<Self> {
        unsafe {
            let dir = if smoke { None } else { rates::user_dir() };
            let (rates, checked) = if smoke {
                (RateData::bundled(), 0)
            } else {
                rates::load(dir.as_deref())
            };
            let theme = Theme::load(dir.as_deref());
            let mut a = Self {
                hwnd,
                controls: Vec::new(),
                by_id: HashMap::new(),
                fonts: [null_mut(); 5],
                brushes: [null_mut(); 3],
                dpi: GetDpiForWindow(hwnd).max(96),
                ox: 0,
                oy: 0,
                theme,
                palette: Palette::new(theme.dark()),
                custom: false,
                dir,
                result: calculator::calculate(&Inputs::default(), &rates),
                rates,
                checked,
                worker: None,
                smoke,
            };
            a.make_resources();
            a.add(0, Kind::Title, "Book Resale Calculator", 20, 15, 430, 36)?;
            a.add(0, Kind::Header, "Theme", 478, 12, 72, 20)?;
            a.add(AUTO, Kind::Button, "Auto", 478, 32, 82, 30)?;
            a.add(LIGHT, Kind::Button, "Light", 566, 32, 82, 30)?;
            a.add(DARK, Kind::Button, "Dark", 654, 32, 82, 30)?;
            a.add(0, Kind::Header, "USPS Media Mail", 20, 54, 155, 22)?;
            a.add(DATE, Kind::Header, "", 177, 54, 284, 22)?;
            a.add(0, Kind::Heading, "Inputs", 35, 96, 300, 28)?;
            let fields = [
                (SELL, "Asking price ($)", "100.00", 35, 139),
                (MATERIALS, "Shipping materials ($)", "0.50", 210, 139),
                (PERCENT, "Referral fee (%)", "15", 35, 208),
                (FIXED, "Variable closing fee ($)", "1.80", 210, 208),
                (WEIGHT, "Billable weight (lb)", "1", 35, 277),
                (BUY, "Buy cost ($, optional)", "", 35, 422),
                (TARGET, "Target ROI (%)", "100", 210, 422),
            ];
            for (id, label, initial, x, y) in fields {
                a.add(0, Kind::Label, label, x, y, 164, 22)?;
                a.add(id, Kind::Edit, initial, x, y + 25, 164, 32)?;
            }
            a.add(0, Kind::Label, "Shipping method", 35, 346, 330, 22)?;
            a.add(MEDIA, Kind::Button, "USPS Media Mail", 35, 371, 164, 32)?;
            a.add(CUSTOM, Kind::Button, "Custom", 210, 371, 164, 32)?;
            a.add(
                CUSTOM_LABEL,
                Kind::Label,
                "Custom shipping ($)",
                210,
                277,
                164,
                22,
            )?;
            a.add(CUSTOM_COST, Kind::Edit, "0", 210, 302, 164, 32)?;
            a.add(
                0,
                Kind::Label,
                "Fractions of a pound round up.",
                35,
                499,
                330,
                25,
            )?;
            a.add(0, Kind::Heading, "Net before book cost", 405, 96, 315, 26)?;
            a.add(NET, Kind::Net, "", 405, 127, 315, 54)?;
            for (id, label, x, y) in [
                (MAX_BUY, "Max buy at target ROI", 405, 197),
                (TOTAL, "Total fees and costs", 570, 197),
                (PROFIT, "Profit after buy cost", 405, 266),
                (ROI, "ROI after buy cost", 570, 266),
            ] {
                a.add(0, Kind::Label, label, x, y, 158, 21)?;
                a.add(id, Kind::Value, "", x, y + 23, 158, 31)?;
            }
            for (id, label, y) in [
                (REFERRAL, "Referral fee", 345),
                (FIXED_OUT, "Variable closing fee", 377),
                (MATERIALS_OUT, "Shipping materials", 409),
                (SHIPPING, "Shipping cost", 441),
            ] {
                a.add(0, Kind::Label, label, 405, y, 194, 24)?;
                a.add(id, Kind::Value, "", 600, y, 120, 26)?;
            }
            a.add(COPY, Kind::Button, "Copy summary", 405, 491, 174, 38)?;
            a.add(RESET, Kind::Button, "Reset", 588, 491, 132, 38)?;
            a.layout();
            a.render();
            a.apply_title_theme();
            Some(a)
        }
    }
    #[allow(clippy::too_many_arguments)]
    unsafe fn add(
        &mut self,
        id: i32,
        kind: Kind,
        label: &str,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    ) -> Option<()> {
        unsafe {
            let (class, style, ex) = match kind {
                Kind::Edit => (
                    "EDIT",
                    WS_CHILD | WS_VISIBLE | WS_TABSTOP | WS_BORDER | ES_AUTOHSCROLL as u32,
                    0,
                ),
                Kind::Button => (
                    "BUTTON",
                    WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_OWNERDRAW as u32,
                    0,
                ),
                _ => ("STATIC", WS_CHILD | WS_VISIBLE | 0x80, 0),
            };
            let hwnd = CreateWindowExW(
                ex,
                w(class).as_ptr(),
                w(label).as_ptr(),
                style,
                0,
                0,
                0,
                0,
                self.hwnd,
                id as usize as HMENU,
                GetModuleHandleW(null()),
                null(),
            );
            if hwnd.is_null() {
                return None;
            }
            if matches!(kind, Kind::Edit) {
                SendMessageW(hwnd, EM_SETLIMITTEXT, 64, 0);
            }
            self.controls.push(Control {
                handle: hwnd,
                id,
                kind,
                x,
                y,
                w: width,
                h: height,
            });
            if id != 0 {
                self.by_id.insert(id, hwnd);
            }
            self.set_font(hwnd, kind);
            Some(())
        }
    }
    fn scale(&self, n: i32) -> i32 {
        (n * self.dpi as i32 + 48) / 96
    }
    unsafe fn make_resources(&mut self) {
        unsafe {
            for f in self.fonts {
                if !f.is_null() {
                    DeleteObject(f);
                }
            }
            for b in self.brushes {
                if !b.is_null() {
                    DeleteObject(b);
                }
            }
            for (idx, (size, weight)) in [(15, 400), (16, 600), (27, 700), (36, 700), (16, 400)]
                .into_iter()
                .enumerate()
            {
                self.fonts[idx] = CreateFontW(
                    -self.scale(size),
                    0,
                    0,
                    0,
                    weight,
                    0,
                    0,
                    0,
                    DEFAULT_CHARSET as u32,
                    OUT_DEFAULT_PRECIS as u32,
                    CLIP_DEFAULT_PRECIS as u32,
                    CLEARTYPE_QUALITY as u32,
                    DEFAULT_PITCH as u32,
                    w("Segoe UI").as_ptr(),
                );
            }
            self.brushes = [
                CreateSolidBrush(self.palette.bg),
                CreateSolidBrush(self.palette.panel),
                CreateSolidBrush(self.palette.field),
            ];
        }
    }
    unsafe fn set_font(&self, h: HWND, k: Kind) {
        unsafe {
            let font = match k {
                Kind::Title => 2,
                Kind::Heading | Kind::Value => 1,
                Kind::Net => 3,
                Kind::Edit => 4,
                _ => 0,
            };
            SendMessageW(h, WM_SETFONT, self.fonts[font] as usize, 1);
        }
    }
    unsafe fn layout(&mut self) {
        unsafe {
            let mut r = RECT::default();
            GetClientRect(self.hwnd, &mut r);
            self.ox = ((r.right - self.scale(W)) / 2).max(0);
            self.oy = ((r.bottom - self.scale(H)) / 2).max(0);
            for c in &self.controls {
                SetWindowPos(
                    c.handle,
                    null_mut(),
                    self.ox + self.scale(c.x),
                    self.oy + self.scale(c.y),
                    self.scale(c.w),
                    self.scale(c.h),
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
            }
            InvalidateRect(self.hwnd, null(), 1);
        }
    }
    fn handle(&self, id: i32) -> HWND {
        self.by_id.get(&id).copied().unwrap_or(null_mut())
    }
    unsafe fn get(&self, id: i32) -> String {
        unsafe { text(self.handle(id)) }
    }
    unsafe fn put(&self, id: i32, s: &str) {
        unsafe {
            let h = self.handle(id);
            if !h.is_null() && text(h) != s {
                SetWindowTextW(h, w(s).as_ptr());
            }
        }
    }
    unsafe fn inputs(&self) -> Inputs {
        unsafe {
            Inputs {
                sell: self.get(SELL),
                percent: self.get(PERCENT),
                fixed: self.get(FIXED),
                materials: self.get(MATERIALS),
                weight: self.get(WEIGHT),
                custom: self.custom,
                shipping: self.get(CUSTOM_COST),
                buy: self.get(BUY),
                target: self.get(TARGET),
            }
        }
    }
    unsafe fn render(&mut self) {
        unsafe {
            self.result = calculator::calculate(&self.inputs(), &self.rates);
            let r = &self.result;
            self.put(NET, &calculator::money(r.net));
            self.put(MAX_BUY, &calculator::money(r.max_buy));
            self.put(TOTAL, &calculator::money(r.total));
            self.put(
                PROFIT,
                &r.profit
                    .map(calculator::money)
                    .unwrap_or_else(|| "N/A".into()),
            );
            self.put(ROI, &calculator::percent(r.roi));
            self.put(REFERRAL, &calculator::money(r.referral));
            self.put(FIXED_OUT, &calculator::money(r.fixed));
            self.put(MATERIALS_OUT, &calculator::money(r.materials));
            self.put(SHIPPING, &calculator::money(r.shipping));
            self.put(DATE, &self.rates.display_date());
            for id in [CUSTOM_LABEL, CUSTOM_COST] {
                ShowWindow(self.handle(id), if self.custom { SW_SHOW } else { SW_HIDE });
            }
            for id in [NET, MAX_BUY, PROFIT, MEDIA, CUSTOM] {
                InvalidateRect(self.handle(id), null(), 1);
            }
        }
    }
    unsafe fn reset(&mut self) {
        unsafe {
            let i = Inputs::default();
            self.custom = false;
            for (id, val) in [
                (SELL, i.sell),
                (PERCENT, i.percent),
                (FIXED, i.fixed),
                (MATERIALS, i.materials),
                (WEIGHT, i.weight),
                (CUSTOM_COST, i.shipping),
                (BUY, i.buy),
                (TARGET, i.target),
            ] {
                self.put(id, &val);
            }
            self.render();
        }
    }
    unsafe fn apply_title_theme(&self) {
        unsafe {
            let dark = if self.theme.dark() { 1i32 } else { 0 };
            DwmSetWindowAttribute(self.hwnd, 20, (&dark as *const i32).cast(), 4);
        }
    }
    unsafe fn set_theme(&mut self, theme: Theme, persist: bool) {
        unsafe {
            self.theme = theme;
            self.palette = Palette::new(theme.dark());
            if persist && let Some(p) = &self.dir {
                let _ = rates::atomic_write(&p.join("theme.txt"), theme.text().as_bytes());
            }
            self.make_resources();
            for c in &self.controls {
                self.set_font(c.handle, c.kind);
                InvalidateRect(c.handle, null(), 1);
            }
            self.apply_title_theme();
            InvalidateRect(self.hwnd, null(), 1);
        }
    }
    unsafe fn refresh(&mut self) {
        unsafe {
            if self.smoke
                || std::env::var_os("BRC_DISABLE_NETWORK").is_some()
                || self.worker.is_some()
                || !rates::due(Utc::now().timestamp_millis(), self.checked)
            {
                return;
            }
            let (tx, rx) = mpsc::channel();
            if std::thread::Builder::new()
                .name("usps-rate-refresh".into())
                .spawn(move || {
                    let _ = tx.send(rates::fetch());
                })
                .is_ok()
            {
                self.worker = Some(rx);
                SetTimer(self.hwnd, FETCH_TIMER, 200, None);
            }
        }
    }
    unsafe fn poll(&mut self) {
        unsafe {
            let Some(rx) = &self.worker else {
                KillTimer(self.hwnd, FETCH_TIMER);
                return;
            };
            match rx.try_recv() {
                Ok(Ok(r)) => {
                    self.rates.accept(r);
                    self.checked = Utc::now().timestamp_millis();
                    if let Some(dir) = &self.dir {
                        let _ = Cache::new(self.rates.clone(), self.checked)
                            .write(&rates::cache_path(dir));
                    }
                    self.render();
                }
                Err(mpsc::TryRecvError::Empty) => return,
                _ => {}
            }
            self.worker = None;
            KillTimer(self.hwnd, FETCH_TIMER);
        }
    }
    fn selected(&self, id: i32) -> bool {
        match id {
            AUTO => self.theme == Theme::Auto,
            LIGHT => self.theme == Theme::Light,
            DARK => self.theme == Theme::Dark,
            MEDIA => !self.custom,
            CUSTOM => self.custom,
            COPY => true,
            _ => false,
        }
    }
    fn rect(&self, x: i32, y: i32, width: i32, height: i32) -> RECT {
        RECT {
            left: self.ox + self.scale(x),
            top: self.oy + self.scale(y),
            right: self.ox + self.scale(x + width),
            bottom: self.oy + self.scale(y + height),
        }
    }
    unsafe fn paint_bg(&self, dc: HDC) {
        unsafe {
            let mut r = RECT::default();
            GetClientRect(self.hwnd, &mut r);
            FillRect(dc, &r, self.brushes[0]);
            for rect in [self.rect(20, 84, 369, 468), self.rect(394, 84, 342, 468)] {
                FillRect(dc, &rect, self.brushes[1]);
            }
        }
    }
    unsafe fn color(&self, dc: HDC, child: HWND) -> LRESULT {
        unsafe {
            let c = self.controls.iter().find(|c| c.handle == child);
            let (fg, bg, brush) = match c {
                Some(c) if matches!(c.kind, Kind::Edit) => {
                    (self.palette.text, self.palette.field, self.brushes[2])
                }
                Some(c) if matches!(c.kind, Kind::Title | Kind::Header) => (
                    if matches!(c.kind, Kind::Title) {
                        self.palette.text
                    } else {
                        self.palette.muted
                    },
                    self.palette.bg,
                    self.brushes[0],
                ),
                Some(c) => {
                    let tone = match c.id {
                        NET => Some(self.result.net),
                        MAX_BUY => Some(self.result.max_buy),
                        PROFIT => self.result.profit,
                        _ => None,
                    };
                    let fg = if let Some(t) = tone {
                        if t < 0.0 {
                            self.palette.bad
                        } else if t == 0.0 {
                            self.palette.warn
                        } else if c.id == NET || c.id == MAX_BUY {
                            self.palette.accent
                        } else {
                            self.palette.text
                        }
                    } else if matches!(c.kind, Kind::Label) {
                        self.palette.muted
                    } else {
                        self.palette.text
                    };
                    (fg, self.palette.panel, self.brushes[1])
                }
                None => (self.palette.text, self.palette.bg, self.brushes[0]),
            };
            SetTextColor(dc, fg);
            SetBkColor(dc, bg);
            SetBkMode(dc, OPAQUE as i32);
            brush as isize
        }
    }
    unsafe fn draw_button(&self, d: &DRAWITEMSTRUCT) {
        unsafe {
            let id = d.CtlID as i32;
            let active = self.selected(id);
            let p = self.palette;
            let bg = if active { p.accent } else { p.field };
            let fg = if active { p.accent_text } else { p.text };
            let brush = CreateSolidBrush(bg);
            FillRect(d.hDC, &d.rcItem, brush);
            DeleteObject(brush);
            let border = CreateSolidBrush(if active { p.accent } else { p.line });
            FrameRect(d.hDC, &d.rcItem, border);
            DeleteObject(border);
            let mut r = d.rcItem;
            if d.itemState & ODS_SELECTED != 0 {
                r.left += 1;
                r.top += 1;
            }
            let mut label = w(&text(d.hwndItem));
            SetBkMode(d.hDC, TRANSPARENT as i32);
            SetTextColor(d.hDC, fg);
            let old = SelectObject(d.hDC, self.fonts[1]);
            DrawTextW(
                d.hDC,
                label.as_mut_ptr(),
                -1,
                &mut r,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
            );
            SelectObject(d.hDC, old);
            if d.itemState & ODS_FOCUS != 0 {
                let mut r = d.rcItem;
                InflateRect(&mut r, -3, -3);
                DrawFocusRect(d.hDC, &r);
            }
        }
    }
}
impl Drop for App {
    fn drop(&mut self) {
        unsafe {
            for f in self.fonts {
                if !f.is_null() {
                    DeleteObject(f);
                }
            }
            for b in self.brushes {
                if !b.is_null() {
                    DeleteObject(b);
                }
            }
        }
    }
}
unsafe fn text(hwnd: HWND) -> String {
    unsafe {
        let n = GetWindowTextLengthW(hwnd).max(0) as usize;
        let mut buf = vec![0u16; n + 1];
        let len = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32).max(0) as usize;
        String::from_utf16_lossy(&buf[..len])
    }
}
unsafe fn copy(hwnd: HWND, s: &str) -> bool {
    unsafe {
        let buf = w(s);
        let mem = GlobalAlloc(GMEM_MOVEABLE, buf.len() * 2);
        if mem.is_null() {
            return false;
        }
        let p = GlobalLock(mem).cast::<u16>();
        if p.is_null() {
            GlobalFree(mem);
            return false;
        }
        std::ptr::copy_nonoverlapping(buf.as_ptr(), p, buf.len());
        GlobalUnlock(mem);
        if OpenClipboard(hwnd) == 0 {
            GlobalFree(mem);
            return false;
        }
        let ok = EmptyClipboard() != 0 && !SetClipboardData(13, mem).is_null();
        CloseClipboard();
        if !ok {
            GlobalFree(mem);
        }
        ok
    }
}
unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        if msg == WM_DESTROY {
            PostQuitMessage(0);
            return 0;
        }
        if msg == WM_GETMINMAXINFO {
            let dpi = GetDpiForWindow(hwnd).max(96) as i32;
            let mut r = RECT {
                left: 0,
                top: 0,
                right: W * dpi / 96,
                bottom: H * dpi / 96,
            };
            AdjustWindowRectExForDpi(&mut r, WS_OVERLAPPEDWINDOW, 0, 0, dpi as u32);
            let mm = &mut *(lp as *mut MINMAXINFO);
            mm.ptMinTrackSize.x = r.right - r.left;
            mm.ptMinTrackSize.y = r.bottom - r.top;
            return 0;
        }
        let handled = APP.with(|state| {
            let Ok(mut b) = state.try_borrow_mut() else {
                return None;
            };
            let a = b.as_mut()?;
            match msg {
                WM_COMMAND => {
                    let id = (wp & 0xffff) as i32;
                    let notification = (wp >> 16) & 0xffff;
                    if (SELL..=TARGET).contains(&id) && notification == EN_CHANGE as usize {
                        a.render();
                        return Some(0);
                    }
                    if notification == BN_CLICKED as usize {
                        match id {
                            MEDIA | CUSTOM => {
                                a.custom = id == CUSTOM;
                                a.render();
                            }
                            AUTO => a.set_theme(Theme::Auto, true),
                            LIGHT => a.set_theme(Theme::Light, true),
                            DARK => a.set_theme(Theme::Dark, true),
                            COPY => {
                                let label = if copy(hwnd, &a.result.summary()) {
                                    "Copied"
                                } else {
                                    "Copy failed"
                                };
                                a.put(COPY, label);
                                SetTimer(hwnd, COPY_TIMER, 1200, None);
                            }
                            RESET => a.reset(),
                            _ => return None,
                        }
                        return Some(0);
                    }
                    None
                }
                WM_SIZE => {
                    a.layout();
                    Some(0)
                }
                WM_DPICHANGED => {
                    a.dpi = (wp & 0xffff) as u32;
                    a.make_resources();
                    for c in &a.controls {
                        a.set_font(c.handle, c.kind);
                    }
                    let r = &*(lp as *const RECT);
                    SetWindowPos(
                        hwnd,
                        null_mut(),
                        r.left,
                        r.top,
                        r.right - r.left,
                        r.bottom - r.top,
                        SWP_NOZORDER | SWP_NOACTIVATE,
                    );
                    a.layout();
                    Some(0)
                }
                WM_SETTINGCHANGE if a.theme == Theme::Auto => {
                    a.set_theme(Theme::Auto, false);
                    Some(0)
                }
                WM_ERASEBKGND => {
                    a.paint_bg(wp as HDC);
                    Some(1)
                }
                WM_CTLCOLORSTATIC | WM_CTLCOLOREDIT => Some(a.color(wp as HDC, lp as HWND)),
                WM_DRAWITEM => {
                    a.draw_button(&*(lp as *const DRAWITEMSTRUCT));
                    Some(1)
                }
                WM_TIMER => {
                    match wp {
                        CHECK_TIMER => a.refresh(),
                        FETCH_TIMER => a.poll(),
                        COPY_TIMER => {
                            a.put(COPY, "Copy summary");
                            KillTimer(hwnd, COPY_TIMER);
                        }
                        SMOKE_TIMER => {
                            PostMessageW(hwnd, WM_CLOSE, 0, 0);
                        }
                        _ => return None,
                    };
                    Some(0)
                }
                _ => None,
            }
        });
        handled.unwrap_or_else(|| DefWindowProcW(hwnd, msg, wp, lp))
    }
}
pub fn run() -> i32 {
    unsafe {
        let smoke = std::env::var("BRC_SMOKE_TEST").as_deref() == Ok("1");
        let instance = GetModuleHandleW(null());
        let class = w("BRC_Native_Window");
        let icon = LoadIconW(instance, std::ptr::without_provenance(1));
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(wndproc),
            hInstance: instance,
            hIcon: icon,
            hIconSm: icon,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            lpszClassName: class.as_ptr(),
            ..Default::default()
        };
        if RegisterClassExW(&wc) == 0 {
            return 1;
        }
        let dpi = GetDpiForSystem().max(96);
        let mut rect = RECT {
            left: 0,
            top: 0,
            right: W * dpi as i32 / 96,
            bottom: H * dpi as i32 / 96,
        };
        AdjustWindowRectExForDpi(&mut rect, WS_OVERLAPPEDWINDOW, 0, 0, dpi);
        let hwnd = CreateWindowExW(
            WS_EX_CONTROLPARENT,
            class.as_ptr(),
            w("Book Resale Calculator").as_ptr(),
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            rect.right - rect.left,
            rect.bottom - rect.top,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        if hwnd.is_null() {
            return 1;
        }
        let Some(app) = App::new(hwnd, smoke) else {
            DestroyWindow(hwnd);
            return 1;
        };
        APP.with(|a| *a.borrow_mut() = Some(app));
        ShowWindow(hwnd, SW_SHOW);
        UpdateWindow(hwnd);
        if smoke {
            let (sell, net, custom, shipping, profit, roi, reset) = APP.with(|s| {
                let s = s.borrow();
                let a = s.as_ref().unwrap();
                (
                    a.handle(SELL),
                    a.handle(NET),
                    a.handle(CUSTOM),
                    a.handle(CUSTOM_COST),
                    a.handle(PROFIT),
                    a.handle(ROI),
                    a.handle(RESET),
                )
            });
            let expected = calculator::money(
                calculator::calculate(&Inputs::default(), &RateData::bundled()).net,
            );
            let mut ok = text(net) == expected;
            SetWindowTextW(sell, w("100").as_ptr());
            SendMessageW(custom, BM_CLICK, 0, 0);
            SetWindowTextW(shipping, w("5.22").as_ptr());
            ok &= text(net) == "$77.48" && text(profit) == "N/A" && text(roi) == "N/A";
            SendMessageW(reset, BM_CLICK, 0, 0);
            ok &= text(net) == expected;
            if !ok {
                DestroyWindow(hwnd);
                APP.with(|a| a.borrow_mut().take());
                return 2;
            }
            SetTimer(hwnd, SMOKE_TIMER, 1500, None);
        } else {
            SetTimer(hwnd, CHECK_TIMER, 3_600_000, None);
            APP.with(|a| {
                if let Some(a) = a.borrow_mut().as_mut() {
                    a.refresh();
                }
            });
        }
        let mut msg = MSG::default();
        let result = loop {
            let n = GetMessageW(&mut msg, null_mut(), 0, 0);
            if n <= 0 {
                break if n < 0 { 1 } else { msg.wParam as i32 };
            }
            if IsDialogMessageW(hwnd, &msg) == 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        };
        APP.with(|a| a.borrow_mut().take());
        result
    }
}
