use windows::{
    Win32::{
        Foundation::{HMODULE, HWND},
        Graphics::{
            Direct3D::{D3D_DRIVER_TYPE_UNKNOWN, D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST},
            Direct3D11::*,
            DirectComposition::*,
            Dxgi::{Common::*, *},
            Gdi::*,
        },
    },
    core::{Interface, Result},
};

const VS_BYTECODE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/blackhole_vs.cso"));
const PS_BYTECODE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/blackhole_ps.cso"));

/// GPU-to-GPU desktop duplicator for zero-stutter live refraction.
/// Keeps a GPU-only copy of the active monitor so moving the black hole over a
/// static desktop updates the lensed patch instantaneously without CPU readback.
struct DesktopDuplicator {
    dupl: IDXGIOutputDuplication,
    desk: windows::Win32::Foundation::RECT,
    cache: ID3D11Texture2D,
    cache_w: u32,
    cache_h: u32,
    has_frame: bool,
}

impl DesktopDuplicator {
    fn new(device: &ID3D11Device, dxgi_device: &IDXGIDevice, cx: i32, cy: i32) -> Result<Self> {
        unsafe {
            let adapter: IDXGIAdapter = dxgi_device.GetAdapter()?;
            for i in 0..16 {
                let Ok(output) = adapter.EnumOutputs(i) else {
                    break;
                };
                let desc = output.GetDesc()?;
                let r = desc.DesktopCoordinates;
                if cx >= r.left && cx < r.right && cy >= r.top && cy < r.bottom {
                    let output1: IDXGIOutput1 = output.cast()?;
                    let dupl = output1.DuplicateOutput(device)?;
                    let w = (r.right - r.left).max(1) as u32;
                    let h = (r.bottom - r.top).max(1) as u32;
                    let tdesc = D3D11_TEXTURE2D_DESC {
                        Width: w,
                        Height: h,
                        MipLevels: 1,
                        ArraySize: 1,
                        Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                        SampleDesc: DXGI_SAMPLE_DESC {
                            Count: 1,
                            Quality: 0,
                        },
                        Usage: D3D11_USAGE_DEFAULT,
                        BindFlags: 0,
                        CPUAccessFlags: 0,
                        MiscFlags: 0,
                    };
                    let mut cache = None;
                    device.CreateTexture2D(&tdesc, None, Some(&mut cache))?;
                    return Ok(Self {
                        dupl,
                        desk: r,
                        cache: cache.unwrap(),
                        cache_w: w,
                        cache_h: h,
                        has_frame: false,
                    });
                }
            }
            Err(windows::core::Error::new(
                windows::core::HRESULT(0x887A0002u32 as i32),
                "No matching DXGI output for desktop duplication",
            ))
        }
    }

    fn contains(&self, cx: i32, cy: i32) -> bool {
        cx >= self.desk.left && cx < self.desk.right && cy >= self.desk.top && cy < self.desk.bottom
    }

