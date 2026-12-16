#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod config;
mod discord;
mod i18n;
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
use models::{Config, MusicData, WidgetPosition, WindowBounds};
use muda::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
use music::MusicState;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::Sender;
use std::thread;
use tao::dpi::{PhysicalPosition, PhysicalSize};
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
use tao::window::{Window, WindowBuilder, WindowId};
use tray_icon::menu::MenuId;
use tray_icon::{MouseButton, MouseButtonState, TrayIcon, TrayIconEvent};
use wry::{Rect, WebView};

const MUSIC_URL: &str = "https://music.youtube.com";
const TITLEBAR_HEIGHT: f64 = 44.0;
const WIDGET_WIDTH: f64 = 360.0;
const WIDGET_HEIGHT: f64 = 74.0;

#[derive(Debug, Clone, serde::Deserialize)]
pub struct EqualizerMessage {
    action: String,
    #[serde(rename = "equalizerEnabled", default)]
    equalizer_enabled: Option<bool>,
    #[serde(rename = "equalizerPreset", default)]
    equalizer_preset: Option<String>,
    #[serde(rename = "equalizerBands", default)]
    equalizer_bands: Option<Vec<f64>>,
}

#[derive(Debug, Clone, serde::Deserialize)]
pub struct SettingsMessage {
    action: String,
    #[serde(default)]
    language: Option<String>,
    #[serde(rename = "closeAction", default)]
    close_action: Option<String>,
    #[serde(rename = "minimizeAction", default)]
    minimize_action: Option<String>,
    #[serde(rename = "showMusicButton", default)]
    show_music_button: Option<bool>,
    #[serde(rename = "showAdButton", default)]
    show_ad_button: Option<bool>,
    #[serde(rename = "widgetVisible", default)]
    widget_visible: Option<bool>,
    #[serde(rename = "widgetAlwaysOnTop", default)]
    widget_always_on_top: Option<bool>,
}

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
    Titlebar(String),
    Widget(String),
    Settings(SettingsMessage),
    Equalizer(EqualizerMessage),
    UpdateCheckResult {
        manual: bool,
        result: Result<Option<updates::UpdateInfo>, String>,
    },
    UpdateDownloaded(PathBuf),
    UpdateDownloadFailed(String),
}

#[derive(Debug, Clone)]
struct UpdateUiState {
    info: updates::UpdateInfo,
    stage: String,
    error: Option<String>,
}

struct TrayState {
    _tray: TrayIcon,
    open_item: MenuItem,
    settings_item: MenuItem,
    shortcuts: Submenu,
    shortcuts_info: MenuItem,
    show_music_item: CheckMenuItem,
    show_ad_item: CheckMenuItem,
    exit_item: MenuItem,
}

struct AppState {
    window: Window,
    webview: WebView,
    titlebar: WebView,
    settings: WebView,
    equalizer: WebView,
    widget_window: Window,
    widget: WebView,
    widget_window_id: WindowId,
    widget_visible: bool,
    config: SharedConfig,
    discord_tx: Sender<DiscordCommand>,
    music: MusicState,
    tray: Option<TrayState>,
    hotkey_manager: Option<GlobalHotKeyManager>,
    last_thumbar_playing: Option<bool>,
    last_maximized: bool,
    #[cfg(windows)]
    thumbar: Option<thumbbar::ThumbarController>,
    settings_open: bool,
    equalizer_open: bool,
    is_quitting: bool,
    update_ui: Option<UpdateUiState>,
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
    let lang = i18n::normalize_lang(&cfg.language);
    let icon = load_tray_icon()?;

    let open_item = MenuItem::with_id("open", i18n::tr(lang, "tray_open"), true, None);
    let settings_item = MenuItem::with_id("settings", i18n::tr(lang, "tray_settings"), true, None);
    let shortcuts_info = MenuItem::with_id(
        "shortcut_info",
        i18n::tr(lang, "tray_shortcut_main"),
        false,
        None,
    );
    let shortcuts =
        Submenu::with_items(i18n::tr(lang, "tray_shortcuts"), true, &[&shortcuts_info]).ok()?;
    let show_music_item = CheckMenuItem::with_id(
        "show_music",
        i18n::tr(lang, "tray_show_music"),
        true,
        cfg.show_music_button,
        None,
    );
    let show_ad_item = CheckMenuItem::with_id(
        "show_ad",
        i18n::tr(lang, "tray_show_ad"),
        true,
        cfg.show_ad_button,
        None,
    );
    let exit_item = MenuItem::with_id("exit", i18n::tr(lang, "tray_exit"), true, None);
    let separator_a = PredefinedMenuItem::separator();
    let separator_b = PredefinedMenuItem::separator();
    let separator_c = PredefinedMenuItem::separator();

    let menu = Menu::with_items(&[
        &open_item,
        &settings_item,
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
        .with_tooltip(i18n::tr(lang, "tray_tooltip"))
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
        open_item,
        settings_item,
        shortcuts,
        shortcuts_info,
        show_music_item,
        show_ad_item,
        exit_item,
    })
}

