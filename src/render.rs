use crate::icons::Rgba;
use crate::laliga::LaLigaStatus;
use crate::local_llm::{LocalLlmPhase, LocalLlmStatus};
use crate::news::NewsItem;
use crate::providers::{AppConfig, DataSource, DockPosition, NotchSize, Subscription, ThemeMode, UsageLevel};
use crate::updater::UpdateNotice;
use chrono::{DateTime, Local, Utc};
use windows::Win32::Foundation::{HWND, POINT, RECT, SIZE};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D_POINT_2F, D2D_RECT_F, D2D_SIZE_F, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_BEZIER_SEGMENT,
    D2D1_COLOR_F, D2D1_FIGURE_BEGIN_FILLED, D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_CLOSED,
    D2D1_FIGURE_END_OPEN, D2D1_GRADIENT_STOP, D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_ARC_SEGMENT, D2D1_ARC_SIZE_LARGE,
    D2D1_ARC_SIZE_SMALL, D2D1_BITMAP_OPTIONS_CANNOT_DRAW, D2D1_BITMAP_OPTIONS_TARGET,
    D2D1_BITMAP_PROPERTIES1, D2D1_CAP_STYLE_ROUND, D2D1_ELLIPSE, D2D1_EXTEND_MODE_CLAMP,
    D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_FEATURE_LEVEL_DEFAULT, D2D1_GAMMA_2_2,
    D2D1_LINE_JOIN_ROUND, D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES, D2D1_RENDER_TARGET_PROPERTIES,
    D2D1_RENDER_TARGET_TYPE_SOFTWARE, D2D1_RENDER_TARGET_USAGE_NONE, D2D1_ROUNDED_RECT,
    D2D1_STROKE_STYLE_PROPERTIES, D2D1_SWEEP_DIRECTION_CLOCKWISE,
    D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE, D2D1CreateFactory,
    ID2D1DCRenderTarget, ID2D1Device, ID2D1DeviceContext, ID2D1Factory, ID2D1Factory1,
    ID2D1RenderTarget, ID2D1SolidColorBrush, ID2D1StrokeStyle,
};
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_WARP;
use windows::Win32::Graphics::Direct3D11::{
    D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_SDK_VERSION, D3D11CreateDevice, ID3D11Device,
};
use windows::Win32::Graphics::DirectComposition::{
    DCompositionCreateDevice, IDCompositionDevice, IDCompositionTarget, IDCompositionVisual,
};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_ALPHA_MODE_PREMULTIPLIED, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_UNKNOWN,
    DXGI_SAMPLE_DESC,
};
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory2, DXGI_CREATE_FACTORY_FLAGS, DXGI_PRESENT, DXGI_SCALING_STRETCH,
    DXGI_SWAP_CHAIN_DESC1, DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL, DXGI_USAGE_RENDER_TARGET_OUTPUT,
    IDXGIDevice, IDXGIFactory2, IDXGISurface, IDXGISwapChain1,
};
use windows::core::Interface;
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL,
    DWRITE_FONT_WEIGHT_BOLD, DWRITE_FONT_WEIGHT_MEDIUM, DWRITE_FONT_WEIGHT_SEMI_BOLD,
    DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_PARAGRAPH_ALIGNMENT_NEAR,
    DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING,
    DWRITE_WORD_WRAPPING_NO_WRAP, DWRITE_WORD_WRAPPING_WRAP, DWriteCreateFactory, IDWriteFactory,
    IDWriteTextFormat,
};
use windows::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION,
    CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, ReleaseDC,
    SelectObject,
};
use windows::Win32::UI::WindowsAndMessaging::{ULW_ALPHA, UpdateLayeredWindow};
use windows::core::w;

// DXGI_FORMAT_B8G8R8A8_UNORM imported from Dxgi::Common

pub const HEALTHY: Rgba = Rgba::hex(0x28C86E, 1.0);
pub const WARNING: Rgba = Rgba::hex(0xF59E0B, 1.0);
pub const CRITICAL: Rgba = Rgba::hex(0xEF4444, 1.0);

#[derive(Clone, Copy)]
pub struct Palette {
    pub surface: Rgba,
    pub footer: Rgba,
    pub border: Rgba,
    pub divider: Rgba,
    pub track: Rgba,
    pub btn_bg: Rgba,
    pub btn_hover: Rgba,
    pub active_bg: Rgba,
    pub toggle_on: Rgba,
    pub toggle_off: Rgba,
    pub toggle_knob: Rgba,
    pub text_primary: Rgba,
    pub text_muted: Rgba,
    pub text_dim: Rgba,
}

impl Palette {
    pub fn resolve(dock: DockPosition, light_apps: bool) -> Self {
        if dock == DockPosition::TopNotch {
            return Self {
                surface: Rgba::hex(0x0B0B0E, 0.99),
                footer: Rgba::hex(0x121217, 1.0),
                border: Rgba::hex(0x22222A, 1.0),
                divider: Rgba::hex(0x1E1E24, 1.0),
                track: Rgba::hex(0x26262E, 1.0),
                btn_bg: Rgba::hex(0x1C1C22, 1.0),
                btn_hover: Rgba::hex(0x282832, 1.0),
                active_bg: Rgba::hex(0x363642, 1.0),
                toggle_on: HEALTHY,
                toggle_off: Rgba::hex(0x2E2E38, 1.0),
                toggle_knob: Rgba::hex(0xF4F4F6, 1.0),
                text_primary: Rgba::hex(0xF2F2F5, 1.0),
                text_muted: Rgba::hex(0x9A9AA6, 1.0),
                text_dim: Rgba::hex(0x6C6C78, 1.0),
            };
        }
        if light_apps {
            Self {
                surface: Rgba::new(1.0, 1.0, 1.0, 0.24),
                footer: Rgba::new(0.0, 0.0, 0.0, 0.04),
                border: Rgba::new(1.0, 1.0, 1.0, 0.78),
                divider: Rgba::new(0.0, 0.0, 0.0, 0.09),
                track: Rgba::new(0.0, 0.0, 0.0, 0.12),
                btn_bg: Rgba::new(1.0, 1.0, 1.0, 0.36),
                btn_hover: Rgba::new(1.0, 1.0, 1.0, 0.62),
                active_bg: Rgba::new(1.0, 1.0, 1.0, 0.84),
                toggle_on: Rgba::hex(0x0067C0, 0.95),
                toggle_off: Rgba::new(0.0, 0.0, 0.0, 0.18),
                toggle_knob: Rgba::hex(0xFFFFFF, 1.0),
                text_primary: Rgba::hex(0x101014, 0.98),
                text_muted: Rgba::hex(0x3A3A46, 0.94),
                text_dim: Rgba::hex(0x585866, 0.90),
            }
        } else {
            Self {
                surface: Rgba::new(0.06, 0.06, 0.09, 0.22),
                footer: Rgba::new(0.0, 0.0, 0.0, 0.14),
                border: Rgba::new(1.0, 1.0, 1.0, 0.34),
                divider: Rgba::new(1.0, 1.0, 1.0, 0.11),
                track: Rgba::new(1.0, 1.0, 1.0, 0.14),
                btn_bg: Rgba::new(1.0, 1.0, 1.0, 0.10),
                btn_hover: Rgba::new(1.0, 1.0, 1.0, 0.19),
                active_bg: Rgba::new(1.0, 1.0, 1.0, 0.24),
                toggle_on: Rgba::hex(0x5294FF, 0.96),
                toggle_off: Rgba::new(1.0, 1.0, 1.0, 0.18),
                toggle_knob: Rgba::hex(0xFFFFFF, 0.98),
                text_primary: Rgba::hex(0xFFFFFF, 0.98),
                text_muted: Rgba::hex(0xD2D2DE, 0.92),
                text_dim: Rgba::hex(0xA6A6B6, 0.84),
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BarHoverZone {
    None,
    Quotas,
    LaLiga,
    LocalLlm,
    News,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct BarLayout {
    pub w: f32,
    pub h: f32,
    pub quota_w: f32,
    pub laliga_box: Option<(f32, f32)>,
    pub local_llm_box: Option<(f32, f32)>,
    pub news_box: Option<(f32, f32)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HitAction {
    TogglePin,
    SyncNow,
    OpenSettings,
    CloseSettings,
    SettingsDone,
    ToggleAutostart,
    ToggleNews,
    ToggleLaLiga,
    ToggleLocalLlm,
    ToggleLocalLlmPower,
    SetDock(DockPosition),
    SetTheme(ThemeMode),
    SetSize(NotchSize),
    SetInterval(u64),
    ToggleSub(String),
    Login(String),
    DismissUpdate,
}

#[derive(Debug, Clone)]
pub struct HitBox {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub action: HitAction,
}

impl HitBox {
    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px <= self.x + self.w && py >= self.y && py <= self.y + self.h
    }
}

pub struct DCompBarSurface {
    _d3d: ID3D11Device,
    _d2d_device: ID2D1Device,
    dc: ID2D1DeviceContext,
    dcomp: IDCompositionDevice,
    _target: IDCompositionTarget,
    _visual: IDCompositionVisual,
    swap_chain: IDXGISwapChain1,
    px_w: u32,
    px_h: u32,
}

impl DCompBarSurface {
    pub fn new(factory: &ID2D1Factory1, hwnd: HWND, px_w: u32, px_h: u32) -> Result<Self, String> {
        unsafe {
            let mut d3d_opt: Option<ID3D11Device> = None;
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_WARP,
                None,
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                None,
                D3D11_SDK_VERSION,
                Some(&mut d3d_opt),
                None,
                None,
            )
            .map_err(|e| format!("D3D11CreateDevice WARP: {e}"))?;
            let d3d = d3d_opt.ok_or_else(|| "No D3D11 device".to_string())?;
            let dxgi_device: IDXGIDevice = d3d.cast().map_err(|e| format!("IDXGIDevice: {e}"))?;
            let d2d_device = factory
                .CreateDevice(&dxgi_device)
                .map_err(|e| format!("D2D CreateDevice: {e}"))?;
            let dc = d2d_device
                .CreateDeviceContext(windows::Win32::Graphics::Direct2D::D2D1_DEVICE_CONTEXT_OPTIONS_NONE)
                .map_err(|e| format!("CreateDeviceContext: {e}"))?;
            dc.SetAntialiasMode(D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
            dc.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);

            let dxgi_factory: IDXGIFactory2 =
                CreateDXGIFactory2(DXGI_CREATE_FACTORY_FLAGS(0))
                    .map_err(|e| format!("CreateDXGIFactory2: {e}"))?;

            let w = px_w.max(1);
            let h = px_h.max(1);
            let desc = DXGI_SWAP_CHAIN_DESC1 {
                Width: w,
                Height: h,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                Stereo: false.into(),
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: 2,
                Scaling: DXGI_SCALING_STRETCH,
                SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
                AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
                Flags: 0,
            };
            let swap_chain = dxgi_factory
                .CreateSwapChainForComposition(&dxgi_device, &desc, None)
                .map_err(|e| format!("CreateSwapChainForComposition: {e}"))?;

            let dcomp: IDCompositionDevice = DCompositionCreateDevice(&dxgi_device)
                .map_err(|e| format!("DCompositionCreateDevice: {e}"))?;
            let target = dcomp
                .CreateTargetForHwnd(hwnd, true)
                .map_err(|e| format!("CreateTargetForHwnd: {e}"))?;
            let visual = dcomp
                .CreateVisual()
                .map_err(|e| format!("CreateVisual: {e}"))?;
            visual
                .SetContent(&swap_chain)
                .map_err(|e| format!("SetContent: {e}"))?;
            target
                .SetRoot(&visual)
                .map_err(|e| format!("SetRoot: {e}"))?;
            dcomp.Commit().map_err(|e| format!("Commit: {e}"))?;

            Ok(Self {
                _d3d: d3d,
                _d2d_device: d2d_device,
                dc,
                dcomp,
                _target: target,
                _visual: visual,
                swap_chain,
                px_w: w,
                px_h: h,
            })
        }
    }

    pub fn present<F>(&mut self, px_w: u32, px_h: u32, dpi: f32, draw: F)
    where
        F: FnOnce(&ID2D1RenderTarget),
    {
        let w = px_w.max(1);
        let h = px_h.max(1);
        unsafe {
            if w != self.px_w || h != self.px_h {
                self.dc.SetTarget(None);
                if self
                    .swap_chain
                    .ResizeBuffers(0, w, h, DXGI_FORMAT_UNKNOWN, Default::default())
                    .is_ok()
                {
                    self.px_w = w;
                    self.px_h = h;
                }
            }
            let Ok(surface) = self.swap_chain.GetBuffer::<IDXGISurface>(0) else {
                return;
            };
            let bmp_props = D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: dpi,
                dpiY: dpi,
                bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
                ..Default::default()
            };
            let Ok(bitmap) = self.dc.CreateBitmapFromDxgiSurface(&surface, Some(&bmp_props)) else {
                return;
            };
            self.dc.SetTarget(&bitmap);
            self.dc.SetDpi(dpi, dpi);
            self.dc.BeginDraw();
            self.dc
                .Clear(Some(&D2D1_COLOR_F { r: 0.0, g: 0.0, b: 0.0, a: 0.0 }));
            let rt: &ID2D1RenderTarget = &self.dc;
            draw(rt);
            let _ = self.dc.EndDraw(None, None);
            self.dc.SetTarget(None);
            let _ = self.swap_chain.Present(0, DXGI_PRESENT(0));
            let _ = self.dcomp.Commit();
        }
    }
}

pub struct D2dRenderer {
    factory: ID2D1Factory1,
    rt: ID2D1DCRenderTarget,
    dwrite: IDWriteFactory,
    stroke_round: ID2D1StrokeStyle,
    fmt_compact_sm: IDWriteTextFormat,
    fmt_compact_md: IDWriteTextFormat,
    fmt_compact_lg: IDWriteTextFormat,
    fmt_name: IDWriteTextFormat,
    fmt_hero: IDWriteTextFormat,
    fmt_plan: IDWriteTextFormat,
    fmt_meta: IDWriteTextFormat,
    fmt_meta_bold: IDWriteTextFormat,
    fmt_section: IDWriteTextFormat,
    fmt_label: IDWriteTextFormat,
    fmt_news: IDWriteTextFormat,
    fmt_notes: IDWriteTextFormat,
    fmt_btn: IDWriteTextFormat,
}

fn d2d_color(c: Rgba) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r: c.r, g: c.g, b: c.b, a: c.a }
}

fn make_format(
    dw: &IDWriteFactory,
    size: f32,
    weight: windows::Win32::Graphics::DirectWrite::DWRITE_FONT_WEIGHT,
    align: windows::Win32::Graphics::DirectWrite::DWRITE_TEXT_ALIGNMENT,
) -> IDWriteTextFormat {
    unsafe {
        let fmt = dw
            .CreateTextFormat(
                w!("Segoe UI"),
                None,
                weight,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                size,
                w!("es-ES"),
            )
            .expect("CreateTextFormat");
        let _ = fmt.SetTextAlignment(align);
        let _ = fmt.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
        let _ = fmt.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
        fmt
    }
}

impl D2dRenderer {
    pub fn new() -> Result<Self, String> {
        unsafe {
            let factory: ID2D1Factory1 =
                D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)
                    .map_err(|e| format!("D2D1CreateFactory: {e}"))?;
            let props = D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: 96.0,
                dpiY: 96.0,
                usage: D2D1_RENDER_TARGET_USAGE_NONE,
                minLevel: D2D1_FEATURE_LEVEL_DEFAULT,
            };
            let rt = factory
                .CreateDCRenderTarget(&props)
                .map_err(|e| format!("CreateDCRenderTarget: {e}"))?;
            rt.SetAntialiasMode(D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
            rt.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);

