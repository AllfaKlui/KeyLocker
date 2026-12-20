//! Vídeo: usa o ffmpeg instalado no PC para mostrar quadros e gravar o .mp4 com as teclas.
//! O replay do jogo não tem imagem; o vídeo vem de uma gravação feita pelo usuário.
use crate::brawl::Match;
use crate::config::{Config, PLAYER};
use crate::draw;
use ab_glyph::FontVec;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use tiny_skia::{FilterQuality, IntSize, Pixmap, PixmapPaint, Transform};

/// Quadros por segundo da camada de teclas (o vídeo mantém o próprio ritmo).
pub const FPS: u32 = 30;
pub const CORNERS: [&str; 4] = ["Canto inferior esquerdo", "Canto inferior direito", "Canto superior esquerdo", "Canto superior direito"];
/// Tamanho máximo da prévia na tela de configuração.
pub const PREVIEW: (u32, u32) = (576, 324);
pub const EXTENSIONS: [&str; 6] = ["mp4", "mkv", "mov", "avi", "webm", "flv"];

pub fn is_video(path: &Path) -> bool {
    path.extension().is_some_and(|e| EXTENSIONS.iter().any(|x| e.eq_ignore_ascii_case(x)))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Info {
    pub width: u32,
    pub height: u32,
    pub duration_ms: u32,
}

/// Procura o ffmpeg/ffprobe: ao lado do programa, no PATH e nos lugares do winget.
pub fn find_tool(name: &str) -> Option<PathBuf> {
    let file = format!("{name}{}", std::env::consts::EXE_SUFFIX);
    let mut dirs: Vec<PathBuf> = Vec::new();
    if let Some(dir) = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)) {
        dirs.push(dir);
    }
    if let Some(path) = std::env::var_os("PATH") {
        dirs.extend(std::env::split_paths(&path));
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) {
        let winget = local.join("Microsoft").join("WinGet");
        dirs.push(winget.join("Links"));
        if let Ok(packages) = std::fs::read_dir(winget.join("Packages")) {
            for package in packages.flatten().filter(|p| p.file_name().to_string_lossy().contains("FFmpeg")) {
                if let Ok(inner) = std::fs::read_dir(package.path()) {
                    dirs.extend(inner.flatten().map(|d| d.path().join("bin")));
                }
            }
        }
    }
    dirs.into_iter().map(|d| d.join(&file)).find(|f| f.is_file())
}

pub struct Tools {
    pub ffmpeg: PathBuf,
    pub ffprobe: PathBuf,
}

pub fn find_tools() -> Option<Tools> {
    Some(Tools { ffmpeg: find_tool("ffmpeg")?, ffprobe: find_tool("ffprobe")? })
}

fn command(tool: &Path) -> Command {
    #[cfg_attr(not(windows), allow(unused_mut))]
    let mut c = Command::new(tool);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // sem janela preta de console
    }
    c
}

fn parse_probe(text: &str) -> Option<Info> {
    let value = |key: &str| text.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix('=')).map(str::trim);
    let (width, height) = (value("width")?.parse().ok()?, value("height")?.parse().ok()?);
    let seconds: f64 = value("duration")?.parse().ok()?;
    (width > 0 && height > 0 && seconds.is_finite() && seconds > 0.0)
        .then(|| Info { width, height, duration_ms: (seconds * 1000.0) as u32 })
}

pub fn probe(ffprobe: &Path, video: &Path) -> Result<Info, String> {
    let out = command(ffprobe)
        .args(["-v", "error", "-select_streams", "v:0", "-show_entries", "stream=width,height:format=duration",
               "-of", "default=noprint_wrappers=1"])
        .arg(video)
        .output()
        .map_err(|e| format!("não consegui abrir o ffprobe: {e}"))?;
    parse_probe(&String::from_utf8_lossy(&out.stdout)).ok_or_else(|| "o arquivo não parece ser um vídeo".to_string())
}

/// Tamanho do vídeo ajustado para caber na caixa, sem distorcer.
pub fn fit(info: &Info, max: (u32, u32)) -> (u32, u32) {
    let k = (max.0 as f32 / info.width as f32).min(max.1 as f32 / info.height as f32);
    (((info.width as f32 * k).round() as u32).max(1), ((info.height as f32 * k).round() as u32).max(1))
}

