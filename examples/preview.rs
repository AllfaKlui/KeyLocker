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

    let font = &font;
    let mut shots: Vec<Pixmap> = Vec::new();
    let plain = draw::keyboard(&cfg, &pressed, false, 1.0, font).pix;
    let mut nice = Config { kb_board: true, pad_body: true, relief: true, extras: true, ..cfg.clone() };
    shots.push(plain);
    shots.push(draw::keyboard(&nice, &pressed, false, 1.0, font).pix);
    let extra = PadState { buttons: pad.buttons | L4, ..pad };
    shots.push(draw::gamepad(&nice, &extra, false, 1.0, font).pix);
    nice.extras_left = true;
    nice.relief = false;
    shots.push(draw::gamepad(&nice, &ps, false, 1.0, font).pix);
    shots.push(draw::actions(&cfg, 0, "Jogador Um", keylocker::brawl::LEFT | keylocker::brawl::LIGHT, false, 1.0, font).pix);
    shots.push(draw::actions(&nice, 1, "Jogador Dois", keylocker::brawl::JUMP, false, 1.0, font).pix);
    draw::player_keyboard(&cfg, 0, "Jogador Um", keylocker::brawl::LEFT | keylocker::brawl::LIGHT, false, 1.0, font).pix.save_png(format!("{}/pkb.png", args[1])).unwrap();
    draw::player_gamepad(&nice, 1, "Jogador Dois", keylocker::brawl::RIGHT | keylocker::brawl::JUMP | keylocker::brawl::DODGE, false, 1.0, font).pix.save_png(format!("{}/ppad.png", args[1])).unwrap();
    let mut out = Pixmap::new(1060, 1090).unwrap();
    out.fill(keylocker::canvas::rgb(0x4a5a48));
    for (p, (x, y)) in shots.iter().zip([(10, 10), (10, 345), (10, 775), (540, 775), (650, 10), (650, 170)]) {
        out.draw_pixmap(x, y, p.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
    }
    out.save_png(format!("{}/overlay.png", args[1])).unwrap();

    let us = Config { model: US75, kb_board: true, relief: true, keys: (0..KEYS.len()).collect(), ..cfg.clone() };
    draw::keyboard(&us, &pressed, false, 1.0, font).pix.save_png(format!("{}/us75.png", args[1])).unwrap();
    let (ui, _) = settings::render(&us, &State::default(), None, "Teclado pronto.", 1.0, font);
    ui.pix.save_png(format!("{}/aba_us.png", args[1])).unwrap();

    let loaded = settings::Loaded {
        file: "[11.02] Exemplo.replay".into(),
        players: vec![("Jogador Um".into(), true, 1), ("Jogador Dois".into(), false, 2)],
    };
    for tab in 0..5 {
        let mut state = State::default();
        (state.tab, state.players) = (tab, 2);
        let (ui, _) = settings::render(&cfg, &state, Some(&loaded), "Teclado pronto.  Controle: Xbox Series X", 1.0, font);
        ui.pix.save_png(format!("{}/aba{tab}.png", args[1])).unwrap();
    }
}
