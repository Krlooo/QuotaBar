use std::env;
use std::fs;
use std::path::PathBuf;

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
        dst[c] = ((s * a + d * da * (1.0 - a)) / out_a)
            .round()
            .clamp(0.0, 255.0) as u8;
    }
    dst[3] = (out_a * 255.0).round().clamp(0.0, 255.0) as u8;
}

fn sd_diamond(px: f32, py: f32, cx: f32, cy: f32, r: f32) -> f32 {
    let dx = (px - cx).abs();
    let dy = (py - cy).abs();
    (dx + dy - r) * 0.7071
}

/// Renders a BMP-inside-ICO image (32-bit BGRA bottom-up + AND mask) for the given icon size.
fn render_ico_bmp(size: u32) -> Vec<u8> {
    let w = size as usize;
    let h = size as usize;
    let mut bgra = vec![0u8; w * h * 4];
    let scale = 64.0 / size as f32;

    for y in 0..h {
        for x in 0..w {
            let px = (x as f32 + 0.5) * scale;
            let py = (y as f32 + 0.5) * scale;
            let mut col = [0u8; 4];

            // Windows 11 Fluent dark squircle with subtle vertical depth gradient
            let d_outer = sd_rounded_box(px, py, 32.0, 32.0, 27.5, 27.5, 14.0);
            let bg_a = (0.7 - d_outer).clamp(0.0, 1.0);
            let t = ((py - 4.0) / 56.0).clamp(0.0, 1.0);
            let bg_r = (34.0 - t * 12.0) as u8;
            let bg_g = (34.0 - t * 12.0) as u8;
            let bg_b = (44.0 - t * 14.0) as u8;
            blend_over(&mut col, [bg_r, bg_g, bg_b], bg_a);

            // Soft ambient coral glow top-left + blue glow bottom-right inside squircle
            let d_glow1 = ((px - 22.0).hypot(py - 23.0) / 26.0).clamp(0.0, 1.0);
            blend_over(&mut col, [217, 119, 87], (1.0 - d_glow1).powi(2) * 0.16 * bg_a);
            let d_glow2 = ((px - 42.0).hypot(py - 43.0) / 26.0).clamp(0.0, 1.0);
            blend_over(&mut col, [78, 140, 255], (1.0 - d_glow2).powi(2) * 0.18 * bg_a);

            // Crisp top-lit glass rim
            let rim_a = (1.1 - (d_outer + 0.8).abs()).clamp(0.0, 1.0) * (0.28 - t * 0.12);
            blend_over(&mut col, [235, 238, 248], rim_a);

            // Row 1 (Claude): coral spark dot + quota pill bar
            let d_dot1 = (px - 15.5).hypot(py - 23.5) - 4.2;
            blend_over(&mut col, [235, 132, 98], (0.7 - d_dot1).clamp(0.0, 1.0));
            let d_track1 = sd_rounded_box(px, py, 38.0, 23.5, 14.5, 4.0, 4.0);
            blend_over(&mut col, [54, 54, 68], (0.7 - d_track1).clamp(0.0, 1.0));
            let d_bar1 = sd_rounded_box(px, py, 35.0, 23.5, 11.5, 4.0, 4.0);
            blend_over(&mut col, [224, 122, 88], (0.7 - d_bar1).clamp(0.0, 1.0));

            // Row 2 (Gemini): electric blue 4-point diamond + quota pill bar
            let d_dot2 = sd_diamond(px, py, 15.5, 40.5, 5.2);
            blend_over(&mut col, [104, 162, 255], (0.7 - d_dot2).clamp(0.0, 1.0));
            let d_track2 = sd_rounded_box(px, py, 38.0, 40.5, 14.5, 4.0, 4.0);
            blend_over(&mut col, [54, 54, 68], (0.7 - d_track2).clamp(0.0, 1.0));
            let d_bar2 = sd_rounded_box(px, py, 32.5, 40.5, 9.0, 4.0, 4.0);
            blend_over(&mut col, [78, 140, 255], (0.7 - d_bar2).clamp(0.0, 1.0));

            // ICO BMPs are bottom-up BGRA
            let row_out = h - 1 - y;
            let idx = (row_out * w + x) * 4;
            bgra[idx] = col[2];
            bgra[idx + 1] = col[1];
            bgra[idx + 2] = col[0];
            bgra[idx + 3] = col[3];
        }
    }

    let mask_stride = ((w + 31) / 32) * 4;
    let mask = vec![0u8; mask_stride * h];

    let mut out = Vec::with_capacity(40 + bgra.len() + mask.len());
    // BITMAPINFOHEADER (40 bytes)
    out.extend_from_slice(&40u32.to_le_bytes()); // biSize
    out.extend_from_slice(&(size as i32).to_le_bytes()); // biWidth
    out.extend_from_slice(&((size * 2) as i32).to_le_bytes()); // biHeight (color + mask)
    out.extend_from_slice(&1u16.to_le_bytes()); // biPlanes
    out.extend_from_slice(&32u16.to_le_bytes()); // biBitCount
    out.extend_from_slice(&0u32.to_le_bytes()); // biCompression (BI_RGB)
    out.extend_from_slice(&((bgra.len() + mask.len()) as u32).to_le_bytes()); // biSizeImage
    out.extend_from_slice(&0i32.to_le_bytes()); // biXPelsPerMeter
    out.extend_from_slice(&0i32.to_le_bytes()); // biYPelsPerMeter
    out.extend_from_slice(&0u32.to_le_bytes()); // biClrUsed
    out.extend_from_slice(&0u32.to_le_bytes()); // biClrImportant
    out.extend_from_slice(&bgra);
    out.extend_from_slice(&mask);
    out
}

fn build_ico(sizes: &[u32]) -> Vec<u8> {
    let images: Vec<Vec<u8>> = sizes.iter().map(|&s| render_ico_bmp(s)).collect();
    let count = sizes.len() as u16;
    let mut ico = Vec::new();
    // ICONDIR (6 bytes)
    ico.extend_from_slice(&0u16.to_le_bytes()); // reserved
    ico.extend_from_slice(&1u16.to_le_bytes()); // type = ICO
    ico.extend_from_slice(&count.to_le_bytes());

    let mut offset = 6u32 + 16u32 * (sizes.len() as u32);
    for (i, &s) in sizes.iter().enumerate() {
        let dim = if s >= 256 { 0u8 } else { s as u8 };
        let len = images[i].len() as u32;
        ico.push(dim); // width
        ico.push(dim); // height
        ico.push(0); // color count
        ico.push(0); // reserved
        ico.extend_from_slice(&1u16.to_le_bytes()); // planes
        ico.extend_from_slice(&32u16.to_le_bytes()); // bpp
        ico.extend_from_slice(&len.to_le_bytes()); // bytes in res
        ico.extend_from_slice(&offset.to_le_bytes()); // image offset
        offset += len;
    }
    for img in images {
        ico.extend_from_slice(&img);
    }
    ico
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
        let ico_path = out_dir.join("quotabar.ico");
        let ico_bytes = build_ico(&[16, 32, 48, 64, 128]);
        fs::write(&ico_path, ico_bytes).expect("write quotabar.ico");

        let mut res = winresource::WindowsResource::new();
        res.set_icon(ico_path.to_str().unwrap());
        res.set("ProductName", "QuotaBar");
        res.set("FileDescription", "QuotaBar - Native Windows 11 AI Quota Monitor");
        res.compile().expect("compile windows icon resource");
    }
}