fn apply_tray_language(tray: &TrayState, lang: &str) {
    tray.open_item.set_text(i18n::tr(lang, "tray_open"));
    tray.settings_item.set_text(i18n::tr(lang, "tray_settings"));
    tray.shortcuts.set_text(i18n::tr(lang, "tray_shortcuts"));
    tray.shortcuts_info
        .set_text(i18n::tr(lang, "tray_shortcut_main"));
    tray.show_music_item
        .set_text(i18n::tr(lang, "tray_show_music"));
    tray.show_ad_item.set_text(i18n::tr(lang, "tray_show_ad"));
    tray.exit_item.set_text(i18n::tr(lang, "tray_exit"));
    let _ = tray._tray.set_tooltip(Some(i18n::tr(lang, "tray_tooltip")));
}

fn config_language(config: &Config) -> &'static str {
    i18n::normalize_lang(&config.language)
}

fn settings_payload(config: &Config) -> serde_json::Value {
    serde_json::json!({
        "language": config_language(config),
        "closeAction": match config.close_action.as_str() {
            "exit" => "exit",
            "widget" => "widget",
            _ => "tray",
        },
        "minimizeAction": match config.minimize_action.as_str() {
            "tray" => "tray",
            "widget" => "widget",
            _ => "minimize",
        },
        "showMusicButton": config.show_music_button,
        "showAdButton": config.show_ad_button,
        "widgetVisible": config.widget_visible,
        "widgetAlwaysOnTop": config.widget_always_on_top,
        "version": env!("CARGO_PKG_VERSION"),
    })
}

fn sync_settings_page(state: &AppState) {
    let cfg = current_config(&state.config);
    let payload = settings_payload(&cfg);
    if let Ok(json) = serde_json::to_string(&payload) {
        let script = format!("window.applySettings && window.applySettings({json});");
        let _ = state.settings.evaluate_script(&script);
    }
}

fn equalizer_audio_payload(config: &Config) -> serde_json::Value {
    serde_json::json!({
        "enabled": config.equalizer_enabled,
        "preset": config.equalizer_preset,
        "bands": config.equalizer_bands,
    })
}

fn sync_equalizer_page(state: &AppState) {
    let cfg = current_config(&state.config);
    let payload = serde_json::json!({
        "enabled": cfg.equalizer_enabled,
        "preset": cfg.equalizer_preset,
        "bands": cfg.equalizer_bands,
        "language": config_language(&cfg),
    });
    if let Ok(json) = serde_json::to_string(&payload) {
        let script = format!("window.applyEqualizerPage && window.applyEqualizerPage({json});");
        let _ = state.equalizer.evaluate_script(&script);
    }
}

fn apply_equalizer_to_music(state: &AppState) {
    let cfg = current_config(&state.config);
    let payload = equalizer_audio_payload(&cfg);
    if let Ok(json) = serde_json::to_string(&payload) {
        let script = format!("window.applyEqualizer && window.applyEqualizer({json});");
        let _ = state.webview.evaluate_script(&script);
    }
}

fn sync_titlebar_equalizer(state: &AppState) {
    let active = state.equalizer_open;
    let script = format!("window.setEqualizerActive && window.setEqualizerActive({active});");
    let _ = state.titlebar.evaluate_script(&script);
}

fn sync_update_overlay(state: &AppState) {
    let Some(ui) = &state.update_ui else {
        return;
    };
    let payload = serde_json::json!({
        "currentVersion": env!("CARGO_PKG_VERSION"),
        "newVersion": ui.info.new_version,
        "stage": ui.stage,
        "error": ui.error,
    });
    if let Ok(json) = serde_json::to_string(&payload) {
        let script = format!("window.showUpdateOverlay && window.showUpdateOverlay({json});");
        let _ = state.settings.evaluate_script(&script);
    }
}

fn start_update_download(
    state: &mut AppState,
    info: updates::UpdateInfo,
    proxy: &EventLoopProxy<UserEvent>,
) {
    state.update_ui = Some(UpdateUiState {
        info: info.clone(),
        stage: "downloading".to_string(),
        error: None,
    });
    show_main_window(state);
    open_settings(state);
    sync_update_overlay(state);

    let update_proxy = proxy.clone();
    thread::spawn(move || match updates::download_update(&info) {
        Ok(path) => {
            let _ = update_proxy.send_event(UserEvent::UpdateDownloaded(path));
        }
        Err(err) => {
            let _ = update_proxy.send_event(UserEvent::UpdateDownloadFailed(err));
        }
    });
}

fn sync_titlebar_language(state: &AppState) {
    let cfg = current_config(&state.config);
    let lang = config_language(&cfg);
    let script = format!("window.setLanguage && window.setLanguage(\"{lang}\");");
    let _ = state.titlebar.evaluate_script(&script);
}

