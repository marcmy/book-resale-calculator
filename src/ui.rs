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
    UI::{
        Controls::*,
        HiDpi::*,
        Input::KeyboardAndMouse::{GetFocus, VK_DOWN, VK_UP},
        WindowsAndMessaging::*,
    },
};
const W: i32 = 700;
const H: i32 = 408;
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
const SHIPPING: i32 = 409;
const DATE: i32 = 410;
const WEIGHT_UP: i32 = 501;
const WEIGHT_DOWN: i32 = 502;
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
    stat: u32,
    stamp: u32,
    net: u32,
    focus: u32,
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
                accent_text: rgb(8, 34, 24),
                stat: rgb(23, 26, 23),
                stamp: rgb(37, 50, 37),
                net: rgb(148, 210, 189),
                focus: rgb(122, 162, 255),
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
                stat: rgb(251, 252, 254),
                stamp: rgb(238, 248, 241),
                net: rgb(16, 93, 56),
                focus: rgb(37, 99, 235),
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
    HighlightedValue,
    Edit,
    Button,
    Header,
    RateLabel,
    RateValue,

    HighlightedLabel,
    StatLabel,
    StatValue,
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
    fonts: [HFONT; 7],
    brushes: [HBRUSH; 5],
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
fn field_insets(id: i32) -> (i32, i32) {
    match id {
        SELL | MATERIALS | FIXED | BUY | CUSTOM_COST => (34, 8),
        WEIGHT => (9, 51),
        PERCENT | TARGET => (10, 27),
        _ => (10, 8),
    }
}
fn field_boxes() -> [(i32, i32, i32, i32, i32, &'static str); 8] {
    [
        (SELL, 28, 126, 152, 32, "$"),
        (MATERIALS, 190, 126, 152, 32, "$"),
        (PERCENT, 28, 184, 152, 32, "%"),
        (FIXED, 190, 184, 152, 32, "$"),
        (WEIGHT, 28, 242, 110, 32, "lb"),
        (BUY, 28, 338, 152, 32, "$"),
        (TARGET, 190, 338, 152, 32, "%"),
        (CUSTOM_COST, 190, 282, 148, 28, "$"),
    ]
}

unsafe fn round(dc: HDC, r: RECT, fill: u32, border: u32, radius: i32) {
    unsafe {
        let brush = CreateSolidBrush(fill);
        let pen = CreatePen(PS_SOLID, 1, border);
        let old_b = SelectObject(dc, brush);
        let old_p = SelectObject(dc, pen);
        RoundRect(dc, r.left, r.top, r.right, r.bottom, radius, radius);
        SelectObject(dc, old_p);
        SelectObject(dc, old_b);
        DeleteObject(pen);
        DeleteObject(brush);
    }
}
unsafe fn draw_label(dc: HDC, r: RECT, label: &str, font: HFONT, fg: u32, flags: u32) {
    unsafe {
        let old = SelectObject(dc, font);
        SetBkMode(dc, TRANSPARENT as i32);
        SetTextColor(dc, fg);
        let mut rect = r;
        let mut s = w(label);
        DrawTextW(
            dc,
            s.as_mut_ptr(),
            -1,
            &mut rect,
            flags | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX,
        );
        SelectObject(dc, old);
    }
}
#[derive(Clone, Copy)]
struct PaintFallback {
    palette: Palette,
    brushes: [HBRUSH; 5],
    fonts: [HFONT; 7],
    dpi: u32,
}
thread_local! {static PAINT: std::cell::Cell<Option<PaintFallback>>=const{std::cell::Cell::new(None)};}
unsafe fn fallback_color(dc: HDC, child: HWND, msg: u32) -> Option<LRESULT> {
    PAINT.with(|p| p.get()).map(|p| unsafe {
        let (fg, bg, brush) =
            if msg == WM_CTLCOLOREDIT || (SELL..=TARGET).contains(&GetDlgCtrlID(child)) {
                (p.palette.text, p.palette.field, p.brushes[2])
            } else {
                (p.palette.text, p.palette.panel, p.brushes[1])
            };
        SetTextColor(dc, fg);
        SetBkColor(dc, bg);
        SetBkMode(dc, OPAQUE as i32);
        brush as isize
    })
}
unsafe fn shipping_menu(hwnd: HWND) {
    let Some((button, custom)) =
        APP.with(|s| s.borrow().as_ref().map(|a| (a.handle(MEDIA), a.custom)))
    else {
        return;
    };
    unsafe {
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return;
        }
        let Some(p) = PAINT.with(|p| p.get()) else {
            DestroyMenu(menu);
            return;
        };
        let info = MENUINFO {
            cbSize: std::mem::size_of::<MENUINFO>() as u32,
            fMask: MIM_BACKGROUND,
            hbrBack: p.brushes[2],
            ..Default::default()
        };
        SetMenuInfo(menu, &info);
        for (idx, (id, label)) in [(MEDIA, "USPS Media Mail"), (CUSTOM, "Custom")]
            .into_iter()
            .enumerate()
        {
            let mut title = w(label);
            let item = MENUITEMINFOW {
                cbSize: std::mem::size_of::<MENUITEMINFOW>() as u32,
                fMask: MIIM_FTYPE | MIIM_ID | MIIM_STRING | MIIM_STATE,
                fType: MFT_OWNERDRAW,
                wID: id as u32,
                fState: if (id == CUSTOM) == custom {
                    MFS_CHECKED
                } else {
                    MFS_UNCHECKED
                },
                dwTypeData: title.as_mut_ptr(),
                cch: (title.len() - 1) as u32,
                ..Default::default()
            };
            InsertMenuItemW(menu, idx as u32, 1, &item);
        }
        let mut r = RECT::default();
        GetWindowRect(button, &mut r);
        let selected = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_NONOTIFY | TPM_LEFTALIGN | TPM_TOPALIGN,
            r.left,
            r.bottom,
            0,
            hwnd,
            null(),
        ) as i32;
        DestroyMenu(menu);
        if selected == MEDIA || selected == CUSTOM {
            APP.with(|s| {
                if let Some(a) = s.borrow_mut().as_mut() {
                    a.set_shipping_mode(selected == CUSTOM);
                    a.render();
                }
            });
        }
    }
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
                fonts: [null_mut(); 7],
                brushes: [null_mut(); 5],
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
            a.add(0, Kind::Title, "Book Resale Calculator", 16, 13, 410, 34)?;
            a.add(0, Kind::Header, "Theme", 456, 29, 57, 20)?;
            a.add(AUTO, Kind::Button, "Auto", 514, 22, 50, 32)?;
            a.add(LIGHT, Kind::Button, "Light", 568, 22, 50, 32)?;
            a.add(DARK, Kind::Button, "Dark", 622, 22, 56, 32)?;
            a.add(0, Kind::RateLabel, "USPS Media Mail rates", 24, 52, 143, 20)?;
            a.add(DATE, Kind::RateValue, "", 168, 52, 94, 20)?;

            for (id, label, initial, x, y, width) in [
                (SELL, "Asking Price", "100.00", 28, 106, 152),
                (MATERIALS, "Shipping Materials", "0.50", 190, 106, 152),
                (PERCENT, "Referral Fee", "15", 28, 164, 152),
                (FIXED, "Variable Closing Fee", "1.80", 190, 164, 152),
                (WEIGHT, "Billable Weight", "1", 28, 222, 110),
            ] {
                a.add(0, Kind::Label, label, x, y, width, 19)?;
                let (left, right) = field_insets(id);
                a.add(
                    id,
                    Kind::Edit,
                    initial,
                    x + left,
                    y + 25,
                    width - left - right,
                    22,
                )?;
            }
            a.add(
                WEIGHT_UP,
                Kind::Button,
                "Increase billable weight",
                114,
                243,
                21,
                15,
            )?;
            a.add(
                WEIGHT_DOWN,
                Kind::Button,
                "Decrease billable weight",
                114,
                258,
                21,
                15,
            )?;
            a.add(0, Kind::Label, "Shipping Method", 146, 222, 196, 19)?;
            a.add(MEDIA, Kind::Button, "USPS Media Mail", 146, 242, 196, 32)?;
            a.add(0, Kind::Heading, "Shipping cost", 39, 285, 140, 22)?;
            a.add(SHIPPING, Kind::Value, "", 190, 285, 141, 22)?;
            a.add(CUSTOM_COST, Kind::Edit, "0", 224, 285, 106, 22)?;
            for (id, label, initial, x) in [
                (BUY, "Buy Cost", "", 28),
                (TARGET, "Target ROI", "100", 190),
            ] {
                a.add(0, Kind::Label, label, x, 318, 152, 19)?;
                let (left, right) = field_insets(id);
                a.add(
                    id,
                    Kind::Edit,
                    initial,
                    x + left,
                    343,
                    152 - left - right,
                    22,
                )?;
            }
            SendMessageW(
                a.handle(BUY),
                EM_SETCUEBANNER,
                0,
                w("0.00").as_ptr() as isize,
            );
            for (id, label, y) in [
                (NET, "Net before buy cost", 98),
                (TOTAL, "Total fees before buy cost", 139),
                (MAX_BUY, "Max buy at target ROI", 180),
            ] {
                a.add(0, Kind::StatLabel, label, 388, y, 180, 41)?;
                a.add(id, Kind::StatValue, "", 568, y, 92, 41)?;
            }
            for (id, label, y) in [
                (PROFIT, "Profit after buy cost", 228),
                (ROI, "ROI after buy cost", 281),
            ] {
                a.add(0, Kind::HighlightedLabel, label, 388, y, 140, 53)?;
                a.add(id, Kind::HighlightedValue, "", 528, y, 132, 53)?;
            }
            a.add(COPY, Kind::Button, "Copy summary", 376, 346, 204, 34)?;
            a.add(RESET, Kind::Button, "Reset", 588, 346, 84, 34)?;
            a.set_shipping_mode(false);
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
                    WS_CHILD | WS_VISIBLE | WS_TABSTOP | ES_AUTOHSCROLL as u32,
                    0,
                ),
                Kind::Button => (
                    "BUTTON",
                    WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_OWNERDRAW as u32,
                    0,
                ),
                Kind::StatValue | Kind::HighlightedValue => {
                    ("STATIC", WS_CHILD | WS_VISIBLE | 0x200 | 2, 0)
                }
                Kind::HighlightedLabel | Kind::StatLabel => {
                    ("STATIC", WS_CHILD | WS_VISIBLE | 0x200, 0)
                }
                Kind::Value | Kind::RateValue => ("STATIC", WS_CHILD | WS_VISIBLE | 0x80 | 2, 0),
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
                SetWindowTheme(hwnd, w("").as_ptr(), w("").as_ptr());
                SendMessageW(hwnd, EM_SETMARGINS, 3, 0);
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
            for (idx, (size, weight)) in [
                (14, 700),
                (16, 700),
                (26, 700),
                (30, 700),
                (16, 400),
                (18, 700),
                (13, 700),
            ]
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
                CreateSolidBrush(self.palette.stat),
                CreateSolidBrush(self.palette.stamp),
            ];
            PAINT.with(|p| {
                p.set(Some(PaintFallback {
                    palette: self.palette,
                    brushes: self.brushes,
                    fonts: self.fonts,
                    dpi: self.dpi,
                }))
            });
        }
    }
    unsafe fn set_font(&self, h: HWND, k: Kind) {
        unsafe {
            let font = match k {
                Kind::Title => 2,
                Kind::Heading | Kind::Value | Kind::RateValue => 1,
                Kind::StatValue => 5,
                Kind::RateLabel | Kind::Header => 6,
                Kind::HighlightedLabel => 0,
                Kind::HighlightedValue => 3,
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
    // Use the widest available font that fits each formatted amount.
    unsafe fn fit_amounts(&self) {
        unsafe {
            let dc = GetDC(self.hwnd);
            if dc.is_null() {
                return;
            }
            for c in &self.controls {
                let choices: &[usize] = match c.kind {
                    Kind::HighlightedValue if text(c.handle) == "N/A" => &[5, 1, 0, 6],
                    Kind::HighlightedValue => &[3, 2, 5, 1, 0, 6],
                    Kind::StatValue => &[5, 1, 0, 6],
                    _ => continue,
                };
                let value = w(&text(c.handle));
                for &idx in choices {
                    let old = SelectObject(dc, self.fonts[idx]);
                    let mut size = SIZE::default();
                    GetTextExtentPoint32W(dc, value.as_ptr(), (value.len() - 1) as i32, &mut size);
                    SelectObject(dc, old);
                    if size.cx <= self.scale(c.w) - 2 || idx == 6 {
                        if SendMessageW(c.handle, WM_GETFONT, 0, 0) != self.fonts[idx] as isize {
                            SendMessageW(c.handle, WM_SETFONT, self.fonts[idx] as usize, 1);
                        }
                        break;
                    }
                }
            }
            ReleaseDC(self.hwnd, dc);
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
            self.put(SHIPPING, &calculator::money(r.shipping));
            self.fit_amounts();
            self.put(DATE, &self.rates.display_date());
            self.put(
                MEDIA,
                if self.custom {
                    "Custom"
                } else {
                    "USPS Media Mail"
                },
            );

            for id in [NET, MAX_BUY, PROFIT, ROI, MEDIA] {
                InvalidateRect(self.handle(id), null(), 1);
            }
        }
    }
    unsafe fn set_shipping_mode(&mut self, custom: bool) {
        unsafe {
            self.custom = custom;
            ShowWindow(
                self.handle(CUSTOM_COST),
                if custom { SW_SHOW } else { SW_HIDE },
            );
            ShowWindow(
                self.handle(SHIPPING),
                if custom { SW_HIDE } else { SW_SHOW },
            );
            self.layout();
        }
    }
    unsafe fn step_weight(&mut self, up: bool) {
        unsafe {
            let current = calculator::calculate(&self.inputs(), &self.rates).weight;
            let next = if up {
                current.saturating_add(1).min(self.rates.rates.len())
            } else {
                current.saturating_sub(1)
            };
            self.put(WEIGHT, &next.to_string());
            self.render();
        }
    }
    unsafe fn reset(&mut self) {
        unsafe {
            let i = Inputs::default();
            self.set_shipping_mode(false);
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
            self.fit_amounts();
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
            MEDIA => false,
            CUSTOM => false,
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
            let p = self.palette;
            let radius = self.scale(12);
            round(dc, self.rect(16, 86, 338, 306), p.panel, p.line, radius);
            round(dc, self.rect(364, 86, 320, 306), p.panel, p.line, radius);
            round(dc, self.rect(446, 17, 238, 42), p.panel, p.line, radius);
            round(
                dc,
                self.rect(16, 49, 256, 26),
                p.stamp,
                p.stamp,
                self.scale(8),
            );
            round(dc, self.rect(376, 98, 296, 123), p.stat, p.stat, radius);
            round(dc, self.rect(376, 228, 296, 106), p.stamp, p.stamp, radius);
            let divider = CreateSolidBrush(p.line);
            for y in [138, 179, 280] {
                FillRect(dc, &self.rect(388, y, 272, 1), divider);
            }
            DeleteObject(divider);
            round(dc, self.rect(28, 278, 314, 36), p.stat, p.stat, radius);
            let focus = GetFocus();
            for (id, x, y, width, height, unit) in field_boxes() {
                if id == CUSTOM_COST && !self.custom {
                    continue;
                }
                let border = if focus == self.handle(id) {
                    p.focus
                } else {
                    p.line
                };
                round(
                    dc,
                    self.rect(x, y, width, height),
                    p.field,
                    border,
                    self.scale(10),
                );
                let unit_x = if unit == "$" {
                    x + 2
                } else if id == WEIGHT {
                    x + width - 51
                } else {
                    x + width - 27
                };
                draw_label(
                    dc,
                    self.rect(unit_x, y, 25, height),
                    unit,
                    self.fonts[1],
                    p.muted,
                    DT_CENTER,
                );
            }
        }
    }

    unsafe fn color(&self, dc: HDC, child: HWND) -> LRESULT {
        unsafe {
            let c = self.controls.iter().find(|c| c.handle == child);
            let p = self.palette;
            let (fg, bg, brush) = match c {
                Some(c) if matches!(c.kind, Kind::Edit) => (p.text, p.field, self.brushes[2]),
                Some(c) if matches!(c.kind, Kind::Title) => (p.text, p.bg, self.brushes[0]),
                Some(c) if matches!(c.kind, Kind::RateLabel) => (p.muted, p.stamp, self.brushes[4]),
                Some(c) if matches!(c.kind, Kind::HighlightedLabel) => {
                    (p.text, p.stamp, self.brushes[4])
                }

                Some(c) if matches!(c.kind, Kind::RateValue | Kind::HighlightedValue) => {
                    (self.tone(c.id), p.stamp, self.brushes[4])
                }
                Some(c)
                    if matches!(
                        c.kind,
                        Kind::StatLabel | Kind::StatValue | Kind::Heading | Kind::Value
                    ) =>
                {
                    let fg = if matches!(c.kind, Kind::StatLabel | Kind::Heading) {
                        p.muted
                    } else {
                        self.tone(c.id)
                    };
                    (fg, p.stat, self.brushes[3])
                }
                Some(c) => {
                    let fg = if matches!(c.kind, Kind::Label | Kind::Header) {
                        p.muted
                    } else {
                        self.tone(c.id)
                    };
                    (fg, p.panel, self.brushes[1])
                }
                None => (p.text, p.panel, self.brushes[1]),
            };
            SetTextColor(dc, fg);
            SetBkColor(dc, bg);
            SetBkMode(dc, OPAQUE as i32);
            brush as isize
        }
    }
    fn tone(&self, id: i32) -> u32 {
        let tone = match id {
            NET => Some(self.result.net),
            MAX_BUY => Some(self.result.max_buy),
            PROFIT => self.result.profit,
            ROI => self.result.roi,
            _ => None,
        };
        match tone {
            Some(t) if t < 0.0 => self.palette.bad,
            Some(0.0) => self.palette.warn,
            Some(_) if matches!(id, PROFIT | ROI) => self.palette.net,
            None if matches!(id, PROFIT | ROI) => self.palette.muted,
            _ => self.palette.text,
        }
    }
    unsafe fn draw_button(&self, d: &DRAWITEMSTRUCT) {
        unsafe {
            let id = d.CtlID as i32;
            let p = self.palette;
            if id == WEIGHT_UP || id == WEIGHT_DOWN {
                let bg = if d.itemState & ODS_SELECTED != 0 {
                    p.line
                } else {
                    p.field
                };
                let brush = CreateSolidBrush(bg);
                FillRect(d.hDC, &d.rcItem, brush);
                DeleteObject(brush);
                if d.itemState & ODS_FOCUS != 0 {
                    let brush = CreateSolidBrush(p.focus);
                    FrameRect(d.hDC, &d.rcItem, brush);
                    DeleteObject(brush);
                }
                draw_label(
                    d.hDC,
                    d.rcItem,
                    if id == WEIGHT_UP {
                        "\u{25b4}"
                    } else {
                        "\u{25be}"
                    },
                    self.fonts[6],
                    p.muted,
                    DT_CENTER,
                );
                return;
            }
            let active = self.selected(id);
            let is_theme = matches!(id, AUTO | LIGHT | DARK);
            let bg = if active {
                p.accent
            } else if is_theme || id == RESET {
                p.panel
            } else {
                p.field
            };
            let fg = if active {
                p.accent_text
            } else if is_theme {
                p.muted
            } else {
                p.text
            };
            let base = p.panel;
            let brush = CreateSolidBrush(base);
            FillRect(d.hDC, &d.rcItem, brush);
            DeleteObject(brush);
            let border = if d.itemState & ODS_FOCUS != 0 {
                p.focus
            } else if active {
                p.accent
            } else if is_theme {
                p.panel
            } else {
                p.line
            };
            round(d.hDC, d.rcItem, bg, border, self.scale(10));
            let mut r = d.rcItem;
            if d.itemState & ODS_SELECTED != 0 {
                r.left += 1;
                r.top += 1;
            }
            if id == MEDIA {
                r.left += self.scale(13);
                r.right -= self.scale(32);
                draw_label(d.hDC, r, &text(d.hwndItem), self.fonts[4], fg, DT_LEFT);
                let mut arrow = d.rcItem;
                arrow.left = arrow.right - self.scale(30);
                draw_label(d.hDC, arrow, "⌄", self.fonts[1], fg, DT_CENTER);
            } else {
                draw_label(
                    d.hDC,
                    r,
                    &text(d.hwndItem),
                    self.fonts[if is_theme { 0 } else { 1 }],
                    fg,
                    DT_CENTER,
                );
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
        // Popup menus can dispatch paint messages synchronously. Do not hold APP
        // while the native menu message loop runs.
        if msg == WM_COMMAND
            && (wp & 0xffff) as i32 == MEDIA
            && (wp >> 16) & 0xffff == BN_CLICKED as usize
        {
            shipping_menu(hwnd);
            return 0;
        }
        if msg == WM_MEASUREITEM {
            let m = &mut *(lp as *mut MEASUREITEMSTRUCT);
            if m.CtlType == ODT_MENU
                && let Some(p) = PAINT.with(|p| p.get())
            {
                m.itemWidth = 200 * p.dpi / 96;
                m.itemHeight = 32 * p.dpi / 96;
                return 1;
            }
        }
        if msg == WM_DRAWITEM {
            let d = &*(lp as *const DRAWITEMSTRUCT);
            if d.CtlType == ODT_MENU
                && let Some(p) = PAINT.with(|p| p.get())
            {
                let selected = d.itemState & ODS_SELECTED != 0;
                let brush = CreateSolidBrush(if selected {
                    p.palette.accent
                } else {
                    p.palette.field
                });
                FillRect(d.hDC, &d.rcItem, brush);
                DeleteObject(brush);
                let mut r = d.rcItem;
                r.left += (12 * p.dpi / 96) as i32;
                let label = if d.itemID == CUSTOM as u32 {
                    "Custom"
                } else {
                    "USPS Media Mail"
                };
                draw_label(
                    d.hDC,
                    r,
                    label,
                    p.fonts[4],
                    if selected {
                        p.palette.accent_text
                    } else {
                        p.palette.text
                    },
                    DT_LEFT,
                );
                return 1;
            }
        }
        if msg == WM_CTLCOLOREDIT
            && let Some(result) = fallback_color(wp as HDC, lp as HWND, msg)
        {
            return result;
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
                    if (SELL..=TARGET).contains(&id)
                        && (notification == EN_SETFOCUS as usize
                            || notification == EN_KILLFOCUS as usize)
                    {
                        InvalidateRect(hwnd, null(), 1);
                        return Some(0);
                    }
                    if (SELL..=TARGET).contains(&id) && notification == EN_CHANGE as usize {
                        a.render();
                        return Some(0);
                    }
                    if notification == BN_CLICKED as usize {
                        match id {
                            MEDIA | CUSTOM => {
                                a.set_shipping_mode(id == CUSTOM);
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
                            WEIGHT_UP | WEIGHT_DOWN => a.step_weight(id == WEIGHT_UP),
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
                    a.fit_amounts();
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
        handled.unwrap_or_else(|| {
            if msg == WM_CTLCOLORSTATIC || msg == WM_CTLCOLOREDIT {
                fallback_color(wp as HDC, lp as HWND, msg)
                    .unwrap_or_else(|| DefWindowProcW(hwnd, msg, wp, lp))
            } else {
                DefWindowProcW(hwnd, msg, wp, lp)
            }
        })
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
                    a.handle(MEDIA),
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
            for theme in [Theme::Light, Theme::Dark] {
                ok &= APP.with(|state| {
                    let mut b = state.borrow_mut();
                    let a = b.as_mut().unwrap();
                    a.set_theme(theme, false);
                    let dc = GetDC(sell);
                    if dc.is_null() {
                        return false;
                    }
                    let brush = SendMessageW(hwnd, WM_CTLCOLOREDIT, dc as usize, sell as isize);
                    let good = brush == a.brushes[2] as isize
                        && GetBkColor(dc) == a.palette.field
                        && GetTextColor(dc) == a.palette.text;
                    ReleaseDC(sell, dc);
                    good
                });
            }
            let count = APP.with(|s| s.borrow().as_ref().unwrap().controls.len());
            let mut bounds = RECT::default();
            GetWindowRect(hwnd, &mut bounds);
            let dpi = GetDpiForWindow(hwnd).max(96);
            SendMessageW(
                hwnd,
                WM_DPICHANGED,
                (dpi | (dpi << 16)) as usize,
                (&bounds as *const RECT) as isize,
            );
            ok &= APP.with(|s| s.borrow().as_ref().unwrap().controls.len() == count)
                && text(net) == expected;
            let (weight, up, down, shipping_value) = APP.with(|s| {
                let s = s.borrow();
                let a = s.as_ref().unwrap();
                (
                    a.handle(WEIGHT),
                    a.handle(WEIGHT_UP),
                    a.handle(WEIGHT_DOWN),
                    a.handle(SHIPPING),
                )
            });
            let bundled = RateData::bundled();
            ok &= text(shipping_value) == calculator::money(bundled.rates[0]);
            SendMessageW(up, BM_CLICK, 0, 0);
            ok &=
                text(weight) == "2" && text(shipping_value) == calculator::money(bundled.rates[1]);
            SendMessageW(down, BM_CLICK, 0, 0);
            ok &= text(weight) == "1" && text(net) == expected;
            SetWindowTextW(weight, w("2.1").as_ptr());
            ok &= text(shipping_value) == calculator::money(bundled.rates[2]);
            SendMessageW(up, BM_CLICK, 0, 0);
            ok &= text(weight) == "4";
            SetWindowTextW(weight, w("70").as_ptr());
            SendMessageW(up, BM_CLICK, 0, 0);
            ok &= text(weight) == "70";
            SendMessageW(reset, BM_CLICK, 0, 0);
            ok &= text(weight) == "1" && text(net) == expected;
            SetWindowTextW(sell, w("100").as_ptr());
            SendMessageW(hwnd, WM_COMMAND, CUSTOM as usize, custom as isize);
            SetWindowTextW(shipping, w("5.22").as_ptr());
            ok &= text(net) == "$77.48"
                && text(profit) == "N/A"
                && text(roi) == "N/A"
                && IsWindowVisible(shipping) != 0
                && IsWindowVisible(shipping_value) == 0;
            SendMessageW(reset, BM_CLICK, 0, 0);
            ok &= text(net) == expected
                && IsWindowVisible(shipping) == 0
                && IsWindowVisible(shipping_value) != 0;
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
            if msg.message == WM_KEYDOWN
                && GetDlgCtrlID(msg.hwnd) == WEIGHT
                && (msg.wParam == VK_UP as usize || msg.wParam == VK_DOWN as usize)
            {
                SendMessageW(
                    hwnd,
                    WM_COMMAND,
                    if msg.wParam == VK_UP as usize {
                        WEIGHT_UP
                    } else {
                        WEIGHT_DOWN
                    } as usize,
                    0,
                );
                continue;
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
