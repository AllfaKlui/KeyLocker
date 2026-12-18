//! Teclado ABNT2 + mouse: rótulo, código virtual do Windows e posição.

pub struct Key {
    pub id: &'static str,
    pub label: &'static str,
    pub vk: u16,
    pub x: f32,
    pub y: f32,
    pub w: f32,
}

macro_rules! keys {
    ($(($id:literal, $label:literal, $vk:expr, $x:expr, $y:expr, $w:expr)),* $(,)?) => {
        &[$(Key { id: $id, label: $label, vk: $vk, x: $x, y: $y, w: $w }),*]
    };
}

#[rustfmt::skip]
pub const KEYS: &[Key] = keys![
    ("esc","Esc",0x1B,0.0,0.0,1.0),
    ("f1","F1",0x70,2.0,0.0,1.0), ("f2","F2",0x71,3.0,0.0,1.0), ("f3","F3",0x72,4.0,0.0,1.0), ("f4","F4",0x73,5.0,0.0,1.0),
    ("f5","F5",0x74,6.5,0.0,1.0), ("f6","F6",0x75,7.5,0.0,1.0), ("f7","F7",0x76,8.5,0.0,1.0), ("f8","F8",0x77,9.5,0.0,1.0),
    ("f9","F9",0x78,11.0,0.0,1.0), ("f10","F10",0x79,12.0,0.0,1.0), ("f11","F11",0x7A,13.0,0.0,1.0), ("f12","F12",0x7B,14.0,0.0,1.0),
    ("apostrophe","'",0xC0,0.0,1.25,1.0),
    ("1","1",0x31,1.0,1.25,1.0), ("2","2",0x32,2.0,1.25,1.0), ("3","3",0x33,3.0,1.25,1.0), ("4","4",0x34,4.0,1.25,1.0), ("5","5",0x35,5.0,1.25,1.0),
    ("6","6",0x36,6.0,1.25,1.0), ("7","7",0x37,7.0,1.25,1.0), ("8","8",0x38,8.0,1.25,1.0), ("9","9",0x39,9.0,1.25,1.0), ("0","0",0x30,10.0,1.25,1.0),
    ("minus","-",0xBD,11.0,1.25,1.0), ("equal","=",0xBB,12.0,1.25,1.0), ("backspace","Back",0x08,13.0,1.25,2.0),
    ("tab","Tab",0x09,0.0,2.25,1.5),
    ("Q","Q",0x51,1.5,2.25,1.0), ("W","W",0x57,2.5,2.25,1.0), ("E","E",0x45,3.5,2.25,1.0), ("R","R",0x52,4.5,2.25,1.0), ("T","T",0x54,5.5,2.25,1.0),
    ("Y","Y",0x59,6.5,2.25,1.0), ("U","U",0x55,7.5,2.25,1.0), ("I","I",0x49,8.5,2.25,1.0), ("O","O",0x4F,9.5,2.25,1.0), ("P","P",0x50,10.5,2.25,1.0),
    ("acute","´",0xDB,11.5,2.25,1.0), ("lbracket","[",0xDD,12.5,2.25,1.0), ("enter","Enter",0x0D,13.5,2.25,1.5),
    ("caps","Caps",0x14,0.0,3.25,1.75),
    ("A","A",0x41,1.75,3.25,1.0), ("S","S",0x53,2.75,3.25,1.0), ("D","D",0x44,3.75,3.25,1.0), ("F","F",0x46,4.75,3.25,1.0), ("G","G",0x47,5.75,3.25,1.0),
    ("H","H",0x48,6.75,3.25,1.0), ("J","J",0x4A,7.75,3.25,1.0), ("K","K",0x4B,8.75,3.25,1.0), ("L","L",0x4C,9.75,3.25,1.0),
    ("cedilla","Ç",0xBA,10.75,3.25,1.0), ("tilde","~",0xDE,11.75,3.25,1.0), ("rbracket","]",0xDC,12.75,3.25,1.0),
    ("lshift","Shift",0xA0,0.0,4.25,1.25), ("backslash","\\",0xE2,1.25,4.25,1.0),
    ("Z","Z",0x5A,2.25,4.25,1.0), ("X","X",0x58,3.25,4.25,1.0), ("C","C",0x43,4.25,4.25,1.0), ("V","V",0x56,5.25,4.25,1.0), ("B","B",0x42,6.25,4.25,1.0),
    ("N","N",0x4E,7.25,4.25,1.0), ("M","M",0x4D,8.25,4.25,1.0), ("comma",",",0xBC,9.25,4.25,1.0), ("period",".",0xBE,10.25,4.25,1.0),
    ("semicolon",";",0xBF,11.25,4.25,1.0), ("slash","/",0xC1,12.25,4.25,1.0), ("rshift","Shift D",0xA1,13.25,4.25,1.75),
    ("lctrl","Ctrl",0xA2,0.0,5.25,1.25), ("win","Win",0x5B,1.25,5.25,1.25), ("lalt","Alt",0xA4,2.5,5.25,1.25),
    ("space","Espaço",0x20,3.75,5.25,6.25), ("ralt","AltGr",0xA5,10.0,5.25,1.5), ("rctrl","Ctrl D",0xA3,11.5,5.25,1.5),
    ("up","↑",0x26,16.5,4.25,1.0), ("left","←",0x25,15.5,5.25,1.0), ("down","↓",0x28,16.5,5.25,1.0), ("right","→",0x27,17.5,5.25,1.0),
    ("numlock","Num",0x90,19.0,1.25,1.0), ("numdiv","N /",0x6F,20.0,1.25,1.0), ("nummul","N *",0x6A,21.0,1.25,1.0), ("numsub","N -",0x6D,22.0,1.25,1.0),
    ("num7","N 7",0x67,19.0,2.25,1.0), ("num8","N 8",0x68,20.0,2.25,1.0), ("num9","N 9",0x69,21.0,2.25,1.0), ("numadd","N +",0x6B,22.0,2.25,1.0),
    ("num4","N 4",0x64,19.0,3.25,1.0), ("num5","N 5",0x65,20.0,3.25,1.0), ("num6","N 6",0x66,21.0,3.25,1.0),
    ("num1","N 1",0x61,19.0,4.25,1.0), ("num2","N 2",0x62,20.0,4.25,1.0), ("num3","N 3",0x63,21.0,4.25,1.0),
    ("num0","N 0",0x60,19.0,5.25,2.0), ("numdec","N ,",0x6E,21.0,5.25,1.0),
    ("mouse1","M1",0x01,0.0,6.5,1.5), ("mouse3","M3",0x04,1.5,6.5,1.5), ("mouse2","M2",0x02,3.0,6.5,1.5),
    ("mouse4","M4",0x05,4.5,6.5,1.5), ("mouse5","M5",0x06,6.0,6.5,1.5),
    ("insert","Ins",0x2D,15.5,1.25,1.0), ("home","Home",0x24,16.5,1.25,1.0), ("pageup","PgUp",0x21,17.5,1.25,1.0),
    ("delete","Del",0x2E,15.5,2.25,1.0), ("end","End",0x23,16.5,2.25,1.0), ("pagedown","PgDn",0x22,17.5,2.25,1.0),
];

