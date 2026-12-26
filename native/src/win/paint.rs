//! Drawing for standard Win32 owner-drawn buttons and the window background.
//! Only immutable display data reaches the window procedure, including during
//! synchronous WM_DRAWITEM callbacks triggered by Windows itself.
use super::*;
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
};
use windows_sys::Win32::{
    Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_CAPTION_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE},
    System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD},
    UI::Input::KeyboardAndMouse::{TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT},
};

pub type Area = [i32; 4];
type Color = u32;
pub const RAIL: i32 = 236;

fn native(rgb: Color) -> COLORREF {
    rgb.swap_bytes() >> 8
}

#[derive(Clone, Copy)]
pub struct Theme {
    pub dark: bool,
    pub rail: Color,
    pub main: Color,
    pub card: Color,
    pub edge: Color,
    pub ink: Color,
    pub muted: Color,
    pub accent: Color,
    pub on_accent: Color,
    pub active: Color,
    pub tint: Color,
    pub track: Color,
    pub hover: Color,
}

impl Theme {
    pub fn current() -> Self {
        let mut light = 1u32;
        let mut length = 4u32;
        unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                wide(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize").as_ptr(),
                wide("AppsUseLightTheme").as_ptr(),
                RRF_RT_REG_DWORD,
                null_mut(),
                (&mut light as *mut u32).cast(),
                &mut length,
            );
        }
        if light == 0 {
            Self {
                dark: true,
                rail: 0x202125,
                main: 0x27282c,
                card: 0x323338,
                edge: 0x414247,
                ink: 0xf5f5f5,
                muted: 0xbbbdc5,
                accent: 0x64c5ff,
                on_accent: 0x0a2030,
                active: 0x393b40,
                tint: 0x263e53,
                track: 0x505358,
                hover: 0x3c3e43,
            }
        } else {
            Self {
                dark: false,
                rail: 0xeff3f9,
                main: 0xf7f8fa,
                card: 0xffffff,
                edge: 0xe1e4e9,
                ink: 0x1c1c1c,
                muted: 0x58606b,
                accent: 0x0067c0,
                on_accent: 0xffffff,
                active: 0xdfe7f1,
                tint: 0xe3f1ff,
                track: 0xe5e9ee,
                hover: 0xf2f6fc,
            }
        }
    }

    pub fn titlebar(self, hwnd: HWND) {
        let dark = self.dark as i32;
        let color = native(self.rail);
        unsafe {
            DwmSetWindowAttribute(
                hwnd,
                DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
                (&dark as *const i32).cast(),
                4,
            );
            DwmSetWindowAttribute(
                hwnd,
                DWMWA_CAPTION_COLOR as u32,
                (&color as *const u32).cast(),
                4,
            );
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Face {
    Caption,
    Text,
    Strong,
    Title,
    Total,
    Subhead,
    Icon,
    BigIcon,
    SmallIcon,
}
impl Face {
    fn font(self, dpi: i32) -> HFONT {
        let (px, weight) = match self {
            Self::Caption => (13, 400),
            Self::Text => (15, 400),
            Self::Strong => (15, 600),
            Self::Title => (29, 600),
            Self::Total => (30, 600),
            Self::Subhead => (18, 600),
            Self::Icon => (17, 400),
            Self::BigIcon => (24, 400),
            Self::SmallIcon => (14, 400),
        };
        let family = match self {
            Self::Icon | Self::BigIcon | Self::SmallIcon => "Segoe MDL2 Assets",
            _ => "Segoe UI",
        };
        unsafe {
            CreateFontW(
                -scaled(px, dpi),
                0,
                0,
                0,
                weight,
                0,
                0,
                0,
                DEFAULT_CHARSET as u32,
                0,
                0,
                CLEARTYPE_QUALITY as u32,
                0,
                wide(family).as_ptr(),
            )
        }
    }
}

enum Element {
    Box(Area, i32, Color, Color),
    Text(Area, String, Face, Color, u32),
    Icon(Area),
    Image(Area, HBITMAP),
    Progress(Area, Color),
}

#[derive(Default)]
pub struct Layer {
    parts: Vec<Element>,
    rollover: Option<(Color, Color)>,
}

impl Layer {
    pub fn rect(&mut self, area: Area, radius: i32, fill: Color, border: Color) {
        self.parts.push(Element::Box(area, radius, fill, border));
    }
    pub fn solid(&mut self, area: Area, radius: i32, color: Color) {
        self.rect(area, radius, color, color);
    }
    pub fn hot(&mut self, base: Color, hover: Color) {
        self.rollover = Some((base, hover));
    }
    pub fn text(&mut self, area: Area, text: &str, face: Face, color: Color) {
        self.aligned(area, text, face, color, DT_LEFT);
    }
    pub fn aligned(&mut self, area: Area, text: &str, face: Face, color: Color, align: u32) {
        self.parts
            .push(Element::Text(area, text.to_owned(), face, color, align));
    }
    pub fn glyph(&mut self, area: Area, code: &str, face: Face, color: Color) {
        self.aligned(area, code, face, color, DT_CENTER);
    }
    pub fn app_icon(&mut self, area: Area) {
        self.parts.push(Element::Icon(area));
    }
    pub fn bitmap(&mut self, area: Area, bitmap: HBITMAP) {
        self.parts.push(Element::Image(area, bitmap));
    }
    pub fn progress(&mut self, area: Area, color: Color) {
        self.parts.push(Element::Progress(area, color));
    }
}

struct Button {
    area: Area,
    id: usize,
    title: String,
    enabled: bool,
    layer: Layer,
}

pub struct Scene {
    dpi: i32,
    fonts: HashMap<Face, HFONT>,
    pub base: Layer,
    buttons: Vec<Button>,
    pub busy: bool,
}

impl Drop for Scene {
    fn drop(&mut self) {
        for font in self.fonts.values() {
            unsafe {
                DeleteObject(*font);
            }
        }
    }
}

thread_local! {
    static DISPLAY: RefCell<Option<Scene>> = const {RefCell::new(None)};
    static HOT: Cell<HWND> = const {Cell::new(null_mut())};
    static TICK: Cell<i32> = const {Cell::new(0)};
}

pub fn scaled(n: i32, dpi: i32) -> i32 {
    (n * dpi + 48) / 96
}

fn bounds([x, y, w, h]: Area, dpi: i32) -> RECT {
    RECT {
        left: scaled(x, dpi),
        top: scaled(y, dpi),
        right: scaled(x + w, dpi),
        bottom: scaled(y + h, dpi),
    }
}

impl Scene {
    pub fn new(dpi: i32) -> Self {
        use Face::*;
        let fonts = [
            Caption, Text, Strong, Title, Total, Subhead, Icon, BigIcon, SmallIcon,
        ]
        .into_iter()
        .map(|face| (face, face.font(dpi)))
        .collect();
        Self {
            dpi,
            fonts,
            base: Layer::default(),
            buttons: Vec::new(),
            busy: false,
        }
    }

    pub fn control(
        &mut self,
        area: Area,
        id: usize,
        title: &str,
        enabled: bool,
        bg: Color,
    ) -> &mut Layer {
        let mut layer = Layer::default();
        layer.solid([0, 0, area[2], area[3]], 0, bg);
        self.buttons.push(Button {
            area,
            id,
            title: title.to_owned(),
            enabled: enabled && !self.busy,
            layer,
        });
        &mut self.buttons.last_mut().unwrap().layer
    }

    pub fn present(self, app: &mut Window, focus: i32) {
        let hwnd = app.hwnd;
        let busy = self.busy;
        let mut handles = Vec::new();
        for button in &self.buttons {
            let r = bounds(button.area, self.dpi);
            let style = WS_CHILD
                | WS_TABSTOP
                | BS_OWNERDRAW as u32
                | if button.enabled { 0 } else { WS_DISABLED };
            unsafe {
                let child = CreateWindowExW(
                    0,
                    wide("BUTTON").as_ptr(),
                    wide(&button.title).as_ptr(),
                    style,
                    r.left,
                    r.top,
                    r.right - r.left,
                    r.bottom - r.top,
                    hwnd,
                    button.id as HMENU,
                    GetModuleHandleW(null()),
                    null(),
                );
                if !child.is_null() {
                    SetWindowSubclass(child, Some(track_hover), 1, 0);
                    handles.push(child);
                }
            }
        }
        DISPLAY.with(|s| s.replace(Some(self)));
        app.controls = handles;
        unsafe {
            if busy {
                SetTimer(hwnd, 1, 32, None);
            } else {
                KillTimer(hwnd, 1);
            }
            for &child in &app.controls {
                ShowWindow(child, SW_SHOWNOACTIVATE);
            }
            if focus > 0 {
                let child = GetDlgItem(hwnd, focus);
                if !child.is_null() {
                    SetFocus(child);
                }
            }
            RedrawWindow(
                hwnd,
                null(),
                null_mut(),
                RDW_INVALIDATE | RDW_ALLCHILDREN | RDW_UPDATENOW,
            );
        }
    }

    unsafe fn draw(&self, target: HDC, size: RECT, layer: &Layer, state: u32, hot: bool) {
        // Paint to a compatible surface so the progress animation and resize are flicker-free.
        let width = size.right - size.left;
        let height = size.bottom - size.top;
        if width <= 0 || height <= 0 {
            return;
        }
        let dc = CreateCompatibleDC(target);
        let surface = CreateCompatibleBitmap(target, width, height);
        if dc.is_null() || surface.is_null() {
            if !dc.is_null() {
                DeleteDC(dc);
            }
            if !surface.is_null() {
                DeleteObject(surface);
            }
            return;
        }
        let original = SelectObject(dc, surface);
        SetBkMode(dc, TRANSPARENT as i32);
        let pressed = state & ODS_SELECTED != 0;
        for part in &layer.parts {
            match part {
                Element::Box(area, radius, fill, edge) => {
                    let mut color = *fill;
                    if hot || pressed {
                        if let Some((normal, hover)) = layer.rollover {
                            if *fill == normal {
                                color = hover;
                            }
                        }
                    }
                    let r = bounds(*area, self.dpi);
                    rounded(
                        dc,
                        r,
                        scaled(*radius, self.dpi),
                        color,
                        if fill == edge { color } else { *edge },
                    );
                }
                Element::Text(area, text, face, color, align) => {
                    let mut r = bounds(*area, self.dpi);
                    if pressed {
                        r.top += 1;
                        r.bottom += 1;
                    }
                    let old = SelectObject(dc, self.fonts[face]);
                    SetTextColor(dc, native(*color));
                    DrawTextW(
                        dc,
                        wide(text).as_ptr(),
                        -1,
                        &mut r,
                        *align | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
                    );
                    SelectObject(dc, old);
                }
                Element::Icon(area) => {
                    let r = bounds(*area, self.dpi);
                    let icon = LoadIconW(GetModuleHandleW(null()), 1usize as _);
                    DrawIconEx(
                        dc,
                        r.left,
                        r.top,
                        icon,
                        r.right - r.left,
                        r.bottom - r.top,
                        0,
                        null_mut(),
                        DI_NORMAL,
                    );
                }
                Element::Image(area, bitmap) => {
                    let r = bounds(*area, self.dpi);
                    let mut metadata = BITMAP::default();
                    if GetObjectW(
                        *bitmap,
                        size_of::<BITMAP>() as i32,
                        (&mut metadata as *mut BITMAP).cast(),
                    ) == 0
                    {
                        continue;
                    }
                    let (w, h) = (metadata.bmWidth, metadata.bmHeight);
                    if w <= 0 || h <= 0 {
                        continue;
                    }
                    let scale = ((r.right - r.left) as f64 / w as f64)
                        .min((r.bottom - r.top) as f64 / h as f64);
                    let (sw, sh) = ((w as f64 * scale) as i32, (h as f64 * scale) as i32);
                    let x = (r.left + r.right - sw) / 2;
                    let y = (r.top + r.bottom - sh) / 2;
                    let src = CreateCompatibleDC(dc);
                    let old = SelectObject(src, *bitmap);
                    // Shell can return opaque bitmaps with an unused fourth channel.
                    // Only blend when the DIB actually contains varying alpha.
                    let blend = BLENDFUNCTION {
                        BlendOp: AC_SRC_OVER as u8,
                        BlendFlags: 0,
                        SourceConstantAlpha: 255,
                        AlphaFormat: AC_SRC_ALPHA as u8,
                    };
                    if !has_alpha(&metadata)
                        || GdiAlphaBlend(dc, x, y, sw, sh, src, 0, 0, w, h, blend) == 0
                    {
                        SetStretchBltMode(dc, HALFTONE);
                        SetBrushOrgEx(dc, 0, 0, null_mut());
                        StretchBlt(dc, x, y, sw, sh, src, 0, 0, w, h, SRCCOPY);
                    }
                    SelectObject(src, old);
                    DeleteDC(src);
                }
                Element::Progress([x, y, w, h], color) => {
                    let t = TICK.with(Cell::get) % 110;
                    let offset = (55 - (t - 55).abs()) * w * 3 / 220;
                    rounded(
                        dc,
                        bounds([x + offset, *y, w / 4, *h], self.dpi),
                        scaled(2, self.dpi),
                        *color,
                        *color,
                    );
                }
            }
        }
        if state & ODS_FOCUS != 0 && state & ODS_NOFOCUSRECT == 0 {
            DrawFocusRect(
                dc,
                &RECT {
                    left: 3,
                    top: 3,
                    right: width - 3,
                    bottom: height - 3,
                },
            );
        }
        BitBlt(
            target, size.left, size.top, width, height, dc, 0, 0, SRCCOPY,
        );
        SelectObject(dc, original);
        DeleteObject(surface);
        DeleteDC(dc);
    }
}

unsafe fn has_alpha(bitmap: &BITMAP) -> bool {
    if bitmap.bmBitsPixel != 32 || bitmap.bmBits.is_null() || bitmap.bmWidthBytes <= 0 {
        return false;
    }
    // GetObjectW exposes a DIB section's row stride and its data pointer.
    // The HBITMAP remains selected and alive during this read.
    let len = bitmap.bmWidthBytes as usize * bitmap.bmHeight as usize;
    let data = std::slice::from_raw_parts(bitmap.bmBits.cast::<u8>(), len);
    data.chunks_exact(4).any(|pixel| pixel[3] != data[3])
}

unsafe fn rounded(dc: HDC, r: RECT, radius: i32, fill: Color, edge: Color) {
    if r.right <= r.left || r.bottom <= r.top {
        return;
    }
    let brush = CreateSolidBrush(native(fill));
    if radius == 0 {
        FillRect(dc, &r, brush);
    } else {
        let pen = CreatePen(PS_SOLID, 1, native(edge));
        let old_pen = SelectObject(dc, pen);
        let old_brush = SelectObject(dc, brush);
        RoundRect(dc, r.left, r.top, r.right, r.bottom, radius * 2, radius * 2);
        SelectObject(dc, old_brush);
        SelectObject(dc, old_pen);
        DeleteObject(pen);
    }
    DeleteObject(brush);
}

unsafe extern "system" fn track_hover(
    hwnd: HWND,
    msg: u32,
    w: usize,
    l: isize,
    _: usize,
    _: usize,
) -> isize {
    match msg {
        WM_MOUSEMOVE if HOT.with(Cell::get) != hwnd => {
            HOT.with(|cell| cell.set(hwnd));
            let mut tracking = TRACKMOUSEEVENT {
                cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: hwnd,
                dwHoverTime: 0,
            };
            TrackMouseEvent(&mut tracking);
            InvalidateRect(hwnd, null(), 0);
        }
        WM_MOUSELEAVE | WM_NCDESTROY if HOT.with(Cell::get) == hwnd => {
            HOT.with(|cell| cell.set(null_mut()));
            InvalidateRect(hwnd, null(), 0);
        }
        _ => {}
    }
    DefSubclassProc(hwnd, msg, w, l)
}

pub unsafe fn button(item: &DRAWITEMSTRUCT) {
    DISPLAY.with(|active| {
        let scene = active.borrow();
        let Some(scene) = scene.as_ref() else { return };
        if let Some(control) = scene
            .buttons
            .iter()
            .find(|button| button.id == item.CtlID as usize)
        {
            let hot = control.enabled && HOT.with(Cell::get) == item.hwndItem;
            scene.draw(item.hDC, item.rcItem, &control.layer, item.itemState, hot);
        }
    });
}

pub unsafe fn window(hwnd: HWND, output: Option<HDC>) {
    let mut paint = PAINTSTRUCT::default();
    let target = output.unwrap_or_else(|| BeginPaint(hwnd, &mut paint));
    let mut area = RECT::default();
    GetClientRect(hwnd, &mut area);
    DISPLAY.with(|entry| {
        if let Some(scene) = entry.borrow().as_ref() {
            scene.draw(target, area, &scene.base, 0, false);
        }
    });
    if output.is_none() {
        EndPaint(hwnd, &paint);
    }
}

pub unsafe fn animate(hwnd: HWND) {
    TICK.with(|t| t.set((t.get() + 1) % 110));
    InvalidateRect(hwnd, null(), 0);
}

pub fn reset() {
    DISPLAY.with(|entry| entry.take());
}
