//! Test-only software painter for the app's egui meshes. No display server,
//! graphics context, winit event loop or mock UI is needed.
#![cfg(test)]

use eframe::egui::{
    self,
    epaint::{ImageDelta, Primitive, Vertex},
    Color32, Context, ImageData, Pos2, Rect, TextureFilter, TextureId, TextureOptions,
    TextureWrapMode, ViewportId,
};
use std::collections::HashMap;

struct Texture {
    size: [usize; 2],
    pixels: Vec<Color32>,
    options: TextureOptions,
}

type Atlas = HashMap<TextureId, Texture>;
type Pixel = [u8; 4];
type Color = [f32; 4];

fn upload(atlas: &mut Atlas, id: TextureId, delta: ImageDelta) {
    let [w, h] = delta.image.size();
    let pixels = match delta.image {
        ImageData::Color(image) => image.pixels.clone(),
        ImageData::Font(font) => font.srgba_pixels(None).collect(),
    };
    assert_eq!(pixels.len(), w * h);
    if let Some([x, y]) = delta.pos {
        let tex = atlas.get_mut(&id).expect("Patch without a texture");
        let [stride, height] = tex.size;
        assert!(x + w <= stride && y + h <= height);
        for (row, data) in pixels.chunks_exact(w).enumerate() {
            let start = (row + y) * stride + x;
            tex.pixels[start..start + w].copy_from_slice(data);
        }
        tex.options = delta.options;
    } else {
        atlas.insert(
            id,
            Texture {
                size: [w, h],
                pixels,
                options: delta.options,
            },
        );
    }
}

impl Texture {
    fn index(&self, n: i32, len: usize) -> usize {
        let len = len as i32;
        let result = match self.options.wrap_mode {
            TextureWrapMode::ClampToEdge => n.clamp(0, len - 1),
            TextureWrapMode::Repeat => n.rem_euclid(len),
            TextureWrapMode::MirroredRepeat => {
                let i = n.rem_euclid(2 * len);
                i.min(2 * len - i - 1)
            }
        };
        result as usize
    }

    fn texel(&self, x: i32, y: i32) -> Color {
        let [w, h] = self.size;
        self.pixels[self.index(y, h) * w + self.index(x, w)]
            .to_array()
            .map(f32::from)
    }

    fn sample(&self, uv: Pos2, filter: TextureFilter) -> Color {
        let u = uv.x * self.size[0] as f32;
        let v = uv.y * self.size[1] as f32;
        if filter == TextureFilter::Nearest {
            return self.texel(u.floor() as i32, v.floor() as i32);
        }
        // Normalized texture coordinates refer to texel *centers* at i + 0.5.
        let x = (u - 0.5).floor() as i32;
        let y = (v - 0.5).floor() as i32;
        let tx = u - 0.5 - x as f32;
        let ty = v - 0.5 - y as f32;
        let a = self.texel(x, y);
        if tx == 0.0 && ty == 0.0 {
            return a;
        }
        let b = self.texel(x + 1, y);
        let c = self.texel(x, y + 1);
        let d = self.texel(x + 1, y + 1);
        std::array::from_fn(|i| {
            let top = a[i] + tx * (b[i] - a[i]);
            let bottom = c[i] + tx * (d[i] - c[i]);
            top + ty * (bottom - top)
        })
    }
}

// Edge equations in 1/256-pixel units make shared edges exact even when the
// winding is inconsistent. Only the top/left triangle owns a sample on a seam.
const SCALE: i64 = 256;
type Point = [i64; 2];
struct Edge {
    dx: i64,
    dy: i64,
    constant: i64,
    threshold: i64,
}

impl Edge {
    fn new([x0, y0]: Point, [x1, y1]: Point) -> Self {
        let dx = y0 - y1;
        let dy = x1 - x0;
        let top_left = dx > 0 || (dx == 0 && dy > 0);
        Self {
            dx,
            dy,
            constant: x0 * y1 - x1 * y0,
            threshold: i64::from(!top_left),
        }
    }
    fn at(&self, [x, y]: Point) -> i64 {
        self.dx * x + self.dy * y + self.constant
    }
}

fn blend(dst: &mut Pixel, src: Color) {
    // egui_glow modulates colors and blends premultiplied alpha in gamma space.
    let keep = 1.0 - src[3] / 255.0;
    for i in 0..4 {
        dst[i] = (src[i] + keep * dst[i] as f32 + 0.5) as u8;
    }
}