/// Modelos de teclado. A identidade de cada tecla é a posição física; muda só o desenho.
pub const MODELS: [&str; 3] = ["ABNT2 (Brasil)", "US completo", "US 75% (AK820)"];
pub const US75: u8 = 2;

/// Como uma tecla aparece num modelo.
#[derive(Clone, Copy)]
pub struct Look {
    pub label: &'static str,
    pub x: f32,
    pub y: f32,
    pub w: f32,
}

/// `None` quando o modelo não tem essa tecla.
pub fn look(model: u8, index: usize) -> Option<Look> {
    let k = &KEYS[index];
    let mut l = Look { label: k.label, x: k.x, y: k.y, w: k.w };
    if model == 0 {
        return Some(l);
    }
    // teclados US não têm as duas teclas extras do ABNT2
    if matches!(k.id, "backslash" | "slash") {
        return None;
    }
    // mesma posição física, outra legenda
    l.label = match k.id {
        "apostrophe" => "`",
        "acute" => "[",
        "lbracket" => "]",
        "rbracket" => "\\",
        "cedilla" => ";",
        "tilde" => "'",
        "semicolon" => "/",
        "ralt" => "Alt D",
        _ => l.label,
    };
    let (x, w) = match k.id {
        "rbracket" => (13.5, 1.5),
        "enter" => (12.75, 2.25),
        "lshift" => (0.0, 2.25),
        _ => (l.x, l.w),
    };
    (l.x, l.w) = (x, w);
    match k.id {
        "rbracket" => l.y = 2.25,
        "enter" => l.y = 3.25,
        _ => {}
    }
    if model != US75 {
        return Some(l);
    }
    if k.id.starts_with("num") || k.id == "insert" {
        return None;
    }
    let spot = match k.id {
        "delete" => Some((15.25, 0.0, 1.0)),
        "home" => Some((15.25, 1.25, 1.0)),
        "pageup" => Some((15.25, 2.25, 1.0)),
        "pagedown" => Some((15.25, 3.25, 1.0)),
        "end" => Some((15.25, 4.25, 1.0)),
        "rshift" => Some((12.25, 4.25, 1.75)),
        "up" => Some((14.1, 4.45, 1.0)),
        "left" => Some((13.1, 5.45, 1.0)),
        "down" => Some((14.1, 5.45, 1.0)),
        "right" => Some((15.1, 5.45, 1.0)),
        "ralt" => Some((10.0, 5.25, 1.0)),
        // a tecla Fn fica entre Alt e Ctrl, mas o Windows não a enxerga
        "rctrl" => Some((12.0, 5.25, 1.0)),
        _ => None,
    };
    if let Some((x, y, w)) = spot {
        (l.x, l.y, l.w) = (x, y, w);
    } else if l.y == 0.0 && l.x > 0.0 {
        // fileira F mais junta que no teclado completo
        let n = k.vk - 0x70;
        l.x = 1.25 + f32::from(n) + f32::from(n / 4) * 0.25;
    }
    if k.id.starts_with("mouse") {
        l.y = 6.7;
    }
    Some(l)
}