/// Um quadro do vídeo em RGBA, já no tamanho `size`.
pub fn frame_at(ffmpeg: &Path, video: &Path, pos_ms: u32, size: (u32, u32)) -> Result<Vec<u8>, String> {
    let out = command(ffmpeg)
        .args(["-v", "error", "-ss", &format!("{:.3}", pos_ms as f64 / 1000.0), "-i"])
        .arg(video)
        .args(["-an", "-frames:v", "1", "-vf", &format!("scale={}:{}", size.0, size.1), "-f", "rawvideo", "-pix_fmt", "rgba", "-"])
        .stderr(Stdio::null())
        .output()
        .map_err(|e| format!("não consegui abrir o ffmpeg: {e}"))?;
    if out.stdout.len() == (size.0 * size.1 * 4) as usize {
        Ok(out.stdout)
    } else {
        Err("não consegui ler esse ponto do vídeo".into())
    }
}

/// Comandos de cada jogador (ordem "eu primeiro") no instante `t` do vídeo menos o atraso.
/// Antes do começo ou depois do fim do replay, ninguém aperta nada.
pub fn flags_at(m: &Match, me: u32, video_ms: i64, offset_ms: i64) -> Vec<u16> {
    let t = video_ms - offset_ms;
    m.order(me)
        .into_iter()
        .take(crate::brawl::MAX_PLAYERS)
        .map(|i| if t < 0 || t > m.length as i64 { 0 } else { m.players[i].at(t as u32) })
        .collect()
}

