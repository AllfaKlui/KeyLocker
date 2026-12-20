//! Tela de configuração desenhada pelo próprio programa (sem bibliotecas de interface).
use crate::canvas::{rgb, Area, Canvas};
use crate::config::{Config, COLORS, GAMEPAD, KEYBOARD, MAX_SCALE, MIN_SCALE, PLAYER};
use crate::draw::{player_color, text_on};
use crate::keys::{index_of, look, KEYS, MODELS, PRESETS};
use crate::state::State;
use ab_glyph::FontVec;

pub const SIZE: (f32, f32) = (860.0, 664.0);
const CELL: f32 = 36.0;
const TABS: [&str; 6] = ["Teclas", "Visual", "Replay", "Comandos", "Vídeo", "Atualização"];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Action {
    Tab(u8),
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
    KbBoard(bool),
    PadBody(bool),
    Relief,
    Extras,
    ExtrasLeft(bool),
    Edit,
    Record,
    Play,
    PlayOwn,
    Open,
    Folder,
    Unload,
    Me(usize),
    Model(u8),
    AutoUpdate,
    CheckUpdate,
    Install,
    /// Muda o aparelho do jogador (posição na lista do replay).
    Device(usize),
    /// Clique e aperte: tecla do teclado ou botão do controle para uma ação.
    MapKey(usize),
    MapPad(usize),
    MapReset,
    VideoOpen,
    /// Posição na barra, de 0 a 1000.
    VideoSeek(u16),
    /// Anda no vídeo (ms).
    VideoStep(i32),
    /// Marca a posição atual como o início do replay.
    VideoMark,
    /// Ajuste fino do atraso (ms).
    VideoOffset(i32),
    VideoCorner,
    VideoExport,
    VideoShow,
}

/// O que a aba Vídeo precisa para se desenhar.
pub struct VideoView<'a> {
    pub tools: bool,
    pub replay: bool,
    pub file: Option<&'a str>,
    pub preview: Option<&'a tiny_skia::Pixmap>,
    pub pos_ms: u32,
    pub duration_ms: u32,
    pub offset_ms: i64,
    pub exporting: Option<(u32, u32)>,
    pub message: &'a str,
    pub done: bool,
}

/// Replay carregado: nome do arquivo e (jogador, é "eu", aparelho) na ordem dos painéis.
pub struct Loaded {
    pub file: String,
    pub players: Vec<(String, bool, u8)>,
}

