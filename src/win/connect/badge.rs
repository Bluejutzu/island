//! A repository's own icon, out of its files.

use island::connect::change::safe;
use island::connect::favicon::{drawn, find, is_square, lighten};
use windows::Win32::Foundation::E_FAIL;
use windows::Win32::Graphics::Direct2D::Common::{
    D2D_SIZE_F, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_RENDER_TARGET_PROPERTIES, D2D1CreateFactory,
    ID2D1DeviceContext5, ID2D1Factory,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPBGRA, IWICImagingFactory,
    WICBitmapCacheOnLoad,
};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::UI::Shell::SHCreateMemStream;
use windows::core::{Error, Interface, Result, w};
use windows_numerics::Matrix3x2;

use super::github::{RAW, page};
use crate::win::desk::carry::Picture;
use crate::win::draw::images;
use crate::win::music::stats::sized;

/// The first that fits, or none if it has no icon of its own.
pub fn own(repo: &str, key: &str, side: u32) -> Option<Picture> {
    let files = page(&format!("repos/{repo}/git/trees/HEAD?recursive=1"), key, RAW).ok()?;
    let name = repo.split('/').next_back()?;
    find(&files, name).iter().find_map(|path| {
        let parts: Vec<_> = path.split('/').map(safe).collect();
        let at = format!("repos/{repo}/contents/{}", parts.join("/"));
        images::load_by(&at, || page(&at, key, RAW), |data| icon(data, side)).ok()
    })
}

fn icon(data: &[u8], side: u32) -> Result<Picture> {
    let text = std::str::from_utf8(data).ok().filter(|t| t.contains("<svg"));
    let mut p = match text {
        Some(svg) => draw(svg, side)?,
        None => sized(data, side)?,
    };
    if !is_square(p.width, p.height) || p.pixels.iter().all(|p| p[3] < 16) {
        return Err(Error::from_hresult(E_FAIL));
    }
    lighten(&mut p.pixels);
    Ok(p)
}

fn draw(svg: &str, side: u32) -> Result<Picture> {
    let (wide, high) = drawn(svg).ok_or_else(|| Error::from_hresult(E_FAIL))?;
    let scale = side as f32 / wide.max(high);
    let fit = |v: f32| ((v * scale).round() as u32).max(1);
    let (width, height) = (fit(wide), fit(high));
    unsafe {
        let images: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let bitmap = images.CreateBitmap(
            width,
            height,
            &GUID_WICPixelFormat32bppPBGRA,
            WICBitmapCacheOnLoad,
        )?;
        let factory: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
        let how = D2D1_RENDER_TARGET_PROPERTIES {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: 96.0,
            dpiY: 96.0,
            ..Default::default()
        };
        let paper: ID2D1DeviceContext5 =
            factory.CreateWicBitmapRenderTarget(&bitmap, &how)?.cast()?;
        let stream = SHCreateMemStream(Some(svg.as_bytes()));
        let stream = stream.ok_or_else(|| Error::from_hresult(E_FAIL))?;
        let drawing = paper.CreateSvgDocument(&stream, D2D_SIZE_F { width: wide, height: high })?;
        // it fills the space it has, however large it says it is
        if svg.contains("viewBox")
            && let Ok(root) = drawing.GetRoot()
        {
            let _ = (root.RemoveAttribute(w!("width")), root.RemoveAttribute(w!("height")));
        }
        paper.BeginDraw();
        paper.Clear(Some(&D2D1_COLOR_F::default()));
        paper.SetTransform(&Matrix3x2 { m11: scale, m22: scale, ..Default::default() });
        paper.DrawSvgDocument(&drawing);
        paper.EndDraw(None, None)?;
        let mut pixels = vec![[0u8; 4]; (width * height) as usize];
        bitmap.CopyPixels(std::ptr::null(), width * 4, pixels.as_flattened_mut())?;
        Ok(Picture { path: Default::default(), width, height, pixels })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};

    #[test]
    fn draws_an_icon() {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let svg = |more: &str| {
            format!(
                "<svg xmlns=\"http://www.w3.org/2000/svg\" {more} viewBox=\"0 0 8 8\">\
                 <rect width=\"4\" height=\"8\" fill=\"#ff0000\"/></svg>"
            )
        };
        for more in ["", "width=\"2\" height=\"2\"", "width=\"100%\" height=\"100%\""] {
            let p = icon(svg(more).as_bytes(), 32).unwrap();
            assert_eq!((p.width, p.height), (32, 32));
            assert_eq!((p.pixels[33], p.pixels[60]), ([0, 0, 255, 255], [0; 4]), "{more}");
        }
        assert!(icon(b"<svg viewBox=\"0 0 9 3\"></svg>", 32).is_err());
        assert!(icon(b"not a picture", 32).is_err());
    }
}
