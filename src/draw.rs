//! Desenho dos dois painéis que ficam sobre o jogo.
use crate::canvas::{rgb, rgba, Area, Canvas};
use crate::config::Config;
use crate::keys::{compact_layout, KEYS};
use crate::pad::*;
use ab_glyph::FontVec;
use tiny_skia::PathBuilder;

const UNIT: f32 = 52.0; // uma tecla em 100%
const PAD: f32 = 6.0;
const WHITE: u32 = 0xffffff;
const DARK: u32 = 0x0a0c12;

pub fn keyboard_size(cfg: &Config) -> (f32, f32) {
    let (_, w, h) = compact_layout(&cfg.keys);
    (w.max(2.0) * UNIT + 2.0 * PAD, h.max(1.0) * UNIT + 2.0 * PAD)
}

pub const GAMEPAD_SIZE: (f32, f32) = (400.0, 270.0);

/// Texto escuro sobre destaque claro, branco sobre o resto.
pub fn text_on(cfg: &Config, on: bool) -> u32 {
    let c = cfg.color;
    let light = ((c >> 16 & 255) * 3 + (c >> 8 & 255) * 6 + (c & 255)) / 10 > 110;
    if on && light { DARK } else { WHITE }
}

fn button(c: &mut Canvas, cfg: &Config, a: Area, radius: f32, on: bool) {
    let fill = if on { rgb(cfg.color) } else { rgba(0x0f121a, 190) };
    let edge = if on { rgb(cfg.color) } else { rgba(WHITE, 90) };
    c.rect(a, radius, fill, edge);
}

fn key(c: &mut Canvas, cfg: &Config, a: Area, radius: f32, on: bool, label: &str, size: f32) {
    button(c, cfg, a, radius, on);
    c.label(a, label, size, rgb(text_on(cfg, on)));
}

fn edit_frame(c: &mut Canvas, cfg: &Config, (w, h): (f32, f32)) {
    c.rect(Area::new(1.0, 1.0, w - 2.0, h - 2.0), 6.0, rgba(0, 110), rgb(cfg.color));
}

pub fn keyboard<'a>(cfg: &Config, pressed: &[usize], editing: bool, dpi: f32, font: &'a FontVec) -> Canvas<'a> {
    let size = keyboard_size(cfg);
    let mut c = Canvas::new(size.0, size.1, cfg.panels[0].scale * dpi, font);
    if editing {
        edit_frame(&mut c, cfg, size);
    }
    for p in compact_layout(&cfg.keys).0 {
        let a = Area::new(PAD + p.x * UNIT + 2.0, PAD + p.y * UNIT + 2.0, p.w * UNIT - 4.0, UNIT - 4.0);
        key(&mut c, cfg, a, 8.0, pressed.contains(&p.key), KEYS[p.key].label, 16.0);
    }
    c
}

/// Setas e símbolos desenhados como formas, para não depender da fonte.
fn symbol(c: &mut Canvas, kind: &str, x: f32, y: f32, r: f32, color: u32) {
    let mut p = PathBuilder::new();
    let line = |p: &mut PathBuilder, points: &[(f32, f32)]| {
        p.move_to(x + points[0].0 * r, y + points[0].1 * r);
        for q in &points[1..] {
            p.line_to(x + q.0 * r, y + q.1 * r);
        }
    };
    match kind {
        "cross" => {
            line(&mut p, &[(-0.8, -0.8), (0.8, 0.8)]);
            line(&mut p, &[(0.8, -0.8), (-0.8, 0.8)]);
        }
        "circle" => p.push_circle(x, y, r),
        "square" => line(&mut p, &[(-0.8, -0.8), (0.8, -0.8), (0.8, 0.8), (-0.8, 0.8), (-0.8, -0.8)]),
        "triangle" => line(&mut p, &[(0.0, -1.0), (0.95, 0.7), (-0.95, 0.7), (0.0, -1.0)]),
        "up" => line(&mut p, &[(-0.8, 0.4), (0.0, -0.5), (0.8, 0.4)]),
        "down" => line(&mut p, &[(-0.8, -0.4), (0.0, 0.5), (0.8, -0.4)]),
        "left" => line(&mut p, &[(0.4, -0.8), (-0.5, 0.0), (0.4, 0.8)]),
        "right" => line(&mut p, &[(-0.4, -0.8), (0.5, 0.0), (-0.4, 0.8)]),
        _ => p.push_circle(x, y, r * 0.5),
    }
    c.stroke_path(p.finish(), rgb(color), 2.5);
}