pub fn apply(action: Action, cfg: &mut Config, state: &mut State) {
    match action {
        Action::Tab(t) => {
            state.tab = t;
            state.detecting = false;
            state.capture = None;
        }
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
        Action::KbBoard(on) => cfg.kb_board = on,
        Action::PadBody(on) => cfg.pad_body = on,
        Action::Relief => cfg.relief ^= true,
        Action::Extras => cfg.extras ^= true,
        Action::ExtrasLeft(on) => cfg.extras_left = on,
        Action::Edit => state.editing ^= true,
        Action::Model(m) => cfg.model = m,
        Action::AutoUpdate => cfg.auto_update ^= true,
        Action::CheckUpdate | Action::Install => {}
        Action::MapKey(i) => state.capture = if state.capture == Some((false, i)) { None } else { Some((false, i)) },
        Action::MapPad(i) => state.capture = if state.capture == Some((true, i)) { None } else { Some((true, i)) },
        Action::MapReset => {
            cfg.kb_map = crate::device::default_kb_map();
            cfg.pad_map = crate::device::PAD_DEFAULT;
            state.capture = None;
        }
        // arquivos e reprodução: quem trata é o programa principal
        Action::Record | Action::Play | Action::PlayOwn | Action::Open | Action::Folder
        | Action::Unload | Action::Me(_) | Action::Device(_) | Action::VideoOpen | Action::VideoSeek(_)
        | Action::VideoStep(_) | Action::VideoMark | Action::VideoOffset(_) | Action::VideoExport | Action::VideoShow => {}
        Action::VideoCorner => cfg.video_corner = (cfg.video_corner + 1) % 4,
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

const MUTED: u32 = 0x8b93a7;
const WHITE: u32 = 0xe8eaf0;

impl Ui<'_, '_> {
    fn button(&mut self, x: f32, y: f32, w: f32, label: &str, on: bool, action: Action) {
        self.area(Area::new(x, y, w, 28.0), label, on, action);
    }

    fn area(&mut self, a: Area, label: &str, on: bool, action: Action) {
        let fill = if on { self.cfg.color } else { 0x1d2230 };
        let edge = if on { self.cfg.color } else { 0x343b4f };
        self.c.rect(a, 6.0, rgb(fill), rgb(edge));
        let color = if on { text_on(self.cfg, true) } else { WHITE };
        self.c.label(a, label, 13.0, rgb(color));
        self.hits.push((a, action));
    }

    fn text(&mut self, x: f32, middle: f32, text: &str, color: u32) {
        self.c.text(x, middle, text, 14.0, rgb(color));
    }

    fn stepper(&mut self, x: f32, y: f32, value: f32, less: Action, more: Action) {
        self.button(x, y, 32.0, "-", false, less);
        let text = format!("{}%", (value * 100.0).round());
        self.c.label(Area::new(x + 36.0, y, 56.0, 28.0), &text, 14.0, rgb(WHITE));
        self.button(x + 96.0, y, 32.0, "+", false, more);
    }

    fn panel_row(&mut self, panel: usize, name: &str, y: f32) {
        let p = self.cfg.panels[panel];
        self.button(16.0, y, 190.0, name, p.visible, Action::Show(panel));
        self.text(226.0, y + 14.0, "Tamanho", MUTED);
        self.stepper(310.0, y, p.scale, Action::Scale(panel, -1), Action::Scale(panel, 1));
    }

    fn keys_tab(&mut self, detecting: bool) {
        for (i, (name, _)) in PRESETS.iter().enumerate() {
            self.button(16.0 + 74.0 * i as f32, 90.0, 68.0, name, false, Action::Preset(i));
        }
        self.button(312.0, 90.0, 68.0, "Limpar", false, Action::Clear);
        let label = if detecting { "Aperte as teclas… (clique p/ parar)" } else { "Detectar teclas" };
        self.button(596.0, 90.0, 248.0, label, detecting, Action::Detect);
        for i in 0..KEYS.len() {
            let Some(key) = look(self.cfg.model, i) else { continue };
            let a = Area::new(16.0 + key.x * CELL, 140.0 + key.y * CELL, key.w * CELL - 3.0, CELL - 3.0);
            self.area(a, key.label, self.cfg.keys.contains(&i), Action::Key(i));
        }
        self.text(16.0, 450.0, "Modelo do teclado", MUTED);
        for (m, name) in MODELS.iter().enumerate() {
            let x = 160.0 + 178.0 * m as f32;
            self.button(x, 436.0, 170.0, name, self.cfg.model == m as u8, Action::Model(m as u8));
        }
        self.text(16.0, 492.0, "Marque as teclas que devem aparecer na tela. A tecla Fn não é enviada ao Windows.", MUTED);
    }

    fn look_tab(&mut self) {
        let cfg = self.cfg;
        self.text(16.0, 104.0, "Teclado", MUTED);
        self.button(120.0, 90.0, 180.0, "Teclas soltas", !cfg.kb_board, Action::KbBoard(false));
        self.button(308.0, 90.0, 180.0, "Formato de teclado", cfg.kb_board, Action::KbBoard(true));
        self.text(16.0, 144.0, "Controle", MUTED);
        self.button(120.0, 130.0, 180.0, "Só os botões", !cfg.pad_body, Action::PadBody(false));
        self.button(308.0, 130.0, 180.0, "Desenho do controle", cfg.pad_body, Action::PadBody(true));
        self.button(520.0, 90.0, 180.0, "Efeito 3D", cfg.relief, Action::Relief);
        self.text(16.0, 184.0, "Extras", MUTED);
        self.button(120.0, 170.0, 180.0, "Mostrar L4 R4 L5 R5", cfg.extras, Action::Extras);
        self.button(308.0, 170.0, 86.0, "Esquerda", cfg.extras_left, Action::ExtrasLeft(true));
        self.button(402.0, 170.0, 86.0, "Direita", !cfg.extras_left, Action::ExtrasLeft(false));

        self.panel_row(KEYBOARD, "Mostrar teclado", 230.0);
        self.panel_row(GAMEPAD, "Mostrar controle", 266.0);
        self.text(226.0, 316.0, "Opacidade", MUTED);
        self.stepper(310.0, 302.0, cfg.opacity, Action::Opacity(-1), Action::Opacity(1));
        self.text(16.0, 362.0, "Cor", MUTED);
        for (i, &color) in COLORS.iter().enumerate() {
            let a = Area::new(120.0 + 38.0 * i as f32, 348.0, 30.0, 28.0);
            let edge = if color == cfg.color { 0xffffff } else { color };
            self.c.rect(a, 6.0, rgb(color), rgb(edge));
            self.hits.push((a, Action::Color(color)));
        }
        self.button(16.0, 396.0, 472.0, "Automático: mostrar só o que estou usando", cfg.auto_hide, Action::Auto);
        let rate = format!("Atualização: {} vezes por segundo", cfg.hz);
        self.button(16.0, 432.0, 472.0, &rate, false, Action::Rate);
    }

    fn commands_tab(&mut self, state: &State) {
        use crate::device::{KB_ACTIONS, PAD_ACTIONS, PAD_CHOICES};
        self.text(16.0, 100.0, "O replay guarda ações do jogo (pular, atacar...), não as teclas. Diga aqui quais teclas e", MUTED);
        self.text(16.0, 122.0, "botões você usa; vale para quem aparecer como Teclado ou Controle na aba Replay.", MUTED);
        self.text(16.0, 164.0, "Teclado", WHITE);
        self.text(450.0, 164.0, "Controle (direções no analógico esquerdo)", WHITE);
        for (i, name) in KB_ACTIONS.iter().enumerate() {
            let y = 182.0 + i as f32 * 36.0;
            self.text(16.0, y + 14.0, name, MUTED);
            let waiting = state.capture == Some((false, i));
            let key = self.cfg.kb_map[i];
            let label = if waiting { "Aperte uma tecla…".to_string() }
                        else { look(self.cfg.model, key).map_or(KEYS[key].label, |k| k.label).to_string() };
            self.button(170.0, y, 160.0, &label, waiting, Action::MapKey(i));
        }
        for (i, name) in PAD_ACTIONS.iter().enumerate() {
            let y = 182.0 + i as f32 * 36.0;
            self.text(450.0, y + 14.0, name, MUTED);
            let waiting = state.capture == Some((true, i));
            let label = if waiting { "Aperte o botão…" } else { PAD_CHOICES[self.cfg.pad_map[i] as usize] };
            self.button(620.0, y, 160.0, label, waiting, Action::MapPad(i));
        }
        self.button(450.0, 392.0, 330.0, "Restaurar padrão", false, Action::MapReset);
        self.text(450.0, 444.0, "Esc cancela. Os padrões são só uma suposição:", MUTED);
        self.text(450.0, 466.0, "ajuste para os comandos que você configurou no jogo.", MUTED);
    }

    fn video_tab(&mut self, v: &VideoView) {
        use crate::video::{clock, PREVIEW};
        let (pw, ph) = (PREVIEW.0 as f32, PREVIEW.1 as f32);
        self.button(16.0, 90.0, 230.0, "Escolher vídeo gravado", false, Action::VideoOpen);
        let tools = if v.tools { "ffmpeg encontrado" } else { "ffmpeg não encontrado" };
        self.text(262.0, 104.0, tools, if v.tools { MUTED } else { 0xfb923c });
        let area = Area::new(16.0, 132.0, pw, ph);
        self.c.rect(area, 4.0, rgb(0x0b0d13), rgb(0x343b4f));
        match v.preview {
            Some(p) => {
                let (x, y) = (16.0 + (pw - p.width() as f32) / 2.0, 132.0 + (ph - p.height() as f32) / 2.0);
                let scale = self.c.scale;
                crate::video::draw_preview(&mut self.c.pix, p, x, y, scale);
            }
            None => {
                let lines: [&str; 4] = if v.tools {
                    ["1. Grave o replay rodando no jogo (Xbox Game Bar: Win+Alt+R)", "2. Clique em Escolher vídeo gravado, ou arraste o arquivo para cá",
                     "3. Ache o início da partida e clique em Marcar", "4. Ajuste o atraso e clique em Exportar .mp4"]
                } else {
                    ["O ffmpeg é necessário para ler e gravar vídeo.", "Abra o Terminal do Windows e rode:  winget install ffmpeg",
                     "Depois feche e abra o KeyLocker de novo.", "(ou coloque ffmpeg.exe e ffprobe.exe ao lado do KeyLocker.exe)"]
                };
                for (i, l) in lines.iter().enumerate() {
                    self.c.label(Area::new(16.0, 190.0 + 32.0 * i as f32, pw, 24.0), l, 13.0, rgb(MUTED));
                }
            }
        }
        if v.file.is_none() {
            return self.video_side(v);
        }
        // barra de posição: cada pedaço é clicável
        const SEGMENTS: u16 = 48;
        let seg = pw / SEGMENTS as f32;
        let filled = if v.duration_ms == 0 { 0.0 } else { v.pos_ms as f32 / v.duration_ms as f32 };
        self.c.rect(Area::new(16.0, 466.0, pw, 14.0), 4.0, rgb(0x1d2230), rgb(0x343b4f));
        self.c.fill(Area::new(18.0, 468.0, ((pw - 4.0) * filled).max(0.0), 10.0), 3.0, rgb(self.cfg.color));
        if v.duration_ms > 0 && v.offset_ms >= 0 && v.offset_ms <= v.duration_ms as i64 {
            let x = 16.0 + pw * v.offset_ms as f32 / v.duration_ms as f32;
            self.c.fill(Area::new(x - 1.0, 462.0, 3.0, 22.0), 1.0, rgb(0xfacc15));
        }
        for i in 0..SEGMENTS {
            let a = Area::new(16.0 + seg * i as f32, 462.0, seg, 22.0);
            self.hits.push((a, Action::VideoSeek((i as u32 * 1000 / (SEGMENTS as u32 - 1)) as u16)));
        }
        for (i, (label, ms)) in [("-5s", -5000), ("-1s", -1000), ("-0,1s", -100), ("+0,1s", 100), ("+1s", 1000), ("+5s", 5000)]
            .into_iter().enumerate() {
            self.button(16.0 + 62.0 * i as f32, 492.0, 58.0, label, false, Action::VideoStep(ms));
        }
        let time = format!("{} / {}", clock(v.pos_ms as i64), clock(v.duration_ms as i64));
        self.text(400.0, 506.0, &time, WHITE);
        self.video_side(v);
    }

    fn video_side(&mut self, v: &VideoView) {
        use crate::video::{clock, CORNERS};
        let x = 612.0;
        if let Some(file) = v.file {
            let mut name = file.to_string();
            while self.c.text_width(&name, 14.0) > 230.0 && name.pop().is_some() {}
            self.text(x, 144.0, &name, WHITE);
        }
        self.text(x, 176.0, "Início do replay no vídeo", MUTED);
        self.text(x, 200.0, &clock(v.offset_ms), self.cfg.color);
        self.button(x, 216.0, 232.0, "Marcar aqui (posição atual)", false, Action::VideoMark);
        self.text(x, 268.0, "Ajuste fino do atraso", MUTED);
        for (i, (label, ms)) in [("-1s", -1000), ("-0,1s", -100), ("+0,1s", 100), ("+1s", 1000)].into_iter().enumerate() {
            self.button(x + 58.0 * i as f32, 282.0, 54.0, label, false, Action::VideoOffset(ms));
        }
        self.text(x, 332.0, "Onde ficam as teclas", MUTED);
        self.button(x, 346.0, 232.0, CORNERS[self.cfg.video_corner as usize % 4], false, Action::VideoCorner);
        let label = if v.exporting.is_some() { "Cancelar exportação" } else { "Exportar .mp4" };
        let ready = v.file.is_some() && v.replay && v.tools;
        if ready || v.exporting.is_some() {
            self.button(x, 396.0, 232.0, label, v.exporting.is_some(), Action::VideoExport);
        } else {
            let why = if !v.replay { "Carregue um replay na aba Replay" } else { "Escolha um vídeo primeiro" };
            self.text(x, 410.0, why, 0xfb923c);
        }
        let mut y = 444.0;
        let mut lines = Vec::new();
        if let Some((a, b)) = v.exporting {
            lines.push(format!("Gravando… {}%", a as u64 * 100 / b.max(1) as u64));
        }
        lines.extend(self.wrap(v.message, 232.0));
        for line in &lines {
            self.text(x, y, line, MUTED);
            y += 22.0;
        }
        if v.done {
            self.button(x, y + 4.0, 232.0, "Abrir a pasta do vídeo", false, Action::VideoShow);
        }
    }

    /// Quebra o texto em linhas que cabem na largura.
    fn wrap(&self, text: &str, width: f32) -> Vec<String> {
        let mut lines: Vec<String> = Vec::new();
        for word in text.split_whitespace() {
            let joined = lines.last().map(|l| format!("{l} {word}")).unwrap_or_else(|| word.to_string());
            if lines.is_empty() || self.c.text_width(&joined, 14.0) > width {
                lines.push(word.to_string());
            } else if let Some(last) = lines.last_mut() {
                *last = joined;
            }
        }
        lines.truncate(4);
        lines
    }

    fn update_tab(&mut self, state: &State) {
        let version = format!("Versão instalada: {}", crate::update::VERSION);
        self.text(16.0, 104.0, &version, WHITE);
        let text = if state.update_text.is_empty() { "Ainda não verificado" } else { &state.update_text };
        self.text(16.0, 140.0, text, if state.update_ready { self.cfg.color } else { MUTED });
        self.button(16.0, 170.0, 220.0, "Verificar agora", false, Action::CheckUpdate);
        if state.update_ready {
            self.button(244.0, 170.0, 300.0, "Baixar e instalar (reinicia o programa)", true, Action::Install);
        }
        self.button(16.0, 214.0, 528.0, "Verificar sozinho ao abrir o programa", self.cfg.auto_update, Action::AutoUpdate);
        self.text(16.0, 276.0, "As versões vêm da aba Releases do repositório no GitHub. O programa só baixa", MUTED);
        self.text(16.0, 298.0, "arquivos publicados por lá, e as suas configurações são mantidas.", MUTED);
    }

    fn replay_tab(&mut self, state: &State, loaded: Option<&Loaded>) {
        let zone = Area::new(16.0, 90.0, 828.0, 70.0);
        self.c.rect(zone, 10.0, rgb(0x171b26), rgb(self.cfg.color));
        let title = loaded.map_or("Deixe seu replay aqui", |l| l.file.as_str());
        self.c.label(Area::new(16.0, 98.0, 828.0, 28.0), title, 18.0, rgb(WHITE));
        self.c.label(Area::new(16.0, 126.0, 828.0, 24.0),
                     "Arraste um .replay do Brawlhalla para esta janela, ou clique para escolher", 13.0, rgb(MUTED));
        self.hits.push((zone, Action::Open));

        if let Some(l) = loaded {
            for (slot, (name, me, device)) in l.players.iter().enumerate() {
                let y = 176.0 + slot as f32 * 38.0;
                let role = if slot == 0 { "Principal".into() } else { format!("{}º", slot + 1) };
                self.text(16.0, y + 14.0, &role, player_color(self.cfg.color, slot));
                let mut name = name.clone();
                while self.c.text_width(&name, 14.0) > 170.0 && name.pop().is_some() {}
                self.text(100.0, y + 14.0, &name, WHITE);
                self.button(286.0, y, 80.0, "Sou eu", *me, Action::Me(slot));
                let p = self.cfg.panels[PLAYER + slot];
                self.button(374.0, y, 90.0, "Mostrar", p.visible, Action::Show(PLAYER + slot));
                self.stepper(480.0, y, p.scale, Action::Scale(PLAYER + slot, -1), Action::Scale(PLAYER + slot, 1));
                let label = format!("Usa: {}", crate::device::DEVICES[*device as usize % 3]);
                self.button(630.0, y, 150.0, &label, *device != crate::device::ACTIONS, Action::Device(slot));
            }
            let play = if state.playing { "Parar" } else { "Reproduzir (Ctrl+Shift+F7)" };
            self.button(16.0, 336.0, 300.0, play, state.playing, Action::Play);
            self.button(324.0, 336.0, 140.0, "Fechar replay", false, Action::Unload);
        }

        self.text(16.0, 400.0, "Gravações do KeyLocker (teclas e controle, ao vivo)", MUTED);
        let record = if state.recording { "Parar gravação" } else { "Gravar movimentos" };
        self.button(16.0, 416.0, 240.0, record, state.recording, Action::Record);
        self.button(264.0, 416.0, 240.0, "Reproduzir a última", false, Action::PlayOwn);
        self.button(512.0, 416.0, 164.0, "Ver pasta", false, Action::Folder);
        self.text(16.0, 468.0, "Ctrl+Shift: F8 grava · F7 reproduz · F6 pausa · setas: esquerda/direita ajustam 0,5 s, cima/baixo velocidade", MUTED);
    }
}

/// Desenha a tela e devolve as áreas clicáveis.
pub fn render<'f>(cfg: &Config, state: &State, loaded: Option<&Loaded>, video: &VideoView, status: &str, dpi: f32,
                  font: &'f FontVec) -> (Canvas<'f>, Vec<(Area, Action)>) {
    let mut c = Canvas::new(SIZE.0, SIZE.1, dpi, font);
    c.pix.fill(rgb(0x11141c));
    let mut ui = Ui { c, cfg, hits: Vec::new() };
    ui.text(16.0, 22.0, status, WHITE);
    for (i, name) in TABS.iter().enumerate() {
        ui.button(16.0 + 126.0 * i as f32, 44.0, if i == 5 { 140.0 } else { 120.0 }, name, state.tab == i as u8, Action::Tab(i as u8));
    }
    match state.tab {
        0 => ui.keys_tab(state.detecting),
        1 => ui.look_tab(),
        2 => ui.replay_tab(state, loaded),
        3 => ui.commands_tab(state),
        4 => ui.video_tab(video),
        _ => ui.update_tab(state),
    }
    ui.area(Area::new(16.0, 552.0, 828.0, 34.0), "Mover / redimensionar na tela", state.editing, Action::Edit);
    ui.text(16.0, 610.0, "No jogo: Ctrl+Shift+F9 mostra/oculta · Ctrl+Shift+F10 liga/desliga a edição.", MUTED);
    ui.text(16.0, 634.0, "Use o jogo em modo janela sem bordas. Fechar esta janela mantém o overlay na bandeja.", MUTED);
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