fn sync_widget_language(state: &AppState) {
    let cfg = current_config(&state.config);
    let lang = config_language(&cfg);
    let script = format!("window.setLanguage && window.setLanguage(\"{lang}\");");
    let _ = state.widget.evaluate_script(&script);
}

fn apply_language(state: &mut AppState, lang: &str) {
    let lang = i18n::normalize_lang(lang);
    if let Some(tray) = &state.tray {
        apply_tray_language(tray, lang);
    }
    let script = format!("window.setLanguage && window.setLanguage(\"{lang}\");");
    let _ = state.titlebar.evaluate_script(&script);
    let widget_script = format!("window.setLanguage && window.setLanguage(\"{lang}\");");
    let _ = state.widget.evaluate_script(&widget_script);
    sync_settings_page(state);
    sync_equalizer_page(state);
}

fn set_widget_visible(state: &mut AppState, visible: bool) {
    let cfg = current_config(&state.config);
    state.widget_visible = visible;
    if visible {
        state
            .widget_window
            .set_always_on_top(cfg.widget_always_on_top);
        if let Some(data) = state.music.current.clone() {
            update_widget_now_playing(&state.widget, &data);
        }
        let lang = config_language(&cfg);
        let script = format!("window.setLanguage && window.setLanguage(\"{lang}\");");
        let _ = state.widget.evaluate_script(&script);
        state.widget_window.set_visible(true);
    } else {
        state.widget_window.set_visible(false);
    }

    let snapshot = {
        let mut cfg = state.config.lock().unwrap_or_else(|e| e.into_inner());
        cfg.widget_visible = visible;
        cfg.clone()
    };
    save_config(&snapshot);
    sync_settings_page(state);
    let script = format!("window.setWidgetActive && window.setWidgetActive({visible});");
    let _ = state.titlebar.evaluate_script(&script);
}

fn save_widget_position(state: &AppState) {
    let Ok(position) = state.widget_window.outer_position() else {
        return;
    };
    let snapshot = {
        let mut cfg = state.config.lock().unwrap_or_else(|e| e.into_inner());
        cfg.widget_position = Some(WidgetPosition {
            x: position.x as f64,
            y: position.y as f64,
        });
        cfg.clone()
    };
    save_config(&snapshot);
}

fn update_widget_bounds(state: &AppState) {
    let size = state.widget_window.inner_size();
    let rect = Rect {
        position: wry::dpi::PhysicalPosition::new(0, 0).into(),
        size: wry::dpi::PhysicalSize::new(size.width.max(1), size.height.max(1)).into(),
    };
    let _ = state.widget.set_bounds(rect);
}

fn handle_widget_action(state: &mut AppState, action: &str) {
    match action {
        "ui_ready" => {
            if let Some(data) = state.music.current.clone() {
                update_widget_now_playing(&state.widget, &data);
            }
            sync_widget_language(state);
        }
        "drag" => {
            let _ = state.widget_window.drag_window();
        }
        "close" => set_widget_visible(state, false),
        "open_main" => {
            set_widget_visible(state, false);
            show_main_window(state);
        }
        "prev" => evaluate_music_control(&state.webview, "previous"),
        "play_pause" => evaluate_music_control(&state.webview, "play-pause"),
        "next" => evaluate_music_control(&state.webview, "next"),
        _ => {}
    }
}

fn open_settings(state: &mut AppState) {
    let (_, settings_rect) = webview_rects(&state.window);
    if state.equalizer_open {
        state.equalizer_open = false;
        let _ = state.equalizer.set_visible(false);
        sync_titlebar_equalizer(state);
    }
    state.settings_open = true;
    let _ = state.settings.set_bounds(settings_rect);
    let _ = state.settings.set_visible(true);
    sync_settings_page(state);
    sync_update_overlay(state);
    let _ = state.settings.focus();
}

fn close_settings(state: &mut AppState) {
    if state.update_ui.is_some() {
        return;
    }
    state.settings_open = false;
    let _ = state.settings.set_visible(false);
    let _ = state.webview.focus();
}

fn open_equalizer(state: &mut AppState) {
    if state.update_ui.is_some() {
        show_main_window(state);
        sync_update_overlay(state);
        return;
    }
    if state.settings_open {
        state.settings_open = false;
        let _ = state.settings.set_visible(false);
    }
    let (_, equalizer_rect) = webview_rects(&state.window);
    state.equalizer_open = true;
    let _ = state.equalizer.set_bounds(equalizer_rect);
    let _ = state.equalizer.set_visible(true);
    sync_equalizer_page(state);
    let _ = state.equalizer.focus();
    sync_titlebar_equalizer(state);
}

fn close_equalizer(state: &mut AppState) {
    state.equalizer_open = false;
    let _ = state.equalizer.set_visible(false);
    let _ = state.webview.focus();
    sync_titlebar_equalizer(state);
}

