//! Regras: o que aparece na tela, atalhos e detecção de teclas.
use crate::config::{Config, GAMEPAD, KEYBOARD, PLAYER};
use crate::keys::KEYS;
use crate::pad::PadState;

const CTRL: u16 = 0x11;
const SHIFT: u16 = 0x10;
const F9: u16 = 0x78;
const F10: u16 = 0x79;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Command {
    Record,
    Play,
    Pause,
    Seek(i32),
    Speed(i32),
}

/// Atalhos de gravação, sempre com Ctrl+Shift.
const TRANSPORT: [(u16, Command); 7] = [
    (0x77, Command::Record),     // F8
    (0x76, Command::Play),       // F7
    (0x75, Command::Pause),      // F6
    (0x25, Command::Seek(-500)), // seta esquerda
    (0x27, Command::Seek(500)),  // seta direita
    (0x28, Command::Speed(-1)),  // seta baixo
    (0x26, Command::Speed(1)),   // seta cima
];

#[derive(Default)]
pub struct State {
    pub hidden: bool,
    pub editing: bool,
    pub detecting: bool,
    pub pressed: Vec<usize>,
    pub pad: PadState,
    pub recording: bool,
    pub playing: bool,
    /// Reproduzindo um replay do jogo (mostra os painéis dos jogadores).
    pub game_playing: bool,
    /// Jogadores do replay carregado.
    pub players: usize,
    /// Aba aberta na tela de configuração.
    pub tab: u8,
    /// Texto da situação da atualização e se há versão nova para instalar.
    pub update_text: String,
    pub update_ready: bool,
    /// Esperando uma tecla (false) ou botão do controle (true) para a ação indicada.
    pub capture: Option<(bool, usize)>,
    /// Atalhos de gravação apertados nesta leitura.
    pub commands: Vec<Command>,
    gamepad_last: bool,
    held: [bool; 2],
    transport_held: [bool; 7],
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

        self.commands.clear();
        for (i, (vk, command)) in TRANSPORT.iter().enumerate() {
            let is_down = combo && down(*vk);
            if is_down && !self.transport_held[i] {
                self.commands.push(*command);
            }
            self.transport_held[i] = is_down;
        }

        let mut added = false;
        if let Some((is_pad, slot)) = self.capture {
            if down(0x1B) {
                self.capture = None;
            } else if is_pad {
                if let Some(choice) = crate::device::pad_choice_down(&pad) {
                    cfg.pad_map[slot] = choice;
                    self.capture = None;
                    added = true;
                }
            } else if let Some(i) = KEYS.iter().position(|k| !k.id.starts_with("mouse") && down(k.vk)) {
                cfg.kb_map[slot] = i;
                self.capture = None;
                added = true;
            }
        }
        if self.detecting && !self.recording {
            for (i, key) in KEYS.iter().enumerate() {
                if !key.id.starts_with("mouse") && down(key.vk) && !cfg.keys.contains(&i) {
                    cfg.keys.push(i);
                    added = true;
                }
            }
        }
        self.pressed.clear();
        self.pressed.extend(cfg.keys.iter().copied().filter(|&i| down(KEYS[i].vk)));
        self.follow(pad);
        added
    }

    fn follow(&mut self, pad: PadState) {
        self.pad = pad;
        if pad.active() {
            self.gamepad_last = true;
        } else if !self.pressed.is_empty() {
            self.gamepad_last = false;
        }
    }

    /// Na reprodução, o que vai para a tela é o gravado.
    pub fn feed(&mut self, pressed: Vec<usize>, pad: PadState) {
        self.pressed = pressed;
        self.follow(pad);
    }

    pub fn visible(&self, cfg: &Config, panel: usize) -> bool {
        self.visible_with(cfg, panel, cfg.keys.is_empty())
    }

    /// Igual a `visible`, para quando a lista de teclas mostrada não é a da configuração.
    pub fn visible_with(&self, cfg: &Config, panel: usize, keys_empty: bool) -> bool {
        if !cfg.panels[panel].visible {
            return false;
        }
        if panel >= PLAYER {
            let loaded = panel - PLAYER < self.players;
            return loaded && (self.editing || (self.game_playing && !self.hidden));
        }
        if self.editing {
            return true;
        }
        if self.game_playing {
            return false;
        }
        let empty = panel == KEYBOARD && keys_empty;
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
    fn transport_hotkeys_fire_once() {
        let (mut s, mut cfg) = (State::default(), Config::default());
        let combo = |vk| [CTRL, SHIFT, 0x77].contains(&vk);
        s.tick(&mut cfg, combo, pad(0));
        assert_eq!(s.commands, vec![Command::Record]);
        s.tick(&mut cfg, combo, pad(0));
        assert!(s.commands.is_empty());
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
    fn game_replay_swaps_panels() {
        let (mut s, cfg) = (State { players: 2, ..State::default() }, Config::default());
        assert!(!s.visible(&cfg, PLAYER));
        s.game_playing = true;
        assert!(s.visible(&cfg, PLAYER) && s.visible(&cfg, PLAYER + 1) && !s.visible(&cfg, PLAYER + 2));
        assert!(!s.visible(&cfg, KEYBOARD));
    }

    #[test]
    fn capture_assigns_key_and_button() {
        let (mut s, mut cfg) = (State { capture: Some((false, 4)), ..State::default() }, Config::default());
        assert!(s.tick(&mut cfg, |vk| vk == b'Z' as u16, pad(0)));
        assert_eq!(cfg.kb_map[4], index_of("Z").unwrap());
        assert!(s.capture.is_none());
        s.capture = Some((true, 0));
        assert!(s.tick(&mut cfg, |_| false, PadState { rt: 1.0, ..pad(0) }));
        assert_eq!(cfg.pad_map[0], 7);
        s.capture = Some((false, 0));
        s.tick(&mut cfg, |vk| vk == 0x1B, pad(0));
        assert!(s.capture.is_none());
    }

    #[test]
    fn disconnected_pad_is_hidden() {
        let (s, cfg) = (State::default(), Config::default());
        assert!(!s.visible(&cfg, GAMEPAD));
    }
}
