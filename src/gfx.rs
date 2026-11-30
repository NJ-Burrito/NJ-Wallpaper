//! One D3D11 device for every screen: the Iris Xe when present, WARP (software) otherwise.
use windows::core::*;
use windows::Win32::Foundation::HMODULE;
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::Media::MediaFoundation::*;

pub struct Gfx {
    pub device: ID3D11Device,
    pub ctx: ID3D11DeviceContext,
    pub factory: IDXGIFactory2,
    /// Hardware video decode; None on WARP (software decode path).
    pub dxgi_manager: Option<IMFDXGIDeviceManager>,
}

impl Gfx {
    pub fn new() -> Result<Gfx> {
        let force_warp = std::env::var_os("NJW_FORCE_WARP").is_some();
        let hw = if force_warp { None } else {
            create(D3D_DRIVER_TYPE_HARDWARE, D3D11_CREATE_DEVICE_VIDEO_SUPPORT | D3D11_CREATE_DEVICE_BGRA_SUPPORT).ok()
        };
        let (device, ctx, is_hw) = match hw {
            Some((d, c)) => (d, c, true),
            // WARP has no video support (spike: 0x887A0004 with VIDEO_SUPPORT).
            None => { let (d, c) = create(D3D_DRIVER_TYPE_WARP, D3D11_CREATE_DEVICE_BGRA_SUPPORT)?; (d, c, false) }
        };
        unsafe {
            let mt: ID3D11Multithread = device.cast()?;
            let _ = mt.SetMultithreadProtected(true);
            // one queued frame: Present(n) then waits for the screen's refresh, which paces animation evenly
            let _ = device.cast::<IDXGIDevice1>()?.SetMaximumFrameLatency(1);
            let factory: IDXGIFactory2 = device.cast::<IDXGIDevice>()?.GetAdapter()?.GetParent()?;
            let dxgi_manager = if is_hw {
                let mut token = 0u32;
                let mut m: Option<IMFDXGIDeviceManager> = None;
                MFCreateDXGIDeviceManager(&mut token, &mut m)?;
                let m = m.unwrap();
                m.ResetDevice(&device, token)?;
                Some(m)
            } else { None };
            Ok(Gfx { device, ctx, factory, dxgi_manager })
        }
    }

    pub fn is_warp(&self) -> bool { self.dxgi_manager.is_none() }
}

fn create(kind: D3D_DRIVER_TYPE, flags: D3D11_CREATE_DEVICE_FLAG) -> Result<(ID3D11Device, ID3D11DeviceContext)> {
    let mut d = None;
    let mut c = None;
    unsafe {
        D3D11CreateDevice(None, kind, HMODULE::default(), flags, Some(&[D3D_FEATURE_LEVEL_11_0]),
            D3D11_SDK_VERSION, Some(&mut d), None, Some(&mut c))?;
    }
    Ok((d.unwrap(), c.unwrap()))
}
