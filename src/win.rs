//! Windows: janelas, bandeja, teclado, controle e laço principal.
use ab_glyph::FontVec;
use keylocker::brawl::{self, Match};
use keylocker::canvas::{Area, Canvas};
use keylocker::config::{Config, GAMEPAD, KEYBOARD, PANELS, PLAYER};
use keylocker::pad::{self, Family, PadState};
use keylocker::replay::{clock, Player, Recording, Source, MAX_MS, SPEEDS};
use keylocker::settings::{self, Action, Loaded};
use keylocker::state::{Command, State};
use keylocker::video::{self, Info, Session};
use keylocker::draw;
use sdl2::controller::{Axis, Button, GameController};
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::ptr::{null, null_mut};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::SystemInformation::GetLocalTime;
use windows_sys::Win32::UI::Controls::Dialogs::*;
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::HiDpi::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const WM_TRAY: u32 = WM_APP + 1;

/// O procedimento de janela só anota o que aconteceu; o laço principal trata.
enum Msg {
    Found(String, String),
    Current,
    Failed(String),
    Downloaded,
}

/// Respostas das threads do vídeo.
enum VMsg {
    Probed(PathBuf, Result<Info, String>),
    Frame(u32, Result<Vec<u8>, String>),
    Progress(u32, u32),
    Done(Result<PathBuf, String>),
}

enum Event {
    Click(f32, f32),
    DragStart(HWND),
    DragMove,
    DragEnd,
    Wheel(HWND, i32),
    Tray(u32),
    CloseSettings,
    Drop(PathBuf),
}

thread_local! {
    static EVENTS: RefCell<Vec<Event>> = const { RefCell::new(Vec::new()) };
    static SETTINGS: Cell<HWND> = const { Cell::new(null_mut()) };
    /// Última imagem da tela de configuração (BGRA, largura, altura).
    static IMAGE: RefCell<(Vec<u8>, i32, i32)> = const { RefCell::new((Vec::new(), 0, 0)) };
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn push(event: Event) {
    EVENTS.with(|e| e.borrow_mut().push(event));
}

fn message(text: &str) {
    unsafe { MessageBoxW(null_mut(), wide(text).as_ptr(), wide("KeyLocker").as_ptr(), MB_ICONERROR) };
}

fn bitmap_info(w: i32, h: i32) -> BITMAPINFO {
    let mut info: BITMAPINFO = unsafe { std::mem::zeroed() };
    info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
    info.bmiHeader.biWidth = w;
    info.bmiHeader.biHeight = -h; // de cima para baixo
    info.bmiHeader.biPlanes = 1;
    info.bmiHeader.biBitCount = 32;
    info
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let is_settings = hwnd == SETTINGS.get();
    let point = || ((lp & 0xFFFF) as i16 as f32, ((lp >> 16) & 0xFFFF) as i16 as f32);
    match msg {
        WM_LBUTTONDOWN if is_settings => push(Event::Click(point().0, point().1)),
        WM_LBUTTONDOWN => {
            SetCapture(hwnd);
            push(Event::DragStart(hwnd));
        }
        WM_MOUSEMOVE if !is_settings && GetCapture() == hwnd => push(Event::DragMove),
        WM_LBUTTONUP if !is_settings => {
            ReleaseCapture();
            push(Event::DragEnd);
        }
        WM_MOUSEWHEEL if !is_settings => {
            push(Event::Wheel(hwnd, if ((wp >> 16) as i16) > 0 { 1 } else { -1 }));
        }
        WM_DROPFILES => {
            let drop = wp as HDROP;
            let mut file = [0u16; 1024];
            let len = DragQueryFileW(drop, 0, file.as_mut_ptr(), file.len() as u32) as usize;
            if len > 0 {
                push(Event::Drop(String::from_utf16_lossy(&file[..len.min(1023)]).into()));
            }
            DragFinish(drop);
        }
        WM_TRAY => push(Event::Tray(lp as u32)),
        WM_CLOSE => {
            if is_settings {
                push(Event::CloseSettings);
            }
            return 0;
        }
        WM_PAINT if is_settings => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let dc = BeginPaint(hwnd, &mut ps);
            IMAGE.with(|i| {
                let (pixels, w, h) = &*i.borrow();
                if !pixels.is_empty() {
                    SetDIBitsToDevice(dc, 0, 0, *w as u32, *h as u32, 0, 0, 0, *h as u32,
                                      pixels.as_ptr().cast(), &bitmap_info(*w, *h), DIB_RGB_COLORS);
                }
            });
            EndPaint(hwnd, &ps);
            return 0;
        }
        _ => return DefWindowProcW(hwnd, msg, wp, lp),
    }
    0
}

/// Janela transparente sobre o jogo, com o conteúdo enviado de uma vez (sem piscar).
struct Overlay {
    hwnd: HWND,
    shown: bool,
}

impl Overlay {
    unsafe fn new(class: *const u16) -> Self {
        let ex = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
        let hwnd = CreateWindowExW(ex, class, wide("KeyLocker overlay").as_ptr(), WS_POPUP, 0, 0, 1, 1,
                                   null_mut(), null_mut(), GetModuleHandleW(null()), null());
        Overlay { hwnd, shown: false }
    }

    /// Fora da edição o clique atravessa para o jogo.
    unsafe fn set_click_through(&self, on: bool) {
        let mut ex = GetWindowLongPtrW(self.hwnd, GWL_EXSTYLE) as u32;
        ex = if on { ex | WS_EX_TRANSPARENT } else { ex & !WS_EX_TRANSPARENT };
        SetWindowLongPtrW(self.hwnd, GWL_EXSTYLE, ex as isize);
    }

