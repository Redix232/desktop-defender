#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod desktop;
mod game;
mod render;

use desktop::DesktopGuard;
use game::Game;
use pixels::{
    Pixels, PixelsBuilder, SurfaceTexture,
    wgpu::{Color, CompositeAlphaMode},
};
use std::{
    sync::Arc,
    time::{Instant, SystemTime, UNIX_EPOCH},
};
use windows_sys::Win32::UI::Controls::{
    TASKDIALOG_BUTTON, TASKDIALOGCONFIG, TASKDIALOGCONFIG_0, TD_SHIELD_ICON, TDCBF_CANCEL_BUTTON,
    TDF_ALLOW_DIALOG_CANCELLATION, TDF_SIZE_TO_CONTENT, TDF_USE_COMMAND_LINKS, TaskDialogIndirect,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GWL_STYLE, GetWindowLongPtrW, IDCANCEL, IDNO, IDYES, MB_ICONQUESTION, MB_SETFOREGROUND,
    MB_YESNOCANCEL, MessageBoxW, SWP_FRAMECHANGED, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER,
    SetWindowLongPtrW, SetWindowPos, WS_BORDER, WS_CAPTION, WS_DLGFRAME, WS_THICKFRAME,
};
use winit::{
    application::ApplicationHandler,
    event::{ElementState, MouseButton, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    keyboard::{KeyCode, PhysicalKey},
    raw_window_handle::{HasWindowHandle, RawWindowHandle},
    window::{Fullscreen, Window, WindowId, WindowLevel},
};

#[derive(Clone, Copy)]
enum GameMode {
    Normal,
    Hard,
}

struct ExitChallenge {
    left: u32,
    right: u32,
    input: String,
    wrong_answer: bool,
}

impl ExitChallenge {
    fn new() -> Self {
        let seed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.subsec_nanos())
            .unwrap_or(7);
        Self {
            left: 3 + seed % 10,
            right: 3 + (seed / 17) % 10,
            input: String::new(),
            wrong_answer: false,
        }
    }

    fn is_correct(&self) -> bool {
        self.input.parse::<u32>().ok() == Some(self.left * self.right)
    }
}

#[derive(Default)]
struct App {
    window: Option<Arc<Window>>,
    pixels: Option<Pixels<'static>>,
    game: Option<Game>,
    desktop: Option<DesktopGuard>,
    desktop_scan_elapsed: f32,
    last_frame: Option<Instant>,
    mode: Option<GameMode>,
    mode_prompted: bool,
    exit_challenge: Option<ExitChallenge>,
}

impl App {
    fn request_exit_confirmation(&mut self) {
        if self.exit_challenge.is_none() {
            self.exit_challenge = Some(ExitChallenge::new());
        }
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }

