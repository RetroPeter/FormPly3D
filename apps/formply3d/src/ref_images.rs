//! Referenzbilder: the design's reference images (the kernel's canvases), as textured quads in
//! the 3D view. Their pixels are decoded once and kept until the image changes or is removed.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

use cad_engine::Session;
use cad_engine::doc::canvas::Canvas;
use cad_view_gpu::view::GpuImage;

/// Largest texture side; bigger images are scaled down for the view.
const MAX_SIDE: u32 = 2048;

/// Decoded pixels: (data length they came from, version, size, RGBA).
type Decoded = (usize, u64, [u32; 2], Arc<Vec<u8>>);

thread_local! {
    static PIXELS: RefCell<HashMap<u64, Option<Decoded>>> = RefCell::new(HashMap::new());
    static VERSION: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

fn pixels(c: &Canvas) -> Option<Decoded> {
    PIXELS.with(|m| {
        let mut m = m.borrow_mut();
        if let Some(d) = m.get(&c.id)
            && d.as_ref().is_none_or(|d| d.0 == c.data.len())
        {
            return d.clone();
        }
        let d = decode(c.bytes()).map(|i| {
            let i = if i.width() > MAX_SIDE || i.height() > MAX_SIDE { i.thumbnail(MAX_SIDE, MAX_SIDE) } else { i };
            let rgba = i.to_rgba8();
            let v = VERSION.with(|v| {
                v.set(v.get() + 1);
                v.get()
            });
            (c.data.len(), v, [rgba.width(), rgba.height()], Arc::new(rgba.into_raw()))
        });
        m.insert(c.id, d.clone());
        d
    })
}

fn decode(bytes: &[u8]) -> Option<image::DynamicImage> {
    match image::guess_format(bytes).ok()? {
        image::ImageFormat::Png | image::ImageFormat::Jpeg => image::load_from_memory(bytes).ok(),
        _ => None,
    }
}

/// The visible reference images as GPU quads.
pub fn gpu_images(s: &Session) -> Vec<GpuImage> {
    let doc = &s.doc;
    PIXELS.with(|m| m.borrow_mut().retain(|id, _| doc.canvases.iter().any(|c| c.id == *id)));
    if doc.canvases.is_empty() {
        return Vec::new();
    }
    let (vals, _) = doc.param_values();
    let state = s.model.state();
    doc.canvases
        .iter()
        .filter(|c| c.visible && c.opacity > 0.0)
        .filter_map(|c| {
            let corners = doc.canvas_corners(&vals, c, &state).ok()?;
            let (_, version, size, rgba) = pixels(c)?;
            let corners = corners.map(|p| [p.x as f32, p.y as f32, p.z as f32]);
            Some(GpuImage { id: c.id, version, size, rgba, corners, opacity: c.opacity.clamp(0.0, 1.0) as f32 })
        })
        .collect()
}
