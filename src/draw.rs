//! Desenho dos dois painéis que ficam sobre o jogo.
use crate::brawl;
use crate::canvas::{rgb, rgba, Area, Canvas};
use crate::config::Config;
use crate::keys::{compact_layout, look, Placed, KEYS};
use crate::pad::*;
use ab_glyph::FontVec;
use tiny_skia::PathBuilder;

const UNIT: f32 = 52.0; // uma tecla em 100%
const PAD: f32 = 6.0;
const WHITE: u32 = 0xffffff;
const DARK: u32 = 0x0a0c12;

/// Teclas a desenhar (com a marca de "escolhida"), largura e altura.
/// No modo teclado as posições são as reais e as vizinhas aparecem apagadas.
fn key_layout(cfg: &Config) -> (Vec<(Placed, bool)>, f32, f32) {
    let model = cfg.model;
    let chosen: Vec<_> = cfg.keys.iter().filter_map(|&i| look(model, i)).collect();
    if !cfg.kb_board || chosen.is_empty() {
        let (placed, w, h) = compact_layout(&cfg.keys, model);
        return (placed.into_iter().map(|p| (p, true)).collect(), w, h);
    }
    let left = chosen.iter().fold(f32::MAX, |m, k| m.min(k.x));
    let top = chosen.iter().fold(f32::MAX, |m, k| m.min(k.y));
    let right = chosen.iter().fold(0.0f32, |m, k| m.max(k.x + k.w));
    let bottom = chosen.iter().fold(0.0f32, |m, k| m.max(k.y + 1.0));
    let placed: Vec<_> = (0..KEYS.len())
        .filter_map(|i| Some((i, look(model, i)?)))
        .filter(|(_, k)| k.x + k.w > left && k.x < right && k.y + 1.0 > top && k.y < bottom)
        .map(|(key, k)| (Placed { key, x: k.x - left, y: k.y - top, w: k.w }, cfg.keys.contains(&key)))
        .collect();
    // teclas cortadas pela borda da seleção aumentam a moldura em vez de sumir
    let shift = placed.iter().fold(0.0f32, |m, p| m.min(p.0.x));
    let placed: Vec<_> = placed.into_iter().map(|(p, s)| (Placed { x: p.x - shift, ..p }, s)).collect();
    let w = placed.iter().fold(0.0f32, |m, p| m.max(p.0.x + p.0.w));
    let h = placed.iter().fold(0.0f32, |m, p| m.max(p.0.y + 1.0));
    (placed, w, h)
}

const DEPTH: f32 = 5.0;

fn border(cfg: &Config) -> f32 {
    if cfg.kb_board { PAD + 8.0 } else { PAD }
}

pub fn keyboard_size(cfg: &Config) -> (f32, f32) {
    let (_, w, h) = key_layout(cfg);
    let edge = border(cfg);
    (w.max(2.0) * UNIT + 2.0 * edge, h.max(1.0) * UNIT + 2.0 * edge + DEPTH)
}

const EXTRA_W: f32 = 58.0;

pub fn gamepad_size(cfg: &Config) -> (f32, f32) {
    let w = if cfg.extras { 400.0 + EXTRA_W } else { 400.0 };
    (w, if cfg.pad_body { 296.0 } else { 276.0 })
}

/// Texto escuro sobre destaque claro, branco sobre o resto.
pub fn text_on(cfg: &Config, on: bool) -> u32 {
    let c = cfg.color;
    let light = ((c >> 16 & 255) * 3 + (c >> 8 & 255) * 6 + (c & 255)) / 10 > 110;
    if on && light { DARK } else { WHITE }
}

/// Desenha um botão e devolve a área onde vai o rótulo (no 3D ela afunda ao apertar).
fn button(c: &mut Canvas, cfg: &Config, a: Area, radius: f32, on: bool) -> Area {
    let fill = if on { rgb(cfg.color) } else { rgba(0x0f121a, 190) };
    let edge = if on { rgb(cfg.color) } else { rgba(WHITE, 90) };
    if !cfg.relief {
        c.rect(a, radius, fill, edge);
        return a;
    }
    // lateral da tecla: a mesma cor, mais escura
    let side = if on { shade(cfg.color, 0.55) } else { 0x05060a };
    c.fill(Area::new(a.x, a.y + DEPTH, a.w, a.h), radius, rgba(side, 235));
    let top = Area::new(a.x, a.y + if on { DEPTH - 1.0 } else { 0.0 }, a.w, a.h);
    c.rect(top, radius, if on { rgb(cfg.color) } else { rgba(0x232838, 235) }, edge);
    // brilho na borda de cima
    c.fill(Area::new(top.x + radius * 0.7, top.y + 2.0, top.w - radius * 1.4, 2.0), 1.0, rgba(WHITE, 60));
    top
}

