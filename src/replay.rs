//! Gravação dos movimentos e reprodução por cima do replay do jogo.
use crate::brawl::Match;
use crate::keys::{index_of, KEYS};
use crate::pad::{Family, PadState};

pub const MAX_MS: u32 = 2 * 60 * 60 * 1000;
pub const SPEEDS: [f64; 5] = [0.25, 0.5, 1.0, 1.5, 2.0];

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Frame {
    pub t: u32,
    pub pressed: Vec<usize>,
    pub pad: PadState,
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Recording {
    /// Teclas que estavam na tela durante a gravação.
    pub keys: Vec<usize>,
    pub frames: Vec<Frame>,
    pub length: u32,
}

fn ids(list: &[usize]) -> String {
    list.iter().map(|&i| KEYS[i].id).collect::<Vec<_>>().join(",")
}

impl Recording {
    pub fn new(keys: Vec<usize>) -> Self {
        Recording { keys, ..Default::default() }
    }

    /// Guarda só quando algo muda.
    pub fn push(&mut self, t: u32, pressed: &[usize], pad: PadState) {
        self.length = t;
        let pressed: Vec<_> = pressed.iter().copied().filter(|i| self.keys.contains(i)).collect();
        if self.frames.last().is_none_or(|f| f.pressed != pressed || f.pad != pad) {
            self.frames.push(Frame { t, pressed, pad });
        }
    }

    pub fn at(&self, t: u32) -> Frame {
        let after = self.frames.partition_point(|f| f.t <= t);
        after.checked_sub(1).map(|i| self.frames[i].clone()).unwrap_or_default()
    }

    pub fn serialize(&self) -> String {
        let mut out = format!("KLR1\nkeys={}\nlength={}\n", ids(&self.keys), self.length);
        for f in &self.frames {
            let p = f.pad;
            let family = match p.family {
                Family::Xbox => 0,
                Family::PlayStation => 1,
                Family::Nintendo => 2,
            };
            out += &format!(
                "{};{};{};{};{};{};{};{};{};{};{}\n",
                f.t, ids(&f.pressed), p.connected as u8, family, p.buttons,
                p.lx, p.ly, p.rx, p.ry, p.lt, p.rt
            );
        }
        out
    }

    /// Linhas estragadas são ignoradas; outro tipo de arquivo é recusado.
    pub fn parse(text: &str) -> Option<Self> {
        let mut lines = text.lines();
        if lines.next()?.trim() != "KLR1" {
            return None;
        }
        let list = |s: &str| s.split(',').filter_map(index_of).collect::<Vec<_>>();
        let mut rec = Recording::default();
        for line in lines {
            if let Some(v) = line.strip_prefix("keys=") {
                rec.keys = list(v);
            } else if let Some(v) = line.strip_prefix("length=") {
                rec.length = v.parse().unwrap_or(0).min(MAX_MS);
            } else if let Some(frame) = parse_frame(line, &list) {
                if rec.frames.last().is_none_or(|f| f.t <= frame.t) {
                    rec.length = rec.length.max(frame.t.min(MAX_MS));
                    rec.frames.push(frame);
                }
            }
        }
        Some(rec)
    }
}

fn parse_frame(line: &str, list: &impl Fn(&str) -> Vec<usize>) -> Option<Frame> {
    let p: Vec<_> = line.split(';').collect();
    if p.len() != 11 {
        return None;
    }
    let axis = |i: usize| p[i].parse::<f32>().ok().filter(|v| v.is_finite()).map(|v| v.clamp(-1.0, 1.0));
    Some(Frame {
        t: p[0].parse().ok()?,
        pressed: list(p[1]),
        pad: PadState {
            connected: p[2] == "1",
            family: match p[3] {
                "1" => Family::PlayStation,
                "2" => Family::Nintendo,
                _ => Family::Xbox,
            },
            buttons: p[4].parse().ok()?,
            lx: axis(5)?, ly: axis(6)?, rx: axis(7)?, ry: axis(8)?, lt: axis(9)?, rt: axis(10)?,
        },
    })
}

/// O que está sendo reproduzido.
pub enum Source {
    /// Gravação feita pelo KeyLocker.
    Own(Recording),
    /// Replay do próprio jogo.
    Game(Match),
}

pub struct Player {
    pub source: Source,
    pub position: f64,
    pub speed: usize,
    pub paused: bool,
}

impl Player {
    pub fn new(source: Source) -> Self {
        Player { source, position: 0.0, speed: 2, paused: false }
    }

    pub fn length(&self) -> u32 {
        match &self.source {
            Source::Own(r) => r.length,
            Source::Game(m) => m.length,
        }
    }

    /// Avança `ms` de tempo real. Retorna false quando termina.
    pub fn advance(&mut self, ms: f64) -> bool {
        if !self.paused {
            self.position += ms * SPEEDS[self.speed];
        }
        self.position <= self.length() as f64
    }

    pub fn seek(&mut self, ms: f64) {
        self.position = (self.position + ms).clamp(0.0, self.length() as f64);
    }

    pub fn change_speed(&mut self, step: i32) {
        self.speed = (self.speed as i32 + step).clamp(0, SPEEDS.len() as i32 - 1) as usize;
    }
}

pub fn clock(ms: u32) -> String {
    format!("{:02}:{:02}", ms / 60_000, ms / 1000 % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Recording {
        let w = index_of("W").unwrap();
        let mut rec = Recording::new(vec![w]);
        rec.push(0, &[], PadState::default());
        rec.push(500, &[w, index_of("P").unwrap()], PadState { connected: true, lx: -0.5, ..Default::default() });
        rec.push(600, &[w], PadState { connected: true, lx: -0.5, ..Default::default() });
        rec.push(2000, &[], PadState::default());
        rec
    }

    #[test]
    fn stores_only_changes_and_selected_keys() {
        let rec = sample();
        assert_eq!(rec.frames.len(), 3);
        assert_eq!(rec.at(700).pressed, vec![index_of("W").unwrap()]);
        assert_eq!(rec.at(100).pressed, Vec::<usize>::new());
        assert_eq!(rec.length, 2000);
    }

    #[test]
    fn file_roundtrip_and_garbage() {
        let rec = sample();
        assert_eq!(Recording::parse(&rec.serialize()), Some(rec));
        assert_eq!(Recording::parse("qualquer coisa"), None);
        assert!(Recording::parse("KLR1\nlixo\n1;;1;0;x;0;0;0;0;0;0").unwrap().frames.is_empty());
    }

    #[test]
    fn player_controls() {
        let mut p = Player::new(Source::Own(sample()));
        p.change_speed(-9);
        assert!(p.advance(400.0));
        assert_eq!(p.position, 100.0);
        p.paused = true;
        p.advance(1000.0);
        assert_eq!(p.position, 100.0);
        p.seek(-500.0);
        assert_eq!(p.position, 0.0);
        p.paused = false;
        assert!(!p.advance(10_000.0));
        assert_eq!(clock(65_400), "01:05");
    }
}
