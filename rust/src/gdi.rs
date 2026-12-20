//! A single top-down 32-bit DIB per visible window. Rust paints the shapes;
//! GDI draws native text and copies the completed frame to the paint DC.
use crate::{MonitorState, win32::*};
use std::{mem::size_of, ptr::null_mut};

#[repr(C)]
#[derive(Default)]
struct BitmapInfoHeader {
    size: u32,
    width: i32,
    height: i32,
    planes: u16,
    bits: u16,
    compression: u32,
    image_bytes: u32,
    x_ppm: i32,
    y_ppm: i32,
    colors: u32,
    important_colors: u32,
}

#[link(name = "gdi32")]
unsafe extern "system" {
    fn CreateCompatibleDC(dc: HDC) -> HDC;
    fn DeleteDC(dc: HDC) -> BOOL;
    fn CreateDIBSection(
        dc: HDC,
        info: *const BitmapInfoHeader,
        usage: u32,
        bits: *mut *mut u32,
        section: isize,
        offset: u32,
    ) -> isize;
    fn SelectObject(dc: HDC, obj: isize) -> isize;
    fn DeleteObject(obj: isize) -> BOOL;
    fn SetBkMode(dc: HDC, mode: i32) -> i32;
    fn SetTextColor(dc: HDC, color: u32) -> u32;
    fn CreateFontW(
        height: i32,
        width: i32,
        escapement: i32,
        orientation: i32,
        weight: i32,
        italic: u32,
        underline: u32,
        strike: u32,
        charset: u32,
        output: u32,
        clip: u32,
        quality: u32,
        pitch: u32,
        family: LPCWSTR,
    ) -> isize;
    fn BitBlt(
        to: HDC,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        from: HDC,
        sx: i32,
        sy: i32,
        op: u32,
    ) -> BOOL;
    fn GdiFlush() -> BOOL;
}

#[link(name = "user32")]
unsafe extern "system" {
    fn DrawTextW(dc: HDC, text: LPCWSTR, len: i32, rect: *mut RECT, flags: u32) -> i32;
}

const ACCENT: u32 = 0x2f80ed;
const LEFT: u32 = 0;
const CENTER: u32 = 1;
const RIGHT: u32 = 2;
const BODY: usize = 0;
const TITLE: usize = 1;
const SMALL: usize = 2;
const LARGE: usize = 3;

// DIB pixels are 0x00RRGGBB. The text API alone uses COLORREF (BGR).
fn blend(bg: u32, fg: u32, coverage: f32) -> u32 {
    let a = (coverage * 256.0 + 0.5) as u32;
    let mix = |mask| (((bg & mask) * (256 - a) + (fg & mask) * a) >> 8) & mask;
    mix(0xff00ff) | mix(0x00ff00)
}

struct Canvas<'a> {
    pixels: &'a mut [u32],
    width: usize,
    scale: f32,
}

impl Canvas<'_> {
    // Only the corners need coverage calculations. Middle rows are solid spans.
    fn round(&mut self, [x, y, w, h]: [f32; 4], radius: f32, rgb: u32) {
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let s = self.scale;
        let (left, top, right, bottom) = (x * s, y * s, (x + w) * s, (y + h) * s);
        let r = (radius * s).min(w * s / 2.0).min(h * s / 2.0);
        let height = self.pixels.len() / self.width;
        let x0 = (left.round() as usize).min(self.width);
        let x1 = (right.round() as usize).min(self.width);
        let y0 = (top.round() as usize).min(height);
        let y1 = (bottom.round() as usize).min(height);
        for iy in y0..y1 {
            let row = &mut self.pixels[iy * self.width..(iy + 1) * self.width];
            let py = iy as f32 + 0.5;
            let dy = (top + r - py).max(py - bottom + r);
            if dy <= 0.0 {
                row[x0..x1].fill(rgb);
                continue;
            }
            let a = ((left + r).round() as usize).clamp(x0, x1);
            let b = ((right - r).round() as usize).clamp(a, x1);
            row[a..b].fill(rgb);
            for ix in (x0..a).chain(b..x1) {
                let px = ix as f32 + 0.5;
                let dx = (left + r - px).max(px - right + r).max(0.0);
                let coverage = (r + 0.5 - (dx * dx + dy * dy).sqrt()).clamp(0.0, 1.0);
                row[ix] = blend(row[ix], rgb, coverage);
            }
        }
    }

    fn slider(&mut self, inset: f32, cy: f32, radius: f32, track: u32, value: Option<i32>) {
        let width = self.width as f32 / self.scale - 2.0 * inset;
        self.round([inset, cy - 4.0, width, 8.0], 4.0, track);
        if let Some(v) = value {
            let progress = width * v.clamp(0, 100) as f32 / 100.0;
            self.round([inset, cy - 4.0, progress, 8.0], 4.0, ACCENT);
            self.round(
                [
                    inset + progress - radius,
                    cy - radius,
                    2.0 * radius,
                    2.0 * radius,
                ],
                radius,
                ACCENT,
            );
        }
    }
}