/// Código físico das teclas de pontuação, cujo código virtual muda com o idioma do Windows.
pub fn scan_code(vk: u16) -> Option<u32> {
    Some(match vk {
        0xC0 => 0x29,
        0xBD => 0x0C,
        0xBB => 0x0D,
        0xDB => 0x1A,
        0xDD => 0x1B,
        0xBA => 0x27,
        0xDE => 0x28,
        0xDC => 0x2B,
        0xE2 => 0x56,
        0xBC => 0x33,
        0xBE => 0x34,
        0xBF => 0x35,
        0xC1 => 0x73,
        _ => return None,
    })
}

pub const PRESETS: &[(&str, &[&str])] = &[
    ("WASD", &["W", "A", "S", "D", "lshift", "space"]),
    ("FPS", &["esc", "tab", "1", "2", "3", "4", "Q", "W", "E", "R", "A", "S", "D", "F", "G",
              "lshift", "Z", "X", "C", "V", "lctrl", "space", "mouse1", "mouse2"]),
    ("MOBA", &["1", "2", "3", "4", "Q", "W", "E", "R", "D", "F", "B", "space", "mouse1", "mouse2"]),
    ("Setas", &["up", "left", "down", "right", "space"]),
];

pub fn index_of(id: &str) -> Option<usize> {
    KEYS.iter().position(|k| k.id == id)
}