fn shade(color: u32, factor: f32) -> u32 {
    let part = |shift: u32| (((color >> shift & 255) as f32 * factor) as u32) << shift;
    part(16) | part(8) | part(0)
}

fn key(c: &mut Canvas, cfg: &Config, a: Area, radius: f32, on: bool, label: &str, size: f32) {
    let top = button(c, cfg, a, radius, on);
    c.label(top, label, size, rgb(text_on(cfg, on)));
}

fn edit_frame(c: &mut Canvas, cfg: &Config, (w, h): (f32, f32)) {
    c.rect(Area::new(1.0, 1.0, w - 2.0, h - 2.0), 6.0, rgba(0, 110), rgb(cfg.color));
}

const HEAD: f32 = 24.0;

/// Título (papel e nome) no topo do painel de um jogador do replay.
fn heading(c: &mut Canvas, cfg: &Config, title: &str, w: f32) {
    let mut t = title.to_string();
    while c.text_width(&t, 14.0) > w - 12.0 && t.pop().is_some() {}
    c.text(6.0, 17.0, &t, 14.0, rgb(cfg.color));
}

fn head_of(title: Option<&str>) -> f32 {
    if title.is_some() { HEAD } else { 0.0 }
}

pub fn keyboard<'a>(cfg: &Config, pressed: &[usize], editing: bool, dpi: f32, font: &'a FontVec) -> Canvas<'a> {
    keyboard_in(cfg, cfg.panels[0].scale, None, pressed, editing, dpi, font)
}

fn keyboard_in<'a>(cfg: &Config, scale: f32, title: Option<&str>, pressed: &[usize], editing: bool, dpi: f32,
                   font: &'a FontVec) -> Canvas<'a> {
    let size = keyboard_size(cfg);
    let head = head_of(title);
    let mut c = Canvas::new(size.0, size.1 + head, scale * dpi, font);
    if editing {
        edit_frame(&mut c, cfg, (size.0, size.1 + head));
    }
    if let Some(t) = title {
        heading(&mut c, cfg, t, size.0);
    }
    c.off.1 = head;
    let edge = border(cfg);
    if cfg.kb_board && !cfg.keys.is_empty() {
        let plate = Area::new(2.0, 2.0, size.0 - 4.0, size.1 - 4.0 - DEPTH);
        if cfg.relief {
            c.fill(Area::new(plate.x, plate.y + DEPTH, plate.w, plate.h), 14.0, rgba(0x05060a, 230));
        }
        c.rect(plate, 14.0, rgba(0x1a1f2c, 215), rgba(WHITE, 70));
    }
    for (p, chosen) in key_layout(cfg).0 {
        let Some(shown) = look(cfg.model, p.key) else { continue };
        let a = Area::new(edge + p.x * UNIT + 2.0, edge + p.y * UNIT + 2.0, p.w * UNIT - 4.0, UNIT - 4.0 - if cfg.relief { 3.0 } else { 0.0 });
        if chosen {
            key(&mut c, cfg, a, 8.0, pressed.contains(&p.key), shown.label, 16.0);
        } else {
            c.rect(a, 8.0, rgba(0x0f121a, 90), rgba(WHITE, 28));
            c.label(a, shown.label, 13.0, rgba(WHITE, 70));
        }
    }
    c
}

pub const BADGE_SIZE: (f32, f32) = (330.0, 34.0);

/// Aviso de gravação/reprodução no topo da tela.
pub fn badge<'a>(text: &str, dot: u32, dpi: f32, font: &'a FontVec) -> Canvas<'a> {
    let (w, h) = BADGE_SIZE;
    let mut c = Canvas::new(w, h, dpi, font);
    c.rect(Area::new(1.0, 1.0, w - 2.0, h - 2.0), 16.0, rgba(0x0f121a, 215), rgba(WHITE, 60));
    c.fill(Area::new(12.0, 11.0, 12.0, 12.0), 6.0, rgb(dot));
    c.label(Area::new(20.0, 0.0, w - 24.0, h), text, 14.0, rgb(WHITE));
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
    gamepad_in(cfg, cfg.panels[1].scale, None, s, editing, dpi, font)
}