pub fn gamepad<'a>(cfg: &Config, s: &PadState, editing: bool, dpi: f32, font: &'a FontVec) -> Canvas<'a> {
    let (w, h) = GAMEPAD_SIZE;
    let mut c = Canvas::new(w, h, cfg.panels[1].scale * dpi, font);
    if editing {
        edit_frame(&mut c, cfg, GAMEPAD_SIZE);
    } else if !s.connected {
        return c; // sem controle, nada na tela
    }
    let names = match s.family {
        Family::Xbox => ["LB", "RB", "LT", "RT"],
        Family::PlayStation => ["L1", "R1", "L2", "R2"],
        Family::Nintendo => ["L", "R", "ZL", "ZR"],
    };
    for (x, label, value) in [(40.0, names[2], s.lt), (270.0, names[3], s.rt)] {
        button(&mut c, cfg, Area::new(x, 8.0, 90.0, 30.0), 8.0, false);
        if value > 0.0 {
            c.fill(Area::new(x, 8.0, 90.0 * value, 30.0), 8.0, rgb(cfg.color));
        }
        c.label(Area::new(x, 8.0, 90.0, 30.0), label, 14.0, rgb(text_on(cfg, value > 0.6)));
    }
    let on = |bit: u32| s.buttons & bit != 0;
    key(&mut c, cfg, Area::new(40.0, 44.0, 90.0, 24.0), 8.0, on(LB), names[0], 14.0);
    key(&mut c, cfg, Area::new(270.0, 44.0, 90.0, 24.0), 8.0, on(RB), names[1], 14.0);

    // botões de ação: baixo, direita, esquerda, cima
    for (i, (bit, x, y)) in [(A, 315.0, 146.0), (B, 347.0, 114.0), (X, 283.0, 114.0), (Y, 315.0, 82.0)]
        .into_iter()
        .enumerate()
    {
        let a = Area::new(x, y, 32.0, 32.0);
        button(&mut c, cfg, a, 16.0, on(bit));
        match s.family {
            Family::Xbox => c.label(a, ["A", "B", "X", "Y"][i], 16.0, rgb(text_on(cfg, on(bit)))),
            Family::Nintendo => c.label(a, ["B", "A", "Y", "X"][i], 16.0, rgb(text_on(cfg, on(bit)))),
            Family::PlayStation => symbol(&mut c, ["cross", "circle", "square", "triangle"][i],
                                          x + 16.0, y + 16.0, 7.0, text_on(cfg, on(bit))),
        }
    }
    let icons = [
        (UP, "up", 112.0, 176.0, 28.0, 28.0), (LEFT, "left", 84.0, 204.0, 28.0, 28.0),
        (RIGHT, "right", 140.0, 204.0, 28.0, 28.0), (DOWN, "down", 112.0, 232.0, 28.0, 28.0),
        (BACK, "left", 150.0, 108.0, 34.0, 22.0), (START, "right", 216.0, 108.0, 34.0, 22.0),
        (GUIDE, "dot", 186.0, 72.0, 28.0, 28.0),
    ];
    for (bit, kind, x, y, bw, bh) in icons {
        button(&mut c, cfg, Area::new(x, y, bw, bh), 8.0, on(bit));
        symbol(&mut c, kind, x + bw / 2.0, y + bh / 2.0, 6.0, text_on(cfg, on(bit)));
    }
    for (bit, label, cx, cy, ax, ay) in [(LS, "L", 82.0, 126.0, s.lx, s.ly), (RS, "R", 262.0, 214.0, s.rx, s.ry)] {
        button(&mut c, cfg, Area::new(cx - 40.0, cy - 40.0, 80.0, 80.0), 40.0, false);
        let knob = Area::new(cx + ax * 18.0 - 20.0, cy + ay * 18.0 - 20.0, 40.0, 40.0);
        key(&mut c, cfg, knob, 20.0, on(bit), label, 14.0);
    }
    c
}
