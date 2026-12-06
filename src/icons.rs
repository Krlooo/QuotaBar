use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateBitmap, CreateDIBSection, DIB_RGB_COLORS,
    DeleteObject, GetDC, ReleaseDC,
};
use windows::Win32::UI::WindowsAndMessaging::{CreateIconIndirect, HICON, ICONINFO};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rgba {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Rgba {
    pub const fn new(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }

    pub const fn hex(rgb: u32, a: f32) -> Self {
        Self {
            r: ((rgb >> 16) & 0xFF) as f32 / 255.0,
            g: ((rgb >> 8) & 0xFF) as f32 / 255.0,
            b: (rgb & 0xFF) as f32 / 255.0,
            a,
        }
    }

    pub fn from_hex(hex: &str, fallback: Rgba) -> Rgba {
        let h = hex.trim().trim_start_matches('#');
        if h.len() != 6 {
            return fallback;
        }
        let Ok(r) = u8::from_str_radix(&h[0..2], 16) else { return fallback };
        let Ok(g) = u8::from_str_radix(&h[2..4], 16) else { return fallback };
        let Ok(b) = u8::from_str_radix(&h[4..6], 16) else { return fallback };
        Rgba {
            r: r as f32 / 255.0,
            g: g as f32 / 255.0,
            b: b as f32 / 255.0,
            a: 1.0,
        }
    }
}

fn sd_rounded_box(px: f32, py: f32, cx: f32, cy: f32, hx: f32, hy: f32, r: f32) -> f32 {
    let qx = (px - cx).abs() - (hx - r);
    let qy = (py - cy).abs() - (hy - r);
    let outside = qx.max(0.0).hypot(qy.max(0.0));
    let inside = qx.max(qy).min(0.0);
    outside + inside - r
}

fn blend_over(dst: &mut [u8; 4], src: [u8; 3], alpha: f32) {
    let a = alpha.clamp(0.0, 1.0);
    if a <= 0.001 {
        return;
    }
    let da = dst[3] as f32 / 255.0;
    let out_a = a + da * (1.0 - a);
    if out_a <= 0.001 {
        return;
    }
    for c in 0..3 {
        let s = src[c] as f32;
        let d = dst[c] as f32;
        dst[c] = ((s * a + d * da * (1.0 - a)) / out_a).round().clamp(0.0, 255.0) as u8;
    }
    dst[3] = (out_a * 255.0).round().clamp(0.0, 255.0) as u8;
}

fn sd_diamond(px: f32, py: f32, cx: f32, cy: f32, r: f32) -> f32 {
    let dx = (px - cx).abs();
    let dy = (py - cy).abs();
    (dx + dy - r) * 0.7071
}

/// Generates a crisp 32×32 Win32 HICON for the system tray matching the QuotaBar app logo.
pub fn create_tray_hicon() -> Option<HICON> {
    const SIZE: i32 = 32;
    let mut bgra = vec![0u8; (SIZE * SIZE * 4) as usize];

    for y in 0..SIZE {
        for x in 0..SIZE {
            let px = (x as f32 + 0.5) * 2.0;
            let py = (y as f32 + 0.5) * 2.0;
            let mut col = [0u8; 4];

            let d_outer = sd_rounded_box(px, py, 32.0, 32.0, 27.5, 27.5, 14.0);
            let bg_a = (0.7 - d_outer).clamp(0.0, 1.0);
            let t = ((py - 4.0) / 56.0).clamp(0.0, 1.0);
            let bg_r = (34.0 - t * 12.0) as u8;
            let bg_g = (34.0 - t * 12.0) as u8;
            let bg_b = (44.0 - t * 14.0) as u8;
            blend_over(&mut col, [bg_r, bg_g, bg_b], bg_a);

            let rim_a = (1.2 - (d_outer + 0.8).abs()).clamp(0.0, 1.0) * (0.28 - t * 0.12);
            blend_over(&mut col, [235, 238, 248], rim_a);

            let d_dot1 = (px - 15.5).hypot(py - 23.5) - 4.2;
            blend_over(&mut col, [235, 132, 98], (0.7 - d_dot1).clamp(0.0, 1.0));
            let d_track1 = sd_rounded_box(px, py, 38.0, 23.5, 14.5, 4.0, 4.0);
            blend_over(&mut col, [54, 54, 68], (0.7 - d_track1).clamp(0.0, 1.0));
            let d_bar1 = sd_rounded_box(px, py, 35.0, 23.5, 11.5, 4.0, 4.0);
            blend_over(&mut col, [224, 122, 88], (0.7 - d_bar1).clamp(0.0, 1.0));

            let d_dot2 = sd_diamond(px, py, 15.5, 40.5, 5.2);
            blend_over(&mut col, [104, 162, 255], (0.7 - d_dot2).clamp(0.0, 1.0));
            let d_track2 = sd_rounded_box(px, py, 38.0, 40.5, 14.5, 4.0, 4.0);
            blend_over(&mut col, [54, 54, 68], (0.7 - d_track2).clamp(0.0, 1.0));
            let d_bar2 = sd_rounded_box(px, py, 32.5, 40.5, 9.0, 4.0, 4.0);
            blend_over(&mut col, [78, 140, 255], (0.7 - d_bar2).clamp(0.0, 1.0));

            let idx = ((y * SIZE + x) * 4) as usize;
            bgra[idx] = col[2];
            bgra[idx + 1] = col[1];
            bgra[idx + 2] = col[0];
            bgra[idx + 3] = col[3];
        }
    }

    unsafe {
        let screen_dc = GetDC(None);
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: SIZE,
                biHeight: -SIZE, // top-down
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
        let color_bmp = CreateDIBSection(screen_dc, &bmi, DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
        if !bits.is_null() {
            std::ptr::copy_nonoverlapping(bgra.as_ptr(), bits as *mut u8, bgra.len());
        }
        let mask_bmp = CreateBitmap(SIZE, SIZE, 1, 1, None);
        let ii = ICONINFO {
            fIcon: true.into(),
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: mask_bmp,
            hbmColor: color_bmp,
        };
        let hicon = CreateIconIndirect(&ii).ok();
        let _ = DeleteObject(color_bmp);
        let _ = DeleteObject(mask_bmp);
        ReleaseDC(None, screen_dc);
        hicon
    }
}
