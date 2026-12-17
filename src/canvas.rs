//! Desenho 2D em software (sem usar a placa de vídeo, que fica para o jogo).
use ab_glyph::{Font, FontVec, PxScale, ScaleFont};
use tiny_skia::*;

pub fn rgb(c: u32) -> Color {
    Color::from_rgba8((c >> 16) as u8, (c >> 8) as u8, c as u8, 255)
}

pub fn rgba(c: u32, a: u8) -> Color {
    Color::from_rgba8((c >> 16) as u8, (c >> 8) as u8, c as u8, a)
}

pub struct Canvas<'a> {
    pub pix: Pixmap,
    pub scale: f32,
    /// Deslocamento aplicado a tudo que é desenhado (unidades lógicas).
    pub off: (f32, f32),
    font: &'a FontVec,
}

#[derive(Clone, Copy)]
pub struct Area {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Area {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Area { x, y, w, h }
    }
    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }
}

fn rounded(a: Area, r: f32) -> Option<Path> {
    let r = r.min(a.w / 2.0).min(a.h / 2.0);
    let (l, t, rr, b) = (a.x, a.y, a.x + a.w, a.y + a.h);
    let c = r * 0.4477; // distância do ponto de controle até o canto, para um arco de círculo
    let mut p = PathBuilder::new();
    p.move_to(l + r, t);
    p.line_to(rr - r, t);
    p.cubic_to(rr - c, t, rr, t + c, rr, t + r);
    p.line_to(rr, b - r);
    p.cubic_to(rr, b - c, rr - c, b, rr - r, b);
    p.line_to(l + r, b);
    p.cubic_to(l + c, b, l, b - c, l, b - r);
    p.line_to(l, t + r);
    p.cubic_to(l, t + c, l + c, t, l + r, t);
    p.close();
    p.finish()
}

impl<'a> Canvas<'a> {
    /// `w` e `h` são em unidades lógicas; a imagem final é multiplicada por `scale`.
    pub fn new(w: f32, h: f32, scale: f32, font: &'a FontVec) -> Self {
        let size = |v: f32| ((v * scale).round() as u32).clamp(1, 8192);
        let pix = Pixmap::new(size(w), size(h)).expect("sem memória para o desenho");
        Canvas { pix, scale, off: (0.0, 0.0), font }
    }

    fn paint(color: Color) -> Paint<'static> {
        let mut paint = Paint::default();
        paint.set_color(color);
        paint.anti_alias = true;
        paint
    }

    fn transform(&self) -> Transform {
        Transform::from_translate(self.off.0, self.off.1).post_scale(self.scale, self.scale)
    }

    pub fn fill_path(&mut self, path: Option<Path>, color: Color) {
        if let Some(path) = path {
            let t = self.transform();
            self.pix.fill_path(&path, &Self::paint(color), FillRule::Winding, t, None);
        }
    }

    pub fn stroke_path(&mut self, path: Option<Path>, color: Color, width: f32) {
        if let Some(path) = path {
            let t = self.transform();
            let stroke = Stroke { width, line_cap: LineCap::Round, ..Stroke::default() };
            self.pix.stroke_path(&path, &Self::paint(color), &stroke, t, None);
        }
    }

    pub fn rect(&mut self, a: Area, radius: f32, fill: Color, edge: Color) {
        self.fill_path(rounded(a, radius), fill);
        self.stroke_path(rounded(a, radius), edge, 2.0);
    }

    pub fn fill(&mut self, a: Area, radius: f32, color: Color) {
        self.fill_path(rounded(a, radius), color);
    }

    pub fn text_width(&self, text: &str, size: f32) -> f32 {
        let f = self.font.as_scaled(PxScale::from(size));
        text.chars().map(|c| f.h_advance(f.glyph_id(c))).sum()
    }

    /// Texto centralizado na área.
    pub fn label(&mut self, a: Area, text: &str, size: f32, color: Color) {
        let x = a.x + (a.w - self.text_width(text, size)) / 2.0;
        self.text(x, a.y + a.h / 2.0, text, size, color);
    }

    /// `x` à esquerda, `middle` no centro vertical.
    pub fn text(&mut self, x: f32, middle: f32, text: &str, size: f32, color: Color) {
        let font = self.font.as_scaled(PxScale::from(size * self.scale));
        let baseline = ((middle + self.off.1) * self.scale + (font.ascent() + font.descent()) / 2.0).round();
        let mut pen = (x + self.off.0) * self.scale;
        let (w, h) = (self.pix.width() as i32, self.pix.height() as i32);
        let src = color.to_color_u8();
        for c in text.chars() {
            let mut glyph = font.scaled_glyph(c);
            glyph.position = ab_glyph::point(pen.round(), baseline);
            pen += font.h_advance(glyph.id);
            let Some(outline) = self.font.outline_glyph(glyph) else { continue };
            let b = outline.px_bounds();
            let data = self.pix.data_mut();
            outline.draw(|gx, gy, coverage| {
                let (px, py) = (b.min.x as i32 + gx as i32, b.min.y as i32 + gy as i32);
                if px < 0 || py < 0 || px >= w || py >= h {
                    return;
                }
                let alpha = coverage.clamp(0.0, 1.0) * src.alpha() as f32 / 255.0;
                let i = ((py * w + px) * 4) as usize;
                for (n, channel) in [src.red(), src.green(), src.blue(), 255].into_iter().enumerate() {
                    data[i + n] = (channel as f32 * alpha + data[i + n] as f32 * (1.0 - alpha)).round() as u8;
                }
            });
        }
    }

    /// Pixels no formato que o Windows espera (BGRA pré-multiplicado).
    pub fn to_bgra(&self, out: &mut [u8]) {
        for (dst, src) in out.chunks_exact_mut(4).zip(self.pix.data().chunks_exact(4)) {
            dst.copy_from_slice(&[src[2], src[1], src[0], src[3]]);
        }
    }
}
