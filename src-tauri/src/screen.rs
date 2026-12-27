//! Looking at the screen: which monitor the pointer is on, what it shows, and hiding our own windows from it.

use image::RgbaImage;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

pub fn pointer() -> (i32, i32) {
    let mut p = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut p);
    }
    (p.x, p.y)
}

/// The monitor under the pointer in physical pixels: whole, and without the taskbar.
pub fn monitor() -> (Rect, Rect) {
    let (x, y) = pointer();
    unsafe {
        let m = MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(m, &mut mi);
        let r = |r: RECT| Rect { x: r.left, y: r.top, w: r.right - r.left, h: r.bottom - r.top };
        (r(mi.rcMonitor), r(mi.rcWork))
    }
}

/// Copies part of the screen at native resolution, without the pointer.
pub fn grab(r: Rect) -> Option<RgbaImage> {
    if r.w <= 0 || r.h <= 0 {
        return None;
    }
    unsafe {
        let screen = GetDC(None);
        if screen.is_invalid() {
            return None;
        }
        let mem = CreateCompatibleDC(Some(screen));
        let bmp = CreateCompatibleBitmap(screen, r.w, r.h);
        let old = SelectObject(mem, bmp.into());
        let copied = BitBlt(mem, 0, 0, r.w, r.h, Some(screen), r.x, r.y, SRCCOPY | CAPTUREBLT).is_ok();
        SelectObject(mem, old);
        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: r.w, biHeight: -r.h, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() },
            ..Default::default()
        };
        let mut buf = vec![0u8; r.w as usize * r.h as usize * 4];
        let lines = GetDIBits(mem, bmp, 0, r.h as u32, Some(buf.as_mut_ptr().cast()), &mut info, DIB_RGB_COLORS);
        let _ = DeleteObject(bmp.into());
        let _ = DeleteDC(mem);
        ReleaseDC(None, screen);
        if !copied || lines == 0 {
            return None;
        }
        for px in buf.chunks_exact_mut(4) {
            px.swap(0, 2);
            px[3] = 255;
        }
        RgbaImage::from_raw(r.w as u32, r.h as u32, buf)
    }
}

/// A coarse brightness map, to tell whether the screen changed.
pub fn thumbprint(img: &RgbaImage) -> Vec<u8> {
    const N: u32 = 32;
    let mut out = Vec::with_capacity((N * N) as usize);
    for gy in 0..N {
        for gx in 0..N {
            let (mut sum, mut n) = (0u32, 0u32);
            for sy in 0..6 {
                for sx in 0..6 {
                    let p = img.get_pixel((gx * 6 + sx) * img.width() / (N * 6), (gy * 6 + sy) * img.height() / (N * 6));
                    sum += (p[0] as u32 * 3 + p[1] as u32 * 6 + p[2] as u32) / 10;
                    n += 1;
                }
            }
            out.push((sum / n) as u8);
        }
    }
    out
}
pub fn differs(a: &[u8], b: &[u8]) -> f32 {
    if a.len() != b.len() {
        return 1.0;
    }
    a.iter().zip(b).map(|(x, y)| x.abs_diff(*y) as f32).sum::<f32>() / a.len() as f32 / 255.0
}

/// Draws a ring where the pointer was, so "this" has a target.
pub fn ring(img: &mut RgbaImage, cx: i32, cy: i32) {
    let r = (img.height() as f32 / 32.0).clamp(18.0, 60.0);
    let t = (r / 7.0).max(3.0);
    let pad = (r + t * 2.0) as i32;
    for y in (cy - pad).max(0)..(cy + pad).min(img.height() as i32) {
        for x in (cx - pad).max(0)..(cx + pad).min(img.width() as i32) {
            let d = (((x - cx).pow(2) + (y - cy).pow(2)) as f32).sqrt();
            let mut mix = |c: [u8; 3], a: f32| {
                let p = img.get_pixel_mut(x as u32, y as u32);
                for i in 0..3 {
                    p[i] = (p[i] as f32 * (1.0 - a) + c[i] as f32 * a) as u8;
                }
            };
            let cover = |half: f32| (half + 0.5 - (d - r).abs()).clamp(0.0, 1.0);
            mix([255, 255, 255], cover(t * 0.5 + 2.0) * 0.9);
            mix([240, 62, 40], cover(t * 0.5));
        }
    }
}

/// Keeps a window out of screenshots, ours included.
pub fn hide_from_capture(hwnd: HWND) {
    if std::env::var_os("QUIBBLE_VISIBLE_IN_CAPTURE").is_none() {
        unsafe {
            let _ = SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE);
        }
    }
}

/// Whether clicks go to what is behind the window.
pub fn let_through(hwnd: HWND, on: bool) {
    unsafe {
        let now = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32 | WS_EX_LAYERED.0;
        let new = if on { now | WS_EX_TRANSPARENT.0 } else { now & !WS_EX_TRANSPARENT.0 };
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, new as isize);
    }
}

/// Shows a window without taking the keyboard away from the app being talked about.
pub fn show_quietly(hwnd: HWND) {
    unsafe {
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
    }
}

/// The counterpart of show_quietly. The window library doesn't know that window is showing, so its own hide does nothing.
pub fn hide(hwnd: HWND) {
    unsafe {
        let _ = ShowWindow(hwnd, SW_HIDE);
    }
}

/// The window that has the keyboard, to give it back later.
pub fn front() -> isize {
    unsafe { GetForegroundWindow().0 as isize }
}
pub fn to_front(hwnd: isize) {
    if hwnd != 0 {
        unsafe {
            let _ = SetForegroundWindow(HWND(hwnd as _));
        }
    }
}

pub fn free_bytes(p: &std::path::Path) -> Option<u64> {
    use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let mut free = 0;
    unsafe { GetDiskFreeSpaceExW(&windows::core::HSTRING::from(p.as_os_str()), Some(&mut free), None, None).ok()? };
    Some(free)
}