fn triangle(
    framebuffer: &mut [Pixel],
    width: usize,
    clip: Rect,
    tex: &Texture,
    [a, mut b, mut c]: [Vertex; 3],
) {
    let point =
        |pos: Pos2| [pos.x, pos.y].map(|n| (n.clamp(-1e6, 1e6) * SCALE as f32).round() as i64);
    let p = point(a.pos);
    let mut q = point(b.pos);
    let mut r = point(c.pos);
    let area = Edge::new(p, q).at(r);
    if area == 0 {
        return;
    }
    if area < 0 {
        std::mem::swap(&mut q, &mut r);
        std::mem::swap(&mut b, &mut c);
    }
    let bounds = Rect::from_min_max(a.pos.min(b.pos).min(c.pos), a.pos.max(b.pos).max(c.pos))
        .intersect(clip);
    if !bounds.is_positive() {
        return;
    }
    let x0 = bounds.left().floor() as usize;
    let x1 = bounds.right().ceil() as usize;
    let y0 = bounds.top().floor() as usize;
    let y1 = bounds.bottom().ceil() as usize;
    let edges = [Edge::new(q, r), Edge::new(r, p), Edge::new(p, q)];
    let scale = 1.0 / area.unsigned_abs() as f32;
    let [ca, cb, cc] = [a, b, c].map(|v| v.color.to_array().map(f32::from));
    let flat_uv = a.uv == b.uv && a.uv == c.uv;
    let flat_color = a.color == b.color && a.color == c.color;
    let ub = b.uv - a.uv;
    let uc = c.uv - a.uv;
    let texel_area = (ub.x * uc.y - ub.y * uc.x).abs() * tex.pixels.len() as f32;
    let filter = if texel_area > area.unsigned_abs() as f32 / (SCALE * SCALE) as f32 {
        tex.options.minification
    } else {
        tex.options.magnification
    };
    let solid = (flat_uv && flat_color).then(|| {
        let t = tex.sample(a.uv, filter);
        std::array::from_fn::<_, 4, _>(|i| t[i] * ca[i] / 255.0)
    });
    let opaque = solid
        .filter(|s| s[3] == 255.0)
        .map(|s| s.map(|v| (v + 0.5) as u8));
    for y in y0..y1 {
        let center = [x0 as i64 * SCALE + SCALE / 2, y as i64 * SCALE + SCALE / 2];
        let mut e = edges.each_ref().map(|f| f.at(center));
        for dst in &mut framebuffer[y * width + x0..y * width + x1] {
            if e[0] >= edges[0].threshold
                && e[1] >= edges[1].threshold
                && e[2] >= edges[2].threshold
            {
                if let Some(pixel) = opaque {
                    *dst = pixel;
                } else if let Some(src) = solid {
                    blend(dst, src);
                } else {
                    let wb = e[1] as f32 * scale;
                    let wc = e[2] as f32 * scale;
                    let uv = a.uv + ub * wb + uc * wc;
                    let t = tex.sample(uv, filter);
                    let src = std::array::from_fn(|i| {
                        let tint = ca[i] + (cb[i] - ca[i]) * wb + (cc[i] - ca[i]) * wc;
                        tint * t[i] / 255.0
                    });
                    blend(dst, src);
                }
            }
            e[0] += edges[0].dx * SCALE;
            e[1] += edges[1].dx * SCALE;
            e[2] += edges[2].dx * SCALE;
        }
    }
}

fn capture(width: usize, height: usize, mut render: impl FnMut(&Context)) -> Vec<Pixel> {
    assert!(width > 0 && height > 0);
    let ctx = Context::default();
    let mut atlas = Atlas::new();
    let physical = egui::vec2(width as f32, height as f32);
    let mut pixels = vec![[0; 4]; width * height];
    // The first pass can install fonts. The second resolves layout. Apply
    // each frame's atlas updates, but only rasterize the settled third frame.
    for frame in 0..3 {
        let size = physical / ctx.zoom_factor();
        let rect = Rect::from_min_size(Pos2::ZERO, size);
        let mut input = egui::RawInput {
            screen_rect: Some(rect),
            max_texture_side: Some(4096),
            time: Some(frame as f64 * 0.25),
            ..Default::default()
        };
        let viewport = input.viewports.get_mut(&ViewportId::ROOT).unwrap();
        viewport.native_pixels_per_point = Some(1.0);
        viewport.monitor_size = Some(size);
        viewport.inner_rect = Some(rect);
        viewport.outer_rect = Some(rect);
        viewport.focused = Some(true);
        let output = ctx.run(input, &mut render);
        for (id, delta) in output.textures_delta.set {
            upload(&mut atlas, id, delta);
        }
        if frame == 2 {
            let ppp = output.pixels_per_point;
            let scissor = |p: Pos2| {
                egui::pos2(
                    (p.x * ppp).round().clamp(0.0, physical.x),
                    (p.y * ppp).round().clamp(0.0, physical.y),
                )
            };
            for item in ctx.tessellate(output.shapes, ppp) {
                let clip =
                    Rect::from_min_max(scissor(item.clip_rect.min), scissor(item.clip_rect.max));
                let Primitive::Mesh(mut mesh) = item.primitive else {
                    panic!("An egui GPU callback cannot be captured by the software painter");
                };
                let tex = &atlas[&mesh.texture_id];
                for v in &mut mesh.vertices {
                    v.pos = v.pos * ppp;
                }
                for indices in mesh.triangles() {
                    let vertices = indices.map(|index| mesh.vertices[index as usize]);
                    triangle(&mut pixels, width, clip, tex, vertices);
                }
            }
        }
        for id in output.textures_delta.free {
            atlas.remove(&id);
        }
    }
    pixels
}