pub struct Placed {
    pub key: usize,
    pub x: f32,
    pub y: f32,
    pub w: f32,
}

/// Encolhe os vazios grandes de um eixo; devolve o deslocamento de cada trecho.
fn squeeze(mut spans: Vec<(f32, f32)>) -> impl Fn(f32) -> f32 {
    const GAP: f32 = 0.5;
    spans.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut shifts = Vec::new();
    let mut removed = spans.first().map_or(0.0, |s| s.0);
    let mut end = spans.first().map_or(0.0, |s| s.0);
    for (start, stop) in spans {
        if start - end > GAP {
            removed += start - end - GAP;
        }
        shifts.push((start, removed));
        end = end.max(stop);
    }
    move |v| v - shifts.iter().rev().find(|s| s.0 <= v).map_or(0.0, |s| s.1)
}

/// Posições das teclas escolhidas (em unidades de tecla), largura e altura.
pub fn compact_layout(selected: &[usize], model: u8) -> (Vec<Placed>, f32, f32) {
    let keys = || selected.iter().filter_map(move |&i| Some((i, look(model, i)?)));
    let mx = squeeze(keys().map(|(_, k)| (k.x, k.x + k.w)).collect());
    let my = squeeze(keys().map(|(_, k)| (k.y, k.y + 1.0)).collect());
    let placed: Vec<_> = keys()
        .map(|(key, k)| Placed { key, x: mx(k.x), y: my(k.y), w: k.w })
        .collect();
    let width = placed.iter().fold(0.0f32, |m, p| m.max(p.x + p.w));
    let height = placed.iter().fold(0.0f32, |m, p| m.max(p.y + 1.0));
    (placed, width, height)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn ids_and_codes_are_unique() {
        assert_eq!(KEYS.iter().map(|k| k.id).collect::<HashSet<_>>().len(), KEYS.len());
        assert_eq!(KEYS.iter().map(|k| k.vk).collect::<HashSet<_>>().len(), KEYS.len());
    }

    #[test]
    fn presets_use_known_keys() {
        for (_, ids) in PRESETS {
            assert!(ids.iter().all(|id| index_of(id).is_some()));
        }
    }

    #[test]
    fn layout_never_overlaps() {
        let (p, _, _) = compact_layout(&(0..KEYS.len()).collect::<Vec<_>>(), 0);
        check(&p);
        for model in 1..3 {
            check(&compact_layout(&(0..KEYS.len()).collect::<Vec<_>>(), model).0);
        }
    }

    fn check(p: &[Placed]) {
        for (i, a) in p.iter().enumerate() {
            for b in &p[i + 1..] {
                assert!(a.x + a.w <= b.x + 1e-4 || b.x + b.w <= a.x + 1e-4
                    || a.y + 1.0 <= b.y + 1e-4 || b.y + 1.0 <= a.y + 1e-4);
            }
        }
    }

    #[test]
    fn distant_keys_are_brought_closer() {
        let ids = [index_of("Q").unwrap(), index_of("P").unwrap()];
        assert!(compact_layout(&ids, 0).1 < 3.0);
        assert_eq!(compact_layout(&[], 0).1, 0.0);
    }

    #[test]
    fn us_keyboard_has_slash_and_backslash() {
        let slash = look(US75, index_of("semicolon").unwrap()).unwrap();
        let back = look(US75, index_of("rbracket").unwrap()).unwrap();
        assert_eq!((slash.label, back.label), ("/", "\\"));
        // posições físicas: / é o scan 0x35 e \ é o 0x2B
        assert_eq!(scan_code(KEYS[index_of("semicolon").unwrap()].vk), Some(0x35));
        assert_eq!(scan_code(KEYS[index_of("rbracket").unwrap()].vk), Some(0x2B));
        assert!(look(US75, index_of("num1").unwrap()).is_none());
    }
}