fn handle_equalizer_message(state: &mut AppState, message: EqualizerMessage) {
    match message.action.as_str() {
        "equalizer_ready" => sync_equalizer_page(state),
        "close_equalizer" => close_equalizer(state),
        "equalizer" => {
            let old = current_config(&state.config);
            let mut cfg = old.clone();
            if let Some(enabled) = message.equalizer_enabled {
                cfg.equalizer_enabled = enabled;
            }
            if let Some(preset) = &message.equalizer_preset {
                let cleaned: String = preset
                    .trim()
                    .chars()
                    .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'))
                    .take(32)
                    .collect();
                cfg.equalizer_preset = if cleaned.is_empty() {
                    "flat".to_string()
                } else {
                    cleaned
                };
            }
            if let Some(bands) = &message.equalizer_bands {
                for (index, band) in cfg.equalizer_bands.iter_mut().enumerate() {
                    let value = bands.get(index).copied().unwrap_or(0.0);
                    *band = if value.is_finite() {
                        value.clamp(-12.0, 12.0)
                    } else {
                        0.0
                    };
                }
            }
            let changed = cfg.equalizer_enabled != old.equalizer_enabled
                || cfg.equalizer_preset != old.equalizer_preset
                || cfg.equalizer_bands != old.equalizer_bands;
            if !changed {
                return;
            }
            save_config(&cfg);
            {
                let mut locked = state.config.lock().unwrap_or_else(|e| e.into_inner());
                *locked = cfg;
            }
            sync_equalizer_page(state);
            apply_equalizer_to_music(state);
        }
        _ => {}
    }
}

fn handle_settings_message(
    state: &mut AppState,
    message: SettingsMessage,
    proxy: &EventLoopProxy<UserEvent>,
) {
    match message.action.as_str() {
        "settings_ready" => {
            sync_settings_page(state);
            sync_update_overlay(state);
        }
        "close_settings" => close_settings(state),
        "settings" => apply_settings_message(state, &message),
        "check_updates" => {
            if state.update_ui.is_some() {
                sync_update_overlay(state);
                return;
            }
            let check_proxy = proxy.clone();
            thread::spawn(move || {
                let result = updates::check_for_update();
                let _ = check_proxy.send_event(UserEvent::UpdateCheckResult {
                    manual: true,
                    result,
                });
            });
        }
        "retry_update" => {
            if let Some(info) = state.update_ui.as_ref().map(|ui| ui.info.clone()) {
                start_update_download(state, info, proxy);
            }
        }
        _ => {}
    }
}

fn set_settings_update_status(state: &AppState, status: &str) {
    let script = format!("window.setUpdateStatus && window.setUpdateStatus(\"{status}\");");
    let _ = state.settings.evaluate_script(&script);
}

fn apply_settings_message(state: &mut AppState, message: &SettingsMessage) {
    let old = current_config(&state.config);
    let mut cfg = old.clone();
    if let Some(lang) = &message.language {
        cfg.language = i18n::normalize_lang(lang).to_string();
    }
    if let Some(close) = &message.close_action {
        cfg.close_action = match close.as_str() {
            "exit" => "exit".to_string(),
            "widget" => "widget".to_string(),
            _ => "tray".to_string(),
        };
    }
    if let Some(minimize) = &message.minimize_action {
        cfg.minimize_action = match minimize.as_str() {
            "tray" => "tray".to_string(),
            "widget" => "widget".to_string(),
            _ => "minimize".to_string(),
        };
    }
    if let Some(value) = message.show_music_button {
        cfg.show_music_button = value;
    }
    if let Some(value) = message.show_ad_button {
        cfg.show_ad_button = value;
    }
    if let Some(value) = message.widget_visible {
        cfg.widget_visible = value;
    }
    if let Some(value) = message.widget_always_on_top {
        cfg.widget_always_on_top = value;
    }

    let buttons_changed =
        cfg.show_music_button != old.show_music_button || cfg.show_ad_button != old.show_ad_button;
    let language_changed = cfg.language != old.language;
    let widget_top_changed = cfg.widget_always_on_top != old.widget_always_on_top;
    let widget_visibility_changed = cfg.widget_visible != old.widget_visible;

    save_config(&cfg);
    {
        let mut locked = state.config.lock().unwrap_or_else(|e| e.into_inner());
        *locked = cfg.clone();
    }

    if let Some(tray) = &state.tray {
        tray.show_music_item.set_checked(cfg.show_music_button);
        tray.show_ad_item.set_checked(cfg.show_ad_button);
    }
    if widget_top_changed {
        state
            .widget_window
            .set_always_on_top(cfg.widget_always_on_top);
    }
    if language_changed {
        apply_language(state, &cfg.language);
    }
    if buttons_changed {
        let _ = state.discord_tx.send(DiscordCommand::Refresh);
    }
    if widget_visibility_changed {
        set_widget_visible(state, cfg.widget_visible);
    }
}

