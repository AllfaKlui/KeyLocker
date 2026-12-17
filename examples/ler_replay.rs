//! Resumo de um replay: cargo run --example ler_replay -- arquivo.replay
fn main() {
    let path = std::env::args().nth(1).expect("informe o arquivo .replay");
    let m = keylocker::brawl::parse(&std::fs::read(path).expect("leitura")).expect("replay");
    println!("versão {} duração {} ms", m.version, m.length);
    for p in &m.players {
        let mut count = [0u32; 14];
        let mut prev = 0;
        for &(_, f) in &p.inputs {
            (0..14).filter(|b| f >> b & 1 == 1 && prev >> b & 1 == 0).for_each(|b| count[b] += 1);
            prev = f;
        }
        println!("{} ({}) mudanças {} apertos {:?}", p.name, p.id, p.inputs.len(), count);
    }
}