            let stroke_props = D2D1_STROKE_STYLE_PROPERTIES {
                startCap: D2D1_CAP_STYLE_ROUND,
                endCap: D2D1_CAP_STYLE_ROUND,
                lineJoin: D2D1_LINE_JOIN_ROUND,
                ..Default::default()
            };
            let base_factory: &ID2D1Factory = &factory;
            let stroke_round = base_factory
                .CreateStrokeStyle(&stroke_props, None)
                .map_err(|e| format!("CreateStrokeStyle: {e}"))?;

            let dwrite: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)
                .map_err(|e| format!("DWriteCreateFactory: {e}"))?;

            let fmt_notes = make_format(&dwrite, 11.5, DWRITE_FONT_WEIGHT_MEDIUM, DWRITE_TEXT_ALIGNMENT_LEADING);
            let _ = fmt_notes.SetWordWrapping(DWRITE_WORD_WRAPPING_WRAP);
            let _ = fmt_notes.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_NEAR);

            Ok(Self {
                factory,
                rt,
                fmt_compact_sm: make_format(&dwrite, 11.5, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_LEADING),
                fmt_compact_md: make_format(&dwrite, 13.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_LEADING),
                fmt_compact_lg: make_format(&dwrite, 15.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_LEADING),
                fmt_name: make_format(&dwrite, 13.5, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_LEADING),
                fmt_hero: make_format(&dwrite, 19.5, DWRITE_FONT_WEIGHT_BOLD, DWRITE_TEXT_ALIGNMENT_TRAILING),
                fmt_plan: make_format(&dwrite, 10.5, DWRITE_FONT_WEIGHT_MEDIUM, DWRITE_TEXT_ALIGNMENT_LEADING),
                fmt_meta: make_format(&dwrite, 10.5, DWRITE_FONT_WEIGHT_MEDIUM, DWRITE_TEXT_ALIGNMENT_LEADING),
                fmt_meta_bold: make_format(&dwrite, 10.5, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_TRAILING),
                fmt_section: make_format(&dwrite, 10.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_LEADING),
                fmt_label: make_format(&dwrite, 12.0, DWRITE_FONT_WEIGHT_MEDIUM, DWRITE_TEXT_ALIGNMENT_LEADING),
                fmt_news: make_format(&dwrite, 11.5, DWRITE_FONT_WEIGHT_MEDIUM, DWRITE_TEXT_ALIGNMENT_LEADING),
                fmt_notes,
                fmt_btn: make_format(&dwrite, 10.5, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_CENTER),
                dwrite,
                stroke_round,
            })
        }
    }

    pub fn create_dcomp_bar(&self, hwnd: HWND, px_w: u32, px_h: u32) -> Result<DCompBarSurface, String> {
        DCompBarSurface::new(&self.factory, hwnd, px_w, px_h)
    }

    fn brush_on(&self, rt: &ID2D1RenderTarget, color: Rgba) -> ID2D1SolidColorBrush {
        unsafe { rt.CreateSolidColorBrush(&d2d_color(color), None).unwrap() }
    }

    fn fill_rounded_on(&self, rt: &ID2D1RenderTarget, x: f32, y: f32, w: f32, h: f32, r: f32, color: Rgba) {
        let rr = D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F { left: x, top: y, right: x + w, bottom: y + h },
            radiusX: r,
            radiusY: r,
        };
        let b = self.brush_on(rt, color);
        unsafe { rt.FillRoundedRectangle(&rr, &b) };
    }

    fn stroke_rounded_on(&self, rt: &ID2D1RenderTarget, x: f32, y: f32, w: f32, h: f32, r: f32, stroke_w: f32, color: Rgba) {
        let half = stroke_w * 0.5;
        let rr = D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F {
                left: x + half,
                top: y + half,
                right: x + w - half,
                bottom: y + h - half,
            },
            radiusX: r,
            radiusY: r,
        };
        let b = self.brush_on(rt, color);
        unsafe { rt.DrawRoundedRectangle(&rr, &b, stroke_w, None) };
    }

    fn fill_rect_on(&self, rt: &ID2D1RenderTarget, x: f32, y: f32, w: f32, h: f32, color: Rgba) {
        let rc = D2D_RECT_F { left: x, top: y, right: x + w, bottom: y + h };
        let b = self.brush_on(rt, color);
        unsafe { rt.FillRectangle(&rc, &b) };
    }

    fn draw_text_on(
        &self,
        rt: &ID2D1RenderTarget,
        s: &str,
        fmt: &IDWriteTextFormat,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        color: Rgba,
    ) {
        let wide: Vec<u16> = s.encode_utf16().collect();
        let rc = D2D_RECT_F { left: x, top: y, right: x + w, bottom: y + h };
        let b = self.brush_on(rt, color);
        unsafe {
            rt.DrawText(
                &wide,
                fmt,
                &rc,
                &b,
                windows::Win32::Graphics::Direct2D::D2D1_DRAW_TEXT_OPTIONS_CLIP,
                windows::Win32::Graphics::DirectWrite::DWRITE_MEASURING_MODE_NATURAL,
            );
        }
    }

    fn draw_provider_icon_on(&self, rt: &ID2D1RenderTarget, icon: &str, x: f32, y: f32, size: f32, color: Rgba) {
        match icon.to_ascii_lowercase().as_str() {
            "claude" | "anthropic" => {
                let s = size / 24.0;
                let p = |vx: f32, vy: f32| D2D_POINT_2F { x: x + vx * s, y: y + vy * s };
                let b = self.brush_on(rt, color);
                unsafe {
                    rt.DrawLine(p(12.0, 2.5), p(12.0, 21.5), &b, 2.2 * s, &self.stroke_round);
                    rt.DrawLine(p(2.5, 12.0), p(21.5, 12.0), &b, 2.2 * s, &self.stroke_round);
                    rt.DrawLine(p(5.3, 5.3), p(18.7, 18.7), &b, 2.1 * s, &self.stroke_round);
                    rt.DrawLine(p(18.7, 5.3), p(5.3, 18.7), &b, 2.1 * s, &self.stroke_round);
                    let ell = D2D1_ELLIPSE { point: p(12.0, 12.0), radiusX: 2.6 * s, radiusY: 2.6 * s };
                    rt.FillEllipse(&ell, &b);
                }
            }
            "gemini" | "google" => {
                let s = size / 24.0;
                let p = |vx: f32, vy: f32| D2D_POINT_2F { x: x + vx * s, y: y + vy * s };
                let draw_star = |outer: f32, ctrl: f32, col: Rgba| unsafe {
                    let Ok(geo) = self.factory.CreatePathGeometry() else { return };
                    let Ok(sink) = geo.Open() else { return };
                    sink.BeginFigure(p(12.0, 12.0 - outer), D2D1_FIGURE_BEGIN_FILLED);
                    sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                        point1: p(12.0 + ctrl, 12.0 - outer * 0.43),
                        point2: p(12.0 + outer * 0.43, 12.0 - ctrl),
                        point3: p(12.0 + outer, 12.0),
                    });
                    sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                        point1: p(12.0 + outer * 0.43, 12.0 + ctrl),
                        point2: p(12.0 + ctrl, 12.0 + outer * 0.43),
                        point3: p(12.0, 12.0 + outer),
                    });
                    sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                        point1: p(12.0 - ctrl, 12.0 + outer * 0.43),
                        point2: p(12.0 - outer * 0.43, 12.0 + ctrl),
                        point3: p(12.0 - outer, 12.0),
                    });
                    sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                        point1: p(12.0 - outer * 0.43, 12.0 - ctrl),
                        point2: p(12.0 - ctrl, 12.0 - outer * 0.43),
                        point3: p(12.0, 12.0 - outer),
                    });
                    sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                    let _ = sink.Close();
                    let b = self.brush_on(rt, col);
                    rt.FillGeometry(&geo, &b, None);
                };
                draw_star(10.2, 1.0, color);
                let hi = Rgba::new(
                    (color.r + 0.22).min(1.0),
                    (color.g + 0.18).min(1.0),
                    (color.b + 0.10).min(1.0),
                    0.90,
                );
                draw_star(5.2, 0.5, hi);
            }
            "codex" | "openai" | "chatgpt" => {
                // ChatGPT / OpenAI 6-petal interlocking blossom around central hexagon
                let s = size / 24.0;
                let cx = x + 12.0 * s;
                let cy = y + 12.0 * s;
                let b = self.brush_on(rt, color);

                let a = 2.35 * s; // inner hexagon apothem
                let v_y = a / 3.0f32.sqrt(); // inner hex half-edge
                let h = 4.95 * s; // straight bar height above center
                let r = 3.75 * s; // petal arc radius
                let c_x = r - a;
                let c_y = -h;

                // Next lobe's arc center (+60 deg CW) and exact outer circle intersection M
                let cos60 = 0.5f32;
                let sin60 = 3.0f32.sqrt() * 0.5;
                let c2_x = c_x * cos60 - c_y * sin60;
                let c2_y = c_x * sin60 + c_y * cos60;
                let mid_x = (c_x + c2_x) * 0.5;
                let mid_y = (c_y + c2_y) * 0.5;
                let d_half = (c_x * c_x + c_y * c_y).sqrt() * 0.5;
                let out_len = (r * r - d_half * d_half).max(0.0).sqrt();
                let mid_len = (mid_x * mid_x + mid_y * mid_y).sqrt().max(0.001);
                let m_x = mid_x + (mid_x / mid_len) * out_len;
                let m_y = mid_y + (mid_y / mid_len) * out_len;

                // Sweep from left (180 deg) clockwise through top (-90 deg) to M
                let ang_m = (m_y - c_y).atan2(m_x - c_x);
                let arc_size = if ang_m >= 0.0 {
                    D2D1_ARC_SIZE_LARGE
                } else {
                    D2D1_ARC_SIZE_SMALL
                };

                let rot = |lx: f32, ly: f32, ca: f32, sa: f32| D2D_POINT_2F {
                    x: cx + lx * ca - ly * sa,
                    y: cy + lx * sa + ly * ca,
                };

                unsafe {
                    let Ok(geo) = self.factory.CreatePathGeometry() else { return };
                    let Ok(sink) = geo.Open() else { return };
                    for i in 0..6 {
                        let theta = (i as f32) * std::f32::consts::FRAC_PI_3;
                        let (sa, ca) = theta.sin_cos();
                        let p0 = rot(-a, v_y, ca, sa);
                        let p1 = rot(-a, -h, ca, sa);
                        let p2 = rot(m_x, m_y, ca, sa);
                        sink.BeginFigure(p0, D2D1_FIGURE_BEGIN_HOLLOW);
                        sink.AddLine(p1);
                        sink.AddArc(&D2D1_ARC_SEGMENT {
                            point: p2,
                            size: D2D_SIZE_F { width: r, height: r },
                            rotationAngle: 0.0,
                            sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
                            arcSize: arc_size,
                        });
                        sink.EndFigure(D2D1_FIGURE_END_OPEN);
                    }
                    let _ = sink.Close();
                    rt.DrawGeometry(&geo, &b, 1.75 * s, &self.stroke_round);
                }
            }
            _ => {
                let s = size / 24.0;
                let p = |vx: f32, vy: f32| D2D_POINT_2F { x: x + vx * s, y: y + vy * s };
                let b = self.brush_on(rt, color);
                unsafe {
                    let ell = D2D1_ELLIPSE { point: p(12.0, 12.0), radiusX: 7.5 * s, radiusY: 7.5 * s };
                    rt.DrawEllipse(&ell, &b, 2.0 * s, None);
                }
            }
        }
    }

    fn brush(&self, color: Rgba) -> ID2D1SolidColorBrush {
        self.brush_on(&self.rt, color)
    }

    fn fill_rounded(&self, x: f32, y: f32, w: f32, h: f32, r: f32, color: Rgba) {
        let rr = D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F { left: x, top: y, right: x + w, bottom: y + h },
            radiusX: r,
            radiusY: r,
        };
        let b = self.brush(color);
        unsafe { self.rt.FillRoundedRectangle(&rr, &b) };
    }

    fn stroke_rounded(&self, x: f32, y: f32, w: f32, h: f32, r: f32, stroke_w: f32, color: Rgba) {
        let half = stroke_w * 0.5;
        let rr = D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F {
                left: x + half,
                top: y + half,
                right: x + w - half,
                bottom: y + h - half,
            },
            radiusX: r,
            radiusY: r,
        };
        let b = self.brush(color);
        unsafe { self.rt.DrawRoundedRectangle(&rr, &b, stroke_w, None) };
    }

    fn fill_rect(&self, x: f32, y: f32, w: f32, h: f32, color: Rgba) {
        let rc = D2D_RECT_F { left: x, top: y, right: x + w, bottom: y + h };
        let b = self.brush(color);
        unsafe { self.rt.FillRectangle(&rc, &b) };
    }

    fn draw_text(
        &self,
        s: &str,
        fmt: &IDWriteTextFormat,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        color: Rgba,
    ) {
        let wide: Vec<u16> = s.encode_utf16().collect();
        let rc = D2D_RECT_F { left: x, top: y, right: x + w, bottom: y + h };
        let b = self.brush(color);
        unsafe {
            self.rt.DrawText(
                &wide,
                fmt,
                &rc,
                &b,
                windows::Win32::Graphics::Direct2D::D2D1_DRAW_TEXT_OPTIONS_CLIP,
                windows::Win32::Graphics::DirectWrite::DWRITE_MEASURING_MODE_NATURAL,
            );
        }
    }

    fn measure_text_width(&self, s: &str, fmt: &IDWriteTextFormat) -> f32 {
        let wide: Vec<u16> = s.encode_utf16().collect();
        unsafe {
            if let Ok(layout) = self.dwrite.CreateTextLayout(&wide, fmt, 400.0, 40.0) {
                let mut metrics = Default::default();
                if layout.GetMetrics(&mut metrics).is_ok() {
                    return metrics.widthIncludingTrailingWhitespace.ceil();
                }
            }
        }
        (s.len() as f32) * 7.5
    }

    fn draw_provider_icon(&self, icon: &str, x: f32, y: f32, size: f32, color: Rgba) {
        match icon.to_ascii_lowercase().as_str() {
            "claude" | "anthropic" => self.draw_claude_icon(x, y, size, color),
            "gemini" | "google" => self.draw_gemini_icon(x, y, size, color),
            _ => self.draw_generic_icon(x, y, size, color),
        }
    }

    fn draw_claude_icon(&self, x: f32, y: f32, size: f32, color: Rgba) {
        let s = size / 24.0;
        let p = |vx: f32, vy: f32| D2D_POINT_2F { x: x + vx * s, y: y + vy * s };
        let b = self.brush(color);
        unsafe {
            self.rt.DrawLine(p(12.0, 2.5), p(12.0, 21.5), &b, 2.2 * s, &self.stroke_round);
            self.rt.DrawLine(p(2.5, 12.0), p(21.5, 12.0), &b, 2.2 * s, &self.stroke_round);
            self.rt.DrawLine(p(5.3, 5.3), p(18.7, 18.7), &b, 2.1 * s, &self.stroke_round);
            self.rt.DrawLine(p(18.7, 5.3), p(5.3, 18.7), &b, 2.1 * s, &self.stroke_round);
            let ell = D2D1_ELLIPSE { point: p(12.0, 12.0), radiusX: 2.6 * s, radiusY: 2.6 * s };
            self.rt.FillEllipse(&ell, &b);
        }
    }

    fn draw_gemini_icon(&self, x: f32, y: f32, size: f32, color: Rgba) {
        let s = size / 24.0;
        let p = |vx: f32, vy: f32| D2D_POINT_2F { x: x + vx * s, y: y + vy * s };
        let draw_star = |outer: f32, ctrl: f32, col: Rgba| unsafe {
            let Ok(geo) = self.factory.CreatePathGeometry() else { return };
            let Ok(sink) = geo.Open() else { return };
            sink.BeginFigure(p(12.0, 12.0 - outer), D2D1_FIGURE_BEGIN_FILLED);
            sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                point1: p(12.0 + ctrl, 12.0 - outer * 0.43),
                point2: p(12.0 + outer * 0.43, 12.0 - ctrl),
                point3: p(12.0 + outer, 12.0),
            });
            sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                point1: p(12.0 + outer * 0.43, 12.0 + ctrl),
                point2: p(12.0 + ctrl, 12.0 + outer * 0.43),
                point3: p(12.0, 12.0 + outer),
            });
            sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                point1: p(12.0 - ctrl, 12.0 + outer * 0.43),
                point2: p(12.0 - outer * 0.43, 12.0 + ctrl),
                point3: p(12.0 - outer, 12.0),
            });
            sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                point1: p(12.0 - outer * 0.43, 12.0 - ctrl),
                point2: p(12.0 - ctrl, 12.0 - outer * 0.43),
                point3: p(12.0, 12.0 - outer),
            });
            sink.EndFigure(D2D1_FIGURE_END_CLOSED);
            let _ = sink.Close();
            let b = self.brush(col);
            self.rt.FillGeometry(&geo, &b, None);
        };
        draw_star(10.2, 1.0, color);
        let hi = Rgba::new(
            (color.r + 0.22).min(1.0),
            (color.g + 0.18).min(1.0),
            (color.b + 0.10).min(1.0),
            0.90,
        );
        draw_star(5.2, 0.5, hi);
    }

    fn draw_generic_icon(&self, x: f32, y: f32, size: f32, color: Rgba) {
        let s = size / 24.0;
        let p = |vx: f32, vy: f32| D2D_POINT_2F { x: x + vx * s, y: y + vy * s };
        let b = self.brush(color);
        unsafe {
            let ell = D2D1_ELLIPSE { point: p(12.0, 12.0), radiusX: 7.5 * s, radiusY: 7.5 * s };
            self.rt.DrawEllipse(&ell, &b, 2.0 * s, None);
        }
    }

    fn draw_shield_icon_on(&self, rt: &ID2D1RenderTarget, x: f32, y: f32, size: f32, color: Rgba, filled: bool) {
        let s = size / 16.0;
        let p = |vx: f32, vy: f32| D2D_POINT_2F { x: x + vx * s, y: y + vy * s };
        let b = self.brush_on(rt, color);
        unsafe {
            if let Ok(geo) = self.factory.CreatePathGeometry() {
                if let Ok(sink) = geo.Open() {
                    sink.BeginFigure(
                        p(8.0, 2.0),
                        if filled { D2D1_FIGURE_BEGIN_FILLED } else { D2D1_FIGURE_BEGIN_HOLLOW },
                    );
                    sink.AddLine(p(13.2, 4.2));
                    sink.AddLine(p(13.2, 8.2));
                    sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                        point1: p(13.2, 11.4),
                        point2: p(10.8, 13.4),
                        point3: p(8.0, 14.3),
                    });
                    sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                        point1: p(5.2, 13.4),
                        point2: p(2.8, 11.4),
                        point3: p(2.8, 8.2),
                    });
                    sink.AddLine(p(2.8, 4.2));
                    sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                    let _ = sink.Close();
                    if filled {
                        rt.FillGeometry(&geo, &b, None);
                    } else {
                        rt.DrawGeometry(&geo, &b, 1.45 * s, &self.stroke_round);
                    }
                }
            }
        }
    }

    fn draw_pin_icon_on(&self, rt: &ID2D1RenderTarget, x: f32, y: f32, size: f32, color: Rgba) {
        let s = size / 16.0;
        let p = |vx: f32, vy: f32| D2D_POINT_2F { x: x + vx * s, y: y + vy * s };
        let b = self.brush_on(rt, color);
        unsafe {
            if let Ok(geo) = self.factory.CreatePathGeometry() {
                if let Ok(sink) = geo.Open() {
                    sink.BeginFigure(p(9.8, 3.2), D2D1_FIGURE_BEGIN_HOLLOW);
                    sink.AddLine(p(12.8, 6.2));
                    sink.AddLine(p(10.6, 8.4));
                    sink.AddLine(p(11.4, 10.4));
                    sink.AddLine(p(5.6, 4.6));
                    sink.AddLine(p(7.6, 5.4));
                    sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                    let _ = sink.Close();
                    rt.DrawGeometry(&geo, &b, 1.35 * s, &self.stroke_round);
                }
            }
            rt.DrawLine(p(8.2, 7.8), p(3.5, 12.5), &b, 1.45 * s, &self.stroke_round);
        }
    }

    fn draw_refresh_icon_on(&self, rt: &ID2D1RenderTarget, x: f32, y: f32, size: f32, color: Rgba) {
        let s = size / 16.0;
        let p = |vx: f32, vy: f32| D2D_POINT_2F { x: x + vx * s, y: y + vy * s };
        let b = self.brush_on(rt, color);
        unsafe {
            if let Ok(geo) = self.factory.CreatePathGeometry() {
                if let Ok(sink) = geo.Open() {
                    let r = 4.8 * s;
                    let cx = x + 8.0 * s;
                    let cy = y + 8.0 * s;
                    let steps = 20;
                    for i in 0..=steps {
                        let ang = (i as f32 / steps as f32) * 1.68 * std::f32::consts::PI + 0.15;
                        let pt = D2D_POINT_2F { x: cx + r * ang.cos(), y: cy + r * ang.sin() };
                        if i == 0 {
                            sink.BeginFigure(pt, D2D1_FIGURE_BEGIN_HOLLOW);
                        } else {
                            sink.AddLine(pt);
                        }
                    }
                    sink.EndFigure(D2D1_FIGURE_END_OPEN);
                    let _ = sink.Close();
                    rt.DrawGeometry(&geo, &b, 1.45 * s, &self.stroke_round);
                }
            }
            rt.DrawLine(p(12.2, 2.6), p(12.2, 5.2), &b, 1.45 * s, &self.stroke_round);
            rt.DrawLine(p(12.2, 5.2), p(9.5, 5.2), &b, 1.45 * s, &self.stroke_round);
        }
    }

    fn draw_settings_icon_on(&self, rt: &ID2D1RenderTarget, x: f32, y: f32, size: f32, color: Rgba) {
        let s = size / 16.0;
        let p = |vx: f32, vy: f32| D2D_POINT_2F { x: x + vx * s, y: y + vy * s };
        let b = self.brush_on(rt, color);
        unsafe {
            let ell = D2D1_ELLIPSE { point: p(8.0, 8.0), radiusX: 2.7 * s, radiusY: 2.7 * s };
            rt.DrawEllipse(&ell, &b, 1.4 * s, None);
            for (a, c) in [
                ((8.0, 2.1), (8.0, 3.7)),
                ((8.0, 12.3), (8.0, 13.9)),
                ((2.1, 8.0), (3.7, 8.0)),
                ((12.3, 8.0), (13.9, 8.0)),
                ((3.8, 3.8), (5.0, 5.0)),
                ((11.0, 11.0), (12.2, 12.2)),
                ((12.2, 3.8), (11.0, 5.0)),
                ((5.0, 11.0), (3.8, 12.2)),
            ] {
                rt.DrawLine(p(a.0, a.1), p(c.0, c.1), &b, 1.4 * s, &self.stroke_round);
            }
        }
    }

    fn draw_back_icon_on(&self, rt: &ID2D1RenderTarget, x: f32, y: f32, size: f32, color: Rgba) {
        let s = size / 16.0;
        let p = |vx: f32, vy: f32| D2D_POINT_2F { x: x + vx * s, y: y + vy * s };
        let b = self.brush_on(rt, color);
        unsafe {
            rt.DrawLine(p(12.5, 8.0), p(4.0, 8.0), &b, 1.5 * s, &self.stroke_round);
            rt.DrawLine(p(7.5, 4.2), p(3.8, 8.0), &b, 1.5 * s, &self.stroke_round);
            rt.DrawLine(p(3.8, 8.0), p(7.5, 11.8), &b, 1.5 * s, &self.stroke_round);
        }
    }

    /// Presents a transparent premultiplied BGRA surface via UpdateLayeredWindow.
    pub fn present_layered<F>(
        &self,
        hwnd: HWND,
        win_x: i32,
        win_y: i32,
        logical_w: f32,
        logical_h: f32,
        dpi: f32,
        draw: F,
    ) where
        F: FnOnce(&Self, f32, f32),
    {
        let scale = (dpi / 96.0).max(1.0);
        let px_w = (logical_w * scale).round().max(1.0) as i32;
        let px_h = (logical_h * scale).round().max(1.0) as i32;

        unsafe {
            let screen_dc = GetDC(None);
            let mem_dc = CreateCompatibleDC(screen_dc);
            let bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: px_w,
                    biHeight: -px_h,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
            let Ok(hbmp) = CreateDIBSection(screen_dc, &bmi, DIB_RGB_COLORS, &mut bits, None, 0)
            else {
                let _ = DeleteDC(mem_dc);
                ReleaseDC(None, screen_dc);
                return;
            };
            let old = SelectObject(mem_dc, hbmp);

            let bind_rc = RECT { left: 0, top: 0, right: px_w, bottom: px_h };
            if self.rt.BindDC(mem_dc, &bind_rc).is_ok() {
                self.rt.SetDpi(dpi, dpi);
                self.rt.BeginDraw();
                self.rt.Clear(Some(&D2D1_COLOR_F { r: 0.0, g: 0.0, b: 0.0, a: 0.0 }));
                draw(self, logical_w, logical_h);
                let _ = self.rt.EndDraw(None, None);
            }

            let pt_dst = POINT { x: win_x, y: win_y };
            let size = SIZE { cx: px_w, cy: px_h };
            let pt_src = POINT { x: 0, y: 0 };
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            let _ = UpdateLayeredWindow(
                hwnd,
                screen_dc,
                Some(&pt_dst),
                Some(&size),
                mem_dc,
                Some(&pt_src),
                windows::Win32::Foundation::COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            );

            SelectObject(mem_dc, old);
            let _ = DeleteObject(hbmp);
            let _ = DeleteDC(mem_dc);
            ReleaseDC(None, screen_dc);
        }
    }

    fn truncate_to_width(&self, s: &str, fmt: &IDWriteTextFormat, max_w: f32) -> String {
        if self.measure_text_width(s, fmt) <= max_w {
            return s.to_string();
        }
        let chars: Vec<char> = s.chars().collect();
        let mut lo = 0usize;
        let mut hi = chars.len();
        while lo < hi {
            let mid = (lo + hi + 1) / 2;
            let cand: String = chars[..mid].iter().collect::<String>() + "…";
            if self.measure_text_width(&cand, fmt) <= max_w {
                lo = mid;
            } else {
                hi = mid - 1;
            }
        }
        if lo == 0 {
            "…".into()
        } else {
            let mut prefix: String = chars[..lo].iter().collect();
            while prefix.ends_with(' ') {
                prefix.pop();
            }
            prefix.push('…');
            prefix
        }
    }

    fn draw_power_icon_on(
        &self,
        rt: &ID2D1RenderTarget,
        x: f32,
        y: f32,
        size: f32,
        color: Rgba,
    ) {
        let cx = x + size * 0.5;
        let cy = y + size * 0.53;
        let r = size * 0.34;
        let stroke_w = (size * 0.13).max(1.3);
        let d2d_col = D2D1_COLOR_F {
            r: color.r,
            g: color.g,
            b: color.b,
            a: color.a,
        };
        let Ok(br) = (unsafe { rt.CreateSolidColorBrush(&d2d_col, None) }) else {
            return;
        };
        // Open arc (from ~-50 deg to ~230 deg, gap at top)
        if let Ok(geom) = unsafe { self.factory.CreatePathGeometry() } {
            if let Ok(sink) = unsafe { geom.Open() } {
                let steps = 18;
                let a0 = -std::f32::consts::FRAC_PI_2 + 0.58;
                let a1 = 1.5 * std::f32::consts::PI - 0.58;
                unsafe {
                    let sx = cx + r * a0.cos();
                    let sy = cy + r * a0.sin();
                    sink.BeginFigure(D2D_POINT_2F { x: sx, y: sy }, D2D1_FIGURE_BEGIN_HOLLOW);
                    for i in 1..=steps {
                        let t = i as f32 / steps as f32;
                        let a = a0 + (a1 - a0) * t;
                        sink.AddLine(D2D_POINT_2F {
                            x: cx + r * a.cos(),
                            y: cy + r * a.sin(),
                        });
                    }
                    sink.EndFigure(D2D1_FIGURE_END_OPEN);
                    let _ = sink.Close();
                    rt.DrawGeometry(&geom, &br, stroke_w, &self.stroke_round);
                }
            }
        }
        // Top vertical power stem
        unsafe {
            rt.DrawLine(
                D2D_POINT_2F { x: cx, y: y + size * 0.14 },
                D2D_POINT_2F { x: cx, y: cy - size * 0.04 },
                &br,
                stroke_w,
                &self.stroke_round,
            );
        }
    }

    fn draw_chip_icon_on(
        &self,
        rt: &ID2D1RenderTarget,
        x: f32,
        y: f32,
        size: f32,
        color: Rgba,
        filled: bool,
    ) {
        let m = size * 0.20;
        let bx = x + m;
        let by = y + m;
        let bw = size - m * 2.0;
        let bh = size - m * 2.0;
        let r = size * 0.14;
        if filled {
            self.fill_rounded_on(rt, bx, by, bw, bh, r, Rgba::new(color.r, color.g, color.b, 0.22));
        }
        self.stroke_rounded_on(rt, bx, by, bw, bh, r, 1.35, color);
        let im = size * 0.36;
        self.fill_rounded_on(rt, x + im, y + im, size - im * 2.0, size - im * 2.0, 1.5, color);
        // Side pins (top, bottom, left, right)
        let pin = size * 0.16;
        for frac in [0.35f32, 0.65f32] {
            let px = x + size * frac;
            let py = y + size * frac;
            self.fill_rect_on(rt, px - 0.6, y, 1.2, pin, color);
            self.fill_rect_on(rt, px - 0.6, y + size - pin, 1.2, pin, color);
            self.fill_rect_on(rt, x, py - 0.6, pin, 1.2, color);
            self.fill_rect_on(rt, x + size - pin, py - 0.6, pin, 1.2, color);
        }
    }

    fn format_k_tokens(n: u64) -> String {
        if n >= 1_000_000 {
            format!("{:.1}M", n as f64 / 1_000_000.0)
        } else if n >= 10_000 {
            format!("{:.0}K", n as f64 / 1_000.0)
        } else if n >= 1_000 {
            format!("{:.1}K", n as f64 / 1_000.0)
        } else {
            format!("{n}")
        }
    }

    fn laliga_label(st: &LaLigaStatus) -> &'static str {
        if !st.checked {
            "..."
        } else if st.blocked {
            if st.warp_connected { "WARP ✓" } else { "Bloqueo" }
        } else if st.warp_connected {
            "WARP"
        } else {
            "Libre"
        }
    }

    pub fn measure_bar_layout(
        &self,
        config: &AppConfig,
        laliga: &LaLigaStatus,
        local_llm: &LocalLlmStatus,
        news: Option<&NewsItem>,
    ) -> BarLayout {
        let (fmt, icon_sz, item_gap, row_gap, pad_x, h) = match config.notch_size {
            NotchSize::Small => (&self.fmt_compact_sm, 12.0, 5.0, 10.0, 10.0, 32.0),
            NotchSize::Medium => (&self.fmt_compact_md, 14.0, 6.0, 12.0, 11.0, 36.0),
            NotchSize::Large => (&self.fmt_compact_lg, 16.0, 7.0, 14.0, 12.0, 40.0),
        };
        let mut quota_w = pad_x * 2.0;
        let enabled: Vec<&Subscription> =
            config.subscriptions.iter().filter(|s| s.enabled).collect();
        for (i, sub) in enabled.iter().enumerate() {
            if i > 0 {
                quota_w += row_gap + 1.0 + row_gap;
            }
            let lbl = if sub.has_live_data() {
                format!("{}%", sub.remaining_pct())
            } else {
                "--".into()
            };
            quota_w += icon_sz + item_gap + self.measure_text_width(&lbl, fmt);
        }
        quota_w = quota_w.ceil().max(80.0);

        let mut cursor_x = quota_w;
        let mut local_llm_box = None;
        if config.dock_position == DockPosition::Taskbar && config.show_local_llm && local_llm.is_visible() {
            let mx = cursor_x + 8.0;
            let lbl = match local_llm.phase {
                LocalLlmPhase::Starting => "Cargando...".to_string(),
                LocalLlmPhase::Stopping => "Apagando...".to_string(),
                _ => local_llm.bar_label(),
            };
            let tw = self.measure_text_width(&lbl, &self.fmt_news).min(190.0);
            let mw = (9.0 + icon_sz + 5.0 + tw + 9.0).ceil();
            local_llm_box = Some((mx, mw));
            cursor_x = mx + mw;
        }

        let mut news_box = None;
        if config.dock_position == DockPosition::Taskbar && config.show_news {
            if let Some(item) = news {
                let news_x = cursor_x + 8.0;
                let age_w = self.measure_text_width(&item.age_short, &self.fmt_meta);
                let max_title_w = 210.0;
                let title_w = self
                    .measure_text_width(&item.title, &self.fmt_news)
                    .min(max_title_w);
                let news_w = (10.0 + title_w + 8.0 + age_w + 10.0).ceil();
                news_box = Some((news_x, news_w));
                cursor_x = news_x + news_w;
            }
        }

        let mut laliga_box = None;
        if config.dock_position == DockPosition::Taskbar && config.show_laliga {
            let lx = cursor_x + 8.0;
            let lbl = Self::laliga_label(laliga);
            let tw = self.measure_text_width(lbl, &self.fmt_news);
            let lw = (9.0 + icon_sz + 5.0 + tw + 9.0).ceil();
            laliga_box = Some((lx, lw));
            cursor_x = lx + lw;
        }

        BarLayout {
            w: cursor_x,
            h,
            quota_w,
            laliga_box,
            local_llm_box,
            news_box,
        }
    }

    pub fn draw_bar_pill(
        &self,
        config: &AppConfig,
        laliga: &LaLigaStatus,
        local_llm: &LocalLlmStatus,
        news: Option<&NewsItem>,
        light_bar: bool,
        hover_zone: BarHoverZone,
        anim_phase: f32,
        w: f32,
        h: f32,
    ) {
        self.draw_bar_pill_on(&self.rt, config, laliga, local_llm, news, light_bar, hover_zone, anim_phase, w, h);
    }

    pub fn draw_bar_pill_on(
        &self,
        rt: &ID2D1RenderTarget,
        config: &AppConfig,
        laliga: &LaLigaStatus,
        local_llm: &LocalLlmStatus,
        news: Option<&NewsItem>,
        light_bar: bool,
        hover_zone: BarHoverZone,
        anim_phase: f32,
        w: f32,
        h: f32,
    ) {
        let is_notch = config.dock_position == DockPosition::TopNotch;
        let (fmt, icon_sz, item_gap, row_gap, div_h, pad_x) = match config.notch_size {
            NotchSize::Small => (&self.fmt_compact_sm, 12.0, 5.0, 10.0, 10.0, 10.0),
            NotchSize::Medium => (&self.fmt_compact_md, 14.0, 6.0, 12.0, 12.0, 11.0),
            NotchSize::Large => (&self.fmt_compact_lg, 16.0, 7.0, 14.0, 14.0, 12.0),
        };
        let layout = self.measure_bar_layout(config, laliga, local_llm, news);
        let quota_w = layout.quota_w;
        let laliga_box = layout.laliga_box;
        let local_llm_box = layout.local_llm_box;
        let news_box = layout.news_box;

        let hover_bg = if light_bar {
            Rgba::new(0.0, 0.0, 0.0, 0.06)
        } else {
            Rgba::new(1.0, 1.0, 1.0, 0.07)
        };

        if is_notch {
            self.fill_rounded_on(rt, 0.0, 0.0, w, h, 14.0, Rgba::hex(0x0B0B0E, 0.99));
            self.stroke_rounded_on(rt, 0.0, 0.0, w, h, 14.0, 1.0, Rgba::hex(0x22222A, 1.0));
        } else {
            self.fill_rounded_on(
                rt,
                0.0,
                0.0,
                quota_w,
                h,
                6.0,
                if hover_zone == BarHoverZone::Quotas {
                    hover_bg
                } else {
                    Rgba::new(0.0, 0.0, 0.0, 0.005)
                },
            );
        }

        let fg_base = if is_notch || !light_bar {
            Rgba::hex(0xEBEBF0, 0.95)
        } else {
            Rgba::hex(0x18181E, 0.94)
        };
        let div_col = if is_notch {
            Rgba::hex(0x2A2A34, 1.0)
        } else if light_bar {
            Rgba::new(0.0, 0.0, 0.0, 0.14)
        } else {
            Rgba::new(1.0, 1.0, 1.0, 0.14)
        };

        let mut cx = pad_x;
        let enabled: Vec<&Subscription> =
            config.subscriptions.iter().filter(|s| s.enabled).collect();
        for (i, sub) in enabled.iter().enumerate() {
            if i > 0 {
                cx += row_gap;
                self.fill_rect_on(rt, cx, (h - div_h) * 0.5, 1.0, div_h, div_col);
                cx += 1.0 + row_gap;
            }
            let accent = Rgba::from_hex(&sub.accent_hex, fg_base);
            self.draw_provider_icon_on(rt, &sub.icon, cx, (h - icon_sz) * 0.5, icon_sz, accent);
            cx += icon_sz + item_gap;

            let lbl = if sub.has_live_data() {
                format!("{}%", sub.remaining_pct())
            } else {
                "--".into()
            };
            let fg = if !sub.has_live_data() {
                Rgba::hex(0x888894, 1.0)
            } else {
                match sub.status_level() {
                    UsageLevel::Healthy => fg_base,
                    UsageLevel::Warning => WARNING,
                    UsageLevel::Critical => CRITICAL,
                }
            };
            let tw = self.measure_text_width(&lbl, fmt);
            self.draw_text_on(rt, &lbl, fmt, cx, 0.0, tw + 4.0, h, fg);
            cx += tw;
        }

        // LaLiga block detector + 1-click Cloudflare WARP pill
        if let Some((lx, lw)) = laliga_box {
            self.fill_rect_on(rt, lx - 4.0, (h - div_h) * 0.5, 1.0, div_h, div_col);
            self.fill_rounded_on(
                rt,
                lx,
                0.0,
                lw,
                h,
                6.0,
                if hover_zone == BarHoverZone::LaLiga {
                    hover_bg
                } else {
                    Rgba::new(0.0, 0.0, 0.0, 0.005)
                },
            );
            let (shield_col, txt_col, filled) = if !laliga.checked {
                (Rgba::hex(0x888894, 0.8), Rgba::hex(0x888894, 0.8), false)
            } else if laliga.blocked {
                if laliga.warp_connected {
                    (Rgba::hex(0xF6821F, 1.0), fg_base, true)
                } else {
                    (CRITICAL, WARNING, true)
                }
            } else if laliga.warp_connected {
                (Rgba::hex(0xF6821F, 0.9), fg_base, false)
            } else {
                let muted = if light_bar {
                    Rgba::hex(0x464652, 0.88)
                } else {
                    Rgba::hex(0xB4B4C2, 0.84)
                };
                (HEALTHY, muted, false)
            };
            self.draw_shield_icon_on(rt, lx + 9.0, (h - icon_sz) * 0.5, icon_sz, shield_col, filled);
            let lbl = Self::laliga_label(laliga);
            let tw = self.measure_text_width(lbl, &self.fmt_news);
            self.draw_text_on(rt, lbl, &self.fmt_news, lx + 9.0 + icon_sz + 5.0, 0.0, tw + 4.0, h, txt_col);
        }

        // Local LLM live throughput + power pill
        if let Some((mx, mw)) = local_llm_box {
            let pulse = 0.5 + 0.5 * (anim_phase * 4.2).sin();
            self.fill_rect_on(rt, mx - 4.0, (h - div_h) * 0.5, 1.0, div_h, div_col);
            let pill_bg = if hover_zone == BarHoverZone::LocalLlm {
                if local_llm.phase == LocalLlmPhase::Offline {
                    Rgba::new(HEALTHY.r, HEALTHY.g, HEALTHY.b, 0.16)
                } else {
                    hover_bg
                }
            } else if local_llm.phase == LocalLlmPhase::Starting {
                Rgba::new(0.22, 0.74, 0.97, 0.08 + 0.10 * pulse)
            } else if local_llm.phase == LocalLlmPhase::Stopping {
                Rgba::new(CRITICAL.r, CRITICAL.g, CRITICAL.b, 0.08 + 0.10 * pulse)
            } else {
                Rgba::new(0.0, 0.0, 0.0, 0.005)
            };
            self.fill_rounded_on(rt, mx, 0.0, mw, h, 6.0, pill_bg);

            let muted_fg = if light_bar {
                Rgba::hex(0x52525E, 0.85)
            } else {
                Rgba::hex(0x9A9AA8, 0.82)
            };
            let (chip_col, txt_col, filled) = match local_llm.phase {
                LocalLlmPhase::Generating => (
                    Rgba::new(HEALTHY.r, HEALTHY.g, HEALTHY.b, 0.68 + 0.32 * pulse),
                    fg_base,
                    true,
                ),
                LocalLlmPhase::Prefill => (
                    Rgba::new(WARNING.r, WARNING.g, WARNING.b, 0.70 + 0.30 * pulse),
                    fg_base,
                    true,
                ),
                LocalLlmPhase::Idle => (Rgba::hex(0x38BDF8, 0.95), fg_base, false),
                LocalLlmPhase::Starting => (
                    Rgba::new(0.22, 0.74, 0.97, 0.55 + 0.45 * pulse),
                    fg_base,
                    pulse > 0.5,
                ),
                LocalLlmPhase::Stopping => (
                    Rgba::new(CRITICAL.r, CRITICAL.g, CRITICAL.b, 0.55 + 0.45 * pulse),
                    fg_base,
                    pulse > 0.5,
                ),
                LocalLlmPhase::Offline => {
                    if hover_zone == BarHoverZone::LocalLlm {
                        (HEALTHY, fg_base, false)
                    } else {
                        (muted_fg, muted_fg, false)
                    }
                }
            };

            if local_llm.phase == LocalLlmPhase::Offline {
                self.draw_power_icon_on(rt, mx + 9.0, (h - icon_sz) * 0.5, icon_sz, chip_col);
            } else {
                self.draw_chip_icon_on(rt, mx + 9.0, (h - icon_sz) * 0.5, icon_sz, chip_col, filled);
            }

            let lbl = local_llm.bar_label_animated(anim_phase);
            let text_w = (mw - (9.0 + icon_sz + 5.0 + 9.0)).max(20.0);
            let clipped = self.truncate_to_width(&lbl, &self.fmt_news, text_w);
            self.draw_text_on(
                rt,
                &clipped,
                &self.fmt_news,
                mx + 9.0 + icon_sz + 5.0,
                0.0,
                text_w + 4.0,
                h,
                txt_col,
            );

            // Animated bottom shimmer line during Starting / Stopping / Prefill
            if matches!(
                local_llm.phase,
                LocalLlmPhase::Starting | LocalLlmPhase::Stopping | LocalLlmPhase::Prefill
            ) {
                let bar_col = match local_llm.phase {
                    LocalLlmPhase::Starting => Rgba::hex(0x38BDF8, 0.92),
                    LocalLlmPhase::Stopping => CRITICAL,
                    _ => WARNING,
                };
                let track_w = (mw - 12.0).max(12.0);
                let seg_w = (track_w * 0.34).max(14.0);
                let travel = (track_w - seg_w).max(0.0);
                let frac = 0.5 - 0.5 * (anim_phase * 2.8).cos();
                self.fill_rounded_on(
                    rt,
                    mx + 6.0 + travel * frac,
                    h - 2.5,
                    seg_w,
                    2.0,
                    1.0,
                    bar_col,
                );
            }
        }

        if let (Some((nx, nw)), Some(item)) = (news_box, news) {
            self.fill_rect_on(rt, nx - 4.0, (h - div_h) * 0.5, 1.0, div_h, div_col);
            self.fill_rounded_on(
                rt,
                nx,
                0.0,
                nw,
                h,
                6.0,
                if hover_zone == BarHoverZone::News {
                    hover_bg
                } else {
                    Rgba::new(0.0, 0.0, 0.0, 0.005)
                },
            );
            let news_fg = if hover_zone == BarHoverZone::News {
                fg_base
            } else if light_bar {
                Rgba::hex(0x464652, 0.90)
            } else {
                Rgba::hex(0xB4B4C2, 0.85)
            };
            let age_fg = if light_bar {
                Rgba::hex(0x70707E, 0.80)
            } else {
                Rgba::hex(0x848494, 0.78)
            };
            let age_w = self.measure_text_width(&item.age_short, &self.fmt_meta);
            let max_title_w = (nw - 20.0 - age_w - 8.0).max(40.0);
            let title_fit = self.truncate_to_width(&item.title, &self.fmt_news, max_title_w);
            let tw = self.measure_text_width(&title_fit, &self.fmt_news);
            self.draw_text_on(rt, &title_fit, &self.fmt_news, nx + 10.0, 0.0, tw + 2.0, h, news_fg);
            self.draw_text_on(rt, &item.age_short, &self.fmt_meta, nx + 10.0 + tw + 8.0, 0.0, age_w + 4.0, h, age_fg);
        }
    }

    /// Paints the Apple Liquid Glass base: translucent tint + top specular sheen +
    /// diagonal glass-refraction specular rim.
    fn draw_liquid_glass_shell(
        &self,
        rt: &ID2D1RenderTarget,
        w: f32,
        h: f32,
        radius: f32,
        pal: &Palette,
        light: bool,
    ) {
        self.fill_rounded_on(rt, 0.0, 0.0, w, h, radius, pal.surface);

        // Top soft specular glass reflection sheen
        unsafe {
            let sheen_stops = [
                D2D1_GRADIENT_STOP {
                    position: 0.0,
                    color: D2D1_COLOR_F {
                        r: 1.0,
                        g: 1.0,
                        b: 1.0,
                        a: if light { 0.42 } else { 0.12 },
                    },
                },
                D2D1_GRADIENT_STOP {
                    position: 0.45,
                    color: D2D1_COLOR_F {
                        r: 1.0,
                        g: 1.0,
                        b: 1.0,
                        a: if light { 0.08 } else { 0.02 },
                    },
                },
                D2D1_GRADIENT_STOP {
                    position: 1.0,
                    color: D2D1_COLOR_F { r: 1.0, g: 1.0, b: 1.0, a: 0.0 },
                },
            ];
            if let Ok(stop_col) =
                rt.CreateGradientStopCollection(&sheen_stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)
            {
                let props = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                    startPoint: D2D_POINT_2F { x: 0.0, y: 0.0 },
                    endPoint: D2D_POINT_2F { x: 0.0, y: h * 0.55 },
                };
                if let Ok(brush) = rt.CreateLinearGradientBrush(&props, None, &stop_col) {
                    let rr = D2D1_ROUNDED_RECT {
                        rect: D2D_RECT_F { left: 0.0, top: 0.0, right: w, bottom: h },
                        radiusX: radius,
                        radiusY: radius,
                    };
                    rt.FillRoundedRectangle(&rr, &brush);
                }
            }
        }
    }

    fn draw_liquid_glass_rim(
        &self,
        rt: &ID2D1RenderTarget,
        w: f32,
        h: f32,
        radius: f32,
        light: bool,
    ) {
        unsafe {
            let rim_stops = [
                D2D1_GRADIENT_STOP {
                    position: 0.0,
                    color: D2D1_COLOR_F {
                        r: 1.0,
                        g: 1.0,
                        b: 1.0,
                        a: if light { 0.85 } else { 0.44 },
                    },
                },
                D2D1_GRADIENT_STOP {
                    position: 0.42,
                    color: D2D1_COLOR_F {
                        r: 1.0,
                        g: 1.0,
                        b: 1.0,
                        a: if light { 0.28 } else { 0.10 },
                    },
                },
                D2D1_GRADIENT_STOP {
                    position: 1.0,
                    color: D2D1_COLOR_F {
                        r: 1.0,
                        g: 1.0,
                        b: 1.0,
                        a: if light { 0.60 } else { 0.26 },
                    },
                },
            ];
            if let Ok(stop_col) =
                rt.CreateGradientStopCollection(&rim_stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)
            {
                let props = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                    startPoint: D2D_POINT_2F { x: 0.0, y: 0.0 },
                    endPoint: D2D_POINT_2F { x: w, y: h },
                };
                if let Ok(brush) = rt.CreateLinearGradientBrush(&props, None, &stop_col) {
                    let rr = D2D1_ROUNDED_RECT {
                        rect: D2D_RECT_F {
                            left: 0.75,
                            top: 0.75,
                            right: w - 0.75,
                            bottom: h - 0.75,
                        },
                        radiusX: radius,
                        radiusY: radius,
                    };
                    rt.DrawRoundedRectangle(&rr, &brush, 1.25, None);
                }
            }
        }
    }

    pub fn flyout_height(
        &self,
        config: &AppConfig,
        local_llm: &LocalLlmStatus,
        settings_open: bool,
        has_err: bool,
        update_bubble: Option<&UpdateNotice>,
    ) -> f32 {
        if update_bubble.is_some() {
            return 126.0;
        }
        if settings_open {
            let prov_count = config.subscriptions.len() as f32;
            let err_h = if has_err { 24.0 } else { 0.0 };
            // Header(44) + General(268) + Providers(42 + 30*N) + Footer(38)
            44.0 + 1.0 + 268.0 + 1.0 + 42.0 + prov_count * 30.0 + err_h + 1.0 + 38.0
        } else {
            let enabled = config.subscriptions.iter().filter(|s| s.enabled).count().max(1) as f32;
            let llm_h = if config.show_local_llm && local_llm.is_visible() {
                if local_llm.active {
                    1.0 + if local_llm.gpu.is_some() { 112.0 } else { 92.0 }
                } else {
                    1.0 + 76.0
                }
            } else {
                0.0
            };
            // Each provider section: 90px + 1px divider, plus optional local LLM card, plus 40px footer
            enabled * 90.0 + (enabled - 1.0) + llm_h + 1.0 + 40.0
        }
    }

    pub fn draw_update_bubble_on(
        &self,
        rt: &ID2D1RenderTarget,
        config: &AppConfig,
        notice: &UpdateNotice,
        light_apps: bool,
        hover_pt: Option<(f32, f32)>,
        w: f32,
        h: f32,
    ) -> Vec<HitBox> {
        let mut hits = Vec::new();
        let pal = Palette::resolve(config.dock_position, light_apps);
        let radius = 10.0;

        self.draw_liquid_glass_shell(rt, w, h, radius, &pal, light_apps);

        // Header: accent dot + "Actualizado a vX.Y.Z" + glass pill "Entendido"
        self.fill_rounded_on(rt, 16.0, 18.0, 8.0, 8.0, 4.0, pal.toggle_on);
        let title = format!("Actualizado a v{}", notice.version);
        self.draw_text_on(rt, &title, &self.fmt_name, 30.0, 10.0, 195.0, 24.0, pal.text_primary);

        let ok_hb = HitBox {
            x: w - 84.0,
            y: 11.0,
            w: 70.0,
            h: 22.0,
            action: HitAction::DismissUpdate,
        };
        let ok_hov = hover_pt.is_some_and(|(hx, hy)| ok_hb.contains(hx, hy));
        self.fill_rounded_on(
            rt,
            ok_hb.x,
            ok_hb.y,
            ok_hb.w,
            ok_hb.h,
            11.0,
            if ok_hov { pal.btn_hover } else { pal.btn_bg },
        );
        self.stroke_rounded_on(rt, ok_hb.x, ok_hb.y, ok_hb.w, ok_hb.h, 11.0, 0.8, pal.border);
        self.draw_text_on(rt, "Entendido", &self.fmt_btn, ok_hb.x, ok_hb.y, ok_hb.w, ok_hb.h, pal.text_primary);
        hits.push(ok_hb);

        self.fill_rect_on(rt, 1.0, 43.0, w - 2.0, 1.0, pal.divider);
        self.draw_text_on(rt, &notice.notes, &self.fmt_notes, 16.0, 53.0, w - 32.0, h - 63.0, pal.text_muted);

        self.draw_liquid_glass_rim(rt, w, h, radius, light_apps);
        hits
    }

    pub fn draw_flyout_on(
        &self,
        rt: &ID2D1RenderTarget,
        config: &AppConfig,
        local_llm: &LocalLlmStatus,
        now: DateTime<Utc>,
        light_apps: bool,
        pinned: bool,
        syncing: bool,
        settings_open: bool,
        autostart: bool,
        settings_error: Option<&str>,
        hover_pt: Option<(f32, f32)>,
        anim_phase: f32,
        w: f32,
        h: f32,
    ) -> Vec<HitBox> {
        let mut hits = Vec::new();
        let pal = Palette::resolve(config.dock_position, light_apps);
        let radius = if config.dock_position == DockPosition::TopNotch { 14.0 } else { 10.0 };

        self.draw_liquid_glass_shell(rt, w, h, radius, &pal, light_apps);

        if settings_open {
            self.draw_settings_content_on(
                rt,
                config,
                &pal,
                autostart,
                settings_error,
                hover_pt,
                w,
                h,
                &mut hits,
            );
        } else {
            self.draw_quotas_content_on(
                rt, config, local_llm, now, &pal, pinned, syncing, hover_pt, anim_phase, w, h, &mut hits,
            );
        }

        self.draw_liquid_glass_rim(rt, w, h, radius, light_apps);
        hits
    }

    fn draw_quotas_content_on(
        &self,
        rt: &ID2D1RenderTarget,
        config: &AppConfig,
        local_llm: &LocalLlmStatus,
        now: DateTime<Utc>,
        pal: &Palette,
        pinned: bool,
        syncing: bool,
        hover_pt: Option<(f32, f32)>,
        anim_phase: f32,
        w: f32,
        h: f32,
        hits: &mut Vec<HitBox>,
    ) {
        let mut y = 0.0f32;
        let enabled: Vec<&Subscription> =
            config.subscriptions.iter().filter(|s| s.enabled).collect();

        for (idx, sub) in enabled.iter().enumerate() {
            if idx > 0 {
                self.fill_rect_on(rt, 1.0, y, w - 2.0, 1.0, pal.divider);
                y += 1.0;
            }
            let accent = Rgba::from_hex(&sub.accent_hex, HEALTHY);
            let live = sub.has_live_data();

            self.draw_provider_icon_on(rt, &sub.icon, 16.0, y + 17.0, 16.0, accent);
            self.draw_text_on(rt, &sub.name, &self.fmt_name, 40.0, y + 11.0, 160.0, 18.0, pal.text_primary);
            self.draw_text_on(rt, &sub.plan, &self.fmt_plan, 40.0, y + 27.0, 160.0, 14.0, pal.text_dim);

            let pct_5h = sub.remaining_pct();
            let frac_5h = if live { sub.remaining_fraction() } else { 0.0 };
            let color_5h = if live {
                match sub.status_level() {
                    UsageLevel::Healthy => accent,
                    UsageLevel::Warning => WARNING,
                    UsageLevel::Critical => CRITICAL,
                }
            } else {
                pal.text_dim
            };

            let show_login = sub.sync_error.is_some()
                && matches!(
                    sub.source,
                    DataSource::ClaudeOAuth | DataSource::GeminiOAuth | DataSource::AntigravityUsage
                );

            if show_login {
                let bx = w - 98.0;
                let by = y + 14.0;
                let bw = 82.0;
                let bh = 24.0;
                let hb = HitBox { x: bx, y: by, w: bw, h: bh, action: HitAction::Login(sub.id.clone()) };
                let is_hov = hover_pt.is_some_and(|(hx, hy)| hb.contains(hx, hy));
                self.fill_rounded_on(rt, bx, by, bw, bh, 12.0, if is_hov { pal.btn_hover } else { pal.btn_bg });
                self.draw_text_on(rt, "Iniciar sesión", &self.fmt_btn, bx, by, bw, bh, pal.text_primary);
                hits.push(hb);
            } else {
                let pct_txt = if live { format!("{pct_5h}%") } else { "--".into() };
                self.draw_text_on(rt, &pct_txt, &self.fmt_hero, w - 116.0, y + 12.0, 100.0, 26.0, color_5h);
            }

            let bar_x = 16.0;
            let bar_y = y + 51.0;
            let bar_w = w - 32.0;
            self.fill_rounded_on(rt, bar_x, bar_y, bar_w, 6.0, 3.0, pal.track);
            let fill_w = (bar_w * frac_5h).max(if live && frac_5h > 0.0 { 4.0 } else { 0.0 });
            if fill_w > 0.0 {
                self.fill_rounded_on(rt, bar_x, bar_y, fill_w, 6.0, 3.0, color_5h);
            }

            let meta_y = y + 65.0;
            if let Some(err) = &sub.sync_error {
                self.draw_text_on(rt, err, &self.fmt_meta, 16.0, meta_y, bar_w * 0.58, 16.0, WARNING);
            } else {
                let left_txt = format!("5h · {} ({})", sub.reset_countdown_short(now), sub.reset_local_clock());
                self.draw_text_on(rt, &left_txt, &self.fmt_meta, 16.0, meta_y, 170.0, 16.0, pal.text_muted);
            }

            let w7_pct = sub.weekly_remaining_pct();
            let w7_txt = match w7_pct {
                Some(p) if live => format!("7d  {p}% · {}", sub.weekly_countdown_short(now)),
                _ => "7d  --".into(),
            };
            let w7_col = match w7_pct {
                Some(p) if live => match Subscription::status_level_for_pct(p) {
                    UsageLevel::Healthy => pal.text_muted,
                    UsageLevel::Warning => WARNING,
                    UsageLevel::Critical => CRITICAL,
                },
                _ => pal.text_dim,
            };
            self.draw_text_on(rt, &w7_txt, &self.fmt_meta_bold, w - 156.0, meta_y, 140.0, 16.0, w7_col);

            y += 90.0;
        }

        // Local LLM live telemetry + power control section
        if config.show_local_llm && local_llm.is_visible() {
            self.fill_rect_on(rt, 1.0, y, w - 2.0, 1.0, pal.divider);
            y += 1.0;

            let pulse = 0.5 + 0.5 * (anim_phase * 4.2).sin();
            let (accent, phase_lbl, filled) = match local_llm.phase {
                LocalLlmPhase::Generating => (
                    Rgba::new(HEALTHY.r, HEALTHY.g, HEALTHY.b, 0.72 + 0.28 * pulse),
                    "Generando",
                    true,
                ),
                LocalLlmPhase::Prefill => (
                    Rgba::new(WARNING.r, WARNING.g, WARNING.b, 0.72 + 0.28 * pulse),
                    "Prefill",
                    true,
                ),
                LocalLlmPhase::Idle => (Rgba::hex(0x38BDF8, 1.0), "En reposo", false),
                LocalLlmPhase::Starting => (
                    Rgba::new(0.22, 0.74, 0.97, 0.60 + 0.40 * pulse),
                    "Iniciando…",
                    pulse > 0.5,
                ),
                LocalLlmPhase::Stopping => (
                    Rgba::new(CRITICAL.r, CRITICAL.g, CRITICAL.b, 0.60 + 0.40 * pulse),
                    "Apagando…",
                    pulse > 0.5,
                ),
                LocalLlmPhase::Offline => (pal.text_dim, "Apagado", false),
            };
            self.draw_chip_icon_on(rt, 16.0, y + 17.0, 16.0, accent, filled);

            let display_name = if local_llm.model_name.is_empty() {
                "Qwen4-35B-A3B"
            } else {
                &local_llm.model_name
            };
            let title_max_w = if local_llm.active { 136.0 } else { 165.0 };
            let title = self.truncate_to_width(display_name, &self.fmt_name, title_max_w);
            self.draw_text_on(rt, &title, &self.fmt_name, 40.0, y + 11.0, title_max_w + 4.0, 18.0, pal.text_primary);

            let sub_txt = if local_llm.active {
                let mut sub_parts = vec![local_llm.backend.clone()];
                if !local_llm.quant.is_empty() {
                    sub_parts.push(local_llm.quant.clone());
                }
                if let Some(gb) = local_llm.model_size_gb {
                    sub_parts.push(format!("{gb:.1} GB"));
                }
                sub_parts.join(" · ")
            } else {
                match local_llm.phase {
                    LocalLlmPhase::Starting => "PolyStrata · 400K + visión".into(),
                    LocalLlmPhase::Stopping => "Liberando VRAM y RAM…".into(),
                    _ => "PolyStrata · Local".into(),
                }
            };
            self.draw_text_on(rt, &sub_txt, &self.fmt_plan, 40.0, y + 27.0, 175.0, 14.0, pal.text_dim);

            // Power toggle button (top right)
            if local_llm.can_control {
                if local_llm.active {
                    // Compact power button at far right; hero tok/s sits to its left
                    let pbtn = HitBox {
                        x: w - 40.0,
                        y: y + 12.0,
                        w: 24.0,
                        h: 24.0,
                        action: HitAction::ToggleLocalLlmPower,
                    };
                    let hov = hover_pt.is_some_and(|(hx, hy)| pbtn.contains(hx, hy));
                    let bg = if hov {
                        Rgba::new(CRITICAL.r, CRITICAL.g, CRITICAL.b, 0.24)
                    } else {
                        pal.btn_bg
                    };
                    let ic = if hov { CRITICAL } else { pal.text_muted };
                    self.fill_rounded_on(rt, pbtn.x, pbtn.y, pbtn.w, pbtn.h, 8.0, bg);
                    self.draw_power_icon_on(rt, pbtn.x + 5.0, pbtn.y + 5.0, 14.0, ic);
                    hits.push(pbtn);
                } else {
                    // Full pill button ("Encender" / "Cargando…" / "Apagando…")
                    let bw = 88.0;
                    let pbtn = HitBox {
                        x: w - 16.0 - bw,
                        y: y + 12.0,
                        w: bw,
                        h: 24.0,
                        action: HitAction::ToggleLocalLlmPower,
                    };
                    let hov = hover_pt.is_some_and(|(hx, hy)| pbtn.contains(hx, hy));
                    let (bg, border_c, fg_c, label) = match local_llm.phase {
                        LocalLlmPhase::Starting => (
                            Rgba::new(0.22, 0.74, 0.97, 0.14 + 0.10 * pulse),
                            Rgba::hex(0x38BDF8, 0.55),
                            Rgba::hex(0x38BDF8, 1.0),
                            "Cargando…",
                        ),
                        LocalLlmPhase::Stopping => (
                            Rgba::new(CRITICAL.r, CRITICAL.g, CRITICAL.b, 0.14 + 0.10 * pulse),
                            Rgba::new(CRITICAL.r, CRITICAL.g, CRITICAL.b, 0.55),
                            CRITICAL,
                            "Apagando…",
                        ),
                        _ => (
                            if hov {
                                Rgba::new(HEALTHY.r, HEALTHY.g, HEALTHY.b, 0.26)
                            } else {
                                Rgba::new(HEALTHY.r, HEALTHY.g, HEALTHY.b, 0.14)
                            },
                            Rgba::new(HEALTHY.r, HEALTHY.g, HEALTHY.b, if hov { 0.85 } else { 0.45 }),
                            HEALTHY,
                            "Encender",
                        ),
                    };
                    self.fill_rounded_on(rt, pbtn.x, pbtn.y, pbtn.w, pbtn.h, 12.0, bg);
                    self.stroke_rounded_on(rt, pbtn.x, pbtn.y, pbtn.w, pbtn.h, 12.0, 0.9, border_c);
                    self.draw_power_icon_on(rt, pbtn.x + 8.0, pbtn.y + 5.0, 14.0, fg_c);
                    self.draw_text_on(rt, label, &self.fmt_btn, pbtn.x + 22.0, pbtn.y, pbtn.w - 26.0, pbtn.h, fg_c);
                    hits.push(pbtn);
                }
            }

            if local_llm.active {
                let hero_txt = match local_llm.phase {
                    LocalLlmPhase::Generating => local_llm
                        .gen_tps
                        .map(|t| format!("{t:.1} t/s"))
                        .unwrap_or_else(|| "gen…".into()),
                    LocalLlmPhase::Prefill => local_llm
                        .prompt_tps
                        .map(|p| format!("{p:.0} pp/s"))
                        .unwrap_or_else(|| "prefill".into()),
                    LocalLlmPhase::Idle => local_llm
                        .gen_tps
                        .map(|t| format!("{t:.1} t/s"))
                        .unwrap_or_else(|| "Listo".into()),
                    _ => String::new(),
                };
                let hero_x = if local_llm.can_control { w - 150.0 } else { w - 126.0 };
                self.draw_text_on(rt, &hero_txt, &self.fmt_hero, hero_x, y + 12.0, 106.0, 26.0, accent);

                // Context utilization bar
                let bar_x = 16.0;
                let bar_y = y + 51.0;
                let bar_w = w - 32.0;
                self.fill_rounded_on(rt, bar_x, bar_y, bar_w, 6.0, 3.0, pal.track);
                let ctx_frac = if local_llm.ctx_max > 0 {
                    (local_llm.ctx_used as f32 / local_llm.ctx_max as f32).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let fill_w = (bar_w * ctx_frac).max(if local_llm.ctx_used > 0 { 4.0 } else { 0.0 });
                if fill_w > 0.0 {
                    self.fill_rounded_on(rt, bar_x, bar_y, fill_w, 6.0, 3.0, accent);
                }

                let meta_y = y + 65.0;
                let ctx_txt = if local_llm.ctx_max > 0 {
                    format!(
                        "{phase_lbl} · {} / {} ctx",
                        Self::format_k_tokens(local_llm.ctx_used),
                        Self::format_k_tokens(local_llm.ctx_max)
                    )
                } else {
                    phase_lbl.to_string()
                };
                self.draw_text_on(rt, &ctx_txt, &self.fmt_meta, 16.0, meta_y, 195.0, 16.0, pal.text_muted);

                let right_meta = if let Some(pp) = local_llm.prompt_tps {
                    format!("PP {pp:.0} t/s")
                } else if local_llm.decoded_tokens > 0 {
                    format!("{} tok", local_llm.decoded_tokens)
                } else {
                    String::new()
                };
                if !right_meta.is_empty() {
                    self.draw_text_on(rt, &right_meta, &self.fmt_meta_bold, w - 126.0, meta_y, 110.0, 16.0, pal.text_muted);
                }

                if let Some(gpu) = &local_llm.gpu {
                    let gpu_y = y + 85.0;
                    let vram_used_gb = gpu.vram_used_mb / 1024.0;
                    let vram_total_gb = gpu.vram_total_mb / 1024.0;
                    let left_gpu = format!("{} · {vram_used_gb:.1}/{vram_total_gb:.1} GB", gpu.name);
                    self.draw_text_on(rt, &left_gpu, &self.fmt_meta, 16.0, gpu_y, 185.0, 16.0, pal.text_dim);
                    let right_gpu = format!("{}% · {}°C · {:.0}W", gpu.util_pct, gpu.temp_c, gpu.power_w);
                    let gpu_col = if gpu.temp_c >= 82 { WARNING } else { pal.text_dim };
                    self.draw_text_on(rt, &right_gpu, &self.fmt_meta_bold, w - 136.0, gpu_y, 120.0, 16.0, gpu_col);
                }
            } else {
                // Offline / Starting / Stopping compact card with animated indeterminate bar
                let bar_x = 16.0;
                let bar_y = y + 48.0;
                let bar_w = w - 32.0;
                self.fill_rounded_on(rt, bar_x, bar_y, bar_w, 5.0, 2.5, pal.track);
                if local_llm.is_busy_transition() {
                    let seg_w = bar_w * 0.34;
                    let travel = bar_w - seg_w;
                    let frac = 0.5 - 0.5 * (anim_phase * 2.8).cos();
                    self.fill_rounded_on(rt, bar_x + travel * frac, bar_y, seg_w, 5.0, 2.5, accent);
                }
                let note = local_llm.status_note.as_deref().unwrap_or(match local_llm.phase {
                    LocalLlmPhase::Starting => "Cargando modelo en VRAM/RAM (~15 s)…",
                    LocalLlmPhase::Stopping => "Cerrando PolyStrata y liberando VRAM…",
                    _ => "Apagado · Pulsa Encender para iniciar Qwen4",
                });
                let note_col = if local_llm.status_note.as_deref().is_some_and(|n| n.starts_with("Error")) {
                    CRITICAL
                } else {
                    pal.text_muted
                };
                self.draw_text_on(rt, note, &self.fmt_meta, 16.0, y + 57.0, w - 32.0, 16.0, note_col);
            }
        }

        let foot_y = h - 40.0;
        self.fill_rect_on(rt, 1.0, foot_y - 1.0, w - 2.0, 1.0, pal.divider);
        self.fill_rounded_on(rt, 1.0, foot_y, w - 2.0, 39.0, 10.0, pal.footer);
        self.fill_rect_on(rt, 1.0, foot_y, w - 2.0, 12.0, pal.footer);

        let status = if syncing {
            "Sincronizando…".to_string()
        } else if let Some(last) = config.subscriptions.iter().filter_map(|s| s.last_synced_utc).max() {
            format!("Actualizado {}", last.with_timezone(&Local).format("%H:%M"))
        } else {
            "Sin sincronizar".to_string()
        };
        self.draw_text_on(rt, &status, &self.fmt_meta, 16.0, foot_y, 170.0, 40.0, pal.text_dim);

        let btn_y = foot_y + 7.0;
        let buttons = [
            (w - 102.0, HitAction::TogglePin, 0),
            (w - 72.0, HitAction::SyncNow, 1),
            (w - 42.0, HitAction::OpenSettings, 2),
        ];
        for (bx, action, kind) in buttons {
            let hb = HitBox { x: bx, y: btn_y, w: 26.0, h: 26.0, action };
            let is_hov = hover_pt.is_some_and(|(hx, hy)| hb.contains(hx, hy));
            if kind == 0 && pinned {
                self.fill_rounded_on(rt, bx, btn_y, 26.0, 26.0, 8.0, pal.active_bg);
            } else if is_hov {
                self.fill_rounded_on(rt, bx, btn_y, 26.0, 26.0, 8.0, pal.btn_hover);
            }
            let ic = if (kind == 0 && pinned) || (kind == 1 && syncing) || is_hov {
                pal.text_primary
            } else {
                pal.text_muted
            };
            match kind {
                0 => self.draw_pin_icon_on(rt, bx + 6.5, btn_y + 6.5, 13.0, ic),
                1 => self.draw_refresh_icon_on(rt, bx + 6.5, btn_y + 6.5, 13.0, ic),
                _ => self.draw_settings_icon_on(rt, bx + 6.5, btn_y + 6.5, 13.0, ic),
            }
            hits.push(hb);
        }
    }

    fn draw_toggle_on(
        &self,
        rt: &ID2D1RenderTarget,
        x: f32,
        y: f32,
        on: bool,
        pal: &Palette,
        action: HitAction,
        hits: &mut Vec<HitBox>,
    ) {
        let tw = 34.0;
        let th = 18.0;
        self.fill_rounded_on(rt, x, y, tw, th, 9.0, if on { pal.toggle_on } else { pal.toggle_off });
        let kx = if on { x + tw - 16.0 } else { x + 2.0 };
        self.fill_rounded_on(rt, kx, y + 2.0, 14.0, 14.0, 7.0, pal.toggle_knob);
        hits.push(HitBox { x, y, w: tw, h: th, action });
    }

    fn draw_segmented_on(
        &self,
        rt: &ID2D1RenderTarget,
        right_x: f32,
        y: f32,
        items: &[(&str, bool, HitAction)],
        pal: &Palette,
        hover_pt: Option<(f32, f32)>,
        hits: &mut Vec<HitBox>,
    ) {
        let mut widths: Vec<f32> = Vec::with_capacity(items.len());
        let mut total_w = 4.0;
        for (lbl, _, _) in items {
            let bw = (self.measure_text_width(lbl, &self.fmt_btn) + 14.0).max(26.0);
            widths.push(bw);
            total_w += bw + 2.0;
        }
        total_w -= 2.0;
        let gx = right_x - total_w;
        self.fill_rounded_on(rt, gx, y, total_w, 24.0, 8.0, pal.btn_bg);

        let mut cx = gx + 2.0;
        for (i, (lbl, active, action)) in items.iter().enumerate() {
            let bw = widths[i];
            let hb = HitBox { x: cx, y: y + 2.0, w: bw, h: 20.0, action: action.clone() };
            let is_hov = hover_pt.is_some_and(|(hx, hy)| hb.contains(hx, hy));
            if *active {
                self.fill_rounded_on(rt, cx, y + 2.0, bw, 20.0, 6.0, pal.active_bg);
            } else if is_hov {
                self.fill_rounded_on(rt, cx, y + 2.0, bw, 20.0, 6.0, pal.btn_hover);
            }
            self.draw_text_on(
                rt,
                lbl,
                &self.fmt_btn,
                cx,
                y + 2.0,
                bw,
                20.0,
                if *active { pal.text_primary } else { pal.text_muted },
            );
            hits.push(hb);
            cx += bw + 2.0;
        }
    }

    fn draw_settings_content_on(
        &self,
        rt: &ID2D1RenderTarget,
        config: &AppConfig,
        pal: &Palette,
        autostart: bool,
        settings_error: Option<&str>,
        hover_pt: Option<(f32, f32)>,
        w: f32,
        h: f32,
        hits: &mut Vec<HitBox>,
    ) {
        let back_hb = HitBox { x: 12.0, y: 9.0, w: 26.0, h: 26.0, action: HitAction::CloseSettings };
        if hover_pt.is_some_and(|(hx, hy)| back_hb.contains(hx, hy)) {
            self.fill_rounded_on(rt, 12.0, 9.0, 26.0, 26.0, 8.0, pal.btn_hover);
        }
        self.draw_back_icon_on(rt, 18.5, 15.5, 13.0, pal.text_primary);
        hits.push(back_hb);

        self.draw_text_on(rt, "Ajustes", &self.fmt_name, 44.0, 0.0, 140.0, 44.0, pal.text_primary);

        let done_hb = HitBox { x: w - 64.0, y: 10.0, w: 48.0, h: 24.0, action: HitAction::SettingsDone };
        let done_hov = hover_pt.is_some_and(|(hx, hy)| done_hb.contains(hx, hy));
        self.fill_rounded_on(rt, w - 64.0, 10.0, 48.0, 24.0, 12.0, if done_hov { pal.btn_hover } else { pal.btn_bg });
        self.draw_text_on(rt, "Listo", &self.fmt_btn, w - 64.0, 10.0, 48.0, 24.0, pal.text_primary);
        hits.push(done_hb);

        self.fill_rect_on(rt, 1.0, 44.0, w - 2.0, 1.0, pal.divider);

        let mut y = 55.0;
        self.draw_text_on(rt, "GENERAL", &self.fmt_section, 16.0, y, 120.0, 14.0, pal.text_dim);
        y += 22.0;

        self.draw_text_on(rt, "Iniciar con Windows", &self.fmt_label, 16.0, y, 160.0, 24.0, pal.text_primary);
        self.draw_toggle_on(rt, w - 50.0, y + 3.0, autostart, pal, HitAction::ToggleAutostart, hits);
        y += 30.0;

        self.draw_text_on(rt, "Noticias en barra", &self.fmt_label, 16.0, y, 160.0, 24.0, pal.text_primary);
        self.draw_toggle_on(rt, w - 50.0, y + 3.0, config.show_news, pal, HitAction::ToggleNews, hits);
        y += 30.0;

        self.draw_text_on(rt, "Bloqueos LaLiga / WARP", &self.fmt_label, 16.0, y, 175.0, 24.0, pal.text_primary);
        self.draw_toggle_on(rt, w - 50.0, y + 3.0, config.show_laliga, pal, HitAction::ToggleLaLiga, hits);
        y += 30.0;

        self.draw_text_on(rt, "Modelo local (LLM)", &self.fmt_label, 16.0, y, 175.0, 24.0, pal.text_primary);
        self.draw_toggle_on(rt, w - 50.0, y + 3.0, config.show_local_llm, pal, HitAction::ToggleLocalLlm, hits);
        y += 30.0;

        self.draw_text_on(rt, "Posición", &self.fmt_label, 16.0, y, 120.0, 24.0, pal.text_primary);
        self.draw_segmented_on(
            rt,
            w - 16.0,
            y,
            &[
                ("Barra", config.dock_position == DockPosition::Taskbar, HitAction::SetDock(DockPosition::Taskbar)),
                ("Notch", config.dock_position == DockPosition::TopNotch, HitAction::SetDock(DockPosition::TopNotch)),
            ],
            pal,
            hover_pt,
            hits,
        );
        y += 30.0;

        self.draw_text_on(rt, "Tema", &self.fmt_label, 16.0, y, 100.0, 24.0, pal.text_primary);
        self.draw_segmented_on(
            rt,
            w - 16.0,
            y,
            &[
                ("Auto", config.theme_mode == ThemeMode::Auto, HitAction::SetTheme(ThemeMode::Auto)),
                ("Oscuro", config.theme_mode == ThemeMode::Dark, HitAction::SetTheme(ThemeMode::Dark)),
                ("Claro", config.theme_mode == ThemeMode::Light, HitAction::SetTheme(ThemeMode::Light)),
            ],
            pal,
            hover_pt,
            hits,
        );
        y += 30.0;

        self.draw_text_on(rt, "Tamaño", &self.fmt_label, 16.0, y, 120.0, 24.0, pal.text_primary);
        self.draw_segmented_on(
            rt,
            w - 16.0,
            y,
            &[
                ("S", config.notch_size == NotchSize::Small, HitAction::SetSize(NotchSize::Small)),
                ("M", config.notch_size == NotchSize::Medium, HitAction::SetSize(NotchSize::Medium)),
                ("L", config.notch_size == NotchSize::Large, HitAction::SetSize(NotchSize::Large)),
            ],
            pal,
            hover_pt,
            hits,
        );
        y += 30.0;

        self.draw_text_on(rt, "Sincronizar", &self.fmt_label, 16.0, y, 100.0, 24.0, pal.text_primary);
        let iv = config.sync_interval_secs;
        self.draw_segmented_on(
            rt,
            w - 16.0,
            y,
            &[
                ("1m", iv == 60, HitAction::SetInterval(60)),
                ("3m", iv == 180, HitAction::SetInterval(180)),
                ("5m", iv == 300, HitAction::SetInterval(300)),
                ("10m", iv == 600, HitAction::SetInterval(600)),
            ],
            pal,
            hover_pt,
            hits,
        );
        y += 34.0;

        self.fill_rect_on(rt, 1.0, y, w - 2.0, 1.0, pal.divider);
        y += 10.0;

        self.draw_text_on(rt, "PROVEEDORES", &self.fmt_section, 16.0, y, 140.0, 14.0, pal.text_dim);
        y += 22.0;

        for sub in &config.subscriptions {
            let accent = Rgba::from_hex(&sub.accent_hex, HEALTHY);
            self.draw_provider_icon_on(rt, &sub.icon, 16.0, y + 5.0, 14.0, accent);
            self.draw_text_on(rt, &sub.name, &self.fmt_label, 38.0, y, 160.0, 24.0, pal.text_primary);
            self.draw_toggle_on(
                rt,
                w - 50.0,
                y + 3.0,
                sub.enabled,
                pal,
                HitAction::ToggleSub(sub.id.clone()),
                hits,
            );
            y += 30.0;
        }

        if let Some(err) = settings_error {
            self.draw_text_on(rt, err, &self.fmt_meta, 16.0, y, w - 32.0, 18.0, WARNING);
        }

        let foot_y = h - 38.0;
        self.fill_rect_on(rt, 1.0, foot_y - 1.0, w - 2.0, 1.0, pal.divider);
        self.fill_rounded_on(rt, 1.0, foot_y, w - 2.0, 37.0, 10.0, pal.footer);
        self.fill_rect_on(rt, 1.0, foot_y, w - 2.0, 12.0, pal.footer);
        let footer_ver = format!("QuotaBar v{} · Liquid Glass", env!("CARGO_PKG_VERSION"));
        self.draw_text_on(rt, &footer_ver, &self.fmt_meta, 16.0, foot_y, w - 32.0, 38.0, pal.text_dim);
    }
}
