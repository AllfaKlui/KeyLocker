//! Preferências salvas em texto simples (chave=valor).
use crate::keys::{index_of, KEYS, PRESETS};
use std::{fs, path::Path};

pub const MIN_SCALE: f32 = 0.4;
pub const MAX_SCALE: f32 = 4.0;
pub const COLORS: [u32; 6] = [0x22d3ee, 0x4ade80, 0xfacc15, 0xfb923c, 0xf43f5e, 0xa78bfa];
pub const KEYBOARD: usize = 0;
pub const GAMEPAD: usize = 1;
/// Painéis dos jogadores de um replay: PLAYER (eu), PLAYER+1, ...
pub const PLAYER: usize = 2;
pub const PANELS: usize = PLAYER + crate::brawl::MAX_PLAYERS;
const NAMES: [&str; PANELS] = ["keyboard", "gamepad", "player1", "player2", "player3", "player4"];

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Panel {
    pub x: i32,
    pub y: i32,
    pub scale: f32,
    pub visible: bool,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Config {
    pub keys: Vec<usize>,
    /// [teclado, controle, jogador 1..4]
    pub panels: [Panel; PANELS],
    pub opacity: f32,
    pub color: u32,
    pub auto_hide: bool,
    /// Atualizações por segundo: 30 (PC fraco) ou 60.
    pub hz: u32,
    /// Teclado com cara de teclado (false = teclas soltas).
    pub kb_board: bool,
    /// Desenho do controle atrás dos botões.
    pub pad_body: bool,
    pub relief: bool,
    pub extras: bool,
    pub extras_left: bool,
    /// Conta do Brawlhalla escolhida como "eu" (0 = ninguém).
    pub me: u32,
    /// Índice em `keys::MODELS`.
    pub model: u8,
    /// Procurar versão nova ao abrir.
    pub auto_update: bool,
    /// Teclas usadas quando um jogador do replay aparece como "Teclado".
    pub kb_map: [usize; 9],
    /// Botões usados quando aparece como "Controle" (índices de `device::PAD_CHOICES`).
    pub pad_map: [u8; 5],
    /// Aparelho escolhido por conta do jogo: (id, `device::ACTIONS|KEYBOARD|GAMEPAD`).
    pub devices: Vec<(u32, u8)>,
    /// Canto do vídeo onde ficam as teclas (0 a 3, ver `video::CORNERS`).
    pub video_corner: u8,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            keys: PRESETS[0].1.iter().filter_map(|id| index_of(id)).collect(),
            panels: [(40, 500), (420, 500), (40, 90), (380, 90), (40, 260), (380, 260)]
                .map(|(x, y)| Panel { x, y, scale: 1.0, visible: true }),
            opacity: 0.9,
            color: COLORS[0],
            auto_hide: false,
            hz: 60,
            kb_board: false,
            pad_body: false,
            relief: false,
            extras: false,
            extras_left: false,
            me: 0,
            model: 0,
            auto_update: true,
            kb_map: crate::device::default_kb_map(),
            pad_map: crate::device::PAD_DEFAULT,
            devices: Vec::new(),
            video_corner: 0,
        }
    }
}

impl Config {
    pub fn device_of(&self, id: u32) -> u8 {
        self.devices.iter().find(|d| d.0 == id).map_or(crate::device::ACTIONS, |d| d.1)
    }

    pub fn set_device(&mut self, id: u32, device: u8) {
        self.devices.retain(|d| d.0 != id);
        if device != crate::device::ACTIONS {
            self.devices.push((id, device));
        }
        if self.devices.len() > 64 {
            self.devices.remove(0);
        }
    }