    /// Pulls the latest desktop frame if available and copies only the patch
    /// overlapping `(x, y, size, size)` into `dst` directly on the GPU.
    /// Returns `Ok(true)` if `dst` was updated, `Ok(false)` if unchanged, or `Err`
    /// if the duplication session was lost and should be recreated.
    fn update_patch(
        &mut self,
        context: &ID3D11DeviceContext,
        dst: &ID3D11Texture2D,
        x: i32,
        y: i32,
        size: u32,
        force_copy: bool,
    ) -> Result<bool> {
        unsafe {
            let mut info = DXGI_OUTDUPL_FRAME_INFO::default();
            let mut resource = None;
            let got = self.dupl.AcquireNextFrame(0, &mut info, &mut resource);
            let mut new_frame = false;
            match got {
                Ok(()) => {
                    if let Some(res) = resource
                        && let Ok(frame_tex) = res.cast::<ID3D11Texture2D>()
                    {
                        let mut fdesc = D3D11_TEXTURE2D_DESC::default();
                        frame_tex.GetDesc(&mut fdesc);
                        if fdesc.Format == DXGI_FORMAT_B8G8R8A8_UNORM
                            && fdesc.Width == self.cache_w
                            && fdesc.Height == self.cache_h
                        {
                            context.CopyResource(&self.cache, &frame_tex);
                            self.has_frame = true;
                            new_frame = true;
                        }
                    }
                    let _ = self.dupl.ReleaseFrame();
                }
                Err(e) if e.code() == DXGI_ERROR_WAIT_TIMEOUT => {}
                Err(e) => return Err(e),
            }
            if !self.has_frame || (!new_frame && !force_copy) {
                return Ok(false);
            }
            let left = (x - self.desk.left).max(0);
            let top = (y - self.desk.top).max(0);
            let right = (x - self.desk.left + size as i32).min(self.cache_w as i32);
            let bottom = (y - self.desk.top + size as i32).min(self.cache_h as i32);
            if right <= left || bottom <= top {
                return Ok(false);
            }
            let dst_x = (left - (x - self.desk.left)).max(0) as u32;
            let dst_y = (top - (y - self.desk.top)).max(0) as u32;
            let src_box = D3D11_BOX {
                left: left as u32,
                top: top as u32,
                front: 0,
                right: right as u32,
                bottom: bottom as u32,
                back: 1,
            };
            context.CopySubresourceRegion(dst, 0, dst_x, dst_y, 0, &self.cache, 0, Some(&src_box));
            Ok(true)
        }
    }
}

struct Backdrop {
    dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u8,
    size: u32,
    texture: ID3D11Texture2D,
    srv: [Option<ID3D11ShaderResourceView>; 1],
}

impl Backdrop {
    fn new(device: &ID3D11Device, size: u32) -> Result<Self> {
        let side = size.max(1);
        unsafe {
            let screen = GetDC(None);
            let dc = CreateCompatibleDC(Some(screen));
            let bi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: side as i32,
                    biHeight: -(side as i32), // top-down DIB matches D3D texture rows
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits = std::ptr::null_mut();
            let bmp = CreateDIBSection(Some(screen), &bi, DIB_RGB_COLORS, &mut bits, None, 0)?;
            ReleaseDC(None, screen);
            let old = SelectObject(dc, bmp.into());

            let desc = D3D11_TEXTURE2D_DESC {
                Width: side,
                Height: side,
                MipLevels: 1,
                ArraySize: 1,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                Usage: D3D11_USAGE_DEFAULT,
                BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
                CPUAccessFlags: 0,
                MiscFlags: 0,
            };
            let mut texture = None;
            device.CreateTexture2D(&desc, None, Some(&mut texture))?;
            let texture = texture.unwrap();
            let mut srv = None;
            device.CreateShaderResourceView(&texture, None, Some(&mut srv))?;
            Ok(Self {
                dc,
                bmp,
                old,
                bits: bits.cast(),
                size: side,
                texture,
                srv: [srv],
            })
        }
    }

    fn capture(&self, context: &ID3D11DeviceContext, x: i32, y: i32) -> bool {
        if self.bits.is_null() {
            return false;
        }
        unsafe {
            let screen = GetDC(None);
            let ok = BitBlt(
                self.dc,
                0,
                0,
                self.size as i32,
                self.size as i32,
                Some(screen),
                x,
                y,
                SRCCOPY,
            )
            .is_ok();
            ReleaseDC(None, screen);
            if ok {
                context.UpdateSubresource(
                    &self.texture,
                    0,
                    None,
                    self.bits.cast(),
                    self.size * 4,
                    0,
                );
            }
            ok
        }
    }
}

impl Drop for Backdrop {
    fn drop(&mut self) {
        unsafe {
            if !self.dc.is_invalid() {
                if !self.old.is_invalid() {
                    let _ = SelectObject(self.dc, self.old);
                }
                if !self.bmp.is_invalid() {
                    let _ = DeleteObject(self.bmp.into());
                }
                let _ = DeleteDC(self.dc);
            }
        }
    }
}