/// Painéis dos jogadores visíveis, empilhados numa imagem só (com a opacidade já aplicada).
pub fn overlay(cfg: &Config, m: &Match, flags: &[u16], dpi: f32, font: &FontVec) -> Option<Pixmap> {
    let order = m.order(cfg.me);
    let mut panels = Vec::new();
    for (slot, &i) in order.iter().take(crate::brawl::MAX_PLAYERS).enumerate() {
        if !cfg.panels[PLAYER + slot].visible {
            continue;
        }
        let p = &m.players[i];
        let canvas = draw::player_panel(cfg, cfg.device_of(p.id), slot, &p.name, flags.get(slot).copied().unwrap_or(0),
                                        false, dpi, font);
        panels.push(canvas.pix);
    }
    let gap = (8.0 * dpi).round() as u32;
    let width = panels.iter().map(Pixmap::width).max()?;
    let height = panels.iter().map(Pixmap::height).sum::<u32>() + gap * (panels.len() as u32 - 1);
    let mut out = Pixmap::new(width, height)?;
    let mut y = 0;
    for p in &panels {
        out.draw_pixmap(0, y as i32, p.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
        y += p.height() + gap;
    }
    let k = cfg.opacity.clamp(0.0, 1.0);
    if k < 1.0 {
        for b in out.data_mut() {
            *b = (*b as f32 * k).round() as u8;
        }
    }
    Some(out)
}

/// Onde a camada fica no quadro (0 inferior esq., 1 inferior dir., 2 superior esq., 3 superior dir.).
fn place(corner: u8, frame: (u32, u32), layer: (u32, u32), margin: u32) -> (i32, i32) {
    let right = corner % 2 == 1;
    let top = corner >= 2;
    let x = if right { frame.0.saturating_sub(layer.0 + margin) } else { margin };
    let y = if top { margin } else { frame.1.saturating_sub(layer.1 + margin) };
    (x as i32, y as i32)
}

fn margin(height: u32) -> u32 {
    ((height as f32 / 1080.0) * 12.0).round().max(4.0) as u32
}

/// Escala do desenho para um vídeo dessa altura (a base é 1080p).
pub fn dpi_for(height: u32) -> f32 {
    (height as f32 / 1080.0 * 0.7).max(0.15)
}

/// Quadro do vídeo com a camada de teclas por cima (para a prévia).
pub fn compose(frame: &[u8], size: (u32, u32), layer: Option<&Pixmap>, corner: u8) -> Option<Pixmap> {
    let mut out = Pixmap::from_vec(frame.to_vec(), IntSize::from_wh(size.0, size.1)?)?;
    if let Some(l) = layer {
        let (x, y) = place(corner, size, (l.width(), l.height()), margin(size.1));
        out.draw_pixmap(x, y, l.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
    }
    Some(out)
}

/// Pixmap (pré-multiplicado) para RGBA "reto", que é o que o ffmpeg espera.
fn straight(pix: &Pixmap, out: &mut Vec<u8>) {
    out.clear();
    for p in pix.data().chunks_exact(4) {
        let a = p[3] as u32;
        let un = |c: u8| if a == 0 { 0 } else { ((c as u32 * 255 + a / 2) / a).min(255) as u8 };
        out.extend_from_slice(&[un(p[0]), un(p[1]), un(p[2]), p[3]]);
    }
}

/// Nome livre ao lado do vídeo: `video_teclas.mp4`, `video_teclas (2).mp4`...
pub fn output_path(video: &Path) -> PathBuf {
    let stem = video.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "video".into());
    let dir = video.parent().map(Path::to_path_buf).unwrap_or_default();
    let mut n = 1;
    loop {
        let name = if n == 1 { format!("{stem}_teclas.mp4") } else { format!("{stem}_teclas ({n}).mp4") };
        let path = dir.join(name);
        if !path.exists() {
            return path;
        }
        n += 1;
    }
}

pub struct Job {
    pub ffmpeg: PathBuf,
    pub video: PathBuf,
    pub out: PathBuf,
    pub info: Info,
    /// Instante do vídeo em que o replay começa.
    pub offset_ms: i64,
    pub corner: u8,
}

/// Grava o .mp4 com as teclas. Roda no fôlego (chame de uma thread). `progress(feitos, total)`.
pub fn export(job: &Job, cfg: &Config, m: &Match, font: &FontVec, cancel: &AtomicBool,
              progress: &mut dyn FnMut(u32, u32)) -> Result<PathBuf, String> {
    let dpi = dpi_for(job.info.height);
    let flags_now = |frame: u32| flags_at(m, cfg.me, (frame as u64 * 1000 / FPS as u64) as i64, job.offset_ms);
    let first = overlay(cfg, m, &flags_now(0), dpi, font).ok_or("Nenhum jogador está marcado como visível")?;
    let (ow, oh) = (first.width(), first.height());
    let (x, y) = place(job.corner, (job.info.width, job.info.height), (ow, oh), margin(job.info.height));
    let total = (job.info.duration_ms as u64 * FPS as u64 / 1000) as u32 + FPS;

    let mut child = command(&job.ffmpeg)
        .args(["-y", "-v", "error", "-i"])
        .arg(&job.video)
        .args(["-f", "rawvideo", "-pix_fmt", "rgba", "-s", &format!("{ow}x{oh}"), "-framerate", &FPS.to_string(), "-i", "-"])
        .args(["-filter_complex", &format!("[0:v][1:v]overlay={x}:{y}:format=auto:shortest=1[v]"),
               "-map", "[v]", "-map", "0:a?", "-c:v", "libx264", "-preset", "veryfast", "-crf", "20",
               "-pix_fmt", "yuv420p", "-c:a", "aac", "-b:a", "160k", "-movflags", "+faststart"])
        .arg(&job.out)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("não consegui abrir o ffmpeg: {e}"))?;
    let mut stdin = child.stdin.take().ok_or("sem entrada no ffmpeg")?;
    let mut stderr = child.stderr.take().ok_or("sem saída de erros do ffmpeg")?;
    let errors = std::thread::spawn(move || {
        let mut text = String::new();
        let _ = stderr.read_to_string(&mut text);
        text
    });

    let (mut last, mut bytes, mut broken) = (flags_now(0), Vec::new(), false);
    straight(&first, &mut bytes);
    for frame in 0..total {
        if cancel.load(Ordering::Relaxed) {
            let _ = child.kill();
            let _ = child.wait();
            let _ = std::fs::remove_file(&job.out);
            return Err("Cancelado".into());
        }
        let now = flags_now(frame);
        if now != last {
            if let Some(pix) = overlay(cfg, m, &now, dpi, font) {
                straight(&pix, &mut bytes);
            }
            last = now;
        }
        if stdin.write_all(&bytes).is_err() {
            broken = true; // o ffmpeg terminou antes: o motivo vem dos erros dele
            break;
        }
        if frame % 15 == 0 {
            progress(frame, total);
        }
    }
    drop(stdin);
    let status = child.wait().map_err(|e| e.to_string())?;
    let log = errors.join().unwrap_or_default();
    // o ffmpeg fecha a entrada sozinho ao acabar o vídeo (shortest): isso não é erro
    if status.success() {
        progress(total, total);
        Ok(job.out.clone())
    } else {
        let _ = std::fs::remove_file(&job.out);
        let detail = log.lines().last().unwrap_or(if broken { "o ffmpeg parou" } else { "erro desconhecido" });
        Err(format!("ffmpeg: {detail}"))
    }
}