    fn create(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let attributes = Window::default_attributes()
            .with_title("Desktop Defender")
            .with_decorations(false)
            .with_transparent(true)
            .with_window_level(WindowLevel::AlwaysOnTop)
            .with_fullscreen(Some(Fullscreen::Borderless(None)));
        let window = Arc::new(
            event_loop
                .create_window(attributes)
                .expect("nie mozna utworzyc okna"),
        );
        if let Ok(handle) = window.window_handle()
            && let RawWindowHandle::Win32(handle) = handle.as_raw()
        {
            let hwnd = handle.hwnd.get() as *mut std::ffi::c_void;
            unsafe {
                let style = GetWindowLongPtrW(hwnd, GWL_STYLE) as u32;
                let borderless = style & !(WS_CAPTION | WS_THICKFRAME | WS_BORDER | WS_DLGFRAME);
                SetWindowLongPtrW(hwnd, GWL_STYLE, borderless as isize);
                SetWindowPos(
                    hwnd,
                    std::ptr::null_mut(),
                    0,
                    0,
                    0,
                    0,
                    SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER,
                );
            }
        }
        let size = window.inner_size();
        let surface = SurfaceTexture::new(size.width, size.height, window.clone());
        let pixels = PixelsBuilder::new(size.width.max(1), size.height.max(1), surface)
            .alpha_mode(CompositeAlphaMode::PreMultiplied)
            .clear_color(Color::TRANSPARENT)
            .build()
            .expect("nie mozna uruchomic renderera");
        let desktop = DesktopGuard::new();
        let mut game = Game::new(size.width as f32, size.height as f32);
        game.sync_desktop(desktop.scan());
        self.game = Some(game);
        self.desktop = Some(desktop);
        self.last_frame = Some(Instant::now());
        self.pixels = Some(pixels);
        self.window = Some(window);
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if !self.mode_prompted {
            self.mode_prompted = true;
            self.mode = choose_game_mode();
            if self.mode.is_none() {
                event_loop.exit();
                return;
            }
        }
        self.create(event_loop);
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        window_id: WindowId,
        event: WindowEvent,
    ) {
        let Some(window) = &self.window else { return };
        if window.id() != window_id {
            return;
        }
        match event {
            WindowEvent::CloseRequested => {
                self.request_exit_confirmation();
            }
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                if let Some(challenge) = &mut self.exit_challenge {
                    if let Some(digit) = digit_from_key(event.physical_key)
                        && challenge.input.len() < 4
                    {
                        challenge.input.push(digit);
                        challenge.wrong_answer = false;
                    } else {
                        match event.physical_key {
                            PhysicalKey::Code(KeyCode::Backspace) => {
                                challenge.input.pop();
                                challenge.wrong_answer = false;
                            }
                            PhysicalKey::Code(KeyCode::Enter)
                            | PhysicalKey::Code(KeyCode::NumpadEnter) => {
                                if challenge.is_correct() {
                                    event_loop.exit();
                                } else {
                                    challenge.input.clear();
                                    challenge.wrong_answer = true;
                                }
                            }
                            _ => {}
                        }
                    }
                    return;
                }
                match event.physical_key {
                    PhysicalKey::Code(KeyCode::Escape) => {
                        self.request_exit_confirmation();
                    }
                    PhysicalKey::Code(KeyCode::KeyR) => {
                        if let (Some(game), Some(desktop)) = (&mut self.game, &mut self.desktop) {
                            game.restart();
                            game.sync_desktop(desktop.scan());
                        }
                    }
                    _ => {}
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                if let Some(game) = &mut self.game {
                    game.mouse = game::Vec2::new(position.x as f32, position.y as f32);
                }
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } => {
                if self.exit_challenge.is_none()
                    && let Some(game) = &mut self.game
                {
                    game.click_mouse();
                }
            }
            WindowEvent::Resized(size) if size.width > 0 && size.height > 0 => {
                if let Some(pixels) = &mut self.pixels {
                    let _ = pixels.resize_surface(size.width, size.height);
                    let _ = pixels.resize_buffer(size.width, size.height);
                }
                if let Some(game) = &mut self.game {
                    game.resize(size.width as f32, size.height as f32);
                }
            }
            WindowEvent::RedrawRequested => {
                let now = Instant::now();
                let dt = self
                    .last_frame
                    .replace(now)
                    .map(|last| (now - last).as_secs_f32())
                    .unwrap_or(0.0);
                if let (Some(game), Some(pixels)) = (&mut self.game, &mut self.pixels) {
                    if self.exit_challenge.is_none() {
                        game.update(dt);
                    }
                    if let Some(desktop) = &mut self.desktop {
                        for path in std::mem::take(&mut game.pending_build_sources) {
                            desktop.recycle(&path);
                        }
                        for path in std::mem::take(&mut game.pending_destroyed) {
                            match self.mode.unwrap_or(GameMode::Normal) {
                                GameMode::Normal => {
                                    desktop.hide(&path);
                                }
                                GameMode::Hard => {
                                    desktop.recycle(&path);
                                }
                            }
                        }
                        self.desktop_scan_elapsed += dt;
                        if self.desktop_scan_elapsed >= 0.15 {
                            self.desktop_scan_elapsed = 0.0;
                            game.sync_desktop(desktop.scan());
                        }
                    }
                    let width = game.width as u32;
                    let height = game.height as u32;
                    render::draw(game, pixels.frame_mut(), width, height);
                    if let Some(challenge) = &self.exit_challenge {
                        render::draw_exit_challenge(
                            pixels.frame_mut(),
                            width,
                            height,
                            challenge.left,
                            challenge.right,
                            &challenge.input,
                            challenge.wrong_answer,
                        );
                    }
                    if pixels.render().is_err() {
                        event_loop.exit();
                    }
                    if game.ready_to_close() {
                        if let Some(desktop) = &mut self.desktop
                            && game.victory
                        {
                            let _ = desktop.create_victory_trophy();
                        }
                        event_loop.exit();
                    }
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }
}

fn digit_from_key(key: PhysicalKey) -> Option<char> {
    match key {
        PhysicalKey::Code(KeyCode::Digit0) | PhysicalKey::Code(KeyCode::Numpad0) => Some('0'),
        PhysicalKey::Code(KeyCode::Digit1) | PhysicalKey::Code(KeyCode::Numpad1) => Some('1'),
        PhysicalKey::Code(KeyCode::Digit2) | PhysicalKey::Code(KeyCode::Numpad2) => Some('2'),
        PhysicalKey::Code(KeyCode::Digit3) | PhysicalKey::Code(KeyCode::Numpad3) => Some('3'),
        PhysicalKey::Code(KeyCode::Digit4) | PhysicalKey::Code(KeyCode::Numpad4) => Some('4'),
        PhysicalKey::Code(KeyCode::Digit5) | PhysicalKey::Code(KeyCode::Numpad5) => Some('5'),
        PhysicalKey::Code(KeyCode::Digit6) | PhysicalKey::Code(KeyCode::Numpad6) => Some('6'),
        PhysicalKey::Code(KeyCode::Digit7) | PhysicalKey::Code(KeyCode::Numpad7) => Some('7'),
        PhysicalKey::Code(KeyCode::Digit8) | PhysicalKey::Code(KeyCode::Numpad8) => Some('8'),
        PhysicalKey::Code(KeyCode::Digit9) | PhysicalKey::Code(KeyCode::Numpad9) => Some('9'),
        _ => None,
    }
}

fn choose_game_mode() -> Option<GameMode> {
    const NORMAL_BUTTON: i32 = 1001;
    const HARD_BUTTON: i32 = 1002;

    let title = wide("Desktop Defender Setup");
    let instruction = wide("Wybierz poziom ochrony pulpitu");
    let content =
        wide("Kreator skonfiguruje sposob obslugi elementow zniszczonych podczas rozgrywki.");
    let normal = wide("Tryb normalny\nZniszczone pliki i foldery pozostaja ukryte na pulpicie.");
    let hard = wide("Tryb hard\nZniszczone pliki i foldery sa przenoszone do Kosza.");
    let footer = wide("Tryb wybierasz osobno przed kazdym uruchomieniem gry.");
    let buttons = [
        TASKDIALOG_BUTTON {
            nButtonID: NORMAL_BUTTON,
            pszButtonText: normal.as_ptr(),
        },
        TASKDIALOG_BUTTON {
            nButtonID: HARD_BUTTON,
            pszButtonText: hard.as_ptr(),
        },
    ];
    let config = TASKDIALOGCONFIG {
        cbSize: std::mem::size_of::<TASKDIALOGCONFIG>() as u32,
        dwFlags: TDF_ALLOW_DIALOG_CANCELLATION | TDF_USE_COMMAND_LINKS | TDF_SIZE_TO_CONTENT,
        dwCommonButtons: TDCBF_CANCEL_BUTTON,
        pszWindowTitle: title.as_ptr(),
        Anonymous1: TASKDIALOGCONFIG_0 {
            pszMainIcon: TD_SHIELD_ICON,
        },
        pszMainInstruction: instruction.as_ptr(),
        pszContent: content.as_ptr(),
        cButtons: buttons.len() as u32,
        pButtons: buttons.as_ptr(),
        nDefaultButton: NORMAL_BUTTON,
        pszFooter: footer.as_ptr(),
        ..Default::default()
    };
    let mut selected = IDCANCEL;
    let status = unsafe {
        TaskDialogIndirect(
            &raw const config,
            &raw mut selected,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    if status >= 0 {
        return match selected {
            NORMAL_BUTTON => Some(GameMode::Normal),
            HARD_BUTTON => Some(GameMode::Hard),
            _ => None,
        };
    }

    choose_game_mode_fallback()
}

fn choose_game_mode_fallback() -> Option<GameMode> {
    let title = wide("Desktop Defender - wybor trybu");
    let message = wide(concat!(
        "Wybierz tryb gry:\n\n",
        "TAK - NORMAL\nZniszczone pliki i foldery pozostaja ukryte.\n\n",
        "NIE - HARD\nZniszczone pliki i foldery trafiaja do Kosza.\n\n",
        "ANULUJ - zamknij gre"
    ));
    match unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            message.as_ptr(),
            title.as_ptr(),
            MB_YESNOCANCEL | MB_ICONQUESTION | MB_SETFOREGROUND,
        )
    } {
        IDYES => Some(GameMode::Normal),
        IDNO => Some(GameMode::Hard),
        _ => None,
    }
}

fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(Some(0)).collect()
}

fn main() {
    let event_loop = EventLoop::new().expect("nie mozna uruchomic petli zdarzen");
    event_loop.set_control_flow(ControlFlow::Poll);
    event_loop
        .run_app(&mut App::default())
        .expect("blad aplikacji");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exit_challenge_accepts_only_the_correct_product() {
        let mut challenge = ExitChallenge {
            left: 7,
            right: 8,
            input: "55".to_owned(),
            wrong_answer: false,
        };
        assert!(!challenge.is_correct());
        challenge.input = "56".to_owned();
        assert!(challenge.is_correct());
    }

    #[test]
    fn exit_challenge_supports_number_row_and_numpad() {
        assert_eq!(
            digit_from_key(PhysicalKey::Code(KeyCode::Digit4)),
            Some('4')
        );
        assert_eq!(
            digit_from_key(PhysicalKey::Code(KeyCode::Numpad9)),
            Some('9')
        );
        assert_eq!(digit_from_key(PhysicalKey::Code(KeyCode::KeyA)), None);
    }
}
