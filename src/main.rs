#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod config;
mod discord;
mod models;
mod music;
mod updates;

#[cfg(windows)]
mod thumbbar;

use config::{APP_ID, SharedConfig, load_config, resolve_bounds, save_config};
use discord::{
    DISCORD_CLIENT_ID_DEV, DISCORD_CLIENT_ID_PROD, DiscordCommand, spawn_discord_worker,
};
use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager};
use models::{MusicData, WindowBounds};
use muda::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
use music::MusicState;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::Sender;
use std::thread;
use tao::dpi::{PhysicalPosition, PhysicalSize};
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
use tao::window::{Window, WindowBuilder};
use tray_icon::menu::MenuId;
use tray_icon::{MouseButton, MouseButtonState, TrayIcon, TrayIconEvent};
use wry::WebView;

const MUSIC_URL: &str = "https://music.youtube.com";
const HOTKEY_LABEL: &str = "Main Window: Ctrl+Shift+M";

pub enum UserEvent {
    Music(MusicData),
    ThumbnailResolved {
        cache_key: String,
        image_url: String,
    },
    Tray(TrayIconEvent),
    Menu(MenuEvent),
    HotKey,
    ThumbarClick(u32),
    UpdateChecked(Option<updates::UpdateInfo>),
}

struct TrayState {
    _tray: TrayIcon,
    show_music_item: CheckMenuItem,
    show_ad_item: CheckMenuItem,
}

struct AppState {
    window: Window,
    webview: WebView,
    config: SharedConfig,
    discord_tx: Sender<DiscordCommand>,
    music: MusicState,
    tray: Option<TrayState>,
    hotkey_manager: Option<GlobalHotKeyManager>,
    last_thumbar_playing: Option<bool>,
    #[cfg(windows)]
    thumbar: Option<thumbbar::ThumbarController>,
    is_quitting: bool,
}

fn asset_path(name: &str) -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("assets").join(name));
            candidates.push(dir.join(name));
            if let Some(parent) = dir.parent() {
                candidates.push(parent.join("assets").join(name));
            }
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd.join("assets").join(name));
    }
    candidates.push(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("assets")
            .join(name),
    );

    candidates.into_iter().find(|path| path.exists())
}

fn load_window_icon() -> Option<tao::window::Icon> {
    let image = image::load_from_memory(include_bytes!("../assets/icon.png"))
        .ok()?
        .into_rgba8();
    let (width, height) = image.dimensions();
    tao::window::Icon::from_rgba(image.into_raw(), width, height).ok()
}

fn load_tray_icon() -> Option<tray_icon::Icon> {
    if cfg!(target_os = "windows") {
        if let Some(path) = asset_path("icon-256.ico").or_else(|| asset_path("icon.ico")) {
            if let Ok(icon) = tray_icon::Icon::from_path(path, Some((16, 16))) {
                return Some(icon);
            }
        }
    } else if let Some(path) = asset_path("icon.png") {
        if let Ok(icon) = tray_icon::Icon::from_path(path, Some((16, 16))) {
            return Some(icon);
        }
    }

    // Fallback: build the tray icon directly from the embedded PNG.
    let image = image::load_from_memory(include_bytes!("../assets/icon.png"))
        .ok()?
        .into_rgba8();
    let (width, height) = image.dimensions();
    tray_icon::Icon::from_rgba(image.into_raw(), width, height).ok()
}

fn log_dev(is_dev: bool, message: &str) {
    if is_dev {
        println!("\x1b[32m</>\x1b[0m {message}");
    }
}

