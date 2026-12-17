//! Preferências salvas em texto simples (chave=valor).
use crate::keys::{index_of, KEYS, PRESETS};
use std::{fs, path::Path};

pub const MIN_SCALE: f32 = 0.4;
pub const MAX_SCALE: f32 = 4.0;
pub const COLORS: [u32; 6] = [0x22d3ee, 0x4ade80, 0xfacc15, 0xfb923c, 0xf43f5e, 0xa78bfa];
pub const KEYBOARD: usize = 0;
pub const GAMEPAD: usize = 1;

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
    /// [teclado, controle]
    pub panels: [Panel; 2],
    pub opacity: f32,
    pub color: u32,
    pub auto_hide: bool,
    /// Atualizações por segundo: 30 (PC fraco) ou 60.
    pub hz: u32,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            keys: PRESETS[0].1.iter().filter_map(|id| index_of(id)).collect(),
            panels: [
                Panel { x: 40, y: 500, scale: 1.0, visible: true },
                Panel { x: 420, y: 500, scale: 1.0, visible: true },
            ],
            opacity: 0.9,
            color: COLORS[0],
            auto_hide: false,
            hz: 60,
        }
    }
}

impl Config {
    pub fn parse(text: &str) -> Self {
        let mut cfg = Config::default();
        for (name, value) in text.lines().filter_map(|l| l.split_once('=')) {
            let value = value.trim();
            match name.trim() {
                "keys" => cfg.keys = value.split(',').filter_map(index_of).collect(),
                "keyboard" => parse_panel(value, &mut cfg.panels[KEYBOARD]),
                "gamepad" => parse_panel(value, &mut cfg.panels[GAMEPAD]),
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
        format!(
            "keys={}\nkeyboard={}\ngamepad={}\nopacity={}\ncolor={:06x}\nauto_hide={}\nhz={}\n",
            ids.join(","), panel(&self.panels[KEYBOARD]), panel(&self.panels[GAMEPAD]),
            self.opacity, self.color, self.auto_hide, self.hz
        )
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
        let mut cfg = Config { opacity: 0.5, hz: 30, color: 0x00ff00, ..Config::default() };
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
