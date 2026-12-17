//! Windows: janelas, bandeja, teclado, controle e laço principal.
use ab_glyph::FontVec;
use keylocker::canvas::{Area, Canvas};
use keylocker::config::{Config, GAMEPAD, KEYBOARD};
use keylocker::pad::{self, Family, PadState};
use keylocker::settings::{self, Action};
use keylocker::state::State;
use keylocker::draw;
use sdl2::controller::{Axis, Button, GameController};
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::ptr::{null, null_mut};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::HiDpi::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const WM_TRAY: u32 = WM_APP + 1;

/// O procedimento de janela só anota o que aconteceu; o laço principal trata.
enum Event {
    Click(f32, f32),
    DragStart(HWND),
    DragMove,
    DragEnd,
    Wheel(HWND, i32),
    Tray(u32),
    CloseSettings,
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
    unsafe { (GetAsyncKeyState(vk as i32) as u16) & 0x8000 != 0 }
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

struct App<'f> {
    cfg: Config,
    state: State,
    font: &'f FontVec,
    path: PathBuf,
    dpi: f32,
    overlays: [Overlay; 2],
    hits: Vec<(Area, Action)>,
    gamepad: Option<Gamepad>,
    status: String,
    /// (painel, deslocamento do cursor) enquanto arrasta.
    drag: Option<(usize, i32, i32)>,
    dirty: [bool; 2],
    ui_dirty: bool,
    save_at: Option<Instant>,
    settings_open: bool,
    quit: bool,
}

impl App<'_> {
    fn changed(&mut self) {
        self.dirty = [true, true];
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

    fn panel_of(&self, hwnd: HWND) -> Option<usize> {
        self.overlays.iter().position(|o| o.hwnd == hwnd)
    }

    unsafe fn set_editing(&mut self, on: bool) {
        self.state.editing = on;
        for o in &self.overlays {
            o.set_click_through(!on);
        }
        self.drag = None;
        self.dirty = [true, true];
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
                    if action == Action::Edit {
                        self.set_editing(!self.state.editing);
                    } else {
                        settings::apply(action, &mut self.cfg, &mut self.state);
                        self.changed();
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
            Event::CloseSettings => {
                self.settings_open = false;
                self.state.detecting = false;
                ShowWindow(SETTINGS.get(), SW_HIDE);
                self.save();
            }
        }
    }

    unsafe fn tick(&mut self) {
        let pad = self.gamepad.as_mut().map(Gamepad::read).unwrap_or_default();
        let (old_pad, old_keys, was_editing) = (self.state.pad, self.state.pressed.clone(), self.state.editing);
        if self.state.tick(&mut self.cfg, key_down, pad) {
            self.changed();
        }
        if self.state.editing != was_editing {
            self.set_editing(self.state.editing);
        }
        self.dirty[KEYBOARD] |= old_keys != self.state.pressed;
        self.dirty[GAMEPAD] |= old_pad != self.state.pad;

        let status = match &self.gamepad {
            None => "Teclado pronto.  Leitura de controle indisponível.".into(),
            Some(g) if pad.connected => format!("Teclado pronto.  Controle: {}", g.name),
            Some(_) => "Teclado pronto.  Nenhum controle detectado.".into(),
        };
        if status != self.status && !self.status.starts_with("Não") {
            self.status = status;
            self.ui_dirty = true;
        }
    }

    /// Só redesenha o que mudou.
    unsafe fn render(&mut self) {
        for i in [KEYBOARD, GAMEPAD] {
            let visible = self.state.visible(&self.cfg, i);
            if visible && (self.dirty[i] || !self.overlays[i].shown) {
                let canvas = if i == KEYBOARD {
                    draw::keyboard(&self.cfg, &self.state.pressed, self.state.editing, self.dpi, self.font)
                } else {
                    draw::gamepad(&self.cfg, &self.state.pad, self.state.editing, self.dpi, self.font)
                };
                let p = self.cfg.panels[i];
                let (x, y) = on_screen(p.x, p.y, canvas.pix.width() as i32, canvas.pix.height() as i32);
                (self.cfg.panels[i].x, self.cfg.panels[i].y) = (x, y);
                self.overlays[i].present(&canvas, x, y, self.cfg.opacity);
                self.dirty[i] = false;
            }
            self.overlays[i].show(visible);
        }
        if self.ui_dirty && self.settings_open {
            let (canvas, hits) = settings::render(&self.cfg, &self.state, &self.status, self.dpi, self.font);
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
    std::panic::set_hook(Box::new(|info| message(&format!("Erro inesperado:\n{info}"))));
    unsafe {
        CreateMutexW(null(), 1, wide("KeyLocker.instancia-unica").as_ptr());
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
        let mut app = App {
            cfg: Config::load(&path),
            state: State::default(),
            font: &font,
            path,
            dpi,
            overlays: [Overlay::new(class.as_ptr()), Overlay::new(class.as_ptr())],
            hits: Vec::new(),
            gamepad: Gamepad::new().ok(),
            status: String::new(),
            drag: None,
            dirty: [true, true],
            ui_dirty: true,
            save_at: None,
            settings_open: true,
            quit: false,
        };
        app.tick();
        app.render();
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
                for o in app.overlays.iter().filter(|o| o.shown) {
                    SetWindowPos(o.hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
                }
            }
            app.render();
            if app.save_at.is_some_and(|t| now >= t) {
                app.save();
            }
        }
        app.save();
        Shell_NotifyIconW(NIM_DELETE, &tray);
    }
}
