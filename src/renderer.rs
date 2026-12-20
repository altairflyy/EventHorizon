use windows::{
    Win32::{
        Foundation::{HMODULE, HWND},
        Graphics::{
            Direct3D::{
                D3D_DRIVER_TYPE_UNKNOWN, D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST, Fxc::D3DCompile,
                ID3DBlob,
            },
            Direct3D11::*,
            DirectComposition::*,
            Dxgi::{Common::*, *},
        },
    },
    core::{Interface, PCSTR},
};

pub struct Renderer {
    pub name: String,
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    swap: IDXGISwapChain1,
    _composition: IDCompositionDevice,
    _target: IDCompositionTarget,
    _visual: IDCompositionVisual,
    vertex: ID3D11VertexShader,
    pixel: ID3D11PixelShader,
    constants: ID3D11Buffer,
    view: [Option<ID3D11RenderTargetView>; 1],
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
        }
    }
    pub fn new(hwnd: HWND, gpu: &str) -> windows::core::Result<Self> {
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
            let dxgi: IDXGIDevice = device.cast()?;
            let composition: IDCompositionDevice = DCompositionCreateDevice(&dxgi)?;
            let target = composition.CreateTargetForHwnd(hwnd, true)?;
            let visual = composition.CreateVisual()?;
            visual.SetContent(&swap)?;
            target.SetRoot(&visual)?;
            composition.Commit()?;
            let vs = compile(b"vs\0", b"vs_5_0\0")?;
            let ps = compile(b"ps\0", b"ps_5_0\0")?;
            let mut vertex = None;
            let mut pixel = None;
            device.CreateVertexShader(
                blob_bytes(&vs),
                None::<&ID3D11ClassLinkage>,
                Some(&mut vertex),
            )?;
            device.CreatePixelShader(
                blob_bytes(&ps),
                None::<&ID3D11ClassLinkage>,
                Some(&mut pixel),
            )?;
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
                ByteWidth: 80,
                Usage: D3D11_USAGE_DEFAULT,
                BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32,
                CPUAccessFlags: 0,
                MiscFlags: 0,
                StructureByteStride: 0,
            };
            device.CreateBuffer(&buffer, None, Some(&mut constants))?;
            let renderer = Self {
                name,
                device,
                context,
                swap,
                _composition: composition,
                _target: target,
                _visual: visual,
                vertex: vertex.unwrap(),
                pixel: pixel.unwrap(),
                constants: constants.unwrap(),
                view: [None],
                size: 1,
                capacity: 512,
                raster: raster.unwrap(),
            };
            renderer.bind_pipeline();
            Ok(renderer)
        }
    }
    pub fn draw(&mut self, size: u32, params: [f32; 16]) -> windows::core::Result<()> {
        self.draw_interactive(size, params, [0.; 4])
    }
    pub fn draw_interactive(
        &mut self,
        size: u32,
        base: [f32; 16],
        interaction: [f32; 4],
    ) -> windows::core::Result<()> {
        let mut params = [0f32; 20];
        params[..16].copy_from_slice(&base);
        params[16..].copy_from_slice(&interaction);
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
            }
            let view = self.view[0].as_ref().unwrap();
            self.context.ClearRenderTargetView(view, &[0.0; 4]);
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
    pub fn snapshot(&self, path: &std::path::Path) -> windows::core::Result<()> {
        self.export_frame(path, false)
    }
    fn export_frame(&self, path: &std::path::Path, transparent: bool) -> windows::core::Result<()> {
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
            self.context.RSSetState(&self.raster);
            self.context
                .IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            self.context.VSSetShader(&self.vertex, None);
            self.context.PSSetShader(&self.pixel, None);
            self.context
                .PSSetConstantBuffers(0, Some(&[Some(self.constants.clone())]));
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
unsafe fn blob_bytes(blob: &ID3DBlob) -> &[u8] {
    unsafe { std::slice::from_raw_parts(blob.GetBufferPointer().cast(), blob.GetBufferSize()) }
}
unsafe fn compile(entry: &[u8], target: &[u8]) -> windows::core::Result<ID3DBlob> {
    let source = include_bytes!("blackhole.hlsl");
    let mut code = None;
    let mut errors = None;
    unsafe {
        D3DCompile(
            source.as_ptr().cast(),
            source.len(),
            PCSTR::null(),
            None,
            None,
            PCSTR(entry.as_ptr()),
            PCSTR(target.as_ptr()),
            0,
            0,
            &mut code,
            Some(&mut errors),
        )?;
    }
    Ok(code.unwrap())
}

#[cfg(test)]
mod tests {
    #[test]
    fn shaders_compile() {
        unsafe {
            super::compile(b"vs\0", b"vs_5_0\0").expect("vertex shader compilation");
            super::compile(b"ps\0", b"ps_5_0\0").expect("pixel shader compilation");
        }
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