fn gamepad_in<'a>(cfg: &Config, scale: f32, title: Option<&str>, s: &PadState, editing: bool, dpi: f32,
                  font: &'a FontVec) -> Canvas<'a> {
    let (w, h) = gamepad_size(cfg);
    let head = head_of(title);
    let mut c = Canvas::new(w, h + head, scale * dpi, font);
    if editing {
        edit_frame(&mut c, cfg, (w, h + head));
    } else if !s.connected {
        return c; // sem controle, nada na tela
    }
    if let Some(t) = title {
        heading(&mut c, cfg, t, w);
    }
    c.off.1 = head;
    if cfg.extras {
        // coluna dos botões traseiros, ao lado
        let x = if cfg.extras_left { 6.0 } else { 406.0 };
        for (i, (bit, label)) in [(L4, "L4"), (R4, "R4"), (L5, "L5"), (R5, "R5")].into_iter().enumerate() {
            let y = 62.0 + i as f32 * 46.0 + if i > 1 { 10.0 } else { 0.0 };
            key(&mut c, cfg, Area::new(x, y, 46.0, 34.0), 9.0, s.buttons & bit != 0, label, 14.0);
        }
        if cfg.extras_left {
            c.off.0 = EXTRA_W;
        }
    }
    if cfg.pad_body {
        body(&mut c, cfg);
    }
    // no PlayStation o direcional fica em cima e o analógico esquerdo embaixo
    let swap = s.family == Family::PlayStation;
    let (stick, cross) = if swap { ((126.0, 214.0), (82.0, 126.0)) } else { ((82.0, 126.0), (126.0, 218.0)) };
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
        let a = button(&mut c, cfg, a, 16.0, on(bit));
        match s.family {
            Family::Xbox => c.label(a, ["A", "B", "X", "Y"][i], 16.0, rgb(text_on(cfg, on(bit)))),
            Family::Nintendo => c.label(a, ["B", "A", "Y", "X"][i], 16.0, rgb(text_on(cfg, on(bit)))),
            Family::PlayStation => symbol(&mut c, ["cross", "circle", "square", "triangle"][i],
                                          a.x + 16.0, a.y + 16.0, 7.0, text_on(cfg, on(bit))),
        }
    }
    let (cx, cy) = cross;
    let icons = [
        (UP, "up", cx - 14.0, cy - 42.0, 28.0, 28.0), (LEFT, "left", cx - 42.0, cy - 14.0, 28.0, 28.0),
        (RIGHT, "right", cx + 14.0, cy - 14.0, 28.0, 28.0), (DOWN, "down", cx - 14.0, cy + 14.0, 28.0, 28.0),
        (BACK, "left", 150.0, 108.0, 34.0, 22.0), (START, "right", 216.0, 108.0, 34.0, 22.0),
        (GUIDE, "dot", 186.0, 72.0, 28.0, 28.0),
    ];
    for (bit, kind, x, y, bw, bh) in icons {
        let top = button(&mut c, cfg, Area::new(x, y, bw, bh), 8.0, on(bit));
        symbol(&mut c, kind, top.x + bw / 2.0, top.y + bh / 2.0, 6.0, text_on(cfg, on(bit)));
    }
    for (bit, label, cx, cy, ax, ay) in [(LS, "L", stick.0, stick.1, s.lx, s.ly), (RS, "R", 262.0, 214.0, s.rx, s.ry)] {
        button(&mut c, cfg, Area::new(cx - 40.0, cy - 40.0, 80.0, 80.0), 40.0, false);
        let knob = Area::new(cx + ax * 18.0 - 20.0, cy + ay * 18.0 - 20.0, 40.0, 40.0);
        key(&mut c, cfg, knob, 20.0, on(bit), label, 14.0);
    }
    c
}

/// Silhueta do controle, atrás dos botões.
fn body(c: &mut Canvas, cfg: &Config) {
    let outline = |dy: f32| {
        let mut p = PathBuilder::new();
        p.move_to(100.0, 64.0 + dy);
        p.line_to(300.0, 64.0 + dy);
        p.cubic_to(362.0, 64.0 + dy, 384.0, 104.0 + dy, 390.0, 170.0 + dy);
        p.cubic_to(398.0, 250.0 + dy, 388.0, 288.0 + dy, 352.0, 288.0 + dy);
        p.cubic_to(322.0, 288.0 + dy, 312.0, 262.0 + dy, 276.0, 262.0 + dy);
        p.line_to(124.0, 262.0 + dy);
        p.cubic_to(88.0, 262.0 + dy, 78.0, 288.0 + dy, 48.0, 288.0 + dy);
        p.cubic_to(12.0, 288.0 + dy, 2.0, 250.0 + dy, 10.0, 170.0 + dy);
        p.cubic_to(16.0, 104.0 + dy, 38.0, 64.0 + dy, 100.0, 64.0 + dy);
        p.close();
        p.finish()
    };
    if cfg.relief {
        c.fill_path(outline(7.0), rgba(0x05060a, 220));
    }
    c.fill_path(outline(0.0), rgba(0x2a3042, 200));
    c.stroke_path(outline(0.0), rgba(WHITE, 90), 2.0);
}

pub const ACTIONS_SIZE: (f32, f32) = (320.0, 140.0);