pub struct Renderer {
    pub name: String,
    device: ID3D11Device,
    dxgi_device: IDXGIDevice,
    context: ID3D11DeviceContext,
    swap: IDXGISwapChain1,
    _composition: IDCompositionDevice,
    _target: IDCompositionTarget,
    _visual: IDCompositionVisual,
    vertex: ID3D11VertexShader,
    pixel: ID3D11PixelShader,
    constants: ID3D11Buffer,
    sampler: [Option<ID3D11SamplerState>; 1],
    view: [Option<ID3D11RenderTargetView>; 1],
    backdrop: Option<Backdrop>,
    duplicator: Option<DesktopDuplicator>,
    dupl_retry_after: Option<std::time::Instant>,
    last_patch_rect: (i32, i32, u32),
    backdrop_valid: bool,
    capacity: u32,
    size: u32,
    raster: ID3D11RasterizerState,
}

impl Renderer {
    unsafe fn bind_pipeline(&self) {
        unsafe {
            self.context.RSSetState(&self.raster);
            self.context
                .IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            self.context.VSSetShader(&self.vertex, None);
            self.context.PSSetShader(&self.pixel, None);
            let cb = [Some(self.constants.clone())];
            self.context.PSSetConstantBuffers(0, Some(&cb));
            self.context.PSSetSamplers(0, Some(&self.sampler));
        }
    }