fn current_config(config: &SharedConfig) -> models::Config {
    config.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

fn is_dev_mode() -> bool {
    cfg!(debug_assertions) || std::env::args().any(|arg| arg == "--dev")
}

fn create_tray(config: &SharedConfig) -> Option<TrayState> {
    let cfg = current_config(config);
    let icon = load_tray_icon()?;

    let open_item = MenuItem::with_id("open", "Open Main Window", true, None);
    let shortcuts_info = MenuItem::with_id("shortcut_info", HOTKEY_LABEL, false, None);
    let shortcuts = Submenu::with_items("Shortcuts", true, &[&shortcuts_info]).ok()?;
    let show_music_item = CheckMenuItem::with_id(
        "show_music",
        "Show Youtube Music Button",
        true,
        cfg.show_music_button,
        None,
    );
    let show_ad_item =
        CheckMenuItem::with_id("show_ad", "Show Ad Button", true, cfg.show_ad_button, None);
    let exit_item = MenuItem::with_id("exit", "Exit", true, None);
    let separator_a = PredefinedMenuItem::separator();
    let separator_b = PredefinedMenuItem::separator();
    let separator_c = PredefinedMenuItem::separator();

    let menu = Menu::with_items(&[
        &open_item,
        &separator_a,
        &shortcuts,
        &separator_b,
        &show_music_item,
        &show_ad_item,
        &separator_c,
        &exit_item,
    ])
    .ok()?;

    let tray = TrayIcon::builder()
        .with_icon(icon)
        .with_tooltip("YouTube Music Discord RPC - Running")
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false)
        .build()
        .ok()?;

    #[cfg(not(target_os = "windows"))]
    {
        let _ = tray.set_title(Some("YTM"));
    }

    Some(TrayState {
        _tray: tray,
        show_music_item,
        show_ad_item,
    })
}

fn show_main_window(state: &mut AppState) {
    state.window.set_visible(true);
    state.window.set_minimized(false);
    state.window.set_focus();
    #[cfg(windows)]
    if let Some(thumbar) = &mut state.thumbar {
        thumbar.update(state.last_thumbar_playing.unwrap_or(false));
    }
}

fn quit_app(state: &mut AppState, control_flow: &mut ControlFlow) {
    state.is_quitting = true;
    if let Some(manager) = &state.hotkey_manager {
        let hotkey = HotKey::new(Some(Modifiers::CONTROL | Modifiers::SHIFT), Code::KeyM);
        let _ = manager.unregister_all(&[hotkey]);
    }
    let _ = state.discord_tx.send(DiscordCommand::Shutdown);
    *control_flow = ControlFlow::Exit;
}

fn handle_exit_request(state: &mut AppState, control_flow: &mut ControlFlow) {
    let playing = state
        .music
        .current
        .as_ref()
        .filter(|data| !data.is_paused && !data.name.is_empty())
        .map(|data| {
            let artist = if data.artists.is_empty() {
                "Unknown"
            } else {
                data.artists.as_str()
            };
            format!("{} - {}", data.name, artist)
        });

    if let Some(playing) = playing {
        let result = rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Warning)
            .set_title("YouTube Music Playing")
            .set_description(format!(
                "Music is currently playing. Are you sure you want to exit the application?\n\nPlaying: {playing}"
            ))
            .set_buttons(rfd::MessageButtons::YesNo)
            .show();
        if !matches!(result, rfd::MessageDialogResult::Yes) {
            return;
        }
    }
    quit_app(state, control_flow);
}

fn save_window_bounds(state: &AppState) {
    let size = state.window.inner_size();
    let position = state.window.outer_position().ok();
    let mut cfg = state.config.lock().unwrap_or_else(|e| e.into_inner());
    cfg.window_bounds = Some(WindowBounds {
        width: size.width as f64,
        height: size.height as f64,
        x: position.map(|p| p.x as f64),
        y: position.map(|p| p.y as f64),
    });
    let snapshot = cfg.clone();
    drop(cfg);
    save_config(&snapshot);
}