/// Comandos de um jogador do replay. `slot` 0 sou eu.
pub fn actions<'a>(cfg: &Config, slot: usize, name: &str, flags: u16, editing: bool, dpi: f32,
                   font: &'a FontVec) -> Canvas<'a> {
    let (w, h) = ACTIONS_SIZE;
    let mut c = Canvas::new(w, h, cfg.panels[crate::config::PLAYER + slot].scale * dpi, font);
    let mut cfg = cfg.clone();
    cfg.color = player_color(cfg.color, slot);
    let cfg = &cfg;
    c.rect(Area::new(1.0, 1.0, w - 2.0, h - 2.0), 12.0, rgba(0x0f121a, 150), rgb(cfg.color));
    if editing {
        edit_frame(&mut c, cfg, ACTIONS_SIZE);
    }
    let role = if slot == 0 { "PRINCIPAL".to_string() } else { format!("{}º", slot + 1) };
    let mut title = format!("{role} · {name}");
    while c.text_width(&title, 14.0) > w - 24.0 && title.pop().is_some() {}
    c.text(12.0, 17.0, &title, 14.0, rgb(cfg.color));

    for (bit, kind, x, y) in [(brawl::AIM_UP, "up", 44.0, 32.0), (brawl::LEFT, "left", 10.0, 66.0),
                              (brawl::RIGHT, "right", 78.0, 66.0), (brawl::DOWN, "down", 44.0, 100.0)] {
        let on = flags & bit != 0;
        let top = button(&mut c, cfg, Area::new(x, y, 32.0, 30.0), 7.0, on);
        symbol(&mut c, kind, top.x + 16.0, top.y + 15.0, 7.0, text_on(cfg, on));
    }
    for (bit, label, x, y, bw) in [(brawl::JUMP, "PULO", 122.0, 34.0, 92.0), (brawl::DODGE, "ESQUIVA", 220.0, 34.0, 90.0),
                                   (brawl::LIGHT, "LEVE", 122.0, 68.0, 92.0), (brawl::HEAVY, "PESADO", 220.0, 68.0, 90.0),
                                   (brawl::THROW, "PEGAR", 122.0, 102.0, 92.0), (brawl::TAUNTS, "PROVOCAR", 220.0, 102.0, 90.0)] {
        key(&mut c, cfg, Area::new(x, y, bw, 29.0), 7.0, flags & bit != 0, label, 13.0);
    }
    c
}

fn player_title(slot: usize, name: &str) -> String {
    let role = if slot == 0 { "PRINCIPAL".to_string() } else { format!("{}º", slot + 1) };
    format!("{role} · {name}")
}

/// Jogador do replay mostrado como teclado, com as teclas do mapeamento.
pub fn player_keyboard<'a>(cfg: &Config, slot: usize, name: &str, flags: u16, editing: bool, dpi: f32,
                           font: &'a FontVec) -> Canvas<'a> {
    let mut view = cfg.clone();
    view.color = player_color(cfg.color, slot);
    view.keys = crate::device::mapped_keys(&cfg.kb_map);
    let pressed = crate::device::keys_from_flags(&cfg.kb_map, flags);
    let scale = cfg.panels[crate::config::PLAYER + slot].scale;
    keyboard_in(&view, scale, Some(&player_title(slot, name)), &pressed, editing, dpi, font)
}

/// Jogador do replay mostrado como controle.
pub fn player_gamepad<'a>(cfg: &Config, slot: usize, name: &str, flags: u16, editing: bool, dpi: f32,
                          font: &'a FontVec) -> Canvas<'a> {
    let mut view = cfg.clone();
    view.color = player_color(cfg.color, slot);
    view.extras = false;
    let state = crate::device::pad_from_flags(&cfg.pad_map, flags);
    let scale = cfg.panels[crate::config::PLAYER + slot].scale;
    gamepad_in(&view, scale, Some(&player_title(slot, name)), &state, editing, dpi, font)
}

/// Painel de um jogador do replay no aparelho escolhido (`device::ACTIONS|KEYBOARD|GAMEPAD`).
pub fn player_panel<'a>(cfg: &Config, device: u8, slot: usize, name: &str, flags: u16, editing: bool, dpi: f32,
                        font: &'a FontVec) -> Canvas<'a> {
    match device {
        crate::device::KEYBOARD => player_keyboard(cfg, slot, name, flags, editing, dpi, font),
        crate::device::GAMEPAD => player_gamepad(cfg, slot, name, flags, editing, dpi, font),
        _ => actions(cfg, slot, name, flags, editing, dpi, font),
    }
}

pub fn player_color(mine: u32, slot: usize) -> u32 {
    use crate::config::COLORS;
    if slot == 0 {
        return mine;
    }
    let others: Vec<_> = [COLORS[3], COLORS[5], COLORS[1], COLORS[4]].into_iter().filter(|&c| c != mine).collect();
    others[(slot - 1) % others.len()]
}