pub(super) struct Renderer {
    dc: HDC,
    bitmap: isize,
    bits: usize,
    fonts: [isize; 4],
    width: i32,
    height: i32,
    scale: f32,
}

impl Drop for Renderer {
    fn drop(&mut self) {
        unsafe {
            // Destroy the private DC first so no font or bitmap is selected.
            if self.dc != 0 {
                DeleteDC(self.dc);
            }
            if self.bitmap != 0 {
                DeleteObject(self.bitmap);
            }
            for font in self.fonts {
                if font != 0 {
                    DeleteObject(font);
                }
            }
        }
    }
}

impl Renderer {
    pub(super) fn new(hdc: HDC, width: i32, height: i32, scale: f32, popup: bool) -> Option<Self> {
        unsafe {
            let mut r = Self {
                dc: CreateCompatibleDC(hdc),
                bitmap: 0,
                bits: 0,
                fonts: [0; 4],
                width,
                height,
                scale,
            };
            if r.dc == 0 {
                return None;
            }
            let info = BitmapInfoHeader {
                size: size_of::<BitmapInfoHeader>() as u32,
                width,
                height: -height,
                planes: 1,
                bits: 32,
                ..Default::default()
            };
            let mut bits = null_mut();
            r.bitmap = CreateDIBSection(hdc, &info, 0, &mut bits, 0, 0);
            if r.bitmap == 0 || bits.is_null() || SelectObject(r.dc, r.bitmap) == 0 {
                return None;
            }
            r.bits = bits as usize;
            SetBkMode(r.dc, 1); // TRANSPARENT
            let family = wide("Microsoft YaHei UI");
            for (i, (size, weight)) in [(14.0, 400), (20.0, 600), (12.0, 400), (34.0, 700)]
                .into_iter()
                .enumerate()
            {
                if popup && i >= SMALL {
                    break;
                }
                r.fonts[i] = CreateFontW(
                    -(size * scale).round() as i32,
                    0,
                    0,
                    0,
                    weight,
                    0,
                    0,
                    0,
                    1,
                    0,
                    0,
                    5,
                    0,
                    family.as_ptr(),
                );
                if r.fonts[i] == 0 {
                    return None;
                }
            }
            Some(r)
        }
    }

    pub(super) fn matches(&self, w: i32, h: i32, scale: f32) -> bool {
        self.width == w && self.height == h && self.scale == scale
    }

    fn text(&self, label: &str, [x, y, w, h]: [f32; 4], font: usize, rgb: u32, align: u32) {
        let px = |v: f32| (v * self.scale).round() as i32;
        let mut rect = RECT {
            left: px(x),
            top: px(y),
            right: px(x + w),
            bottom: px(y + h),
        };
        let chars = wide(label);
        // DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS
        unsafe {
            SelectObject(self.dc, self.fonts[font]);
            SetTextColor(self.dc, colorref(rgb));
            DrawTextW(
                self.dc,
                chars.as_ptr(),
                -1,
                &mut rect,
                align | 0x04 | 0x20 | 0x800 | 0x8000,
            );
        }
    }

