use std::cell::Cell;
use windows::core::{implement, Interface, HSTRING, PCWSTR};
use windows::Foundation::Numerics::Vector2;
use windows::Foundation::PropertyValue;
use windows::Graphics::Effects::{IGraphicsEffect, IGraphicsEffectSource};
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::{
    CLSID_D2D1GaussianBlur, D2D1CreateFactory, ID2D1Bitmap1, ID2D1Device, ID2D1DeviceContext,
    ID2D1Factory1, D2D1_BITMAP_OPTIONS_CANNOT_DRAW, D2D1_BITMAP_OPTIONS_TARGET,
    D2D1_BITMAP_PROPERTIES1, D2D1_DEBUG_LEVEL_NONE, D2D1_DEVICE_CONTEXT_OPTIONS_NONE,
    D2D1_FACTORY_OPTIONS, D2D1_FACTORY_TYPE_SINGLE_THREADED,
    D2D1_GAUSSIANBLUR_OPTIMIZATION_BALANCED, D2D1_GAUSSIANBLUR_PROP_BORDER_MODE,
    D2D1_GAUSSIANBLUR_PROP_OPTIMIZATION, D2D1_GAUSSIANBLUR_PROP_STANDARD_DEVIATION,
    D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE,
};
use windows::Win32::Graphics::Direct3D::{
    D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP, D3D_FEATURE_LEVEL_10_0, D3D_FEATURE_LEVEL_11_0,
    D3D_FEATURE_LEVEL_11_1,
};
use windows::Win32::Graphics::Direct3D11::{
    D3D11CreateDevice, ID3D11Device, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_SDK_VERSION,
};
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat, DWRITE_FACTORY_TYPE_SHARED,
    DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT_BOLD,
    DWRITE_FONT_WEIGHT_MEDIUM, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD,
};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_ALPHA_MODE_PREMULTIPLIED, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC,
};
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory1, IDXGIDevice, IDXGIFactory2, IDXGISurface, IDXGISwapChain1, DXGI_PRESENT,
    DXGI_SWAP_CHAIN_DESC1, DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL, DXGI_USAGE_RENDER_TARGET_OUTPUT,
};
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Gdi::{CreateRoundRectRgn, SetWindowRgn};
use windows::Win32::System::WinRT::Composition::{ICompositorDesktopInterop, ICompositorInterop};
use windows::Win32::System::WinRT::Graphics::Direct2D::{
    IGraphicsEffectD2D1Interop, IGraphicsEffectD2D1Interop_Impl,
    GRAPHICS_EFFECT_PROPERTY_MAPPING,
};
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::{
    CompositionEffectSourceParameter, CompositionRoundedRectangleGeometry, Compositor,
    ContainerVisual, SpriteVisual,
};

#[implement(IGraphicsEffect, IGraphicsEffectSource, IGraphicsEffectD2D1Interop)]
struct BlurEffect {
    name: Cell<Option<HSTRING>>,
    source: CompositionEffectSourceParameter,
    blur_sigma: f32,
}

impl BlurEffect {
    fn new(blur_sigma: f32) -> windows::core::Result<Self> {
        let source = CompositionEffectSourceParameter::Create(&HSTRING::from("source"))?;
        Ok(Self {
            name: Cell::new(Some(HSTRING::from("GaussianBlur"))),
            source,
            blur_sigma,
        })
    }
}

impl windows::Graphics::Effects::IGraphicsEffectSource_Impl for BlurEffect_Impl {}

impl windows::Graphics::Effects::IGraphicsEffect_Impl for BlurEffect_Impl {
    fn Name(&self) -> windows::core::Result<HSTRING> {
        let val = self.name.take();
        let ret = val.clone().unwrap_or_default();
        self.name.set(val);
        Ok(ret)
    }

    fn SetName(&self, name: &HSTRING) -> windows::core::Result<()> {
        self.name.set(Some(name.clone()));
        Ok(())
    }
}

impl IGraphicsEffectD2D1Interop_Impl for BlurEffect_Impl {
    fn GetEffectId(&self) -> windows::core::Result<windows::core::GUID> {
        Ok(CLSID_D2D1GaussianBlur)
    }