fn handle_music(state: &mut AppState, data: MusicData, proxy: &EventLoopProxy<UserEvent>) {
    let outcome = state.music.process(data);
    if let Some(fetch) = outcome.fetch {
        let proxy = proxy.clone();
        thread::spawn(move || {
            if let Some(image_url) = music::fetch_thumbnail(&fetch.query) {
                let _ = proxy.send_event(UserEvent::ThumbnailResolved {
                    cache_key: fetch.cache_key,
                    image_url,
                });
            }
        });
    }

    let _ = state
        .discord_tx
        .send(DiscordCommand::SetMusic(outcome.data));

    let is_playing = !outcome.is_paused;
    if state.last_thumbar_playing != Some(is_playing) {
        state.last_thumbar_playing = Some(is_playing);
        #[cfg(windows)]
        if let Some(thumbar) = &mut state.thumbar {
            thumbar.update(is_playing);
        }
    }
}

fn update_button_setting(state: &mut AppState, which: &str) {
    let (show_music, show_ad) = match &state.tray {
        Some(tray) => (
            tray.show_music_item.is_checked(),
            tray.show_ad_item.is_checked(),
        ),
        None => return,
    };
    let snapshot = {
        let mut cfg = state.config.lock().unwrap_or_else(|e| e.into_inner());
        match which {
            "show_music" => cfg.show_music_button = show_music,
            "show_ad" => cfg.show_ad_button = show_ad,
            _ => {}
        }
        cfg.clone()
    };
    save_config(&snapshot);
    let _ = state.discord_tx.send(DiscordCommand::Refresh);
}

