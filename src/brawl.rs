//! Leitura do arquivo `.replay` do Brawlhalla (só o necessário: jogadores e comandos).
//! Formato documentado pela comunidade em BrawlhallaReplayLibrary (MIT, AllHailCheese).

pub const AIM_UP: u16 = 1;
pub const DOWN: u16 = 2;
pub const LEFT: u16 = 4;
pub const RIGHT: u16 = 8;
pub const JUMP: u16 = 16;
pub const HEAVY: u16 = 64;
pub const LIGHT: u16 = 128;
pub const DODGE: u16 = 256;
pub const THROW: u16 = 512;
pub const TAUNTS: u16 = 0x3C00;

pub const MAX_PLAYERS: usize = 4;

const KEY: [u8; 64] = [
    107, 16, 222, 60, 68, 75, 209, 70, 160, 16, 82, 193, 178, 49, 211, 106, 251, 172, 17, 222, 6,
    104, 8, 120, 140, 213, 179, 249, 106, 64, 214, 19, 12, 174, 157, 197, 212, 107, 84, 114, 252,
    87, 93, 26, 6, 115, 194, 81, 75, 176, 201, 140, 120, 4, 17, 122, 239, 116, 62, 70, 57, 160,
    199, 166,
];

#[derive(Debug, Clone, PartialEq)]
pub struct Player {
    pub entity: u32,
    /// Número da conta: é o que permite reconhecer "eu" em outros replays.
    pub id: u32,
    pub name: String,
    /// (tempo em ms, botões apertados)
    pub inputs: Vec<(u32, u16)>,
}