/// O que a aba Vídeo mostra e controla.
pub struct Session {
    pub path: PathBuf,
    pub info: Info,
    pub pos_ms: u32,
    /// Instante do vídeo em que o replay começa (pode ser negativo).
    pub offset_ms: i64,
    pub frame: Option<(Vec<u8>, (u32, u32))>,
    /// Quadro sendo lido, e o próximo pedido enquanto isso.
    pub loading: bool,
    pub wanted: Option<u32>,
    pub preview: Option<Pixmap>,
    /// (feitos, total) durante a exportação.
    pub exporting: Option<(u32, u32)>,
    pub message: String,
    pub output: Option<PathBuf>,
}

impl Session {
    pub fn new(path: PathBuf, info: Info) -> Self {
        Session { path, info, pos_ms: 0, offset_ms: 0, frame: None, loading: false, wanted: None, preview: None,
                  exporting: None, message: String::new(), output: None }
    }

    pub fn size(&self) -> (u32, u32) {
        fit(&self.info, PREVIEW)
    }

    pub fn seek(&mut self, ms: i64) {
        self.pos_ms = ms.clamp(0, self.info.duration_ms as i64) as u32;
    }

    /// Refaz a prévia com o quadro atual e as teclas desse instante.
    pub fn rebuild(&mut self, cfg: &Config, game: Option<&Match>, font: &FontVec) {
        let Some((frame, size)) = &self.frame else { return };
        let layer = game.and_then(|m| {
            let flags = flags_at(m, cfg.me, self.pos_ms as i64, self.offset_ms);
            overlay(cfg, m, &flags, dpi_for(size.1), font)
        });
        self.preview = compose(frame, *size, layer.as_ref(), cfg.video_corner);
    }
}

pub fn clock(ms: i64) -> String {
    let sign = if ms < 0 { "-" } else { "" };
    let ms = ms.unsigned_abs();
    format!("{sign}{}:{:02}.{}", ms / 60000, ms / 1000 % 60, ms / 100 % 10)
}

