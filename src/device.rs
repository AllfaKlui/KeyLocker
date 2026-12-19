//! Que aparelho cada jogador do replay estava usando, e como os comandos do jogo
//! viram teclas ou botões. O replay guarda ações (pular, atacar...), não teclas físicas,
//! por isso o mapeamento é editável na aba "Comandos".
use crate::brawl::{AIM_UP, DODGE, DOWN, HEAVY, JUMP, LEFT, LIGHT, RIGHT, THROW};
use crate::keys::index_of;
use crate::pad::{self, Family, PadState};

pub const ACTIONS: u8 = 0;
pub const KEYBOARD: u8 = 1;
pub const GAMEPAD: u8 = 2;
pub const DEVICES: [&str; 3] = ["Ações", "Teclado", "Controle"];

/// Ações do teclado, na ordem do mapeamento `kb_map`.
pub const KB_ACTIONS: [&str; 9] = ["Cima", "Baixo", "Esquerda", "Direita", "Pulo", "Ataque leve", "Ataque pesado", "Esquiva", "Pegar"];
const KB_BITS: [u16; 9] = [AIM_UP, DOWN, LEFT, RIGHT, JUMP, LIGHT, HEAVY, DODGE, THROW];
const KB_DEFAULT: [&str; 9] = ["W", "S", "A", "D", "space", "J", "K", "L", "H"];

/// Ações do controle (as direções vão no analógico esquerdo), na ordem de `pad_map`.
pub const PAD_ACTIONS: [&str; 5] = ["Pulo", "Ataque leve", "Ataque pesado", "Esquiva", "Pegar"];
const PAD_BITS: [u16; 5] = [JUMP, LIGHT, HEAVY, DODGE, THROW];
/// Botões que podem ser escolhidos.
pub const PAD_CHOICES: [&str; 10] = ["A", "B", "X", "Y", "LB", "RB", "LT", "RT", "LS", "RS"];
pub const PAD_DEFAULT: [u8; 5] = [0, 2, 1, 5, 3];

pub fn default_kb_map() -> [usize; 9] {
    KB_DEFAULT.map(|id| index_of(id).unwrap_or(0))
}

/// Teclas (índices em `KEYS`) usadas pelo mapeamento, sem repetir.
pub fn mapped_keys(map: &[usize; 9]) -> Vec<usize> {
    let mut out = Vec::new();
    for &k in map {
        if !out.contains(&k) {
            out.push(k);
        }
    }
    out
}

/// Teclas apertadas para um conjunto de comandos do jogo.
pub fn keys_from_flags(map: &[usize; 9], flags: u16) -> Vec<usize> {
    let mut out = Vec::new();
    for (&key, bit) in map.iter().zip(KB_BITS) {
        if flags & bit != 0 && !out.contains(&key) {
            out.push(key);
        }
    }
    out
}

/// Estado do controle para um conjunto de comandos do jogo.
pub fn pad_from_flags(map: &[u8; 5], flags: u16) -> PadState {
    let mut s = PadState { connected: true, family: Family::Xbox, ..PadState::default() };
    s.lx = if flags & LEFT != 0 { -1.0 } else if flags & RIGHT != 0 { 1.0 } else { 0.0 };
    s.ly = if flags & AIM_UP != 0 { -1.0 } else if flags & DOWN != 0 { 1.0 } else { 0.0 };
    for (&choice, bit) in map.iter().zip(PAD_BITS) {
        if flags & bit == 0 {
            continue;
        }
        match choice {
            0 => s.buttons |= pad::A,
            1 => s.buttons |= pad::B,
            2 => s.buttons |= pad::X,
            3 => s.buttons |= pad::Y,
            4 => s.buttons |= pad::LB,
            5 => s.buttons |= pad::RB,
            6 => s.lt = 1.0,
            7 => s.rt = 1.0,
            8 => s.buttons |= pad::LS,
            _ => s.buttons |= pad::RS,
        }
    }
    s
}

/// Qual dos botões escolhíveis está apertado agora (para o "clique e aperte").
pub fn pad_choice_down(s: &PadState) -> Option<u8> {
    let bits = [pad::A, pad::B, pad::X, pad::Y, pad::LB, pad::RB];
    if let Some(i) = bits.iter().position(|b| s.buttons & b != 0) {
        return Some(i as u8);
    }
    if s.lt > 0.5 {
        return Some(6);
    }
    if s.rt > 0.5 {
        return Some(7);
    }
    if s.buttons & pad::LS != 0 {
        return Some(8);
    }
    (s.buttons & pad::RS != 0).then_some(9)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flags_become_keys() {
        let map = default_kb_map();
        let keys = keys_from_flags(&map, LEFT | LIGHT);
        assert_eq!(keys, vec![index_of("A").unwrap(), index_of("J").unwrap()]);
        assert!(keys_from_flags(&map, 0).is_empty());
    }

    #[test]
    fn flags_become_pad() {
        let s = pad_from_flags(&PAD_DEFAULT, RIGHT | AIM_UP | JUMP | DODGE);
        assert_eq!((s.lx, s.ly), (1.0, -1.0));
        assert_eq!(s.buttons, pad::A | pad::RB);
        let t = pad_from_flags(&[6, 7, 0, 0, 0], JUMP | LIGHT);
        assert_eq!((t.lt, t.rt), (1.0, 1.0));
    }

    #[test]
    fn capture_reads_triggers() {
        assert_eq!(pad_choice_down(&PadState { rt: 0.9, ..PadState::default() }), Some(7));
        assert_eq!(pad_choice_down(&PadState::default()), None);
    }
}