impl Player {
    pub fn at(&self, t: u32) -> u16 {
        let after = self.inputs.partition_point(|i| i.0 <= t);
        after.checked_sub(1).map_or(0, |i| self.inputs[i].1)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Match {
    pub version: u32,
    pub length: u32,
    pub players: Vec<Player>,
}

impl Match {
    /// Ordem de exibição: eu primeiro (se estiver na partida), depois os outros.
    pub fn order(&self, me: u32) -> Vec<usize> {
        let mut order: Vec<_> = (0..self.players.len()).collect();
        order.sort_by_key(|&i| self.players[i].id != me);
        order
    }
}

struct Bits {
    data: Vec<u8>,
    pos: usize,
}

type Res<T> = Result<T, String>;

impl Bits {
    fn read(&mut self, n: u32) -> Res<u32> {
        let mut v = 0u64;
        for _ in 0..n {
            let byte = *self.data.get(self.pos / 8).ok_or("o arquivo terminou antes da hora")?;
            v = v << 1 | u64::from(byte >> (7 - self.pos % 8) & 1);
            self.pos += 1;
        }
        Ok(v as u32)
    }
    fn bit(&mut self) -> Res<bool> {
        Ok(self.read(1)? == 1)
    }
    fn int(&mut self) -> Res<u32> {
        self.read(32)
    }
    fn skip(&mut self, ints: usize) -> Res<()> {
        for _ in 0..ints {
            self.int()?;
        }
        Ok(())
    }
    fn text(&mut self) -> Res<String> {
        let len = self.read(16)?;
        let bytes = (0..len).map(|_| self.read(8).map(|b| b as u8)).collect::<Res<Vec<_>>>()?;
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    }
}

fn game_data(b: &mut Bits) -> Res<Vec<Player>> {
    b.skip(15 + 1)?; // regras da partida e mapa
    let heroes = b.read(16)?;
    if !(1..=5).contains(&heroes) {
        return Err("formato não reconhecido (quantidade de lendas)".into());
    }
    let mut players = Vec::new();
    while b.bit()? {
        let entity = b.int()?;
        let id = b.int()?;
        let name = b.text()?;
        b.skip(6 + 8)?; // cores, efeitos e provocações
        b.read(32)?; // provocações de vitória e derrota
        while b.bit()? {
            b.int()?;
        }
        b.read(16)?; // avatar
        b.skip(2)?; // time e tempo de conexão
        for _ in 0..heroes {
            b.skip(3)?;
            b.read(32)?; // visuais das armas
        }
        b.bit()?; // bot
        if b.bit()? {
            b.skip(3)?; // desvantagens
        }
        players.push(Player { entity, id, name, inputs: Vec::new() });
        if players.len() > 16 {
            return Err("jogadores demais".into());
        }
    }
    b.int()?; // verificação
    Ok(players)
}

pub fn parse(raw: &[u8]) -> Res<Match> {
    let mut data = miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(raw, 32 << 20)
        .map_err(|_| "não é um replay do Brawlhalla".to_string())?;
    for (i, byte) in data.iter_mut().enumerate() {
        *byte ^= KEY[i % KEY.len()];
    }
    let mut b = Bits { data, pos: 0 };
    let version = b.int()?;
    let mut players = Vec::new();
    let mut inputs: Vec<(u32, Vec<(u32, u16)>)> = Vec::new();
    let mut length = 0;
    loop {
        match b.read(4)? {
            1 => {
                while b.bit()? {
                    let entity = b.read(5)?;
                    let count = b.int()?;
                    let mut list = Vec::new();
                    for _ in 0..count {
                        let t = b.int()?;
                        let flags = if b.bit()? { b.read(14)? as u16 } else { 0 };
                        list.push((t, flags));
                    }
                    list.sort_by_key(|i| i.0);
                    inputs.push((entity, list));
                }
            }
            2 => break,
            3 => {
                b.int()?; // semente
                if b.int()? != 0 {
                    b.text()?; // nome da fila
                }
                b.bit()?; // online
            }
            4 => players = game_data(&mut b)?,
            5 | 7 => {
                while b.bit()? {
                    b.read(5)?;
                    b.int()?;
                }
            }
            6 => {
                length = b.int()?.max(length);
                if b.bit()? {
                    while b.bit()? {
                        b.read(5 + 16)?;
                    }
                }
                b.int()?;
            }
            other => return Err(format!("versão {version} do replay ainda não é suportada (bloco {other})")),
        }
    }
    for (entity, list) in inputs {
        if let Some(p) = players.iter_mut().find(|p| p.entity == entity) {
            length = length.max(list.last().map_or(0, |i| i.0));
            p.inputs.extend(list);
        }
    }
    if players.is_empty() {
        return Err("nenhum jogador no replay".into());
    }
    Ok(Match { version, length: length.min(crate::replay::MAX_MS), players })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Monta um replay inventado no mesmo formato.
    fn fake() -> Vec<u8> {
        let mut bits = Vec::new();
        let mut put = |v: u32, n: u32| (0..n).rev().for_each(|i| bits.push((v >> i & 1) as u8));
        put(273, 32);
        put(3, 4);
        for (v, n) in [(7, 32), (0, 32), (1, 1)] {
            put(v, n);
        }
        put(4, 4);
        (0..16).for_each(|_| put(0, 32));
        put(1, 16);
        for (entity, id, name) in [(1u32, 100u32, "Amigo"), (2, 200, "Eu")] {
            put(1, 1);
            put(entity, 32);
            put(id, 32);
            put(name.len() as u32, 16);
            name.bytes().for_each(|c| put(c.into(), 8));
            (0..14).for_each(|_| put(0, 32));
            put(0, 32);
            put(0, 1);
            put(0, 16);
            (0..2 + 3 + 1).for_each(|_| put(0, 32));
            put(0, 2);
        }
        put(0, 1);
        put(0, 32);
        put(1, 4);
        put(1, 1);
        put(2, 5);
        put(2, 32);
        put(1000, 32);
        put(1, 1);
        put(u32::from(LEFT | JUMP), 14);
        put(1500, 32);
        put(0, 1);
        put(0, 1);
        put(2, 4);
        let mut bytes = vec![0u8; bits.len().div_ceil(8)];
        bits.iter().enumerate().for_each(|(i, &b)| bytes[i / 8] |= b << (7 - i % 8));
        bytes.iter_mut().enumerate().for_each(|(i, b)| *b ^= KEY[i % 64]);
        miniz_oxide::deflate::compress_to_vec_zlib(&bytes, 6)
    }

    #[test]
    fn reads_players_and_inputs() {
        let m = parse(&fake()).unwrap();
        assert_eq!((m.version, m.length, m.players.len()), (273, 1500, 2));
        let me = &m.players[1];
        assert_eq!((me.name.as_str(), me.id), ("Eu", 200));
        assert_eq!((me.at(999), me.at(1200), me.at(1600)), (0, LEFT | JUMP, 0));
        assert_eq!(m.order(200), vec![1, 0]);
        assert_eq!(m.order(0), vec![0, 1]);
    }

    #[test]
    fn rejects_broken_files() {
        assert!(parse(b"qualquer coisa").is_err());
        let ok = fake();
        assert!(parse(&ok[..ok.len() / 2]).is_err());
    }
}
