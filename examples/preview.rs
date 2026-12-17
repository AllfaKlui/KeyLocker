//! Gera imagens do overlay e da configuração com entradas simuladas.
//! Uso: cargo run --example preview -- caminho/da/fonte.ttf pasta_de_saida
use ab_glyph::FontVec;
use keylocker::{config::Config, draw, keys::*, pad::*, settings, state::State};
use tiny_skia::{Pixmap, PixmapPaint, Transform};

fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let font = FontVec::try_from_vec(std::fs::read(&args[0]).expect("fonte")).expect("fonte inválida");
    let cfg = Config {
        keys: PRESETS[1].1.iter().filter_map(|id| index_of(id)).collect(),
        ..Config::default()
    };
    let pressed: Vec<_> = ["W", "lshift", "mouse1"].iter().filter_map(|id| index_of(id)).collect();
    let pad = PadState { connected: true, buttons: A | RB | LEFT, lx: 0.7, ly: -0.7, lt: 0.3, rt: 0.9,
                         ..PadState::default() };
    let ps = PadState { family: Family::PlayStation, buttons: B | UP, ..pad };

    let k = draw::keyboard(&cfg, &pressed, false, 1.0, &font).pix;
    let pads = [draw::gamepad(&cfg, &pad, false, 1.0, &font).pix, draw::gamepad(&cfg, &ps, false, 1.0, &font).pix];
    let mut out = Pixmap::new(k.width() + 2 * 400 + 80, k.height().max(270) + 40).unwrap();
    out.fill(keylocker::canvas::rgb(0x4a5a48));
    let mut put = |p: &Pixmap, x: u32| {
        out.draw_pixmap(x as i32, 20, p.as_ref(), &PixmapPaint::default(), Transform::identity(), None)
    };
    put(&k, 20);
    put(&pads[0], k.width() + 40);
    put(&pads[1], k.width() + 460);
    out.save_png(format!("{}/overlay.png", args[1])).unwrap();

    let state = State::default();
    let (ui, _) = settings::render(&cfg, &state, "Teclado pronto.  Controle: Xbox Series X", 1.0, &font);
    ui.pix.save_png(format!("{}/settings.png", args[1])).unwrap();
}