    pub(super) fn paint(
        &mut self,
        hdc: HDC,
        state: &MonitorState,
        shortcut_error: Option<&str>,
        dark: bool,
        popup: bool,
    ) {
        let (bg, panel, text, muted, track, border) = if dark {
            (0x1b1c1f, 0x25272c, 0xf2f4f7, 0xa6adb8, 0x3a3d44, 0x444851)
        } else {
            (0xf4f6f8, 0xffffff, 0x20252d, 0x68717d, 0xe1e5ea, 0xd5dbe2)
        };
        let w = self.width as f32 / self.scale;
        let h = self.height as f32 / self.scale;
        let button = |i: usize| {
            let bw = (w - 84.0) / 3.0;
            [28.0 + i as f32 * (bw + 14.0), h - 64.0, bw, 34.0]
        };
        {
            // Finish GDI's previous batch before accessing the DIB from Rust.
            // A 32-bit BI_RGB scanline has no padding; the DC owns this entire DIB.
            let pixels = unsafe {
                GdiFlush();
                std::slice::from_raw_parts_mut(
                    self.bits as *mut u32,
                    self.width as usize * self.height as usize,
                )
            };
            pixels.fill(bg);
            let mut c = Canvas {
                pixels,
                width: self.width as usize,
                scale: self.scale,
            };
            let (pad, r) = if popup { (0.0, 12.0) } else { (13.0, 13.0) };
            for (p, radius, color) in [(pad, r, border), (pad + 1.0, r - 1.0, panel)] {
                c.round([p, p, w - 2.0 * p, h - 2.0 * p], radius, color);
            }
            if popup {
                c.slider(16.0, 70.0, 10.0, track, state.percent);
            } else {
                c.slider(34.0, 123.0, 11.0, track, state.percent);
                for i in 0..3 {
                    c.round(button(i), 7.0, bg);
                }
            }
        }
        let percent = state
            .percent
            .map(|v| format!("{v}%"))
            .unwrap_or_else(|| "--".into());
        if popup {
            let title = if state.percent.is_none() && state.error.is_some() {
                "无法读取亮度 · 检查 DDC/CI"
            } else {
                &format!("{} · 亮度", state.name)
            };
            self.text(title, [16.0, 10.0, w - 116.0, 28.0], BODY, text, LEFT);
            self.text(&percent, [w - 92.0, 7.0, 76.0, 34.0], TITLE, ACCENT, RIGHT);
        } else {
            self.text(
                &state.name,
                [32.0, 24.0, w * 0.60, 32.0],
                TITLE,
                text,
                LEFT,
            );
            self.text(
                "主屏幕 · 硬件亮度",
                [32.0, 55.0, w * 0.64, 24.0],
                SMALL,
                muted,
                LEFT,
            );
            self.text(
                &percent,
                [w - 142.0, 24.0, 104.0, 48.0],
                LARGE,
                ACCENT,
                RIGHT,
            );
            self.text(
                state.error.as_deref().unwrap_or("拖动滑块调节亮度"),
                [34.0, 158.0, w - 68.0, 30.0],
                BODY,
                muted,
                LEFT,
            );
            if let Some(error) = shortcut_error {
                self.text(error, [34.0, 187.0, w - 68.0, 28.0], SMALL, muted, LEFT);
            }
            for (i, label) in ["重新检测", "隐藏到托盘", "退出"].iter().enumerate() {
                self.text(label, button(i), BODY, text, CENTER);
            }
        }
        unsafe {
            BitBlt(
                hdc,
                0,
                0,
                self.width,
                self.height,
                self.dc,
                0,
                0,
                0x00cc0020,
            );
        } // SRCCOPY
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dib_layout_and_coverage() {
        assert_eq!(size_of::<BitmapInfoHeader>(), 40);
        assert_eq!(blend(0xffffff, 0, 0.0), 0xffffff);
        assert_eq!(blend(0, 0xffffff, 1.0), 0xffffff);
        assert_eq!(blend(0xff0000, 0x0000ff, 0.5), 0x7f007f);
    }
    #[test]
    fn slider_endpoints_and_missing_value() {
        for s in [1.0, 1.25, 1.5, 2.0] {
            let width = (350.0_f32 * s).round() as usize;
            let mut pixels = vec![0; width * (108.0 * s) as usize];
            let mut c = Canvas {
                pixels: &mut pixels,
                width,
                scale: s,
            };
            let at = |x: f32| (70.0 * s) as usize * width + (x * s) as usize;
            for value in [None, Some(0), Some(1), Some(50), Some(100)] {
                c.pixels.fill(0);
                c.slider(16.0, 70.0, 10.0, 1, value);
                assert_eq!(c.pixels[at(18.0)], if value.is_some() { ACCENT } else { 1 });
                assert_eq!(
                    c.pixels[at(332.0)],
                    if value == Some(100) { ACCENT } else { 1 }
                );
                assert_eq!(
                    c.pixels[at(175.0)],
                    if value >= Some(50) { ACCENT } else { 1 }
                );
            }
        }
    }
}
