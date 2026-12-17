//! Tela de configuração desenhada pelo próprio programa (sem bibliotecas de interface).
use crate::canvas::{rgb, Area, Canvas};
use crate::config::{Config, COLORS, GAMEPAD, KEYBOARD, MAX_SCALE, MIN_SCALE};
use crate::draw::text_on;
use crate::keys::{index_of, KEYS, PRESETS};
use crate::state::State;
use ab_glyph::FontVec;

pub const SIZE: (f32, f32) = (860.0, 600.0);
const CELL: f32 = 36.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Action {
    Preset(usize),
    Clear,
    Detect,
    Key(usize),
    Show(usize),
    Scale(usize, i32),
    Opacity(i32),
    Color(u32),
    Auto,
    Rate,
    Edit,
}

pub fn apply(action: Action, cfg: &mut Config, state: &mut State) {
    match action {
        Action::Preset(i) => cfg.keys = PRESETS[i].1.iter().filter_map(|id| index_of(id)).collect(),
        Action::Clear => cfg.keys.clear(),
        Action::Detect => state.detecting = !state.detecting,
        Action::Key(i) => match cfg.keys.iter().position(|&k| k == i) {
            Some(at) => {
                cfg.keys.remove(at);
            }
            None => cfg.keys.push(i),
        },
        Action::Show(p) => cfg.panels[p].visible ^= true,
        Action::Scale(p, step) => change_scale(cfg, p, step),
        Action::Opacity(step) => {
            cfg.opacity = ((cfg.opacity * 10.0).round() + step as f32).clamp(2.0, 10.0) / 10.0
        }
        Action::Color(c) => cfg.color = c,
        Action::Auto => cfg.auto_hide ^= true,
        Action::Rate => cfg.hz = if cfg.hz == 60 { 30 } else { 60 },
        Action::Edit => state.editing ^= true,
    }
}

/// Muda o tamanho de 10 em 10%.
pub fn change_scale(cfg: &mut Config, panel: usize, step: i32) {
    let tenths = (cfg.panels[panel].scale * 10.0).round() + step as f32;
    cfg.panels[panel].scale = (tenths / 10.0).clamp(MIN_SCALE, MAX_SCALE);
}

struct Ui<'a, 'f> {
    c: Canvas<'f>,
    cfg: &'a Config,
    hits: Vec<(Area, Action)>,
}

impl Ui<'_, '_> {
    fn button(&mut self, a: Area, label: &str, on: bool, action: Action) {
        let fill = if on { self.cfg.color } else { 0x1d2230 };
        let edge = if on { self.cfg.color } else { 0x343b4f };
        self.c.rect(a, 6.0, rgb(fill), rgb(edge));
        let color = if on { text_on(self.cfg, true) } else { 0xe8eaf0 };
        self.c.label(a, label, 13.0, rgb(color));
        self.hits.push((a, action));
    }

    fn text(&mut self, x: f32, middle: f32, text: &str, color: u32) {
        self.c.text(x, middle, text, 14.0, rgb(color));
    }

    fn stepper(&mut self, x: f32, y: f32, value: f32, less: Action, more: Action) {
        self.button(Area::new(x, y, 32.0, 28.0), "-", false, less);
        let text = format!("{}%", (value * 100.0).round());
        self.c.label(Area::new(x + 36.0, y, 56.0, 28.0), &text, 14.0, rgb(0xe8eaf0));
        self.button(Area::new(x + 96.0, y, 32.0, 28.0), "+", false, more);
    }
}

/// Desenha a tela e devolve as áreas clicáveis.
pub fn render<'f>(cfg: &Config, state: &State, status: &str, dpi: f32, font: &'f FontVec)
    -> (Canvas<'f>, Vec<(Area, Action)>) {
    let mut c = Canvas::new(SIZE.0, SIZE.1, dpi, font);
    c.pix.fill(rgb(0x11141c));
    let mut ui = Ui { c, cfg, hits: Vec::new() };

    ui.text(16.0, 22.0, status, 0xe8eaf0);
    ui.text(16.0, 54.0, "Teclas que aparecem na tela", 0x8b93a7);
    for (i, (name, _)) in PRESETS.iter().enumerate() {
        ui.button(Area::new(16.0 + 74.0 * i as f32, 70.0, 68.0, 28.0), name, false, Action::Preset(i));
    }
    ui.button(Area::new(312.0, 70.0, 68.0, 28.0), "Limpar", false, Action::Clear);
    let label = if state.detecting { "Aperte as teclas… (clique p/ parar)" } else { "Detectar teclas" };
    ui.button(Area::new(596.0, 70.0, 248.0, 28.0), label, state.detecting, Action::Detect);

    for (i, key) in KEYS.iter().enumerate() {
        let a = Area::new(16.0 + key.x * CELL, 110.0 + key.y * CELL, key.w * CELL - 3.0, CELL - 3.0);
        ui.button(a, key.label, cfg.keys.contains(&i), Action::Key(i));
    }

    for (p, name, y) in [(KEYBOARD, "Mostrar teclado", 390.0), (GAMEPAD, "Mostrar controle", 426.0)] {
        ui.button(Area::new(16.0, y, 170.0, 28.0), name, cfg.panels[p].visible, Action::Show(p));
        ui.text(206.0, y + 14.0, "Tamanho", 0x8b93a7);
        ui.stepper(290.0, y, cfg.panels[p].scale, Action::Scale(p, -1), Action::Scale(p, 1));
    }
    ui.text(206.0, 476.0, "Opacidade", 0x8b93a7);
    ui.stepper(290.0, 462.0, cfg.opacity, Action::Opacity(-1), Action::Opacity(1));

    ui.text(456.0, 404.0, "Cor", 0x8b93a7);
    for (i, &color) in COLORS.iter().enumerate() {
        let a = Area::new(500.0 + 38.0 * i as f32, 390.0, 30.0, 28.0);
        let edge = if color == cfg.color { 0xffffff } else { color };
        ui.c.rect(a, 6.0, rgb(color), rgb(edge));
        ui.hits.push((a, Action::Color(color)));
    }
    ui.button(Area::new(456.0, 426.0, 388.0, 28.0), "Automático: mostrar só o que estou usando",
              cfg.auto_hide, Action::Auto);
    let rate = format!("Atualização: {} vezes por segundo", cfg.hz);
    ui.button(Area::new(456.0, 462.0, 388.0, 28.0), &rate, false, Action::Rate);
    ui.button(Area::new(16.0, 504.0, 828.0, 34.0), "Mover / redimensionar na tela",
              state.editing, Action::Edit);
    ui.text(16.0, 558.0, "No jogo: Ctrl+Shift+F9 mostra/oculta · Ctrl+Shift+F10 liga/desliga a edição.", 0x8b93a7);
    ui.text(16.0, 578.0, "Use o jogo em modo janela sem bordas. Fechar esta janela mantém o overlay na bandeja.", 0x8b93a7);
    (ui.c, ui.hits)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn actions_change_config() {
        let (mut cfg, mut state) = (Config::default(), State::default());
        let w = index_of("W").unwrap();
        apply(Action::Key(w), &mut cfg, &mut state);
        assert!(!cfg.keys.contains(&w));
        for _ in 0..50 {
            apply(Action::Scale(KEYBOARD, -1), &mut cfg, &mut state);
            apply(Action::Opacity(1), &mut cfg, &mut state);
        }
        assert_eq!((cfg.panels[KEYBOARD].scale, cfg.opacity), (MIN_SCALE, 1.0));
    }
}