    fn GetNamedPropertyMapping(
        &self,
        _name: &PCWSTR,
        _index: *mut u32,
        _mapping: *mut GRAPHICS_EFFECT_PROPERTY_MAPPING,
    ) -> windows::core::Result<()> {
        Err(windows::core::Error::from(
            windows::Win32::Foundation::E_INVALIDARG,
        ))
    }

    fn GetPropertyCount(&self) -> windows::core::Result<u32> {
        Ok(3)
    }

    fn GetProperty(&self, index: u32) -> windows::core::Result<windows::Foundation::IPropertyValue> {
        let pv = match index {
            idx if idx == D2D1_GAUSSIANBLUR_PROP_STANDARD_DEVIATION.0 as u32 => {
                PropertyValue::CreateSingle(self.blur_sigma)?
            }
            idx if idx == D2D1_GAUSSIANBLUR_PROP_OPTIMIZATION.0 as u32 => {
                PropertyValue::CreateUInt32(D2D1_GAUSSIANBLUR_OPTIMIZATION_BALANCED.0 as u32)?
            }
            idx if idx == D2D1_GAUSSIANBLUR_PROP_BORDER_MODE.0 as u32 => {
                // 1 = D2D1_BORDER_MODE_HARD prevents edge transparency bleed on backdrop blur.
                PropertyValue::CreateUInt32(1)?
            }
            _ => {
                return Err(windows::core::Error::from(
                    windows::Win32::Foundation::E_INVALIDARG,
                ))
            }
        };
        pv.cast()
    }

    fn GetSource(&self, index: u32) -> windows::core::Result<IGraphicsEffectSource> {
        if index == 0 {
            self.source.cast()
        } else {
            Err(windows::core::Error::from(
                windows::Win32::Foundation::E_INVALIDARG,
            ))
        }
    }

    fn GetSourceCount(&self) -> windows::core::Result<u32> {
        Ok(1)
    }
}

pub struct TextFormats {
    pub pill_primary: IDWriteTextFormat,
    pub pill_secondary: IDWriteTextFormat,
    pub input_query: IDWriteTextFormat,
    pub row_title: IDWriteTextFormat,
    pub row_sub: IDWriteTextFormat,
    pub badge: IDWriteTextFormat,
    pub timer_big: IDWriteTextFormat,
}

impl TextFormats {
    fn new(dwrite: &IDWriteFactory) -> windows::core::Result<Self> {
        Ok(Self {
            pill_primary: make_format(dwrite, 12.5, DWRITE_FONT_WEIGHT_SEMI_BOLD)?,
            pill_secondary: make_format(dwrite, 11.5, DWRITE_FONT_WEIGHT_MEDIUM)?,
            input_query: make_format(dwrite, 16.5, DWRITE_FONT_WEIGHT_NORMAL)?,
            row_title: make_format(dwrite, 13.5, DWRITE_FONT_WEIGHT_MEDIUM)?,
            row_sub: make_format(dwrite, 11.5, DWRITE_FONT_WEIGHT_NORMAL)?,
            badge: make_format(dwrite, 10.5, DWRITE_FONT_WEIGHT_SEMI_BOLD)?,
            timer_big: make_format(dwrite, 34.0, DWRITE_FONT_WEIGHT_BOLD)?,
        })
    }
}

