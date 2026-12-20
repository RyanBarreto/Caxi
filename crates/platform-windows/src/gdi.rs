//! GDI helpers: fonts, text measuring/masks and a per-pixel-alpha layered
//! window backed by a 32-bit premultiplied DIB.
//!
//! Real transparency: the window is composited by DWM with the alpha of each
//! pixel (`UpdateLayeredWindow` + `ULW_ALPHA`), so whatever is behind a label
//! stays visible through its background.

use caxi_core::raster::Canvas;
use caxi_core::Rect;
use windows::core::{w, Result};
use windows::Win32::Foundation::{HANDLE, HWND, LPARAM, LRESULT, POINT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::WindowsAndMessaging::*;

/// DPI scale (1.0 = 96 dpi) of the monitor containing the point.
pub fn scale_at(x: i32, y: i32) -> f32 {
    unsafe {
        let mon = MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST);
        let (mut dx, mut dy) = (96u32, 96u32);
        if GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dx, &mut dy).is_err() || dx == 0 {
            return 1.0;
        }
        dx as f32 / 96.0
    }
}

/// Bounds of the whole virtual desktop.
pub fn virtual_screen() -> Rect {
    unsafe {
        let x = GetSystemMetrics(SM_XVIRTUALSCREEN);
        let y = GetSystemMetrics(SM_YVIRTUALSCREEN);
        Rect::new(
            x,
            y,
            x + GetSystemMetrics(SM_CXVIRTUALSCREEN),
            y + GetSystemMetrics(SM_CYVIRTUALSCREEN),
        )
    }
}

/// Work area (without taskbar) of the monitor containing the point.
pub fn work_area_at(x: i32, y: i32) -> Rect {
    unsafe {
        let mon = MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(mon, &mut mi).as_bool() {
            let r = mi.rcWork;
            Rect::new(r.left, r.top, r.right, r.bottom)
        } else {
            virtual_screen()
        }
    }
}

pub struct Font(pub HFONT);

impl Font {
    pub fn new(px: i32, weight: u16) -> Self {
        unsafe {
            Font(CreateFontW(
                -px,
                0,
                0,
                0,
                weight as i32,
                0,
                0,
                0,
                DEFAULT_CHARSET.0 as u32,
                OUT_DEFAULT_PRECIS.0 as u32,
                CLIP_DEFAULT_PRECIS.0 as u32,
                ANTIALIASED_QUALITY.0 as u32, // grayscale AA: usable as an alpha mask
                (DEFAULT_PITCH.0 | FF_DONTCARE.0) as u32,
                w!("Segoe UI"),
            ))
        }
    }
}

impl Drop for Font {
    fn drop(&mut self) {
        unsafe {
            let _ = DeleteObject(self.0);
        }
    }
}

/// A memory DC used for measuring and rendering text masks.
pub struct TextDc(HDC);

impl TextDc {
    pub fn new() -> Self {
        unsafe { TextDc(CreateCompatibleDC(None)) }
    }

    pub fn measure(&self, font: &Font, text: &[u16]) -> (i32, i32) {
        unsafe {
            let old = SelectObject(self.0, font.0);
            let mut size = SIZE::default();
            let _ = GetTextExtentPoint32W(self.0, text, &mut size);
            SelectObject(self.0, old);
            (size.cx, size.cy)
        }
    }

    /// White-on-black render of `text`; returns `w*h` coverage bytes.
    pub fn mask(&self, font: &Font, text: &[u16], w: i32, h: i32) -> Vec<u8> {
        if w <= 0 || h <= 0 {
            return Vec::new();
        }
        unsafe {
            let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
            let bmi = dib_info(w, h);
            let Ok(bmp) = CreateDIBSection(
                self.0,
                &bmi,
                DIB_RGB_COLORS,
                &mut bits,
                HANDLE::default(),
                0,
            ) else {
                return vec![0; (w * h) as usize];
            };
            if bits.is_null() {
                let _ = DeleteObject(bmp);
                return vec![0; (w * h) as usize];
            }
            let old_bmp = SelectObject(self.0, bmp);
            let old_font = SelectObject(self.0, font.0);
            let slice = std::slice::from_raw_parts_mut(bits as *mut u8, (w * h * 4) as usize);
            slice.fill(0);
            SetBkMode(self.0, TRANSPARENT);
            SetTextColor(self.0, windows::Win32::Foundation::COLORREF(0x00FF_FFFF));
            let _ = TextOutW(self.0, 0, 0, text);
            let out = slice.as_chunks::<4>().0.iter().map(|px| px[1]).collect();
            SelectObject(self.0, old_font);
            SelectObject(self.0, old_bmp);
            let _ = DeleteObject(bmp);
            out
        }
    }
}

impl Drop for TextDc {
    fn drop(&mut self) {
        unsafe {
            let _ = DeleteDC(self.0);
        }
    }
}