    pub fn parse(text: &str) -> Self {
        let mut cfg = Config::default();
        for (name, value) in text.lines().filter_map(|l| l.split_once('=')) {
            let value = value.trim();
            match name.trim() {
                "keys" => cfg.keys = value.split(',').filter_map(index_of).collect(),
                n if NAMES.contains(&n) => {
                    let i = NAMES.iter().position(|x| *x == n).unwrap_or(0);
                    parse_panel(value, &mut cfg.panels[i])
                }
                "kb_map" => {
                    let ids: Vec<_> = value.split(',').map(index_of).collect();
                    if ids.len() == 9 && ids.iter().all(Option::is_some) {
                        for (slot, id) in cfg.kb_map.iter_mut().zip(ids) {
                            *slot = id.unwrap_or(0);
                        }
                    }
                }
                "pad_map" => {
                    let v: Vec<u8> = value.split(',').filter_map(|x| x.parse().ok()).collect();
                    if v.len() == 5 && v.iter().all(|&x| (x as usize) < crate::device::PAD_CHOICES.len()) {
                        cfg.pad_map.copy_from_slice(&v);
                    }
                }
                "video_corner" => cfg.video_corner = value.parse().ok().filter(|&c: &u8| c < 4).unwrap_or(0),
                "devices" => {
                    cfg.devices = value.split(',').filter_map(|p| {
                        let (id, dev) = p.split_once(':')?;
                        Some((id.parse().ok()?, dev.parse().ok().filter(|&d: &u8| d <= 2)?))
                    }).take(64).collect();
                }
                "auto_update" => cfg.auto_update = value != "false",
                "kb_board" => cfg.kb_board = value == "true",
                "pad_body" => cfg.pad_body = value == "true",
                "relief" => cfg.relief = value == "true",
                "extras" => cfg.extras = value == "true",
                "extras_left" => cfg.extras_left = value == "true",
                "me" => cfg.me = value.parse().unwrap_or(0),
                "model" => cfg.model = value.parse().ok().filter(|&m: &u8| m < 3).unwrap_or(0),
                "opacity" => {
                    if let Ok(v) = value.parse::<f32>() {
                        cfg.opacity = v.clamp(0.2, 1.0);
                    }
                }
                "color" => {
                    if let Ok(v) = u32::from_str_radix(value, 16) {
                        cfg.color = v & 0xFFFFFF;
                    }
                }
                "auto_hide" => cfg.auto_hide = value == "true",
                "hz" => cfg.hz = if value == "30" { 30 } else { 60 },
                _ => {}
            }
        }
        cfg
    }

    pub fn serialize(&self) -> String {
        let ids: Vec<_> = self.keys.iter().map(|&i| KEYS[i].id).collect();
        let panel = |p: &Panel| format!("{},{},{},{}", p.x, p.y, p.scale, p.visible);
        let mut out = format!(
            "keys={}\nopacity={}\ncolor={:06x}\nauto_hide={}\nhz={}\n",
            ids.join(","), self.opacity, self.color, self.auto_hide, self.hz
        );
        out += &format!(
            "auto_update={}\nmodel={}\nkb_board={}\npad_body={}\nrelief={}\nextras={}\nextras_left={}\nme={}\n",
            self.auto_update, self.model, self.kb_board, self.pad_body, self.relief, self.extras, self.extras_left, self.me
        );
        let kb: Vec<_> = self.kb_map.iter().map(|&i| KEYS[i].id).collect();
        let pad: Vec<_> = self.pad_map.iter().map(|x| x.to_string()).collect();
        let dev: Vec<_> = self.devices.iter().map(|(id, d)| format!("{id}:{d}")).collect();
        out += &format!("kb_map={}\npad_map={}\ndevices={}\nvideo_corner={}\n", kb.join(","), pad.join(","), dev.join(","), self.video_corner);
        for (name, p) in NAMES.iter().zip(&self.panels) {
            out += &format!("{name}={}\n", panel(p));
        }
        out
    }

    /// Arquivo ausente ou estragado nunca impede o programa de abrir.
    pub fn load(path: &Path) -> Self {
        fs::read_to_string(path).map(|t| Self::parse(&t)).unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let temp = path.with_extension("tmp");
        fs::write(&temp, self.serialize())?;
        fs::rename(temp, path)
    }
}

fn parse_panel(text: &str, panel: &mut Panel) {
    let parts: Vec<_> = text.split(',').collect();
    if let [x, y, scale, visible] = parts[..] {
        if let (Ok(x), Ok(y), Ok(scale)) = (x.parse(), y.parse(), scale.parse::<f32>()) {
            if scale.is_finite() {
                *panel = Panel { x, y, scale: scale.clamp(MIN_SCALE, MAX_SCALE), visible: visible == "true" };
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip() {
        let mut cfg = Config { opacity: 0.5, hz: 30, color: 0x00ff00, pad_body: true, me: 77, model: 2, auto_update: false, devices: vec![(5, 1), (9, 2)], pad_map: [1, 2, 3, 4, 5], video_corner: 3, ..Config::default() };
        cfg.panels[GAMEPAD].x = -123;
        assert_eq!(Config::parse(&cfg.serialize()), cfg);
    }

    #[test]
    fn save_and_load() {
        let path = std::env::temp_dir().join(format!("keylocker-{}/config.ini", std::process::id()));
        let cfg = Config { auto_hide: true, ..Config::default() };
        cfg.save(&path).unwrap();
        cfg.save(&path).unwrap(); // sobrescrever também funciona
        assert_eq!(Config::load(&path), cfg);
        fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }

    #[test]
    fn broken_text_keeps_defaults() {
        let cfg = Config::parse("lixo\ngamepad=1,2\nkeyboard=a,b,NaN,true\nopacity=x");
        assert_eq!(cfg.panels, Config::default().panels);
        assert_eq!(cfg.opacity, 0.9);
    }
}