    unsafe fn present(&self, canvas: &Canvas, x: i32, y: i32, opacity: f32) {
        let (w, h) = (canvas.pix.width() as i32, canvas.pix.height() as i32);
        let screen = GetDC(null_mut());
        let mem = CreateCompatibleDC(screen);
        let mut bits = null_mut();
        let dib = CreateDIBSection(screen, &bitmap_info(w, h), DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        if !dib.is_null() && !bits.is_null() {
            canvas.to_bgra(std::slice::from_raw_parts_mut(bits.cast::<u8>(), (w * h * 4) as usize));
            let old = SelectObject(mem, dib);
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: (opacity * 255.0) as u8,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            UpdateLayeredWindow(self.hwnd, screen, &POINT { x, y }, &SIZE { cx: w, cy: h },
                                mem, &POINT { x: 0, y: 0 }, 0, &blend, ULW_ALPHA);
            SelectObject(mem, old);
        }
        DeleteObject(dib);
        DeleteDC(mem);
        ReleaseDC(null_mut(), screen);
    }

    unsafe fn show(&mut self, on: bool) {
        if on != self.shown {
            ShowWindow(self.hwnd, if on { SW_SHOWNOACTIVATE } else { SW_HIDE });
            self.shown = on;
        }
    }
}

struct Gamepad {
    subsystem: sdl2::GameControllerSubsystem,
    events: sdl2::EventPump,
    pad: Option<GameController>,
    name: String,
}

impl Gamepad {
    fn new() -> Result<Self, String> {
        // Ler com o jogo em foco e tratar os botões pela posição física.
        sdl2::hint::set("SDL_JOYSTICK_ALLOW_BACKGROUND_EVENTS", "1");
        sdl2::hint::set("SDL_GAMECONTROLLER_USE_BUTTON_LABELS", "0");
        sdl2::hint::set("SDL_NO_SIGNAL_HANDLERS", "1");
        let sdl = sdl2::init()?;
        Ok(Gamepad { subsystem: sdl.game_controller()?, events: sdl.event_pump()?, pad: None, name: String::new() })
    }

    /// Detecta sozinho o primeiro controle, inclusive se for conectado depois.
    fn read(&mut self) -> PadState {
        for _ in self.events.poll_iter() {}
        if self.pad.as_ref().is_some_and(|p| !p.attached()) {
            self.pad = None;
        }
        if self.pad.is_none() {
            let count = self.subsystem.num_joysticks().unwrap_or(0);
            self.pad = (0..count)
                .filter(|&i| self.subsystem.is_game_controller(i))
                .find_map(|i| self.subsystem.open(i).ok());
            self.name = self.pad.as_ref().map(|p| p.name()).unwrap_or_default();
        }
        let Some(p) = &self.pad else { return PadState::default() };
        let buttons = [
            (Button::A, pad::A), (Button::B, pad::B), (Button::X, pad::X), (Button::Y, pad::Y),
            (Button::Back, pad::BACK), (Button::Guide, pad::GUIDE), (Button::Start, pad::START),
            (Button::LeftStick, pad::LS), (Button::RightStick, pad::RS),
            (Button::LeftShoulder, pad::LB), (Button::RightShoulder, pad::RB),
            (Button::DPadUp, pad::UP), (Button::DPadDown, pad::DOWN),
            (Button::DPadLeft, pad::LEFT), (Button::DPadRight, pad::RIGHT),
            (Button::Paddle1, pad::R4), (Button::Paddle2, pad::L4),
            (Button::Paddle3, pad::R5), (Button::Paddle4, pad::L5),
        ]
        .into_iter()
        .filter(|&(b, _)| p.button(b))
        .fold(0, |acc, (_, bit)| acc | bit);
        let axis = |a| pad::axis(p.axis(a));
        PadState {
            connected: true,
            family: Family::from_name(&self.name),
            buttons,
            lx: axis(Axis::LeftX),
            ly: axis(Axis::LeftY),
            rx: axis(Axis::RightX),
            ry: axis(Axis::RightY),
            lt: axis(Axis::TriggerLeft).max(0.0),
            rt: axis(Axis::TriggerRight).max(0.0),
        }
    }
}

fn key_down(vk: u16) -> bool {
    unsafe {
        // Pontuação: parte da posição física e pergunta o código no idioma do jogo.
        let vk = match keylocker::keys::scan_code(vk) {
            Some(scan) => {
                let thread = GetWindowThreadProcessId(GetForegroundWindow(), null_mut());
                match MapVirtualKeyExW(scan, MAPVK_VSC_TO_VK_EX, GetKeyboardLayout(thread)) {
                    0 => vk,
                    real => real as u16,
                }
            }
            None => vk,
        }; (GetAsyncKeyState(vk as i32) as u16) & 0x8000 != 0 }
}

fn load_font() -> Option<FontVec> {
    let dir = PathBuf::from(std::env::var_os("WINDIR").unwrap_or_else(|| "C:\\Windows".into())).join("Fonts");
    ["segoeuib.ttf", "arialbd.ttf", "segoeui.ttf", "arial.ttf"]
        .iter()
        .find_map(|f| FontVec::try_from_vec(std::fs::read(dir.join(f)).ok()?).ok())
}

/// Painel salvo num monitor que não existe mais volta para a tela principal.
unsafe fn on_screen(x: i32, y: i32, w: i32, h: i32) -> (i32, i32) {
    let center = POINT { x: x + w / 2, y: y + h / 2 };
    if MonitorFromPoint(center, MONITOR_DEFAULTTONULL).is_null() { (40, 40) } else { (x, y) }
}

fn game_replays_dir() -> PathBuf {
    PathBuf::from(std::env::var_os("USERPROFILE").unwrap_or_default()).join("BrawlhallaReplays")
}

fn recordings_dir(config: &std::path::Path) -> PathBuf {
    config.with_file_name("gravacoes")
}

/// A mais recente (o nome é a data, então a ordem alfabética serve).
fn latest_recording(dir: &std::path::Path) -> Option<PathBuf> {
    std::fs::read_dir(dir)
        .ok()?
        .filter_map(|e| Some(e.ok()?.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "klr"))
        .max()
}

unsafe fn choose_file(dir: &std::path::Path, filter: &str) -> Option<PathBuf> {
    let filter = wide(filter);
    let start = wide(&dir.to_string_lossy());
    let mut file = [0u16; 1024];
    let mut dialog: OPENFILENAMEW = std::mem::zeroed();
    dialog.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
    dialog.hwndOwner = SETTINGS.get();
    dialog.lpstrFilter = filter.as_ptr();
    dialog.lpstrFile = file.as_mut_ptr();
    dialog.nMaxFile = file.len() as u32;
    dialog.lpstrInitialDir = start.as_ptr();
    dialog.Flags = OFN_FILEMUSTEXIST | OFN_NOCHANGEDIR | OFN_EXPLORER;
    if GetOpenFileNameW(&mut dialog) == 0 {
        return None;
    }
    let end = file.iter().position(|&c| c == 0).unwrap_or(0);
    Some(String::from_utf16_lossy(&file[..end]).into())
}

fn exe_path() -> PathBuf {
    std::env::current_exe().unwrap_or_else(|_| "keylocker.exe".into())
}

struct App {
    cfg: Config,
    state: State,
    font: &'static FontVec,
    path: PathBuf,
    dpi: f32,
    overlays: [Overlay; PANELS],
    /// Replay do jogo carregado (nome do arquivo, partida).
    game: Option<(String, Match)>,
    /// Comandos de cada painel de jogador no último desenho.
    flags: [u16; brawl::MAX_PLAYERS],
    hits: Vec<(Area, Action)>,
    gamepad: Option<Gamepad>,
    status: String,
    /// (painel, deslocamento do cursor) enquanto arrasta.
    drag: Option<(usize, i32, i32)>,
    dirty: [bool; PANELS],
    ui_dirty: bool,
    save_at: Option<Instant>,
    settings_open: bool,
    quit: bool,
    recording: Option<(Recording, Instant)>,
    player: Option<Player>,
    last_tick: Instant,
    badge: Overlay,
    /// (texto, cor) do aviso no topo.
    badge_text: (String, u32),
    /// Aviso passageiro, com a hora em que some.
    notice: Option<(String, Instant)>,
    updates: std::sync::mpsc::Receiver<Msg>,
    tx: std::sync::mpsc::Sender<Msg>,
    found: Option<String>,
    restart: bool,
    /// Teclas desenhadas por último (para só redesenhar quando mudam).
    shown_keys: Vec<usize>,
    tools: Option<video::Tools>,
    video: Option<Session>,
    video_note: String,
    video_rx: std::sync::mpsc::Receiver<VMsg>,
    video_tx: std::sync::mpsc::Sender<VMsg>,
    cancel: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

impl App {
    fn changed(&mut self) {
        self.dirty = [true; PANELS];
        self.ui_dirty = true;
        self.save_at = Some(Instant::now() + Duration::from_millis(500));
    }

