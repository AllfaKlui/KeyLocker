//! Regras: o que aparece na tela, atalhos e detecção de teclas.
use crate::config::{Config, GAMEPAD, KEYBOARD};
use crate::keys::KEYS;
use crate::pad::PadState;

const CTRL: u16 = 0x11;
const SHIFT: u16 = 0x10;
const F9: u16 = 0x78;
const F10: u16 = 0x79;

#[derive(Default)]
pub struct State {
    pub hidden: bool,
    pub editing: bool,
    pub detecting: bool,
    pub pressed: Vec<usize>,
    pub pad: PadState,
    gamepad_last: bool,
    held: [bool; 2],
}

impl State {
    /// Lê uma "foto" das entradas. Retorna true se a lista de teclas mudou (detecção).
    pub fn tick(&mut self, cfg: &mut Config, down: impl Fn(u16) -> bool, pad: PadState) -> bool {
        let combo = down(CTRL) && down(SHIFT);
        let now = [combo && down(F9), combo && down(F10)];
        if now[0] && !self.held[0] {
            self.hidden = !self.hidden;
        }
        if now[1] && !self.held[1] {
            self.editing = !self.editing;
        }
        self.held = now;

        let mut added = false;
        if self.detecting {
            for (i, key) in KEYS.iter().enumerate() {
                if !key.id.starts_with("mouse") && down(key.vk) && !cfg.keys.contains(&i) {
                    cfg.keys.push(i);
                    added = true;
                }
            }
        }
        self.pressed.clear();
        self.pressed.extend(cfg.keys.iter().copied().filter(|&i| down(KEYS[i].vk)));
        self.pad = pad;
        if pad.active() {
            self.gamepad_last = true;
        } else if !self.pressed.is_empty() {
            self.gamepad_last = false;
        }
        added
    }

    pub fn visible(&self, cfg: &Config, panel: usize) -> bool {
        if !cfg.panels[panel].visible {
            return false;
        }
        if self.editing {
            return true;
        }
        let empty = panel == KEYBOARD && cfg.keys.is_empty();
        let unused = cfg.auto_hide && (panel == GAMEPAD) != self.gamepad_last;
        let disconnected = panel == GAMEPAD && !self.pad.connected;
        !(self.hidden || empty || unused || disconnected)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keys::index_of;
    use crate::pad::A;

    fn pad(buttons: u32) -> PadState {
        PadState { connected: true, buttons, ..PadState::default() }
    }

    #[test]
    fn hotkey_toggles_once_per_press() {
        let (mut s, mut cfg) = (State::default(), Config::default());
        let combo = |vk| [CTRL, SHIFT, F9].contains(&vk);
        s.tick(&mut cfg, combo, pad(0));
        s.tick(&mut cfg, combo, pad(0));
        assert!(s.hidden && !s.visible(&cfg, KEYBOARD));
        s.tick(&mut cfg, |_| false, pad(0));
        s.tick(&mut cfg, combo, pad(0));
        assert!(!s.hidden);
    }

    #[test]
    fn automatic_mode_follows_last_device() {
        let (mut s, mut cfg) = (State::default(), Config { auto_hide: true, ..Config::default() });
        s.tick(&mut cfg, |_| false, pad(A));
        assert!(s.visible(&cfg, GAMEPAD) && !s.visible(&cfg, KEYBOARD));
        s.tick(&mut cfg, |vk| vk == b'W' as u16, pad(0));
        assert!(!s.visible(&cfg, GAMEPAD) && s.visible(&cfg, KEYBOARD));
    }

    #[test]
    fn detection_adds_keys_but_not_mouse() {
        let (mut s, mut cfg) = (State { detecting: true, ..State::default() }, Config::default());
        cfg.keys.clear();
        assert!(s.tick(&mut cfg, |vk| vk == b'H' as u16 || vk == 1, pad(0)));
        assert_eq!(cfg.keys, vec![index_of("H").unwrap()]);
    }

    #[test]
    fn disconnected_pad_is_hidden() {
        let (s, cfg) = (State::default(), Config::default());
        assert!(!s.visible(&cfg, GAMEPAD));
    }
}