fn show_main_window(state: &mut AppState) {
    state.window.set_visible(true);
    state.window.set_minimized(false);
    state.window.set_focus();
    if state.update_ui.is_some() && !state.settings_open {
        open_settings(state);
    }
    if state.settings_open {
        let _ = state.settings.focus();
    } else if state.equalizer_open {
        let _ = state.equalizer.focus();
    } else {
        let _ = state.webview.focus();
    }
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
    if state.update_ui.is_some() {
        show_main_window(state);
        sync_update_overlay(state);
        return;
    }
    let cfg = current_config(&state.config);
    let lang = config_language(&cfg);
    let playing = state
        .music
        .current
        .as_ref()
        .filter(|data| !data.is_paused && !data.name.is_empty())
        .map(|data| {
            let artist = if data.artists.is_empty() {
                i18n::tr(lang, "unknown_artist")
            } else {
                data.artists.as_str()
            };
            format!("{} - {}", data.name, artist)
        });

    if let Some(playing) = playing {
        let result = rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Warning)
            .set_title(i18n::tr(lang, "dialog_playing_title"))
            .set_description(format!(
                "{}\n\n{}: {playing}",
                i18n::tr(lang, "dialog_playing_message"),
                i18n::tr(lang, "dialog_playing_prefix")
            ))
            .set_buttons(rfd::MessageButtons::YesNo)
            .show();
        if !matches!(result, rfd::MessageDialogResult::Yes) {
            return;
        }
    }
    quit_app(state, control_flow);
}

fn handle_close_action(state: &mut AppState, control_flow: &mut ControlFlow) {
    if state.update_ui.is_some() {
        show_main_window(state);
        sync_update_overlay(state);
        return;
    }
    if state.is_quitting {
        quit_app(state, control_flow);
        return;
    }
    let cfg = current_config(&state.config);
    match cfg.close_action.as_str() {
        "exit" => handle_exit_request(state, control_flow),
        "widget" => {
            state.window.set_visible(false);
            set_widget_visible(state, true);
        }
        _ => {
            if state.tray.is_some() {
                state.window.set_visible(false);
            } else {
                handle_exit_request(state, control_flow);
            }
        }
    }
}

fn handle_minimize_action(state: &mut AppState) {
    if state.update_ui.is_some() {
        show_main_window(state);
        return;
    }
    let cfg = current_config(&state.config);
    match cfg.minimize_action.as_str() {
        "tray" if state.tray.is_some() => state.window.set_visible(false),
        "widget" => {
            state.window.set_visible(false);
            set_widget_visible(state, true);
        }
        _ => state.window.set_minimized(true),
    }
}

fn titlebar_height(scale_factor: f64) -> u32 {
    (TITLEBAR_HEIGHT * scale_factor).round().max(28.0) as u32
}

fn webview_rects(window: &Window) -> (Rect, Rect) {
    let bar_height = titlebar_height(window.scale_factor());
    let size = window.inner_size();
    let width = size.width.max(1);
    let music_height = size.height.saturating_sub(bar_height).max(1);
    let bar_rect = Rect {
        position: wry::dpi::PhysicalPosition::new(0, 0).into(),
        size: wry::dpi::PhysicalSize::new(width, bar_height).into(),
    };
    let music_rect = Rect {
        position: wry::dpi::PhysicalPosition::new(0, bar_height as i32).into(),
        size: wry::dpi::PhysicalSize::new(width, music_height).into(),
    };
    (bar_rect, music_rect)
}

fn update_webview_bounds(state: &AppState) {
    let (bar_rect, music_rect) = webview_rects(&state.window);
    let (_, settings_rect) = webview_rects(&state.window);
    let _ = state.titlebar.set_bounds(bar_rect);
    let _ = state.webview.set_bounds(music_rect);
    let _ = state.settings.set_bounds(settings_rect);
    let _ = state.equalizer.set_bounds(settings_rect);
}

fn update_titlebar_maximized(state: &mut AppState) {
    let maximized = state.window.is_maximized();
    if maximized != state.last_maximized {
        state.last_maximized = maximized;
        let script = format!("window.setMaximized && window.setMaximized({maximized});");
        let _ = state.titlebar.evaluate_script(&script);
    }
}

fn now_playing_json(data: &MusicData) -> Option<String> {
    let payload = serde_json::json!({
        "name": data.name,
        "artists": data.artists,
        "imageUrl": data.image_url,
        "isPaused": data.is_paused,
        "musicNow": data.times.music_now,
        "musicMax": data.times.music_max,
    });
    serde_json::to_string(&payload).ok()
}

fn update_titlebar_now_playing(titlebar: &WebView, data: &MusicData) {
    if let Some(json) = now_playing_json(data) {
        let script = format!("window.updateNowPlaying && window.updateNowPlaying({json});");
        let _ = titlebar.evaluate_script(&script);
    }
}

fn update_widget_now_playing(widget: &WebView, data: &MusicData) {
    if let Some(json) = now_playing_json(data) {
        let script = format!("window.updateNowPlaying && window.updateNowPlaying({json});");
        let _ = widget.evaluate_script(&script);
    }
}