    fn save(&mut self) {
        self.save_at = None;
        if let Err(e) = self.cfg.save(&self.path) {
            self.status = format!("Não foi possível salvar: {e}");
            self.ui_dirty = true;
        }
    }

    fn check_update(&mut self) {
        self.state.update_text = "Verificando…".into();
        self.ui_dirty = true;
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(match crate::net::latest() {
                Ok(Some((v, url))) => Msg::Found(v, url),
                Ok(None) => Msg::Current,
                Err(e) => Msg::Failed(e),
            });
        });
    }

    fn install_update(&mut self) {
        let Some(url) = self.found.clone() else { return };
        self.state.update_text = "Baixando…".into();
        self.state.update_ready = false;
        self.ui_dirty = true;
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(match crate::net::download(&url, &exe_path().with_extension("new")) {
                Ok(()) => Msg::Downloaded,
                Err(e) => Msg::Failed(e),
            });
        });
    }

    /// O Windows deixa renomear o programa em uso: o antigo vira .old e o novo toma o lugar.
    fn swap_exe(&mut self) {
        let exe = exe_path();
        let (new, old) = (exe.with_extension("new"), exe.with_extension("old"));
        let _ = std::fs::remove_file(&old);
        let result = std::fs::rename(&exe, &old).and_then(|_| {
            std::fs::rename(&new, &exe).inspect_err(|_| {
                let _ = std::fs::rename(&old, &exe);
            })
        });
        match result {
            Ok(()) => {
                self.restart = true;
                self.quit = true;
            }
            Err(e) => self.state.update_text = format!("Não consegui trocar o programa: {e}"),
        }
    }

    fn poll_updates(&mut self) {
        while let Ok(msg) = self.updates.try_recv() {
            self.ui_dirty = true;
            match msg {
                Msg::Found(version, url) => {
                    self.state.update_text = format!("Nova versão {version} disponível");
                    self.state.update_ready = true;
                    self.found = Some(url);
                    self.notify(format!("Nova versão {version}: veja a aba Atualização"));
                }
                Msg::Current => {
                    self.state.update_text = "Você já está na versão mais recente".into();
                    self.state.update_ready = false;
                }
                Msg::Failed(e) => self.state.update_text = format!("Não foi possível atualizar: {e}"),
                Msg::Downloaded => self.swap_exe(),
            }
        }
    }

    fn notify(&mut self, text: impl Into<String>) {
        self.notice = Some((text.into(), Instant::now() + Duration::from_secs(4)));
    }

    fn toggle_record(&mut self) {
        if self.recording.is_some() {
            return self.stop_record();
        }
        self.stop_play();
        if self.cfg.keys.is_empty() && !self.state.pad.connected {
            return self.notify("Escolha teclas ou conecte um controle");
        }
        self.recording = Some((Recording::new(self.cfg.keys.clone()), Instant::now()));
        self.notice = None;
        self.state.detecting = false;
        self.state.recording = true;
        self.ui_dirty = true;
    }

    fn stop_record(&mut self) {
        let Some((rec, _)) = self.recording.take() else { return };
        self.state.recording = false;
        self.ui_dirty = true;
        let t = unsafe {
            let mut t = std::mem::zeroed();
            GetLocalTime(&mut t);
            t
        };
        let name = format!("{:04}-{:02}-{:02}_{:02}-{:02}-{:02}.klr",
                           t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond);
        let dir = recordings_dir(&self.path);
        match std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(dir.join(name), rec.serialize())) {
            Ok(()) => self.notify(format!("Gravação salva ({})", clock(rec.length))),
            Err(e) => self.notify(format!("Erro ao salvar: {e}")),
        }
    }

    /// Abre um replay do jogo ou uma gravação do KeyLocker.
    fn open(&mut self, file: PathBuf) {
        self.stop_play();
        self.state.tab = 2;
        self.ui_dirty = true;
        if file.extension().is_some_and(|e| e.eq_ignore_ascii_case("klr")) {
            return self.play_recording(Some(file));
        }
        let name = file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let small = std::fs::metadata(&file).is_ok_and(|m| m.len() < 8 << 20);
        let read = if small { std::fs::read(&file).ok() } else { None };
        let Some(bytes) = read else { return self.notify("Não consegui ler o arquivo (.replay)") };
        match brawl::parse(&bytes) {
            Ok(m) => {
                self.state.players = m.players.len().min(brawl::MAX_PLAYERS);
                self.game = Some((name, m));
                self.notify("Replay carregado. Ctrl+Shift+F7 para reproduzir");
                self.dirty = [true; PANELS];
            }
            Err(e) => self.notify(format!("Replay não lido: {e}")),
        }
    }

    fn start(&mut self, source: Source) {
        self.stop_record();
        self.stop_play();
        self.state.playing = true;
        self.state.game_playing = matches!(source, Source::Game(_));
        self.player = Some(Player::new(source));
        self.notice = None;
        self.last_tick = Instant::now();
        self.dirty = [true; PANELS];
        self.ui_dirty = true;
    }

    fn play_recording(&mut self, file: Option<PathBuf>) {
        match file.and_then(|f| std::fs::read_to_string(f).ok()).and_then(|t| Recording::parse(&t)) {
            Some(rec) => self.start(Source::Own(rec)),
            None => self.notify("Nenhuma gravação para reproduzir"),
        }
    }

    /// Replay do jogo se houver um carregado; senão a última gravação.
    fn play_default(&mut self) {
        match &self.game {
            Some((_, m)) => self.start(Source::Game(m.clone())),
            None => self.play_recording(latest_recording(&recordings_dir(&self.path))),
        }
    }

    fn stop_play(&mut self) {
        if self.player.take().is_some() {
            self.state.playing = false;
            self.state.game_playing = false;
            self.dirty = [true; PANELS];
            self.ui_dirty = true;
        }
    }

    // ---- vídeo ----

    fn video_error(&mut self, text: impl Into<String>) {
        let text = text.into();
        match &mut self.video {
            Some(v) => v.message = text,
            None => self.video_note = text,
        }
        self.ui_dirty = true;
    }

    fn open_video(&mut self, file: PathBuf) {
        self.state.tab = 4;
        self.ui_dirty = true;
        if self.tools.is_none() {
            self.tools = video::find_tools();
        }
        let Some(tools) = &self.tools else {
            return self.video_error("O ffmpeg não foi encontrado. Instale com: winget install ffmpeg");
        };
        self.video_note = "Lendo o vídeo…".into();
        let (ffprobe, tx) = (tools.ffprobe.clone(), self.video_tx.clone());
        std::thread::spawn(move || {
            let info = video::probe(&ffprobe, &file);
            let _ = tx.send(VMsg::Probed(file, info));
        });
    }

    /// Pede o quadro da posição atual; se já há um sendo lido, só guarda o pedido mais novo.
    fn request_frame(&mut self) {
        let (Some(v), Some(tools)) = (&mut self.video, &self.tools) else { return };
        if v.loading {
            v.wanted = Some(v.pos_ms);
            return;
        }
        v.loading = true;
        let (ffmpeg, path, pos, size, tx) = (tools.ffmpeg.clone(), v.path.clone(), v.pos_ms, v.size(), self.video_tx.clone());
        std::thread::spawn(move || {
            let _ = tx.send(VMsg::Frame(pos, video::frame_at(&ffmpeg, &path, pos, size)));
        });
    }

    fn rebuild_preview(&mut self) {
        let game = self.game.as_ref().map(|(_, m)| m);
        if let Some(v) = &mut self.video {
            v.rebuild(&self.cfg, game, self.font);
        }
    }

    fn start_export(&mut self) {
        use std::sync::atomic::Ordering;
        if self.video.as_ref().is_some_and(|v| v.exporting.is_some()) {
            self.cancel.store(true, Ordering::Relaxed);
            return;
        }
        let (Some(tools), Some(v), Some((_, m))) = (&self.tools, &mut self.video, &self.game) else {
            return self.video_error("Carregue um replay e escolha um vídeo");
        };
        self.cancel.store(false, Ordering::Relaxed);
        let job = video::Job { ffmpeg: tools.ffmpeg.clone(), video: v.path.clone(), out: video::output_path(&v.path),
                               info: v.info, offset_ms: v.offset_ms, corner: self.cfg.video_corner };
        v.exporting = Some((0, 1));
        v.message = String::new();
        v.output = None;
        let (cfg, m, font, cancel, tx) = (self.cfg.clone(), m.clone(), self.font, self.cancel.clone(), self.video_tx.clone());
        std::thread::spawn(move || {
            let report = tx.clone();
            let result = video::export(&job, &cfg, &m, font, &cancel, &mut |a, b| {
                let _ = report.send(VMsg::Progress(a, b));
            });
            let _ = tx.send(VMsg::Done(result));
        });
        self.ui_dirty = true;
    }

    fn poll_video(&mut self) {
        while let Ok(msg) = self.video_rx.try_recv() {
            self.ui_dirty = true;
            match msg {
                VMsg::Probed(path, Ok(info)) => {
                    self.video_note.clear();
                    self.video = Some(Session::new(path, info));
                    self.request_frame();
                }
                VMsg::Probed(_, Err(e)) => self.video_error(format!("Vídeo não aberto: {e}")),
                VMsg::Frame(pos, result) => {
                    let Some(v) = &mut self.video else { continue };
                    v.loading = false;
                    match result {
                        Ok(frame) => {
                            let size = v.size();
                            v.frame = Some((frame, size));
                        }
                        Err(e) => v.message = e,
                    }
                    let _ = pos;
                    if let Some(v) = &mut self.video {
                        if v.wanted.take().is_some_and(|w| w != pos) {
                            self.request_frame();
                        }
                    }
                }
                VMsg::Progress(a, b) => {
                    if let Some(v) = &mut self.video {
                        v.exporting = Some((a, b));
                    }
                }
                VMsg::Done(result) => {
                    let Some(v) = &mut self.video else { continue };
                    v.exporting = None;
                    match result {
                        Ok(path) => {
                            v.message = format!("Pronto: {}", path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default());
                            v.output = Some(path);
                        }
                        Err(e) => v.message = e,
                    }
                }
            }
        }
    }

    fn video_view_action(&mut self, action: Action) {
        let Some(v) = &mut self.video else { return };
        match action {
            Action::VideoSeek(permille) => v.seek(v.info.duration_ms as i64 * permille as i64 / 1000),
            Action::VideoStep(ms) => v.seek(v.pos_ms as i64 + ms as i64),
            Action::VideoMark => v.offset_ms = v.pos_ms as i64,
            Action::VideoOffset(ms) => v.offset_ms = (v.offset_ms + ms as i64).clamp(-600_000, 3_600_000),
            _ => {}
        }
        match action {
            Action::VideoSeek(_) | Action::VideoStep(_) => self.request_frame(),
            _ => {}
        }
        self.ui_dirty = true;
    }

    /// Nome e posição (0 = eu) de cada jogador carregado.
    fn loaded(&self) -> Option<Loaded> {
        let (file, m) = self.game.as_ref()?;
        let players = m.order(self.cfg.me).into_iter().take(brawl::MAX_PLAYERS)
            .map(|i| (m.players[i].name.clone(), m.players[i].id == self.cfg.me, self.cfg.device_of(m.players[i].id)))
            .collect();
        Some(Loaded { file: file.clone(), players })
    }

    fn command(&mut self, command: Command) {
        match (command, &mut self.player) {
            (Command::Record, _) => self.toggle_record(),
            (Command::Play, Some(_)) => self.stop_play(),
            (Command::Play, None) => self.play_default(),
            (Command::Pause, Some(p)) => p.paused ^= true,
            (Command::Seek(ms), Some(p)) => p.seek(ms as f64),
            (Command::Speed(step), Some(p)) => p.change_speed(step),
            _ => {}
        }
    }

    /// Grava ou reproduz conforme o momento e atualiza o aviso.
    fn transport(&mut self) {
        let now = Instant::now();
        let elapsed = now.duration_since(self.last_tick).as_secs_f64() * 1000.0;
        self.last_tick = now;
        for command in std::mem::take(&mut self.state.commands) {
            self.command(command);
        }
        if let Some((rec, start)) = &mut self.recording {
            let t = start.elapsed().as_millis().min(MAX_MS as u128) as u32;
            rec.push(t, &self.state.pressed, self.state.pad);
            if t >= MAX_MS {
                self.stop_record();
            }
        }
        let mut finished = false;
        if let Some(player) = &mut self.player {
            finished = !player.advance(elapsed);
            if let Source::Own(rec) = &player.source {
                let frame = rec.at(player.position as u32);
                self.state.feed(frame.pressed, frame.pad);
            }
        }
        if finished {
            self.stop_play();
            self.notify("Reprodução terminada");
        }
        if self.notice.as_ref().is_some_and(|n| now >= n.1) {
            self.notice = None;
        }
    }

    fn badge_content(&self) -> (String, u32) {
        if let Some((_, start)) = &self.recording {
            (format!("GRAVANDO {}", clock(start.elapsed().as_millis() as u32)), 0xf43f5e)
        } else if let Some(p) = &self.player {
            let mode = if p.paused { "PAUSADO" } else { "REPLAY" };
            let text = format!("{mode} {} / {}  {}x", clock(p.position as u32), clock(p.length()), SPEEDS[p.speed]);
            (text, 0x4ade80)
        } else {
            (self.notice.as_ref().map(|n| n.0.clone()).unwrap_or_default(), 0x22d3ee)
        }
    }

    fn panel_of(&self, hwnd: HWND) -> Option<usize> {
        self.overlays.iter().position(|o| o.hwnd == hwnd)
    }

    unsafe fn set_editing(&mut self, on: bool) {
        self.state.editing = on;
        for o in &self.overlays {
            o.set_click_through(!on);
        }
        self.drag = None;
        self.dirty = [true; PANELS];
        self.ui_dirty = true;
    }

    unsafe fn open_settings(&mut self) {
        self.settings_open = true;
        self.ui_dirty = true;
        ShowWindow(SETTINGS.get(), SW_RESTORE);
        SetForegroundWindow(SETTINGS.get());
    }

    unsafe fn tray_menu(&mut self) {
        let menu = CreatePopupMenu();
        for (id, label) in [(1, "Configurações"), (2, "Mostrar / ocultar overlay"),
                            (3, "Mover / redimensionar"), (4, "Sair")] {
            AppendMenuW(menu, MF_STRING, id, wide(label).as_ptr());
        }
        let mut p = POINT { x: 0, y: 0 };
        GetCursorPos(&mut p);
        SetForegroundWindow(SETTINGS.get());
        let choice = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, p.x, p.y, 0, SETTINGS.get(), null());
        DestroyMenu(menu);
        match choice {
            1 => self.open_settings(),
            2 => self.state.hidden ^= true,
            3 => self.set_editing(!self.state.editing),
            4 => self.quit = true,
            _ => {}
        }
    }

    unsafe fn handle(&mut self, event: Event) {
        let mut cursor = POINT { x: 0, y: 0 };
        GetCursorPos(&mut cursor);
        match event {
            Event::Click(x, y) => {
                let (x, y) = (x / self.dpi, y / self.dpi);
                if let Some(&(_, action)) = self.hits.iter().find(|(a, _)| a.contains(x, y)) {
                    match action {
                        Action::Edit => self.set_editing(!self.state.editing),
                        Action::CheckUpdate => self.check_update(),
                        Action::Install => self.install_update(),
                        Action::Record => self.toggle_record(),
                        Action::Play => self.command(Command::Play),
                        Action::PlayOwn => {
                            if self.player.is_some() {
                                self.stop_play();
                            } else {
                                self.play_recording(latest_recording(&recordings_dir(&self.path)));
                            }
                        }
                        Action::Open => {
                            if let Some(file) = choose_file(&game_replays_dir(), "Replays e gravações\0*.replay;*.klr\0") {
                                self.open(file);
                            }
                        }
                        Action::Unload => {
                            self.stop_play();
                            self.game = None;
                            self.state.players = 0;
                            self.changed();
                        }
                        Action::Me(slot) => {
                            if let Some((_, m)) = &self.game {
                                if let Some(&i) = m.order(self.cfg.me).get(slot) {
                                    self.cfg.me = m.players[i].id;
                                    self.changed();
                                }
                            }
                        }
                        Action::Device(slot) => {
                            if let Some((_, m)) = &self.game {
                                if let Some(&i) = m.order(self.cfg.me).get(slot) {
                                    let id = m.players[i].id;
                                    let next = (self.cfg.device_of(id) + 1) % 3;
                                    self.cfg.set_device(id, next);
                                    self.changed();
                                }
                            }
                        }
                        Action::VideoOpen => {
                            let filter = "Vídeos\0*.mp4;*.mkv;*.mov;*.avi;*.webm;*.flv\0";
                            let start = std::env::var_os("USERPROFILE").map(|u| PathBuf::from(u).join("Videos")).unwrap_or_default();
                            if let Some(file) = choose_file(&start, filter) {
                                self.open_video(file);
                            }
                        }
                        Action::VideoSeek(_) | Action::VideoStep(_) | Action::VideoMark | Action::VideoOffset(_) => {
                            self.video_view_action(action);
                        }
                        Action::VideoExport => self.start_export(),
                        Action::VideoShow => {
                            if let Some(dir) = self.video.as_ref().and_then(|v| v.output.as_ref()?.parent().map(PathBuf::from)) {
                                ShellExecuteW(null_mut(), wide("open").as_ptr(), wide(&dir.to_string_lossy()).as_ptr(),
                                              null(), null(), SW_SHOWNORMAL);
                            }
                        }
                        Action::VideoCorner => {
                            settings::apply(action, &mut self.cfg, &mut self.state);
                            self.changed();
                        }
                        Action::Folder => {
                            let dir = recordings_dir(&self.path);
                            let _ = std::fs::create_dir_all(&dir);
                            ShellExecuteW(null_mut(), wide("open").as_ptr(), wide(&dir.to_string_lossy()).as_ptr(),
                                          null(), null(), SW_SHOWNORMAL);
                        }
                        _ => {
                            settings::apply(action, &mut self.cfg, &mut self.state);
                            self.changed();
                        }
                    }
                }
            }
            Event::DragStart(hwnd) => {
                if let (true, Some(i)) = (self.state.editing, self.panel_of(hwnd)) {
                    let p = &self.cfg.panels[i];
                    self.drag = Some((i, cursor.x - p.x, cursor.y - p.y));
                }
            }
            Event::DragMove => {
                if let Some((i, dx, dy)) = self.drag {
                    self.cfg.panels[i].x = cursor.x - dx;
                    self.cfg.panels[i].y = cursor.y - dy;
                    self.dirty[i] = true;
                }
            }
            Event::DragEnd => {
                if self.drag.take().is_some() {
                    self.changed();
                }
            }
            Event::Wheel(hwnd, step) => {
                if let (true, Some(i)) = (self.state.editing, self.panel_of(hwnd)) {
                    settings::change_scale(&mut self.cfg, i, step);
                    self.changed();
                }
            }
            Event::Tray(WM_LBUTTONDBLCLK) => self.open_settings(),
            Event::Tray(WM_RBUTTONUP) => self.tray_menu(),
            Event::Tray(_) => {}
            Event::Drop(file) => {
                if video::is_video(&file) {
                    self.open_video(file);
                } else {
                    self.open(file);
                }
            }
            Event::CloseSettings => {
                self.settings_open = false;
                self.state.detecting = false;
                ShowWindow(SETTINGS.get(), SW_HIDE);
                self.save();
            }
        }
    }

    unsafe fn tick(&mut self) {
        self.poll_updates();
        self.poll_video();
        let pad = self.gamepad.as_mut().map(Gamepad::read).unwrap_or_default();
        let (old_pad, was_editing) = (self.state.pad, self.state.editing);
        if self.state.tick(&mut self.cfg, key_down, pad) {
            self.changed();
        }
        if self.state.editing != was_editing {
            self.set_editing(self.state.editing);
        }
        self.transport();
        if self.shown_keys != self.state.pressed {
            self.shown_keys.clone_from(&self.state.pressed); // reaproveita a memória
            self.dirty[KEYBOARD] = true;
        }
        self.dirty[GAMEPAD] |= old_pad != self.state.pad;

        if (self.status.is_empty() || old_pad.connected != pad.connected) && !self.status.starts_with("Não") {
            self.status = match &self.gamepad {
                None => "Teclado pronto.  Leitura de controle indisponível.".into(),
                Some(g) if pad.connected => format!("Teclado pronto.  Controle: {}", g.name),
                Some(_) => "Teclado pronto.  Nenhum controle detectado.".into(),
            };
            self.ui_dirty = true;
        }
    }

    /// Só redesenha o que mudou.
    unsafe fn render(&mut self) {
        // Na reprodução de uma gravação, o teclado mostra as teclas que foram gravadas.
        let own_keys = match self.player.as_ref().map(|p| &p.source) {
            Some(Source::Own(rec)) => Some(&rec.keys),
            _ => None,
        };
        let keys_empty = own_keys.map_or(self.cfg.keys.is_empty(), |k| k.is_empty());
        // jogadores do replay: (posição na partida, comandos agora, aparelho), na ordem "eu primeiro"
        let mut players = Vec::new();
        if let Some((_, m)) = &self.game {
            let t = self.player.as_ref().map_or(0, |p| p.position as u32);
            for (slot, i) in m.order(self.cfg.me).into_iter().take(brawl::MAX_PLAYERS).enumerate() {
                let now = if self.state.game_playing { m.players[i].at(t) } else { 0 };
                if self.flags[slot] != now {
                    self.flags[slot] = now;
                    self.dirty[PLAYER + slot] = true;
                }
                players.push((i, now, self.cfg.device_of(m.players[i].id)));
            }
        }
        for i in 0..PANELS {
            let visible = self.state.visible_with(&self.cfg, i, keys_empty);
            if visible && (self.dirty[i] || !self.overlays[i].shown) {
                let editing = self.state.editing;
                let canvas = match i {
                    KEYBOARD => match own_keys {
                        Some(keys) => {
                            let view = Config { keys: keys.clone(), ..self.cfg.clone() };
                            draw::keyboard(&view, &self.state.pressed, editing, self.dpi, self.font)
                        }
                        None => draw::keyboard(&self.cfg, &self.state.pressed, editing, self.dpi, self.font),
                    },
                    GAMEPAD => draw::gamepad(&self.cfg, &self.state.pad, editing, self.dpi, self.font),
                    _ => {
                        let slot = i - PLAYER;
                        let (idx, now, device) = players[slot];
                        let name = self.game.as_ref().map_or("", |(_, m)| m.players[idx].name.as_str());
                        draw::player_panel(&self.cfg, device, slot, name, now, editing, self.dpi, self.font)
                    }
                };
                let p = self.cfg.panels[i];
                let (x, y) = on_screen(p.x, p.y, canvas.pix.width() as i32, canvas.pix.height() as i32);
                (self.cfg.panels[i].x, self.cfg.panels[i].y) = (x, y);
                self.overlays[i].present(&canvas, x, y, self.cfg.opacity);
                self.dirty[i] = false;
            }
            self.overlays[i].show(visible);
        }
        let content = self.badge_content();
        let show = !content.0.is_empty();
        if show && (content != self.badge_text || !self.badge.shown) {
            let canvas = draw::badge(&content.0, content.1, self.dpi, self.font);
            let x = (GetSystemMetrics(SM_CXSCREEN) - canvas.pix.width() as i32) / 2;
            self.badge.present(&canvas, x, 8, 0.95);
            self.badge_text = content;
        }
        self.badge.show(show);
        if self.ui_dirty && self.settings_open {
            if self.state.tab == 4 {
                self.rebuild_preview(); // a prévia acompanha replay, aparelho, tamanho e canto
            }
            let note = self.video_note.clone();
            let view = settings::VideoView {
                tools: self.tools.is_some(),
                replay: self.game.is_some(),
                file: self.video.as_ref().and_then(|v| v.path.file_name()).and_then(|n| n.to_str()),
                preview: self.video.as_ref().and_then(|v| v.preview.as_ref()),
                pos_ms: self.video.as_ref().map_or(0, |v| v.pos_ms),
                duration_ms: self.video.as_ref().map_or(0, |v| v.info.duration_ms),
                offset_ms: self.video.as_ref().map_or(0, |v| v.offset_ms),
                exporting: self.video.as_ref().and_then(|v| v.exporting),
                message: self.video.as_ref().map_or(note.as_str(), |v| v.message.as_str()),
                done: self.video.as_ref().is_some_and(|v| v.output.is_some()),
            };
            let (canvas, hits) = settings::render(&self.cfg, &self.state, self.loaded().as_ref(), &view, &self.status, self.dpi, self.font);
            self.hits = hits;
            IMAGE.with(|i| {
                let (pixels, w, h) = &mut *i.borrow_mut();
                (*w, *h) = (canvas.pix.width() as i32, canvas.pix.height() as i32);
                pixels.resize(canvas.pix.data().len(), 0);
                canvas.to_bgra(pixels);
            });
            InvalidateRect(SETTINGS.get(), null(), 0);
            self.ui_dirty = false;
        }
    }
}