fn main() {
    let is_dev = is_dev_mode();

    #[cfg(windows)]
    thumbbar::init_app_id(APP_ID);

    let config = load_config();
    let client_id = if is_dev {
        DISCORD_CLIENT_ID_DEV
    } else {
        DISCORD_CLIENT_ID_PROD
    }
    .to_string();
    let discord_tx = spawn_discord_worker(client_id, config.clone(), is_dev);

    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    TrayIconEvent::set_event_handler(Some({
        let proxy = proxy.clone();
        move |event| {
            let _ = proxy.send_event(UserEvent::Tray(event));
        }
    }));
    MenuEvent::set_event_handler(Some(Arc::new({
        let proxy = proxy.clone();
        move |event| {
            let _ = proxy.send_event(UserEvent::Menu(event));
        }
    })));
    GlobalHotKeyEvent::set_event_handler(Some({
        let proxy = proxy.clone();
        move |_event| {
            let _ = proxy.send_event(UserEvent::HotKey);
        }
    }));

    // Register the global shortcut (Ctrl+Shift+M) to show the main window.
    let hotkey_manager = GlobalHotKeyManager::new().ok();
    if let Some(manager) = &hotkey_manager {
        let hotkey = HotKey::new(Some(Modifiers::CONTROL | Modifiers::SHIFT), Code::KeyM);
        if let Err(err) = manager.register(hotkey) {
            log_dev(
                is_dev,
                &format!("Failed to register global shortcut: {err}"),
            );
        }
    }

    let monitor_size = event_loop
        .primary_monitor()
        .map(|monitor| monitor.size())
        .unwrap_or(PhysicalSize::new(1920, 1080));
    let bounds = {
        let cfg = current_config(&config);
        resolve_bounds(&cfg, monitor_size.width as f64, monitor_size.height as f64)
    };

    let mut window_builder = WindowBuilder::new()
        .with_title("YouTube Music")
        .with_inner_size(PhysicalSize::new(
            bounds.width.max(200.0) as u32,
            bounds.height.max(200.0) as u32,
        ))
        .with_window_icon(load_window_icon());

    if let (Some(x), Some(y)) = (bounds.x, bounds.y) {
        window_builder = window_builder.with_position(PhysicalPosition::new(x as i32, y as i32));
    }

    let window = window_builder
        .build(&event_loop)
        .expect("failed to create main window");

    let ipc_proxy = event_loop.create_proxy();
    let webview = wry::WebViewBuilder::new()
        .with_url(MUSIC_URL)
        .with_initialization_script(include_str!("inject.js"))
        .with_devtools(is_dev)
        .with_ipc_handler(move |request| {
            let body = request.body().clone();
            match serde_json::from_str::<MusicData>(&body) {
                Ok(data) => {
                    let _ = ipc_proxy.send_event(UserEvent::Music(data));
                }
                Err(err) => {
                    eprintln!("[music] failed to parse IPC payload: {err}");
                }
            }
        })
        .build(&window)
        .expect("failed to create webview");

    let tray = create_tray(&config);

    #[cfg(windows)]
    let mut thumbar = Some(thumbbar::ThumbarController::new(&window, proxy.clone()));
    #[cfg(windows)]
    if let Some(controller) = &mut thumbar {
        controller.update(false);
    }

    // Check for updates in the background so startup is never blocked.
    {
        let update_proxy = proxy.clone();
        thread::spawn(move || {
            let info = updates::check_for_update();
            let _ = update_proxy.send_event(UserEvent::UpdateChecked(info));
        });
    }

    let mut state = AppState {
        window,
        webview,
        config,
        discord_tx,
        music: MusicState::new(),
        tray,
        hotkey_manager,
        last_thumbar_playing: None,
        #[cfg(windows)]
        thumbar,
        is_quitting: false,
    };

    event_loop.run(move |event, _target, control_flow| {
        *control_flow = ControlFlow::Wait;

        match event {
            Event::WindowEvent { event, .. } => match event {
                WindowEvent::CloseRequested => {
                    if state.is_quitting {
                        quit_app(&mut state, control_flow);
                    } else if state.tray.is_some() {
                        state.window.set_visible(false);
                    } else {
                        quit_app(&mut state, control_flow);
                    }
                }
                WindowEvent::Moved(_) | WindowEvent::Resized(_) => {
                    save_window_bounds(&state);
                }
                _ => {}
            },
            Event::UserEvent(user_event) => match user_event {
                UserEvent::Music(data) => {
                    handle_music(&mut state, data, &proxy);
                }
                UserEvent::ThumbnailResolved {
                    cache_key,
                    image_url,
                } => {
                    if let Some(updated) = state.music.apply_thumbnail(&cache_key, image_url) {
                        let _ = state.discord_tx.send(DiscordCommand::SetMusic(updated));
                    }
                }
                UserEvent::Tray(event) => match event {
                    TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    }
                    | TrayIconEvent::DoubleClick {
                        button: MouseButton::Left,
                        ..
                    } => {
                        show_main_window(&mut state);
                    }
                    _ => {}
                },
                UserEvent::Menu(event) => {
                    let id: &MenuId = event.id();
                    match id.as_ref() {
                        "open" => show_main_window(&mut state),
                        "show_music" => update_button_setting(&mut state, "show_music"),
                        "show_ad" => update_button_setting(&mut state, "show_ad"),
                        "exit" => handle_exit_request(&mut state, control_flow),
                        _ => {}
                    }
                }
                UserEvent::HotKey => show_main_window(&mut state),
                UserEvent::ThumbarClick(button_id) => {
                    let script = match button_id {
                        #[cfg(windows)]
                        thumbbar::BUTTON_PREV_ID => {
                            "document.querySelector('.previous-button')?.click();"
                        }
                        #[cfg(windows)]
                        thumbbar::BUTTON_PLAY_PAUSE_ID => {
                            "(document.querySelector('#play-pause-button') || document.querySelector('#play-pause-button-mweb') || document.querySelector('.play-pause-button'))?.click();"
                        }
                        #[cfg(windows)]
                        thumbbar::BUTTON_NEXT_ID => {
                            "document.querySelector('.next-button')?.click();"
                        }
                        _ => "",
                    };
                    if !script.is_empty() {
                        if let Err(err) = state.webview.evaluate_script(script) {
                            eprintln!("[thumbar] evaluate_script failed: {err}");
                        }
                    }
                }
                UserEvent::UpdateChecked(Some(info)) => {
                    updates::show_update_dialog(&info);
                }
                UserEvent::UpdateChecked(None) => {}
            },
            _ => {}
        }
    });
}