fn evaluate_music_control(webview: &WebView, action: &str) {
    let script = match action {
        "previous" => {
            "(document.querySelector('.previous-button button') || document.querySelector('.previous-button'))?.click();"
        }
        "play-pause" => {
            "(document.querySelector('#play-pause-button button') || document.querySelector('#play-pause-button') || document.querySelector('#play-pause-button-mweb button') || document.querySelector('#play-pause-button-mweb') || document.querySelector('.play-pause-button button') || document.querySelector('.play-pause-button'))?.click();"
        }
        "next" => {
            "(document.querySelector('.next-button button') || document.querySelector('.next-button'))?.click();"
        }
        _ => return,
    };
    if let Err(err) = webview.evaluate_script(script) {
        eprintln!("[music] evaluate_script failed: {err}");
    }
}

fn save_window_bounds(state: &AppState) {
    if state.window.is_maximized() {
        return;
    }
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

    update_titlebar_now_playing(&state.titlebar, &outcome.data);
    update_widget_now_playing(&state.widget, &outcome.data);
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

fn handle_titlebar_action(state: &mut AppState, action: &str, control_flow: &mut ControlFlow) {
    match action {
        "drag" => {
            let _ = state.window.drag_window();
        }
        "minimize" => handle_minimize_action(state),
        "maximize" => {
            let maximized = state.window.is_maximized();
            state.window.set_maximized(!maximized);
            update_titlebar_maximized(state);
        }
        "close" => handle_close_action(state, control_flow),
        "settings" => {
            if state.settings_open {
                close_settings(state);
            } else {
                open_settings(state);
            }
        }
        "equalizer" => {
            if state.equalizer_open {
                close_equalizer(state);
            } else {
                open_equalizer(state);
            }
        }
        "widget_toggle" => {
            let visible = state.widget_visible;
            set_widget_visible(state, !visible);
        }
        "ui_ready" => {
            if let Some(data) = state.music.current.clone() {
                update_titlebar_now_playing(&state.titlebar, &data);
            }
            sync_titlebar_language(state);
            sync_titlebar_equalizer(state);
            let active = state.widget_visible;
            let script = format!("window.setWidgetActive && window.setWidgetActive({active});");
            let _ = state.titlebar.evaluate_script(&script);
        }
        "prev" => evaluate_music_control(&state.webview, "previous"),
        "play_pause" => evaluate_music_control(&state.webview, "play-pause"),
        "next" => evaluate_music_control(&state.webview, "next"),
        _ => {}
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
    sync_settings_page(state);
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

    let primary_monitor = event_loop.primary_monitor();
    let monitor_pos = primary_monitor
        .as_ref()
        .map(|monitor| monitor.position())
        .unwrap_or(PhysicalPosition::new(0, 0));
    let monitor_size = primary_monitor
        .as_ref()
        .map(|monitor| monitor.size())
        .unwrap_or(PhysicalSize::new(1920, 1080));
    let monitor_scale = primary_monitor
        .as_ref()
        .map(|monitor| monitor.scale_factor())
        .unwrap_or(1.0);
    let startup_cfg = current_config(&config);
    let bounds = resolve_bounds(
        &startup_cfg,
        monitor_size.width as f64,
        monitor_size.height as f64,
    );
    let widget_visible_initial = startup_cfg.widget_visible;
    let widget_always_on_top = startup_cfg.widget_always_on_top;
    let widget_position = startup_cfg.widget_position.clone().unwrap_or_else(|| {
        let width = (WIDGET_WIDTH * monitor_scale).round() as i32;
        let height = (WIDGET_HEIGHT * monitor_scale).round() as i32;
        WidgetPosition {
            x: (monitor_pos.x + monitor_size.width as i32 - width - 24) as f64,
            y: (monitor_pos.y + monitor_size.height as i32 - height - 72) as f64,
        }
    });

    let mut window_builder = WindowBuilder::new()
        .with_title("YouTube Music")
        .with_decorations(false)
        .with_inner_size(PhysicalSize::new(
            bounds.width.max(720.0) as u32,
            bounds.height.max(480.0) as u32,
        ))
        .with_min_inner_size(PhysicalSize::new(720, 480))
        .with_window_icon(load_window_icon());

    #[cfg(windows)]
    {
        use tao::platform::windows::WindowBuilderExtWindows;
        window_builder = window_builder.with_undecorated_shadow(true);
    }

    if let (Some(x), Some(y)) = (bounds.x, bounds.y) {
        window_builder = window_builder.with_position(PhysicalPosition::new(x as i32, y as i32));
    }

    let window = window_builder
        .build(&event_loop)
        .expect("failed to create main window");

    let (bar_rect, music_rect) = webview_rects(&window);
    let last_maximized = window.is_maximized();

    let initial_eq_json = serde_json::to_string(&equalizer_audio_payload(&startup_cfg))
        .unwrap_or_else(|_| r#"{"enabled":false,"preset":"flat","bands":[0,0,0,0,0]}"#.to_string());
    let initial_eq_b64 = {
        use base64::Engine as _;
        base64::engine::general_purpose::STANDARD.encode(initial_eq_json.as_bytes())
    };
    let inject_script =
        include_str!("inject.js").replace("{{EQUALIZER_INITIAL_B64}}", &initial_eq_b64);

    let ipc_proxy = event_loop.create_proxy();
    let webview = wry::WebViewBuilder::new()
        .with_bounds(music_rect)
        .with_url(MUSIC_URL)
        .with_initialization_script(inject_script.as_str())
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
        .build_as_child(&window)
        .expect("failed to create webview");

    let settings_proxy = event_loop.create_proxy();
    let (_, settings_rect) = webview_rects(&window);
    let settings = wry::WebViewBuilder::new()
        .with_bounds(settings_rect)
        .with_html(include_str!("settings.html"))
        .with_visible(false)
        .with_ipc_handler(move |request| {
            match serde_json::from_str::<SettingsMessage>(request.body()) {
                Ok(message) => {
                    let _ = settings_proxy.send_event(UserEvent::Settings(message));
                }
                Err(err) => {
                    eprintln!("[settings] failed to parse IPC payload: {err}");
                }
            }
        })
        .build_as_child(&window)
        .expect("failed to create settings webview");

    let equalizer_proxy = event_loop.create_proxy();
    let (_, equalizer_rect) = webview_rects(&window);
    let equalizer = wry::WebViewBuilder::new()
        .with_bounds(equalizer_rect)
        .with_html(include_str!("equalizer.html"))
        .with_visible(false)
        .with_ipc_handler(move |request| {
            match serde_json::from_str::<EqualizerMessage>(request.body()) {
                Ok(message) => {
                    let _ = equalizer_proxy.send_event(UserEvent::Equalizer(message));
                }
                Err(err) => {
                    eprintln!("[equalizer] failed to parse IPC payload: {err}");
                }
            }
        })
        .build_as_child(&window)
        .expect("failed to create equalizer webview");

    let titlebar_proxy = event_loop.create_proxy();
    let logo_base64 = {
        use base64::Engine as _;
        base64::engine::general_purpose::STANDARD.encode(include_bytes!("../assets/icon.png"))
    };
    let titlebar_html = include_str!("titlebar.html")
        .replace("{{VERSION}}", env!("CARGO_PKG_VERSION"))
        .replace(
            "{{LOGO_DATA_URI}}",
            &format!("data:image/png;base64,{logo_base64}"),
        );
    let titlebar = wry::WebViewBuilder::new()
        .with_bounds(bar_rect)
        .with_html(titlebar_html)
        .with_ipc_handler(move |request| {
            if let Ok(value) = serde_json::from_str::<serde_json::Value>(request.body()) {
                if let Some(action) = value.get("action").and_then(|v| v.as_str()) {
                    let _ = titlebar_proxy.send_event(UserEvent::Titlebar(action.to_string()));
                }
            }
        })
        .build_as_child(&window)
        .expect("failed to create titlebar webview");

    let mut widget_builder = WindowBuilder::new()
        .with_title("YouTube Music Widget")
        .with_decorations(false)
        .with_resizable(false)
        .with_always_on_top(widget_always_on_top)
        .with_inner_size(tao::dpi::LogicalSize::new(WIDGET_WIDTH, WIDGET_HEIGHT))
        .with_position(PhysicalPosition::new(
            widget_position.x as i32,
            widget_position.y as i32,
        ))
        .with_visible(widget_visible_initial)
        .with_window_icon(load_window_icon());

    #[cfg(windows)]
    {
        use tao::platform::windows::WindowBuilderExtWindows;
        widget_builder = widget_builder
            .with_skip_taskbar(true)
            .with_undecorated_shadow(true);
    }

    let widget_window = widget_builder
        .build(&event_loop)
        .expect("failed to create widget window");

    let widget_proxy = event_loop.create_proxy();
    let widget_html = include_str!("widget.html").replace(
        "{{LOGO_DATA_URI}}",
        &format!("data:image/png;base64,{logo_base64}"),
    );
    let widget_size = widget_window.inner_size();
    let widget_rect = Rect {
        position: wry::dpi::PhysicalPosition::new(0, 0).into(),
        size: wry::dpi::PhysicalSize::new(widget_size.width.max(1), widget_size.height.max(1))
            .into(),
    };
    let widget = wry::WebViewBuilder::new()
        .with_bounds(widget_rect)
        .with_html(widget_html)
        .with_ipc_handler(move |request| {
            if let Ok(value) = serde_json::from_str::<serde_json::Value>(request.body()) {
                if let Some(action) = value.get("action").and_then(|v| v.as_str()) {
                    let _ = widget_proxy.send_event(UserEvent::Widget(action.to_string()));
                }
            }
        })
        .build_as_child(&widget_window)
        .expect("failed to create widget webview");

    let _ = webview.focus();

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
            let result = updates::check_for_update();
            let _ = update_proxy.send_event(UserEvent::UpdateCheckResult {
                manual: false,
                result,
            });
        });
    }

    let widget_window_id = widget_window.id();

    let mut state = AppState {
        window,
        webview,
        titlebar,
        settings,
        equalizer,
        widget_window,
        widget,
        widget_window_id,
        widget_visible: widget_visible_initial,
        config,
        discord_tx,
        music: MusicState::new(),
        tray,
        hotkey_manager,
        last_thumbar_playing: None,
        last_maximized,
        #[cfg(windows)]
        thumbar,
        settings_open: false,
        equalizer_open: false,
        is_quitting: false,
        update_ui: None,
    };

    event_loop.run(move |event, _target, control_flow| {
        *control_flow = ControlFlow::Wait;

        match event {
            Event::WindowEvent {
                window_id, event, ..
            } => {
                if window_id == state.widget_window_id {
                    match event {
                        WindowEvent::CloseRequested => set_widget_visible(&mut state, false),
                        WindowEvent::Moved(_) => save_widget_position(&state),
                        WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                            update_widget_bounds(&state);
                        }
                        _ => {}
                    }
                } else {
                    match event {
                        WindowEvent::CloseRequested => {
                            handle_close_action(&mut state, control_flow);
                        }
                        WindowEvent::Moved(_) => {
                            save_window_bounds(&state);
                        }
                        WindowEvent::Resized(_) => {
                            save_window_bounds(&state);
                            update_webview_bounds(&state);
                            update_titlebar_maximized(&mut state);
                        }
                        WindowEvent::ScaleFactorChanged { .. } => {
                            update_webview_bounds(&state);
                        }
                        _ => {}
                    }
                }
            }
            Event::UserEvent(user_event) => match user_event {
                UserEvent::Music(data) => {
                    handle_music(&mut state, data, &proxy);
                }
                UserEvent::ThumbnailResolved {
                    cache_key,
                    image_url,
                } => {
                    if let Some(updated) = state.music.apply_thumbnail(&cache_key, image_url) {
                        update_titlebar_now_playing(&state.titlebar, &updated);
                        update_widget_now_playing(&state.widget, &updated);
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
                        "settings" => {
                            show_main_window(&mut state);
                            open_settings(&mut state);
                        }
                        "show_music" => update_button_setting(&mut state, "show_music"),
                        "show_ad" => update_button_setting(&mut state, "show_ad"),
                        "exit" => handle_exit_request(&mut state, control_flow),
                        _ => {}
                    }
                }
                UserEvent::HotKey => show_main_window(&mut state),
                UserEvent::ThumbarClick(button_id) => {
                    #[cfg(windows)]
                    {
                        let action = match button_id {
                            thumbbar::BUTTON_PREV_ID => "previous",
                            thumbbar::BUTTON_PLAY_PAUSE_ID => "play-pause",
                            thumbbar::BUTTON_NEXT_ID => "next",
                            _ => "",
                        };
                        if !action.is_empty() {
                            evaluate_music_control(&state.webview, action);
                        }
                    }
                    #[cfg(not(windows))]
                    let _ = button_id;
                }
                UserEvent::Titlebar(action) => {
                    handle_titlebar_action(&mut state, &action, control_flow);
                }
                UserEvent::Widget(action) => {
                    handle_widget_action(&mut state, &action);
                }
                UserEvent::Settings(message) => {
                    handle_settings_message(&mut state, message, &proxy);
                }
                UserEvent::Equalizer(message) => {
                    handle_equalizer_message(&mut state, message);
                }
                UserEvent::UpdateCheckResult { manual, result } => match result {
                    Ok(Some(info)) => {
                        start_update_download(&mut state, info, &proxy);
                    }
                    Ok(None) => {
                        if manual {
                            set_settings_update_status(&state, "latest");
                        }
                    }
                    Err(_) => {
                        if manual {
                            set_settings_update_status(&state, "error");
                        }
                    }
                },
                UserEvent::UpdateDownloaded(path) => {
                    if let Some(ui) = state.update_ui.as_mut() {
                        ui.stage = "installing".to_string();
                        ui.error = None;
                    }
                    sync_update_overlay(&state);
                    match updates::launch_installer(&path) {
                        Ok(()) => quit_app(&mut state, control_flow),
                        Err(err) => {
                            if let Some(ui) = state.update_ui.as_mut() {
                                ui.stage = "error".to_string();
                                ui.error = Some(err);
                            }
                            sync_update_overlay(&state);
                        }
                    }
                }
                UserEvent::UpdateDownloadFailed(err) => {
                    if let Some(ui) = state.update_ui.as_mut() {
                        ui.stage = "error".to_string();
                        ui.error = Some(err);
                    }
                    sync_update_overlay(&state);
                }
            },
            _ => {}
        }
    });
}