    pub fn new(hwnd: HWND, gpu: &str) -> Result<Self> {
        // COM interfaces and GPU resources are owned by this renderer; all pointers passed to
        // D3D are valid for the duration of their calls and the HWND is owned by the caller.
        unsafe {
            let factory: IDXGIFactory2 = CreateDXGIFactory1()?;
            let mut candidates = Vec::new();
            for i in 0..128 {
                let Ok(adapter) = factory.EnumAdapters1(i) else {
                    break;
                };
                let desc = adapter.GetDesc1()?;
                if desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0 {
                    continue;
                }
                let end = desc
                    .Description
                    .iter()
                    .position(|&x| x == 0)
                    .unwrap_or(desc.Description.len());
                let name = String::from_utf16_lossy(&desc.Description[..end]);
                candidates.push((adapter, name, desc.DedicatedVideoMemory));
            }
            let mon = windows::Win32::Graphics::Gdi::MonitorFromWindow(
                hwnd,
                windows::Win32::Graphics::Gdi::MONITOR_DEFAULTTONEAREST,
            );
            let owner = candidates.iter().position(|c| {
                for i in 0..64 {
                    let Ok(out) = c.0.EnumOutputs(i) else { break };
                    if out.GetDesc().is_ok_and(|d| d.Monitor == mon) {
                        return true;
                    }
                }
                false
            });
            let selected = select(&candidates, gpu, owner).ok_or_else(|| {
                windows::core::Error::new(
                    windows::core::HRESULT(0x887A0002u32 as i32),
                    "Requested hardware GPU was not found",
                )
            })?;
            let name = selected.1.clone();
            let mut device = None;
            let mut context = None;
            D3D11CreateDevice(
                &selected.0,
                D3D_DRIVER_TYPE_UNKNOWN,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                None,
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                Some(&mut context),
            )?;
            let device = device.unwrap();
            let context = context.unwrap();
            let desc = DXGI_SWAP_CHAIN_DESC1 {
                Width: 512,
                Height: 512,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                Stereo: false.into(),
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: 2,
                Scaling: DXGI_SCALING_STRETCH,
                SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
                AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
                Flags: 0,
            };
            let swap =
                factory.CreateSwapChainForComposition(&device, &desc, None::<&IDXGIOutput>)?;
            let dxgi_device: IDXGIDevice = device.cast()?;
            let composition: IDCompositionDevice = DCompositionCreateDevice(&dxgi_device)?;
            let target = composition.CreateTargetForHwnd(hwnd, true)?;
            let visual = composition.CreateVisual()?;
            visual.SetContent(&swap)?;
            target.SetRoot(&visual)?;
            composition.Commit()?;
            let mut vertex = None;
            let mut pixel = None;
            device.CreateVertexShader(
                VS_BYTECODE,
                None::<&ID3D11ClassLinkage>,
                Some(&mut vertex),
            )?;
            device.CreatePixelShader(PS_BYTECODE, None::<&ID3D11ClassLinkage>, Some(&mut pixel))?;
            let mut raster = None;
            let raster_desc = D3D11_RASTERIZER_DESC {
                FillMode: D3D11_FILL_SOLID,
                CullMode: D3D11_CULL_NONE,
                DepthClipEnable: true.into(),
                ..Default::default()
            };
            device.CreateRasterizerState(&raster_desc, Some(&mut raster))?;
            let mut constants = None;
            let buffer = D3D11_BUFFER_DESC {
                ByteWidth: 96, // 6 * float4 (p0, p1, p2, p3, pull, refract)
                Usage: D3D11_USAGE_DEFAULT,
                BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32,
                CPUAccessFlags: 0,
                MiscFlags: 0,
                StructureByteStride: 0,
            };
            device.CreateBuffer(&buffer, None, Some(&mut constants))?;
            let mut sampler = None;
            let sampler_desc = D3D11_SAMPLER_DESC {
                Filter: D3D11_FILTER_MIN_MAG_MIP_LINEAR,
                AddressU: D3D11_TEXTURE_ADDRESS_CLAMP,
                AddressV: D3D11_TEXTURE_ADDRESS_CLAMP,
                AddressW: D3D11_TEXTURE_ADDRESS_CLAMP,
                MaxLOD: f32::MAX,
                ..Default::default()
            };
            device.CreateSamplerState(&sampler_desc, Some(&mut sampler))?;
            let renderer = Self {
                name,
                device,
                dxgi_device,
                context,
                swap,
                _composition: composition,
                _target: target,
                _visual: visual,
                vertex: vertex.unwrap(),
                pixel: pixel.unwrap(),
                constants: constants.unwrap(),
                sampler: [sampler],
                view: [None],
                backdrop: None,
                duplicator: None,
                dupl_retry_after: None,
                last_patch_rect: (i32::MIN, i32::MIN, 0),
                backdrop_valid: false,
                size: 1,
                capacity: 512,
                raster: raster.unwrap(),
            };
            renderer.bind_pipeline();
            Ok(renderer)
        }
    }

    /// Ask DXGI/GPU driver to release temporary internal memory when hidden or paused.
    pub fn trim(&self) {
        if let Ok(dxgi3) = self.dxgi_device.cast::<IDXGIDevice3>() {
            unsafe {
                dxgi3.Trim();
            }
        }
    }

    pub fn clear_backdrop(&mut self) {
        self.backdrop_valid = false;
        self.duplicator = None;
        self.last_patch_rect = (i32::MIN, i32::MIN, 0);
        if self.backdrop.is_some() {
            unsafe {
                self.context.PSSetShaderResources(0, Some(&[None]));
            }
            self.backdrop = None;
        }
    }

    pub fn uses_gpu_duplication(&self) -> bool {
        self.duplicator.is_some()
    }