/// Render the supplied native UI into a PNG at a fixed physical size.
pub fn shot(path: &str, width: usize, height: usize, render: impl FnMut(&egui::Context)) {
    let mut pixels = capture(width, height, render);
    // PNG stores straight alpha. Only transparent windows need conversion.
    for pixel in &mut pixels {
        if pixel[3] != 255 {
            let [r, g, b, a] = *pixel;
            *pixel = Color32::from_rgba_premultiplied(r, g, b, a).to_srgba_unmultiplied();
        }
    }
    image::save_buffer_with_format(
        path,
        pixels.as_flattened(),
        width as u32,
        height as u32,
        image::ColorType::Rgba8,
        image::ImageFormat::Png,
    )
    .unwrap_or_else(|e| panic!("Saving {path} failed: {e}"));
}

#[test]
fn clips_and_blends_each_shared_edge_once() {
    let pixels = capture(40, 40, |ctx| {
        let p = ctx.layer_painter(egui::LayerId::background());
        let screen = ctx.screen_rect();
        p.rect_filled(screen, 0.0, Color32::WHITE);
        let clip = Rect::from_min_max(egui::pos2(10.0, 10.0), egui::pos2(30.0, 30.0));
        p.with_clip_rect(clip)
            .rect_filled(screen, 0.0, Color32::from_black_alpha(128));
    });
    for y in 0..40 {
        for x in 0..40 {
            let gray = if (10..30).contains(&x) && (10..30).contains(&y) {
                127
            } else {
                255
            };
            assert_eq!(pixels[y * 40 + x], [gray, gray, gray, 255], "x={x} y={y}");
        }
    }
}

#[test]
fn applies_partial_texture_updates_and_uses_the_font_atlas() {
    let mut texture: Option<egui::TextureHandle> = None;
    let pixels = capture(160, 60, |ctx| {
        let tex = texture.get_or_insert_with(|| {
            ctx.load_texture(
                "patch",
                egui::ColorImage::new([2, 1], Color32::RED),
                TextureOptions::NEAREST,
            )
        });
        // The final frame depends on both earlier uploads.
        if ctx.cumulative_pass_nr() == 1 {
            tex.set_partial(
                [1, 0],
                egui::ColorImage::new([1, 1], Color32::GREEN),
                TextureOptions::NEAREST,
            );
        }
        let p = ctx.layer_painter(egui::LayerId::background());
        p.image(
            tex.id(),
            Rect::from_min_size(Pos2::ZERO, egui::vec2(160.0, 20.0)),
            Rect::from_min_max(Pos2::ZERO, egui::pos2(1.0, 1.0)),
            Color32::WHITE,
        );
        p.text(
            egui::pos2(12.0, 24.0),
            egui::Align2::LEFT_TOP,
            "Zak Daily",
            egui::FontId::proportional(20.0),
            Color32::WHITE,
        );
    });
    assert_eq!(pixels[160 * 10 + 30], Color32::RED.to_array());
    assert_eq!(pixels[160 * 10 + 130], Color32::GREEN.to_array());
    let text = &pixels[160 * 24..];
    assert!(text.iter().filter(|p| p[3] > 0).count() > 100);
    assert!(text.iter().any(|p| p[3] > 0 && p[3] < 255));
}

#[test]
fn maps_logical_coordinates_to_physical_pixels_after_zoom() {
    let pixels = capture(80, 40, |ctx| {
        if ctx.cumulative_pass_nr() == 0 {
            ctx.set_pixels_per_point(2.0);
        }
        let p = ctx.layer_painter(egui::LayerId::background());
        p.rect_filled(ctx.screen_rect(), 0.0, Color32::BLUE);
        p.rect_filled(
            Rect::from_min_size(Pos2::ZERO, egui::vec2(20.0, 10.0)),
            0.0,
            Color32::RED,
        );
    });
    assert_eq!(pixels[19 * 80 + 39], Color32::RED.to_array());
    assert_eq!(pixels[20 * 80 + 40], Color32::BLUE.to_array());
    assert_eq!(pixels.last(), Some(&Color32::BLUE.to_array()));
}
