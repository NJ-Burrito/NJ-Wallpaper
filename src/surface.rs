//! One child window + swapchain per monitor, inside the desktop WorkerW.
use crate::gfx::Gfx;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;

pub struct Surface {
    pub hwnd: HWND,
    pub swap: IDXGISwapChain1,
    /// Backbuffer size in pixels (monitor size × quality scale).
    pub size: (i32, i32),
}

extern "system" fn wndproc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if m == WM_ERASEBKGND { return LRESULT(1); }
    unsafe { DefWindowProcW(h, m, w, l) }
}

fn register_class() -> Result<()> {
    static ONCE: std::sync::Once = std::sync::Once::new();
    let mut res = Ok(());
    ONCE.call_once(|| unsafe {
        let hinst = match GetModuleHandleW(None) { Ok(h) => h, Err(e) => { res = Err(e); return; } };
        let wc = WNDCLASSW { lpfnWndProc: Some(wndproc), hInstance: hinst.into(), lpszClassName: w!("NJWallpaperSurface"), ..Default::default() };
        RegisterClassW(&wc);
    });
    res
}

impl Surface {
    /// `rect` is in the parent's client coordinates; `scale` is the quality render scale.
    pub fn new(gfx: &Gfx, parent: HWND, rect: RECT, scale: f32) -> Result<Surface> {
        register_class()?;
        let (w, h) = (rect.right - rect.left, rect.bottom - rect.top);
        let size = (((w as f32) * scale).round().max(1.0) as i32, ((h as f32) * scale).round().max(1.0) as i32);
        unsafe {
            let hwnd = CreateWindowExW(WS_EX_NOACTIVATE, w!("NJWallpaperSurface"), w!("NJ-Wallpaper"),
                WS_CHILD | WS_VISIBLE | WS_DISABLED, rect.left, rect.top, w, h, parent, None,
                GetModuleHandleW(None)?, None)?;
            let sd = DXGI_SWAP_CHAIN_DESC1 {
                Width: size.0 as u32, Height: size.1 as u32, Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: 2, Scaling: DXGI_SCALING_STRETCH, SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD,
                ..Default::default()
            };
            let swap = gfx.factory.CreateSwapChainForHwnd(&gfx.device, hwnd, &sd, None, None)?;
            Ok(Surface { hwnd, swap, size })
        }
    }

    pub fn backbuffer(&self) -> Result<ID3D11Texture2D> { unsafe { self.swap.GetBuffer(0) } }

    pub fn clear(&self, gfx: &Gfx) -> Result<()> { self.clear_rgb(gfx, [0; 3]) }

    /// Fill the backbuffer with one colour (the letterbox colour).
    pub fn clear_rgb(&self, gfx: &Gfx, rgb: [u8; 3]) -> Result<()> {
        unsafe {
            let bb = self.backbuffer()?;
            let mut rtv = None;
            gfx.device.CreateRenderTargetView(&bb, None, Some(&mut rtv))?;
            let c = |v: u8| v as f32 / 255.0;
            gfx.ctx.ClearRenderTargetView(&rtv.unwrap(), &[c(rgb[0]), c(rgb[1]), c(rgb[2]), 1.0]);
        }
        Ok(())
    }

    /// Copy BGRA rows into the backbuffer at `dst` (already clipped to the buffer).
    pub fn blit(&self, gfx: &Gfx, dst: RECT, pixels: &[u8], stride: u32) -> Result<()> {
        unsafe {
            let bb = self.backbuffer()?;
            let bx = D3D11_BOX { left: dst.left as u32, top: dst.top as u32, front: 0, right: dst.right as u32, bottom: dst.bottom as u32, back: 1 };
            gfx.ctx.UpdateSubresource(&bb, 0, Some(&bx), pixels.as_ptr() as _, stride, 0);
        }
        Ok(())
    }

    /// A GPU copy of the backbuffer (the still under the frog; FLIP_DISCARD loses it on Present).
    pub fn snapshot(&self, gfx: &Gfx) -> Result<ID3D11Texture2D> {
        unsafe {
            let bb = self.backbuffer()?;
            let mut d = D3D11_TEXTURE2D_DESC::default();
            bb.GetDesc(&mut d);
            d.BindFlags = 0; d.CPUAccessFlags = 0; d.MiscFlags = 0; d.Usage = D3D11_USAGE_DEFAULT;
            let mut t = None;
            gfx.device.CreateTexture2D(&d, None, Some(&mut t))?;
            let t = t.unwrap();
            gfx.ctx.CopyResource(&t, &bb);
            Ok(t)
        }
    }

    pub fn restore(&self, gfx: &Gfx, from: &ID3D11Texture2D) -> Result<()> {
        unsafe { gfx.ctx.CopyResource(&self.backbuffer()?, from); }
        Ok(())
    }

    pub fn present(&self, vsync: u32) -> Result<()> { unsafe { self.swap.Present(vsync, DXGI_PRESENT(0)).ok() } }
}

impl Drop for Surface {
    fn drop(&mut self) { unsafe { let _ = DestroyWindow(self.hwnd); } }
}