    /// Updates the circumscribed desktop patch for live lensing.
    /// Prefers GPU-to-GPU DXGI Desktop Duplication (near-zero CPU, full refresh
    /// smoothness) and falls back cleanly to targeted `BitBlt` if unavailable.
    pub fn capture_backdrop(&mut self, x: i32, y: i32, size: u32) -> bool {
        if size == 0 {
            return false;
        }
        let needs_alloc = self.backdrop.as_ref().is_none_or(|b| b.size != size);
        if needs_alloc {
            if self.backdrop.is_some() {
                unsafe {
                    self.context.PSSetShaderResources(0, Some(&[None]));
                }
                self.backdrop = None;
            }
            self.backdrop_valid = false;
            self.last_patch_rect = (i32::MIN, i32::MIN, 0);
            let Ok(b) = Backdrop::new(&self.device, size) else {
                return false;
            };
            unsafe {
                self.context.PSSetShaderResources(0, Some(&b.srv));
            }
            self.backdrop = Some(b);
        }

        let cx = x + size as i32 / 2;
        let cy = y + size as i32 / 2;
        let rect_changed = self.last_patch_rect != (x, y, size);

        // Try GPU-to-GPU Desktop Duplication first.
        let need_new_dupl = self.duplicator.as_ref().is_none_or(|d| !d.contains(cx, cy));
        if need_new_dupl {
            let can_retry = self
                .dupl_retry_after
                .is_none_or(|t| std::time::Instant::now() >= t);
            if can_retry {
                self.duplicator =
                    match DesktopDuplicator::new(&self.device, &self.dxgi_device, cx, cy) {
                        Ok(d) => {
                            self.dupl_retry_after = None;
                            Some(d)
                        }
                        Err(_) => {
                            self.dupl_retry_after =
                                Some(std::time::Instant::now() + std::time::Duration::from_secs(1));
                            None
                        }
                    };
            }
        }

        if let (Some(dupl), Some(b)) = (self.duplicator.as_mut(), self.backdrop.as_ref()) {
            match dupl.update_patch(
                &self.context,
                &b.texture,
                x,
                y,
                size,
                rect_changed || !self.backdrop_valid,
            ) {
                Ok(updated) => {
                    if updated {
                        self.backdrop_valid = true;
                        self.last_patch_rect = (x, y, size);
                    }
                    // If the monitor had no new frame and we already hold a valid patch,
                    // keep reusing the cached GPU texture at zero cost.
                    return self.backdrop_valid;
                }
                Err(_) => {
                    // Access lost (mode switch / fullscreen transition / UAC); retry cleanly.
                    self.duplicator = None;
                    self.dupl_retry_after =
                        Some(std::time::Instant::now() + std::time::Duration::from_millis(500));
                }
            }
        }

        // Fallback: targeted BitBlt of the window patch only.
        let ok = self
            .backdrop
            .as_ref()
            .is_some_and(|b| b.capture(&self.context, x, y));
        if ok {
            self.backdrop_valid = true;
            self.last_patch_rect = (x, y, size);
        }
        ok
    }

    pub fn draw(&mut self, size: u32, params: [f32; 16]) -> Result<()> {
        self.draw_with_refraction(size, params, [0.; 4], [0.; 4])
    }

    pub fn draw_interactive(
        &mut self,
        size: u32,
        base: [f32; 16],
        interaction: [f32; 4],
    ) -> Result<()> {
        self.draw_with_refraction(size, base, interaction, [0.; 4])
    }