fn make_format(
    dwrite: &IDWriteFactory,
    size: f32,
    weight: windows::Win32::Graphics::DirectWrite::DWRITE_FONT_WEIGHT,
) -> windows::core::Result<IDWriteTextFormat> {
    let family = to_wide("Segoe UI");
    let locale = to_wide("en-US");
    unsafe {
        dwrite.CreateTextFormat(
            PCWSTR(family.as_ptr()),
            None,
            weight,
            DWRITE_FONT_STYLE_NORMAL,
            DWRITE_FONT_STRETCH_NORMAL,
            size,
            PCWSTR(locale.as_ptr()),
        )
    }
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub struct GlassEngine {
    pub hwnd: HWND,
    pub canvas_w_dip: f32,
    pub canvas_h_dip: f32,
    pub dpi_scale: f32,
    pub has_live_backdrop: bool,

    _target: DesktopWindowTarget,
    _root: ContainerVisual,
    backdrop_visual: Option<SpriteVisual>,
    backdrop_clear_visual: Option<SpriteVisual>,
    backdrop_clip_geo: Option<CompositionRoundedRectangleGeometry>,
    backdrop_clear_mode: bool,
    _ui_visual: SpriteVisual,

    swap_chain: IDXGISwapChain1,
    pub d2d_ctx: ID2D1DeviceContext,
    pub dwrite: IDWriteFactory,
    pub formats: TextFormats,
    target_bitmap: Option<ID2D1Bitmap1>,

    last_rgn: (i32, i32, i32, i32, i32),
}

impl GlassEngine {
    pub fn new(
        hwnd: HWND,
        canvas_w_dip: f32,
        canvas_h_dip: f32,
        dpi_scale: f32,
    ) -> windows::core::Result<Self> {
        let px_w = ((canvas_w_dip * dpi_scale).round() as u32).max(64);
        let px_h = ((canvas_h_dip * dpi_scale).round() as u32).max(64);

        let d3d_device = create_d3d_device()?;
        let dxgi_device: IDXGIDevice = d3d_device.cast()?;
        let dxgi_factory: IDXGIFactory2 = unsafe { CreateDXGIFactory1()? };

        let sc_desc = DXGI_SWAP_CHAIN_DESC1 {
            Width: px_w,
            Height: px_h,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            Stereo: false.into(),
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
            BufferCount: 2,
            Scaling: windows::Win32::Graphics::Dxgi::DXGI_SCALING_STRETCH,
            SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
            AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
            Flags: 0,
        };
        let swap_chain = unsafe { dxgi_factory.CreateSwapChainForComposition(&d3d_device, &sc_desc, None)? };

        let d2d_factory: ID2D1Factory1 = unsafe {
            D2D1CreateFactory(
                D2D1_FACTORY_TYPE_SINGLE_THREADED,
                Some(&D2D1_FACTORY_OPTIONS {
                    debugLevel: D2D1_DEBUG_LEVEL_NONE,
                }),
            )?
        };
        let d2d_device: ID2D1Device = unsafe { d2d_factory.CreateDevice(&dxgi_device)? };
        let d2d_ctx: ID2D1DeviceContext =
            unsafe { d2d_device.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)? };
        unsafe {
            d2d_ctx.SetDpi(96.0 * dpi_scale, 96.0 * dpi_scale);
            d2d_ctx.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
        }

        let dwrite: IDWriteFactory = unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)? };
        let formats = TextFormats::new(&dwrite)?;

        let compositor = Compositor::new()?;
        let desktop_interop: ICompositorDesktopInterop = compositor.cast()?;
        let target: DesktopWindowTarget =
            unsafe { desktop_interop.CreateDesktopWindowTarget(hwnd, false)? };
        let root = compositor.CreateContainerVisual()?;
        root.SetSize(Vector2 {
            X: canvas_w_dip,
            Y: canvas_h_dip,
        })?;
        target.SetRoot(&root)?;

        // Build native frosted HostBackdropBrush visual for Material / Spatial.
        // Liquid Glass stays crystal-clear via premultiplied DXGI alpha (no opaque backdrop fill).
        let (backdrop_visual, backdrop_clear_visual, backdrop_clip_geo, has_live_backdrop) =
            match setup_backdrop_visuals(&compositor, canvas_w_dip, canvas_h_dip) {
                Ok((frosted, clear, geo)) => {
                    let _ = frosted.SetIsVisible(false);
                    let _ = clear.SetIsVisible(false);
                    let _ = root.Children()?.InsertAtTop(&frosted);
                    let _ = root.Children()?.InsertAtTop(&clear);
                    (Some(frosted), Some(clear), Some(geo), true)
                }
                Err(_) => (None, None, None, false),
            };

        let comp_interop: ICompositorInterop = compositor.cast()?;
        let surface = unsafe { comp_interop.CreateCompositionSurfaceForSwapChain(&swap_chain)? };
        let surface_brush = compositor.CreateSurfaceBrushWithSurface(&surface)?;
        let ui_visual = compositor.CreateSpriteVisual()?;
        ui_visual.SetSize(Vector2 {
            X: canvas_w_dip,
            Y: canvas_h_dip,
        })?;
        ui_visual.SetBrush(&surface_brush)?;
        root.Children()?.InsertAtTop(&ui_visual)?;

        let mut engine = Self {
            hwnd,
            canvas_w_dip,
            canvas_h_dip,
            dpi_scale,
            has_live_backdrop,
            _target: target,
            _root: root,
            backdrop_visual,
            backdrop_clear_visual,
            backdrop_clip_geo,
            backdrop_clear_mode: true,
            _ui_visual: ui_visual,
            swap_chain,
            d2d_ctx,
            dwrite,
            formats,
            target_bitmap: None,
            last_rgn: (0, 0, 0, 0, 0),
        };
        engine.bind_swapchain_target()?;
        Ok(engine)
    }

    fn bind_swapchain_target(&mut self) -> windows::core::Result<()> {
        unsafe {
            self.d2d_ctx.SetTarget(None);
            self.target_bitmap = None;
            let back_buf: IDXGISurface = self.swap_chain.GetBuffer(0)?;
            let props = D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: 96.0 * self.dpi_scale,
                dpiY: 96.0 * self.dpi_scale,
                bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
                colorContext: std::mem::ManuallyDrop::new(None),
            };
            let bmp = self.d2d_ctx.CreateBitmapFromDxgiSurface(&back_buf, Some(&props))?;
            self.d2d_ctx.SetTarget(&bmp);
            self.target_bitmap = Some(bmp);
        }
        Ok(())
    }

    pub fn update_pill_geometry(&mut self, x: f32, y: f32, w: f32, h: f32, radius: f32) {
        if let Some(ref geo) = self.backdrop_clip_geo {
            let _ = geo.SetOffset(Vector2 { X: x, Y: y });
            let _ = geo.SetSize(Vector2 { X: w, Y: h });
            let _ = geo.SetCornerRadius(Vector2 {
                X: radius,
                Y: radius,
            });
        }

        // Expand the region to cover soft ambient shadows, refraction bleed, and alert halos
        // without hard-clipping them. Click-through outside the pill is enforced by WM_NCHITTEST.
        let pad = 14.0;
        let left = ((x - pad) * self.dpi_scale).floor() as i32;
        let top = ((y - pad) * self.dpi_scale).floor() as i32;
        let right = ((x + w + pad) * self.dpi_scale).ceil() as i32;
        let bottom = ((y + h + pad) * self.dpi_scale).ceil() as i32;
        let r_px = ((radius + pad) * self.dpi_scale * 2.0).round() as i32;
        let key = (left, top, right, bottom, r_px);
        if key != self.last_rgn {
            self.last_rgn = key;
            unsafe {
                let rgn = CreateRoundRectRgn(left, top, right, bottom, r_px, r_px);
                let _ = SetWindowRgn(self.hwnd, rgn, false);
            }
        }
    }

    pub fn set_backdrop_clear(&mut self, clear: bool) {
        if self.backdrop_clear_mode == clear {
            return;
        }
        self.backdrop_clear_mode = clear;
        // Liquid Glass uses true DXGI alpha transparency in the center with refractive
        // edges drawn directly on top; frosted HostBackdropBrush is only for Material/Spatial.
        if let Some(ref vis) = self.backdrop_visual {
            let _ = vis.SetIsVisible(!clear);
        }
        if let Some(ref vis) = self.backdrop_clear_visual {
            let _ = vis.SetIsVisible(false);
        }
    }

    pub fn hide_region(&mut self) {
        self.last_rgn = (0, 0, 0, 0, 0);
        unsafe {
            let rgn = CreateRoundRectRgn(0, 0, 0, 0, 0, 0);
            let _ = SetWindowRgn(self.hwnd, rgn, false);
        }
        if let Some(ref vis) = self.backdrop_visual {
            let _ = vis.SetIsVisible(false);
        }
        if let Some(ref vis) = self.backdrop_clear_visual {
            let _ = vis.SetIsVisible(false);
        }
    }

    pub fn show_backdrop(&self) {
        if let Some(ref vis) = self.backdrop_visual {
            let _ = vis.SetIsVisible(!self.backdrop_clear_mode);
        }
        if let Some(ref vis) = self.backdrop_clear_visual {
            let _ = vis.SetIsVisible(false);
        }
    }

    pub fn begin_draw(&self) {
        unsafe {
            self.d2d_ctx.BeginDraw();
            self.d2d_ctx.Clear(Some(&D2D1_COLOR_F {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.0,
            }));
        }
    }

    pub fn end_draw(&self, sync_interval: u32) -> windows::core::Result<()> {
        unsafe {
            self.d2d_ctx.EndDraw(None, None)?;
            self.swap_chain.Present(sync_interval, DXGI_PRESENT(0)).ok()?;
        }
        Ok(())
    }

    pub fn window_rect(&self, mon_x: i32, mon_y: i32, mon_w: i32) -> RECT {
        let px_w = (self.canvas_w_dip * self.dpi_scale).round() as i32;
        let px_h = (self.canvas_h_dip * self.dpi_scale).round() as i32;
        let left = mon_x + (mon_w - px_w) / 2;
        RECT {
            left,
            top: mon_y,
            right: left + px_w,
            bottom: mon_y + px_h,
        }
    }
}