fn dib_info(w: i32, h: i32) -> BITMAPINFO {
    BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h, // top-down
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
        WM_ERASEBKGND => LRESULT(1),
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

/// Click-through, never-activated, always-on-top window whose pixels carry alpha.
pub struct Layered {
    hwnd: HWND,
    mem_dc: HDC,
    bmp: HBITMAP,
    old_bmp: HGDIOBJ,
    bits: *mut u8,
    pub bounds: Rect,
}

impl Layered {
    pub fn new(bounds: Rect) -> Result<Self> {
        unsafe {
            let (w, h) = (bounds.width().max(1), bounds.height().max(1));
            let hinst = GetModuleHandleW(None)?;
            let class = w!("CaxiOverlay");
            let wc = WNDCLASSW {
                lpfnWndProc: Some(wndproc),
                hInstance: hinst.into(),
                lpszClassName: class,
                ..Default::default()
            };
            RegisterClassW(&wc); // 0 when already registered: harmless

            let mem_dc = CreateCompatibleDC(None);
            let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
            let bmi = dib_info(w, h);
            let bmp = match CreateDIBSection(
                mem_dc,
                &bmi,
                DIB_RGB_COLORS,
                &mut bits,
                HANDLE::default(),
                0,
            ) {
                Ok(b) if !bits.is_null() => b,
                Ok(b) => {
                    let _ = DeleteObject(b);
                    let _ = DeleteDC(mem_dc);
                    return Err(windows::core::Error::from_win32());
                }
                Err(e) => {
                    let _ = DeleteDC(mem_dc);
                    return Err(e);
                }
            };
            let old_bmp = SelectObject(mem_dc, bmp);
            let hwnd = match CreateWindowExW(
                WS_EX_LAYERED
                    | WS_EX_TOPMOST
                    | WS_EX_TOOLWINDOW
                    | WS_EX_TRANSPARENT
                    | WS_EX_NOACTIVATE,
                class,
                w!("CaxiOverlay"),
                WS_POPUP,
                bounds.left,
                bounds.top,
                w,
                h,
                None,
                None,
                hinst,
                None,
            ) {
                Ok(h) => h,
                Err(e) => {
                    SelectObject(mem_dc, old_bmp);
                    let _ = DeleteObject(bmp);
                    let _ = DeleteDC(mem_dc);
                    return Err(e);
                }
            };
            Ok(Self {
                hwnd,
                mem_dc,
                bmp,
                old_bmp,
                bits: bits as *mut u8,
                bounds: Rect::new(bounds.left, bounds.top, bounds.left + w, bounds.top + h),
            })
        }
    }

    pub fn canvas(&mut self) -> Canvas<'_> {
        let (w, h) = (self.bounds.width(), self.bounds.height());
        // SAFETY: `bits` points to a w*h*4 DIB section owned by `self`, alive as long as `&mut self`.
        let data = unsafe { std::slice::from_raw_parts_mut(self.bits, (w * h * 4) as usize) };
        Canvas {
            data,
            width: w,
            height: h,
        }
    }

    /// Sends the DIB to the compositor and makes sure the window is shown
    /// without ever activating it.
    pub fn present(&self) {
        self.present_alpha(255);
    }

    /// Like [`Layered::present`] with an overall opacity (`255` = as drawn).
    /// Only the blend changes, so it is cheap enough to run every frame of a
    /// fade-out: nothing is redrawn.
    pub fn present_alpha(&self, alpha: u8) {
        unsafe {
            let pos = POINT {
                x: self.bounds.left,
                y: self.bounds.top,
            };
            let size = SIZE {
                cx: self.bounds.width(),
                cy: self.bounds.height(),
            };
            let src = POINT::default();
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: alpha,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            if let Err(e) = UpdateLayeredWindow(
                self.hwnd,
                None,
                Some(&pos),
                Some(&size),
                self.mem_dc,
                Some(&src),
                windows::Win32::Foundation::COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            ) {
                log::warn!("UpdateLayeredWindow failed: {e}");
            }
            // Shell surfaces (Start, search) are top-most too and the one shown
            // last wins: put the overlay back above them, without activating
            // anything (so the menu underneath never loses the focus).
            let _ = SetWindowPos(
                self.hwnd,
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
            let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE); // never SetForegroundWindow here
        }
    }

    pub fn hwnd(&self) -> HWND {
        self.hwnd
    }

    /// Puts the window back at the top of the top-most windows without
    /// activating it (the menu underneath keeps the focus). Cheap enough to
    /// repeat while a menu that keeps re-asserting itself is being labelled.
    pub fn raise(&self) {
        unsafe {
            let _ = SetWindowPos(
                self.hwnd,
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
    }

    /// Hides the window without destroying it (it can be presented again).
    pub fn hide(&self) {
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_HIDE);
        }
    }
}

impl Drop for Layered {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.hwnd);
            SelectObject(self.mem_dc, self.old_bmp);
            let _ = DeleteObject(self.bmp);
            let _ = DeleteDC(self.mem_dc);
        }
    }
}
