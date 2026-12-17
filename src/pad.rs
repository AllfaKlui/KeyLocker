//! Estado do controle, já normalizado.

pub const A: u32 = 1 << 0;
pub const B: u32 = 1 << 1;
pub const X: u32 = 1 << 2;
pub const Y: u32 = 1 << 3;
pub const BACK: u32 = 1 << 4;
pub const GUIDE: u32 = 1 << 5;
pub const START: u32 = 1 << 6;
pub const LS: u32 = 1 << 7;
pub const RS: u32 = 1 << 8;
pub const LB: u32 = 1 << 9;
pub const RB: u32 = 1 << 10;
pub const UP: u32 = 1 << 11;
pub const DOWN: u32 = 1 << 12;
pub const LEFT: u32 = 1 << 13;
pub const RIGHT: u32 = 1 << 14;
// botões extras (traseiros), quando o controle os informa
pub const L4: u32 = 1 << 15;
pub const R4: u32 = 1 << 16;
pub const L5: u32 = 1 << 17;
pub const R5: u32 = 1 << 18;

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub enum Family {
    #[default]
    Xbox,
    PlayStation,
    Nintendo,
}

impl Family {
    pub fn from_name(name: &str) -> Self {
        let n = name.to_lowercase();
        let has = |list: &[&str]| list.iter().any(|s| n.contains(s));
        if has(&["ps3", "ps4", "ps5", "dualsense", "dualshock", "playstation"]) {
            Family::PlayStation
        } else if has(&["nintendo", "switch", "joy-con"]) {
            Family::Nintendo
        } else {
            Family::Xbox
        }
    }
}

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct PadState {
    pub connected: bool,
    pub family: Family,
    pub buttons: u32,
    pub lx: f32,
    pub ly: f32,
    pub rx: f32,
    pub ry: f32,
    pub lt: f32,
    pub rt: f32,
}

impl PadState {
    pub fn active(&self) -> bool {
        const DEAD: f32 = 0.25;
        self.buttons != 0
            || [self.lx, self.ly, self.rx, self.ry, self.lt, self.rt].iter().any(|v| v.abs() > DEAD)
    }
}

/// Converte o eixo bruto, ignora a folga do analógico e arredonda (evita redesenho à toa).
pub fn axis(raw: i16) -> f32 {
    let v = (raw as f32 / 32767.0).clamp(-1.0, 1.0);
    if v.abs() < 0.08 { 0.0 } else { (v * 50.0).round() / 50.0 }
}