    pub fn draw_with_refraction(
        &mut self,
        size: u32,
        base: [f32; 16],
        interaction: [f32; 4],
        refraction: [f32; 4],
    ) -> Result<()> {
        let mut params = [0f32; 24];
        params[..16].copy_from_slice(&base);
        params[16..20].copy_from_slice(&interaction);
        params[20] = if self.backdrop_valid {
            refraction[0]
        } else {
            0.
        };
        params[21..24].copy_from_slice(&refraction[1..4]);
        if size == 0 {
            return Ok(());
        }
        unsafe {
            // The HWND clips the unused area. Retain the last presented surface
            // across animation frames instead of discarding it on every pixel.
            if size > self.capacity {
                let capacity = size.div_ceil(256) * 256;
                self.context
                    .OMSetRenderTargets(None, None::<&ID3D11DepthStencilView>);
                self.view = [None];
                self.swap.ResizeBuffers(
                    0,
                    capacity,
                    capacity,
                    DXGI_FORMAT_UNKNOWN,
                    DXGI_SWAP_CHAIN_FLAG(0),
                )?;
                self.capacity = capacity;
            }
            self.size = size;
            if self.view[0].is_none() {
                let texture: ID3D11Texture2D = self.swap.GetBuffer(0)?;
                self.device
                    .CreateRenderTargetView(&texture, None, Some(&mut self.view[0]))?;
                // Clear newly allocated back buffers once; subsequent draws overwrite the full viewport.
                if let Some(view) = self.view[0].as_ref() {
                    self.context.ClearRenderTargetView(view, &[0.0; 4]);
                }
            }
            self.context
                .OMSetRenderTargets(Some(&self.view), None::<&ID3D11DepthStencilView>);
            self.context.RSSetViewports(Some(&[D3D11_VIEWPORT {
                TopLeftX: 0.,
                TopLeftY: 0.,
                Width: size as f32,
                Height: size as f32,
                MinDepth: 0.,
                MaxDepth: 1.,
            }]));
            self.context
                .UpdateSubresource(&self.constants, 0, None, params.as_ptr().cast(), 0, 0);
            self.context.Draw(3, 0);
            self.context
                .OMSetRenderTargets(None, None::<&ID3D11DepthStencilView>);
            self.swap.Present(1, DXGI_PRESENT(0)).ok()?;
            Ok(())
        }
    }

    /// Writes a BMP of the last parameters. Re-renders into the current back buffer
    /// before the copy because a flip-model back buffer is undefined after Present.
    pub fn snapshot(&self, path: &std::path::Path) -> Result<()> {
        self.export_frame(path, false)
    }

