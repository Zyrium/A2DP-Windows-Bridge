//! The tray icon as a battery level (issue #807): the percentage as digits
//! filling the icon, in the taskbar's text colour.
//!
//! GDI draws the digits white on black into a DIB; the brightness of each
//! pixel then becomes its alpha, so the edges stay smooth on any taskbar.
//! Grayscale antialiasing only: ClearType's coloured fringes would show.

use std::ffi::c_void;

use windows::Win32::Foundation::{COLORREF, RECT, SIZE};
use windows::Win32::Graphics::Gdi::{
    ANTIALIASED_QUALITY, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CLIP_DEFAULT_PRECIS, CreateCompatibleDC,
    CreateDIBSection, CreateFontW, DEFAULT_CHARSET, DIB_RGB_COLORS, DT_CENTER, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER,
    DeleteDC, DeleteObject, DrawTextW, FF_SWISS, FW_BOLD, GetTextExtentPoint32W, HFONT, HGDIOBJ, OUT_TT_PRECIS,
    SelectObject, SetBkMode, SetTextColor, TRANSPARENT, VARIABLE_PITCH,
};
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows::core::w;

/// Whether the taskbar is light (Windows' mode, not the apps' mode): dark
/// digits then. Dark when the setting is missing, as Windows' default.
pub fn taskbar_is_light() -> bool {
    let mut value = 0u32;
    let mut size = size_of::<u32>() as u32;
    // SAFETY: NUL-terminated literals; a u32 buffer with its size
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"),
            w!("SystemUsesLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some(std::ptr::from_mut(&mut value).cast::<c_void>()),
            Some(&mut size),
        )
    };
    status.is_ok() && value != 0
}

/// The digits of `percent` (at most 100) as a `size` x `size` RGBA image,
/// white on a dark taskbar and black on a light one. None when GDI fails.
pub fn battery_rgba(size: u32, percent: u8, light_taskbar: bool) -> Option<Vec<u8>> {
    let text: Vec<u16> = percent.min(100).to_string().encode_utf16().collect();
    let coverage = centre_rows(draw_white(size, &text)?, size as usize);
    let ink: [u8; 3] = if light_taskbar { [0, 0, 0] } else { [255, 255, 255] };
    let mut rgba = Vec::with_capacity(coverage.len() * 4);
    for alpha in coverage {
        rgba.extend_from_slice(&[ink[0], ink[1], ink[2], alpha]);
    }
    Some(rgba)
}

/// Moves the drawn rows to the middle: GDI centres the line with its
/// descent, which leaves digits low
fn centre_rows(coverage: Vec<u8>, side: usize) -> Vec<u8> {
    let inked = |y: &usize| coverage[y * side..(y + 1) * side].iter().any(|&a| a > 0);
    let (Some(top), Some(bottom)) = ((0..side).find(inked), (0..side).rev().find(inked)) else {
        return coverage;
    };
    let shift = (side - 1 - bottom) as isize - top as isize;
    let shift = shift / 2;
    if shift == 0 {
        return coverage;
    }
    let mut out = vec![0u8; coverage.len()];
    for y in top..=bottom {
        let to = (y as isize + shift) as usize;
        out[to * side..(to + 1) * side].copy_from_slice(&coverage[y * side..(y + 1) * side]);
    }
    out
}

/// Selects a GDI object into a DC for its scope, then puts the old one back
/// and deletes the new one
struct Selected {
    dc: windows::Win32::Graphics::Gdi::HDC,
    old: HGDIOBJ,
    new: HGDIOBJ,
}

impl Selected {
    fn new(dc: windows::Win32::Graphics::Gdi::HDC, new: HGDIOBJ) -> Selected {
        // SAFETY: a valid DC and object, both owned by the caller
        let old = unsafe { SelectObject(dc, new) };
        Selected { dc, old, new }
    }
}

impl Drop for Selected {
    fn drop(&mut self) {
        // SAFETY: puts back what new() replaced, then frees the object it
        // created (no longer selected)
        unsafe {
            SelectObject(self.dc, self.old);
            let _ = DeleteObject(self.new);
        }
    }
}

fn font(height: i32) -> HFONT {
    // SAFETY: a NUL-terminated face name; GDI falls back to a similar font
    unsafe {
        CreateFontW(
            -height,
            0,
            0,
            0,
            FW_BOLD.0 as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_TT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            ANTIALIASED_QUALITY,
            (VARIABLE_PITCH.0 | FF_SWISS.0) as u32,
            w!("Segoe UI"),
        )
    }
}