pub fn draw_preview(into: &mut Pixmap, preview: &Pixmap, x: f32, y: f32, scale: f32) {
    let paint = PixmapPaint { quality: FilterQuality::Bilinear, ..PixmapPaint::default() };
    into.draw_pixmap(0, 0, preview.as_ref(), &paint, Transform::from_translate(x, y).post_scale(scale, scale), None);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::brawl::Player;

    #[test]
    fn reads_probe_output() {
        let info = parse_probe("width=1920\nheight=1080\nduration=64.352000\n").unwrap();
        assert_eq!(info, Info { width: 1920, height: 1080, duration_ms: 64352 });
        assert!(parse_probe("width=0\nheight=1\nduration=3").is_none());
        assert!(parse_probe("lixo").is_none());
    }

    #[test]
    fn fits_without_distortion() {
        let info = Info { width: 1920, height: 1080, duration_ms: 1000 };
        assert_eq!(fit(&info, PREVIEW), (576, 324));
        assert_eq!(fit(&Info { width: 1080, height: 1920, duration_ms: 1 }, PREVIEW), (182, 324));
    }

    #[test]
    fn replay_time_follows_offset() {
        let m = Match {
            version: 1,
            length: 3000,
            players: vec![Player { entity: 1, id: 7, name: "A".into(), inputs: vec![(0, 0), (1000, 16), (2000, 0)] }],
        };
        // replay começa aos 500 ms do vídeo: o pulo (1000..2000) aparece em 1500..2500
        assert_eq!(flags_at(&m, 7, 1400, 500), vec![0]);
        assert_eq!(flags_at(&m, 7, 1600, 500), vec![16]);
        assert_eq!(flags_at(&m, 7, 2600, 500), vec![0]);
        assert_eq!(flags_at(&m, 7, 100, 500), vec![0]); // antes do começo
        assert_eq!(flags_at(&m, 7, 9000, 500), vec![0]); // depois do fim
    }

    #[test]
    fn places_in_corners() {
        assert_eq!(place(0, (1000, 500), (100, 50), 10), (10, 440));
        assert_eq!(place(3, (1000, 500), (100, 50), 10), (890, 10));
    }

    #[test]
    fn clock_shows_sign() {
        assert_eq!(clock(63_250), "1:03.2");
        assert_eq!(clock(-500), "-0:00.5");
    }

    fn font() -> Option<FontVec> {
        ["/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf"]
            .iter()
            .find_map(|f| FontVec::try_from_vec(std::fs::read(f).ok()?).ok())
    }

    fn mean_diff(a: &[u8], b: &[u8]) -> f32 {
        a.iter().zip(b).map(|(x, y)| (*x as i32 - *y as i32).unsigned_abs() as f32).sum::<f32>() / a.len() as f32
    }

    /// Teste de ponta a ponta com o ffmpeg de verdade (pula se não houver ffmpeg ou fonte).
    #[test]
    fn exports_video_with_keys_at_the_right_time() {
        let (Some(tools), Some(font)) = (find_tools(), font()) else { return };
        let dir = std::env::temp_dir().join(format!("keylocker-video-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let src = dir.join("origem.mp4");
        let made = Command::new(&tools.ffmpeg)
            .args(["-y", "-v", "error", "-f", "lavfi", "-i", "testsrc=duration=4:size=640x360:rate=30", "-pix_fmt", "yuv420p"])
            .arg(&src)
            .status()
            .unwrap();
        assert!(made.success());
        let info = probe(&tools.ffprobe, &src).unwrap();
        assert_eq!((info.width, info.height), (640, 360));
        assert!((3900..=4100).contains(&info.duration_ms));

        let m = Match {
            version: 1,
            length: 3000,
            players: vec![Player { entity: 1, id: 7, name: "Eu".into(), inputs: vec![(0, 0), (1000, 16 | 128), (2000, 0)] }],
        };
        let mut cfg = Config { me: 7, ..Config::default() };
        cfg.set_device(7, crate::device::KEYBOARD);
        let job = Job { ffmpeg: tools.ffmpeg.clone(), video: src.clone(), out: output_path(&src), info, offset_ms: 500, corner: 0 };
        let cancel = AtomicBool::new(false);
        let mut last = (0, 0);
        let out = export(&job, &cfg, &m, &font, &cancel, &mut |a, b| last = (a, b)).unwrap();
        assert_eq!(last.0, last.1);
        let out_info = probe(&tools.ffprobe, &out).unwrap();
        assert_eq!((out_info.width, out_info.height), (640, 360));
        assert!((3800..=4300).contains(&out_info.duration_ms), "{out_info:?}");

        // canto inferior esquerdo, onde a camada fica
        let corner = |video: &Path, ms: u32| {
            let f = frame_at(&tools.ffmpeg, video, ms, (640, 360)).unwrap();
            let mut region = Vec::new();
            for row in 250..350usize {
                region.extend_from_slice(&f[(row * 640 * 4)..(row * 640 * 4 + 200 * 4)]);
            }
            region
        };
        // as teclas só aparecem apertadas entre 1500 e 2500 ms, mas o painel existe o tempo todo
        let added = |ms: u32| mean_diff(&corner(&src, ms), &corner(&out, ms));
        let (before, during, after) = (added(1000), added(2000), added(3200));
        eprintln!("diferença no canto: antes {before:.2}, durante {during:.2}, depois {after:.2}");
        assert!(before > 3.0, "o painel deveria aparecer");
        assert!(during > before + 0.3 && during > after + 0.3, "as teclas apertadas deveriam acender só no meio");
        // a prévia de dentro do programa usa o mesmo cálculo de tempo
        assert_ne!(flags_at(&m, 7, 1000, 500), flags_at(&m, 7, 2000, 500));

        let cancelled = AtomicBool::new(true);
        let again = Job { out: output_path(&src), ..job };
        assert_eq!(export(&again, &cfg, &m, &font, &cancelled, &mut |_, _| {}), Err("Cancelado".into()));
        assert!(!again.out.exists());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