fn setup_backdrop_visuals(
    compositor: &Compositor,
    w: f32,
    h: f32,
) -> windows::core::Result<(SpriteVisual, SpriteVisual, CompositionRoundedRectangleGeometry)> {
    let host_brush = compositor.CreateHostBackdropBrush()?;
    let geo = compositor.CreateRoundedRectangleGeometry()?;
    geo.SetSize(Vector2 { X: 224.0, Y: 34.0 })?;
    geo.SetCornerRadius(Vector2 { X: 17.0, Y: 17.0 })?;

    let frosted_effect: IGraphicsEffect = BlurEffect::new(26.0)?.into();
    let frosted_factory = compositor.CreateEffectFactory(&frosted_effect)?;
    let frosted_brush = frosted_factory.CreateBrush()?;
    frosted_brush.SetSourceParameter(&HSTRING::from("source"), &host_brush)?;
    let frosted_clip = compositor.CreateGeometricClipWithGeometry(&geo)?;
    let frosted_vis = compositor.CreateSpriteVisual()?;
    frosted_vis.SetSize(Vector2 { X: w, Y: h })?;
    frosted_vis.SetBrush(&frosted_brush)?;
    frosted_vis.SetClip(&frosted_clip)?;

    // Subtle crystal blur (sigma 3.5) keeps desktop details clearly visible through Liquid Glass.
    let clear_effect: IGraphicsEffect = BlurEffect::new(3.5)?.into();
    let clear_factory = compositor.CreateEffectFactory(&clear_effect)?;
    let clear_brush = clear_factory.CreateBrush()?;
    clear_brush.SetSourceParameter(&HSTRING::from("source"), &host_brush)?;
    let clear_clip = compositor.CreateGeometricClipWithGeometry(&geo)?;
    let clear_vis = compositor.CreateSpriteVisual()?;
    clear_vis.SetSize(Vector2 { X: w, Y: h })?;
    clear_vis.SetBrush(&clear_brush)?;
    clear_vis.SetClip(&clear_clip)?;

    Ok((frosted_vis, clear_vis, geo))
}

fn create_d3d_device() -> windows::core::Result<ID3D11Device> {
    let levels = [
        D3D_FEATURE_LEVEL_11_1,
        D3D_FEATURE_LEVEL_11_0,
        D3D_FEATURE_LEVEL_10_0,
    ];
    let mut device: Option<ID3D11Device> = None;
    let res = unsafe {
        D3D11CreateDevice(
            None,
            D3D_DRIVER_TYPE_HARDWARE,
            None,
            D3D11_CREATE_DEVICE_BGRA_SUPPORT,
            Some(&levels),
            D3D11_SDK_VERSION,
            Some(&mut device),
            None,
            None,
        )
    };
    if res.is_ok() {
        if let Some(d) = device {
            return Ok(d);
        }
    }
    unsafe {
        D3D11CreateDevice(
            None,
            D3D_DRIVER_TYPE_WARP,
            None,
            D3D11_CREATE_DEVICE_BGRA_SUPPORT,
            Some(&levels),
            D3D11_SDK_VERSION,
            Some(&mut device),
            None,
            None,
        )?;
    }
    Ok(device.unwrap())
}