/// Coverage (0-255) per pixel, rows from the top, of `text` drawn as large
/// as fits into `size` x `size`
fn draw_white(size: u32, text: &[u16]) -> Option<Vec<u8>> {
    let side = i32::try_from(size).ok().filter(|&s| s > 0 && s <= 256)?;
    // SAFETY: a memory DC compatible with the screen, deleted below
    let dc = unsafe { CreateCompatibleDC(None) };
    if dc.is_invalid() {
        return None;
    }
    let out = draw_in(dc, side, text);
    // SAFETY: the DC created above; everything selected into it is back out
    unsafe {
        let _ = DeleteDC(dc);
    }
    out
}

fn draw_in(dc: windows::Win32::Graphics::Gdi::HDC, side: i32, text: &[u16]) -> Option<Vec<u8>> {
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: side,
            // Negative: rows from the top
            biHeight: -side,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut bits: *mut c_void = std::ptr::null_mut();
    // SAFETY: a 32-bit top-down DIB; `bits` receives its pixels, which live
    // as long as the bitmap (selected below, deleted by Selected's drop)
    let bitmap = unsafe { CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0) }.ok()?;
    if bits.is_null() {
        // SAFETY: the bitmap created above, not selected anywhere
        unsafe {
            let _ = DeleteObject(bitmap.into());
        }
        return None;
    }
    let _bitmap = Selected::new(dc, bitmap.into());

    // The largest font whose digits fit: two digits fill the icon, "100"
    // gets a smaller one
    let mut height = side + side / 4;
    let chosen = loop {
        let f = font(height);
        if f.is_invalid() {
            return None;
        }
        let selected = Selected::new(dc, f.into());
        let mut extent = SIZE::default();
        // SAFETY: the DC with the font selected; text and its length
        let fits = unsafe { GetTextExtentPoint32W(dc, text, &mut extent) }.as_bool()
            && extent.cx <= side
            && extent.cy <= side + side / 2;
        if fits || height <= 6 {
            break selected;
        }
        drop(selected);
        height -= 1;
    };

    let mut rect = RECT { left: 0, top: 0, right: side, bottom: side };
    let mut owned = text.to_vec();
    // SAFETY: the DC with the bitmap and font selected; a writable copy of
    // the text, as DrawTextW may modify it
    unsafe {
        SetBkMode(dc, TRANSPARENT);
        SetTextColor(dc, COLORREF(0x00FF_FFFF));
        DrawTextW(dc, &mut owned, &mut rect, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
    }
    drop(chosen);

    let count = (side * side) as usize;
    // SAFETY: the DIB's pixels: `count` BGRA u32s, alive while _bitmap is
    let pixels = unsafe { std::slice::from_raw_parts(bits.cast::<u32>(), count) };
    // The brightest channel: the coverage of white text on black
    let coverage = pixels.iter().map(|p| ((p >> 16) & 0xFF).max((p >> 8) & 0xFF).max(p & 0xFF) as u8).collect();
    Some(coverage)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ink_columns(rgba: &[u8], size: usize) -> (usize, usize) {
        let inked: Vec<usize> = (0..size).filter(|&x| (0..size).any(|y| rgba[(y * size + x) * 4 + 3] > 64)).collect();
        (*inked.first().unwrap(), *inked.last().unwrap())
    }

    #[test]
    fn digits_are_drawn_inside_the_icon() {
        for size in [16u32, 20, 24, 32] {
            for percent in [5u8, 42, 100] {
                let rgba = battery_rgba(size, percent, false).unwrap();
                assert_eq!(rgba.len(), (size * size * 4) as usize);
                let (first, last) = ink_columns(&rgba, size as usize);
                assert!(last > first, "{percent}% at {size} px: nothing drawn");
                // Every pixel is white, only its alpha varies
                assert!(rgba.chunks(4).all(|p| p[..3] == [255, 255, 255]));
            }
        }
    }

    #[test]
    fn digits_stand_in_the_middle() {
        for size in [16usize, 20, 24] {
            let rgba = battery_rgba(size as u32, 42, false).unwrap();
            let inked = |y: &usize| (0..size).any(|x| rgba[(y * size + x) * 4 + 3] > 0);
            let top = (0..size).find(inked).unwrap();
            let below = size - 1 - (0..size).rev().find(inked).unwrap();
            assert!(top.abs_diff(below) <= 1, "{size} px: {top} above, {below} below");
        }
    }

    #[test]
    fn a_light_taskbar_gets_black_digits() {
        let rgba = battery_rgba(16, 80, true).unwrap();
        assert!(rgba.chunks(4).all(|p| p[..3] == [0, 0, 0]));
        assert!(rgba.chunks(4).any(|p| p[3] == 255));
    }

    #[test]
    fn two_digits_fill_most_of_the_width() {
        let rgba = battery_rgba(20, 88, false).unwrap();
        let (first, last) = ink_columns(&rgba, 20);
        assert!(last - first >= 12, "88 spans columns {first}..{last}");
    }
}