pub fn run() {
    std::panic::set_hook(Box::new(|info| {
        // deixa um registro para quem usa o programa poder enviar ao desenvolvedor
        let log = std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("KeyLocker").join("erro.log"));
        if let Some(log) = log {
            let _ = std::fs::create_dir_all(log.parent().unwrap_or(&log));
            let _ = std::fs::write(&log, format!("KeyLocker {}\n{info}\n", keylocker::update::VERSION));
        }
        message(&format!("Erro inesperado (salvo em %APPDATA%\\KeyLocker\\erro.log):\n{info}"));
    }));
    unsafe {
        let mutex = CreateMutexW(null(), 1, wide("KeyLocker.instancia-unica").as_ptr());
        if GetLastError() == ERROR_ALREADY_EXISTS {
            message("O KeyLocker já está aberto (veja o ícone na bandeja).");
            return;
        }
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let Some(font) = load_font() else {
            message("Não encontrei uma fonte do Windows para desenhar.");
            return;
        };
        let instance = GetModuleHandleW(null());
        let class = wide("KeyLockerWindow");
        let mut wc: WNDCLASSW = std::mem::zeroed();
        wc.lpfnWndProc = Some(wndproc);
        wc.hInstance = instance;
        wc.lpszClassName = class.as_ptr();
        wc.hCursor = LoadCursorW(null_mut(), IDC_ARROW);
        wc.hIcon = LoadIconW(null_mut(), IDI_APPLICATION);
        RegisterClassW(&wc);

        // Janela de configuração, encolhida se a tela for pequena.
        let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
        let system_dpi = GetDpiForSystem() as f32 / 96.0;
        let fit = (GetSystemMetrics(SM_CXSCREEN) as f32 / (settings::SIZE.0 + 20.0))
            .min(GetSystemMetrics(SM_CYSCREEN) as f32 / (settings::SIZE.1 + 90.0));
        let dpi = system_dpi.min(fit);
        let mut r = RECT { left: 0, top: 0, right: (settings::SIZE.0 * dpi).round() as i32,
                           bottom: (settings::SIZE.1 * dpi).round() as i32 };
        AdjustWindowRectExForDpi(&mut r, style, 0, 0, GetDpiForSystem());
        let window = CreateWindowExW(0, class.as_ptr(), wide("KeyLocker").as_ptr(), style,
                                     CW_USEDEFAULT, CW_USEDEFAULT, r.right - r.left, r.bottom - r.top,
                                     null_mut(), null_mut(), instance, null());
        SETTINGS.set(window);

        let mut tray: NOTIFYICONDATAW = std::mem::zeroed();
        tray.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        tray.hWnd = window;
        tray.uID = 1;
        tray.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
        tray.uCallbackMessage = WM_TRAY;
        tray.hIcon = LoadIconW(null_mut(), IDI_APPLICATION);
        for (dst, src) in tray.szTip.iter_mut().zip(wide("KeyLocker")) {
            *dst = src;
        }
        Shell_NotifyIconW(NIM_ADD, &tray);

        let base = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(|| ".".into());
        let path = base.join("KeyLocker").join("config.ini");
        let (tx, rx) = std::sync::mpsc::channel();
        let (video_tx, video_rx) = std::sync::mpsc::channel();
        let font: &'static FontVec = Box::leak(Box::new(font));
        let mut app = App {
            cfg: Config::load(&path),
            state: State::default(),
            font,
            path,
            dpi,
            overlays: std::array::from_fn(|_| Overlay::new(class.as_ptr())),
            game: None,
            flags: [0; brawl::MAX_PLAYERS],
            hits: Vec::new(),
            gamepad: Gamepad::new().ok(),
            status: String::new(),
            drag: None,
            dirty: [true; PANELS],
            ui_dirty: true,
            save_at: None,
            settings_open: true,
            quit: false,
            recording: None,
            player: None,
            last_tick: Instant::now(),
            badge: Overlay::new(class.as_ptr()),
            badge_text: (String::new(), 0),
            notice: None,
            updates: rx,
            tx,
            found: None,
            restart: false,
            shown_keys: Vec::new(),
            tools: video::find_tools(),
            video: None,
            video_note: String::new(),
            video_rx,
            video_tx,
            cancel: Default::default(),
        };
        let _ = std::fs::remove_file(exe_path().with_extension("old"));
        if app.cfg.auto_update {
            app.check_update();
        }
        app.tick();
        app.render();
        DragAcceptFiles(window, 1);
        ShowWindow(window, SW_SHOW);

        let mut next_tick = Instant::now();
        let mut next_raise = Instant::now();
        while !app.quit {
            let wait = next_tick.saturating_duration_since(Instant::now()).as_millis() as u32;
            MsgWaitForMultipleObjects(0, null(), 0, wait, QS_ALLINPUT);
            let mut msg: MSG = std::mem::zeroed();
            while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            for event in EVENTS.with(|e| std::mem::take(&mut *e.borrow_mut())) {
                app.handle(event);
            }
            let now = Instant::now();
            if now >= next_tick {
                // O relógio do Windows anda em passos de ~15,6 ms.
                next_tick = now + Duration::from_millis(if app.cfg.hz == 30 { 31 } else { 15 });
                app.tick();
            }
            if now >= next_raise {
                next_raise = now + Duration::from_secs(2);
                for o in app.overlays.iter().chain([&app.badge]).filter(|o| o.shown) {
                    SetWindowPos(o.hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
                }
            }
            app.render();
            if app.save_at.is_some_and(|t| now >= t) {
                app.save();
            }
        }
        app.stop_record(); // não perde a gravação ao sair
        app.save();
        Shell_NotifyIconW(NIM_DELETE, &tray);
        if app.restart {
            // solta a trava de instância única para o programa novo poder abrir
            CloseHandle(mutex);
            let _ = std::process::Command::new(exe_path()).spawn();
        }
    }
}
