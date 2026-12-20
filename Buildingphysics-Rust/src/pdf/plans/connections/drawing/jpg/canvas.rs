//! RGB output for a single drawing. All coordinates arrive in the A3
//! point system. The model-to-paper transform is shared with the PDF.
use super::*;
use ab_glyph::{Font as _, FontRef, GlyphId, point};
use ab_glyph_rasterizer::Rasterizer;
use image::{
    Rgb, RgbImage,
    codecs::jpeg::{JpegEncoder, PixelDensity},
};

const PIXELS: f32 = 2.;
const ORIGIN: DVec2 = DVec2::new(80., 20.);
const WHITE: Rgb<u8> = Rgb([255; 3]);

fn color(rgb: &str) -> Rgb<u8> {
    let mut values = rgb.split_ascii_whitespace();
    Rgb(std::array::from_fn(|_| {
        (values.next().unwrap().parse::<f32>().unwrap() * 255.).round() as u8
    }))
}

fn blend(img: &mut RgbImage, x: i32, y: i32, ink: Rgb<u8>, alpha: f32) {
    if alpha <= 0. || x < 0 || y < 0 {
        return;
    }
    if let Some(dst) = img.get_pixel_mut_checked(x as _, y as _) {
        let a = alpha.min(1.);
        for (c, v) in dst.0.iter_mut().zip(ink.0) {
            *c = (*c as f32 + (v as f32 - *c as f32) * a).round() as u8;
        }
    }
}

pub(super) struct Canvas {
    img: RgbImage,
    fonts: [Font; 2],
    faces: [FontRef<'static>; 2],
    raster: Rasterizer,
}

impl Canvas {
    pub(super) fn new() -> Result<Self> {
        Ok(Self {
            img: RgbImage::from_pixel(2200, 1600, WHITE),
            fonts: [
                Font::new("Inter-Regular", REG)?,
                Font::new("Inter-SemiBold", BOLD)?,
            ],
            faces: [
                FontRef::try_from_slice(REG)?,
                FontRef::try_from_slice(BOLD)?,
            ],
            raster: Rasterizer::new(0, 0),
        })
    }

    pub(super) fn encode(&self) -> Result<Vec<u8>> {
        let mut bytes = Vec::new();
        let mut encoder = JpegEncoder::new_with_quality(&mut bytes, 92);
        encoder.set_pixel_density(PixelDensity::dpi(508));
        encoder.encode_image(&self.img)?;
        Ok(bytes)
    }

    fn polygon(&mut self, pts: &[DVec2], ink: Rgb<u8>) {
        if pts.len() < 3 {
            return;
        }
        let (lo, hi) = pts
            .iter()
            .fold((pts[0], pts[0]), |(lo, hi), &v| (lo.min(v), hi.max(v)));
        let lo = lo.floor() - 1.;
        let size = hi.ceil() + 1. - lo;
        if !size.is_finite() || size.x > 2204. || size.y > 1604. {
            return;
        }
        self.raster.reset(size.x as usize, size.y as usize);
        let point = |p: DVec2| ab_glyph_rasterizer::point((p.x - lo.x) as f32, (p.y - lo.y) as f32);
        let mut last = *pts.last().unwrap();
        for &p in pts {
            self.raster.draw_line(point(last), point(p));
            last = p;
        }
        self.raster.for_each_pixel_2d(|x, y, a| {
            blend(
                &mut self.img,
                lo.x as i32 + x as i32,
                lo.y as i32 + y as i32,
                ink,
                a,
            )
        });
    }

    fn segment(&mut self, a: DVec2, b: DVec2, width: f32, ink: Rgb<u8>) {
        let dir = (b - a).normalize_or_zero() * (width * PIXELS * 0.5) as f64;
        let delta = dir.perp();
        self.polygon(
            &[
                a - dir - delta,
                b + dir - delta,
                b + dir + delta,
                a - dir + delta,
            ],
            ink,
        );
    }

    /// The table and the drawing use the embedded Inter advances, including
    /// absent characters and ellipses, exactly as in the PDF.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn text(
        &mut self,
        x: f32,
        y: f32,
        s: &str,
        pt: f32,
        style: usize,
        rgb: &str,
        limit: f32,
    ) {
        let font = &self.fonts[style];
        let face = &self.faces[style];
        let text = font.fitted(s, pt, limit);
        let ink = color(rgb);
        let pixels = pt * PIXELS;
        let scale = pixels * face.height_unscaled() / font.face.units_per_em() as f32;
        let mut pos = point(
            (x - ORIGIN.x as f32) * PIXELS,
            (y - ORIGIN.y as f32) * PIXELS,
        );
        for c in text.chars() {
            let id = font.g(c).0;
            if let Some(g) = face.outline_glyph(GlyphId(id).with_scale_and_position(scale, pos)) {
                let p = g.px_bounds().min;
                g.draw(|x, y, a| {
                    blend(
                        &mut self.img,
                        p.x as i32 + x as i32,
                        p.y as i32 + y as i32,
                        ink,
                        a,
                    )
                });
            }
            pos.x += font.width(id) * pixels;
        }
    }
}

impl Plot for Canvas {
    fn shape(&mut self, pts: &[DVec2], stroke: &str, sw: f32, fill: Option<&str>) {
        let pixels = pts
            .iter()
            .map(|p| (*p - ORIGIN) * PIXELS as f64)
            .collect::<Vec<_>>();
        let ink = color(stroke);
        if let Some(fill) = fill
            && pixels.len() >= 3
        {
            self.polygon(&pixels, color(fill));
            self.segment(pixels[0], *pixels.last().unwrap(), sw, ink);
        }
        for pair in pixels.windows(2) {
            self.segment(pair[0], pair[1], sw, ink);
        }
    }
    fn width(&self, name: &str) -> f32 {
        self.fonts[1].measure(name, 9.)
    }
    fn leader(&mut self, a: (f32, f32), b: (f32, f32)) {
        let pt = |(x, y): (f32, f32)| DVec2::new(x as _, y as _);
        self.shape(&[pt(a), pt(b)], SLATE, 0.52, None);
    }
    fn block(&mut self, x: f32, y: f32, w: f32, h: f32, rgb: &str) {
        let ink = color(rgb);
        let p = (DVec2::new(x as _, y as _) - ORIGIN) * PIXELS as f64;
        let hi = p + DVec2::new(w as _, h as _) * PIXELS as f64;
        for i in p.y.round() as u32..(hi.y.round() as u32).min(self.img.height()) {
            for j in p.x.round() as u32..(hi.x.round() as u32).min(self.img.width()) {
                self.img.put_pixel(j, i, ink);
            }
        }
    }
    fn label(&mut self, x: f32, y: f32, name: &str, rgb: &str, width: f32) {
        self.text(x, y, name, 9., 1, rgb, width)
    }
}