    fn export_frame(&self, path: &std::path::Path, transparent: bool) -> Result<()> {
        unsafe {
            let texture: ID3D11Texture2D = self.swap.GetBuffer(0)?;
            let mut desc = D3D11_TEXTURE2D_DESC::default();
            texture.GetDesc(&mut desc);
            let mut view = None;
            self.device
                .CreateRenderTargetView(&texture, None, Some(&mut view))?;
            self.context
                .OMSetRenderTargets(Some(&[view]), None::<&ID3D11DepthStencilView>);
            self.context.RSSetViewports(Some(&[D3D11_VIEWPORT {
                TopLeftX: 0.,
                TopLeftY: 0.,
                Width: self.size as f32,
                Height: self.size as f32,
                MinDepth: 0.,
                MaxDepth: 1.,
            }]));
            self.context.Draw(3, 0);
            self.context
                .OMSetRenderTargets(None, None::<&ID3D11DepthStencilView>);
            desc.Usage = D3D11_USAGE_STAGING;
            desc.BindFlags = 0;
            desc.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as u32;
            desc.MiscFlags = 0;
            let mut staging = None;
            self.device
                .CreateTexture2D(&desc, None, Some(&mut staging))?;
            let staging = staging.unwrap();
            self.context.CopyResource(&staging, &texture);
            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            self.context
                .Map(&staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped))?;
            desc.Width = self.size;
            desc.Height = self.size;
            let bytes = (desc.Width as usize) * (desc.Height as usize) * 4;
            let mut bmp = Vec::with_capacity(54 + bytes);
            bmp.extend_from_slice(b"BM");
            bmp.extend_from_slice(&((54 + bytes) as u32).to_le_bytes());
            bmp.extend_from_slice(&[0; 4]);
            bmp.extend_from_slice(&54u32.to_le_bytes());
            bmp.extend_from_slice(&40u32.to_le_bytes());
            bmp.extend_from_slice(&(desc.Width as i32).to_le_bytes());
            bmp.extend_from_slice(&(-(desc.Height as i32)).to_le_bytes());
            bmp.extend_from_slice(&1u16.to_le_bytes());
            bmp.extend_from_slice(&32u16.to_le_bytes());
            bmp.extend_from_slice(&[0; 24]);
            for y in 0..desc.Height as usize {
                let row = std::slice::from_raw_parts(
                    (mapped.pData as *const u8).add(y * mapped.RowPitch as usize),
                    desc.Width as usize * 4,
                );
                // Composite the premultiplied surface over a dark checkerboard for inspection.
                for (x, pixel) in row.as_chunks::<4>().0.iter().enumerate() {
                    if transparent {
                        let a = pixel[3] as u32;
                        for v in &pixel[..3] {
                            bmp.push(((*v as u32 * 255 + a / 2) / a.max(1)).min(255) as u8);
                        }
                        bmp.push(pixel[3]);
                        continue;
                    }
                    let bg = if ((x / 16) + (y / 16)) % 2 == 0 {
                        36u16
                    } else {
                        23u16
                    };
                    let inv = 255 - pixel[3] as u16;
                    for channel in &pixel[..3] {
                        bmp.push((*channel as u16 + bg * inv / 255).min(255) as u8);
                    }
                    bmp.push(255);
                }
            }
            self.context.Unmap(&staging, 0);
            std::fs::write(path, bmp).map_err(|e| {
                windows::core::Error::new(
                    windows::core::HRESULT(0x80004005u32 as i32),
                    e.to_string(),
                )
            })?;
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn shaders_compile() {
        assert!(!super::VS_BYTECODE.is_empty());
        assert!(!super::PS_BYTECODE.is_empty());
    }
}

#[cfg(test)]
mod gpu_preview_test {
    use super::*;
    use windows::{
        Win32::{
            System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize},
            UI::WindowsAndMessaging::*,
        },
        core::w,
    };
    #[test]
    #[ignore = "requires a Windows desktop and hardware GPU"]
    fn hardware_preview() {
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().unwrap();
            let hwnd = CreateWindowExW(
                WS_EX_NOREDIRECTIONBITMAP,
                w!("STATIC"),
                w!("preview"),
                WS_POPUP,
                0,
                0,
                512,
                512,
                None,
                None,
                None,
                None,
            )
            .unwrap();
            let mut r = Renderer::new(hwnd, "auto").unwrap();
            r.draw(
                512,
                [
                    1., 0.6, 0., 0., 1., 1., 1., 1., 1., 1., 1., 255., 1., 0.55, 0.2, 0.,
                ],
            )
            .unwrap();
            r.snapshot(&std::env::temp_dir().join("event-horizon-preview.bmp"))
                .unwrap();
            for (name, mass) in [("empty", 0.), ("full", 1.)] {
                for size in [16, 24, 32, 48, 64, 96, 128, 256] {
                    r.draw(
                        size,
                        [
                            1.,
                            mass,
                            0.,
                            0.,
                            0.88 + mass * 0.45,
                            1.,
                            1.,
                            1.,
                            1.,
                            1.,
                            1.,
                            255.,
                            1.,
                            0.49 + mass * 0.21,
                            0.12 + mass * 0.25,
                            0.,
                        ],
                    )
                    .unwrap();
                    r.export_frame(
                        &std::path::PathBuf::from(format!("target/{name}-{size}.bmp")),
                        true,
                    )
                    .unwrap();
                }
            }
            let base = [
                0., 0.06, 0., 0., 1., 1., 1., 1., 1., 1., 1., 255., 1., 0.55, 0.2, 0.,
            ];
            let out = std::path::Path::new("target/motion");
            std::fs::create_dir_all(out).unwrap();
            let mut pull = crate::model::Attraction::default();
            let mut first = None;
            for k in 0..96 {
                let t = k as f32 / 30.;
                let mut args = base;
                args[0] = t;
                let drag = (12..58).contains(&k);
                if drag {
                    pull.aim([0.88 - (t - 0.4) * 0.46, 0.42 - (t - 0.4) * 0.28]);
                }
                if k == 58 {
                    pull.capture = 1.;
                }
                if k >= 58 {
                    args[3] = (-2.2 * (k - 58) as f32 / 30.).exp();
                }
                let input = pull.step(1. / 30., drag);
                let side = 512 - (k * 10i32 - 470).abs().min(464);
                SetWindowPos(
                    hwnd,
                    None,
                    k * 2,
                    30,
                    side,
                    side,
                    SWP_NOACTIVATE | SWP_NOZORDER,
                )
                .unwrap();
                r.draw_interactive(side as u32, args, input).unwrap();
                let tex: ID3D11Texture2D = r.swap.GetBuffer(0).unwrap();
                assert_eq!(first.get_or_insert(tex.clone()), &tex);
                let probe = out.join("probe.bmp");
                r.snapshot(&probe).unwrap();
                let b = std::fs::read(probe).unwrap();
                let mid = 54 + 4 * ((side / 2 * side + side / 2) as usize);
                assert_eq!(&b[mid..mid + 3], &[0, 0, 0]);
                assert!(
                    b[54..]
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .any(|pixel| pixel[0] > 120)
                );
                r.draw_interactive(288, args, input).unwrap();
                r.snapshot(&out.join(format!("{k:03}.bmp"))).unwrap();
            }
            // Verify live desktop lensing path with a synthetic high-contrast grid backdrop.
            let gsize = 384u32;
            let mut grid_px = vec![0u8; (gsize * gsize * 4) as usize];
            for y in 0..gsize {
                for x in 0..gsize {
                    let i = ((y * gsize + x) * 4) as usize;
                    let on_line = x % 24 < 2 || y % 24 < 2;
                    let bg = if on_line {
                        [210u8, 185, 145, 255]
                    } else {
                        [28u8, 32, 42, 255]
                    };
                    grid_px[i..i + 4].copy_from_slice(&bg);
                }
            }
            let b = Backdrop::new(&r.device, gsize).unwrap();
            std::ptr::copy_nonoverlapping(grid_px.as_ptr(), b.bits, grid_px.len());
            r.context
                .UpdateSubresource(&b.texture, 0, None, b.bits.cast(), gsize * 4, 0);
            r.context.PSSetShaderResources(0, Some(&b.srv));
            r.backdrop = Some(b);
            r.backdrop_valid = true;
            let mut pull = crate::model::Attraction::default();
            pull.aim([0.75, 0.35]);
            let input = pull.step(0.033, true);
            r.draw_with_refraction(
                gsize,
                [
                    1.5, 0.25, 0.7, 0., 1., 1., 1., 1., 1., 1., 1., 255., 1., 0.55, 0.2, 0.,
                ],
                input,
                [1., 1.2, 0., 0.],
            )
            .unwrap();
            r.snapshot(std::path::Path::new("target/refraction-preview.bmp"))
                .unwrap();
            r.clear_backdrop();
            drop(r);
            DestroyWindow(hwnd).unwrap();
            CoUninitialize();
        }
    }
}

fn select<'a, T>(
    devices: &'a [(T, String, usize)],
    mode: &str,
    owner: Option<usize>,
) -> Option<&'a (T, String, usize)> {
    let key = mode.to_lowercase();
    match key.as_str() {
        "integrated" => devices.iter().min_by_key(|x| x.2),
        "dedicated" => devices.iter().max_by_key(|x| x.2),
        "" | "auto" | "eco" => owner
            .and_then(|i| devices.get(i))
            .or_else(|| devices.first()),
        _ => devices.iter().find(|x| x.1.to_lowercase().contains(&key)),
    }
}
#[test]
fn simulated_adapters() {
    let cards = [(0, "Intel".to_string(), 128), (1, "RTX".to_string(), 12288)];
    for (mode, expected) in [
        ("integrated", 0),
        ("dedicated", 1),
        ("auto", 1),
        ("eco", 1),
        ("rtx", 1),
    ] {
        assert_eq!(select(&cards, mode, Some(1)).unwrap().0, expected);
        assert_eq!(select(&cards[1..], mode, None).unwrap().0, 1);
    }
    assert!(select(&cards, "other", None).is_none());
    assert!(select(&cards[..0], "auto", None).is_none());
}
