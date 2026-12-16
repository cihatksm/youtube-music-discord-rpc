#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod config;
mod discord;
mod i18n;
mod models;
mod music;
mod system;
mod updates;

#[cfg(windows)]
mod thumbbar;

use config::{SharedConfig, load_config, resolve_bounds, save_config};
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
use std::sync::atomic::{AtomicU64, Ordering};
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
const WIDGET_COMPACT_WIDTH: f64 = 286.0;
const WIDGET_COMPACT_HEIGHT: f64 = 54.0;

fn widget_size(compact: bool) -> (f64, f64) {
    if compact {
        (WIDGET_COMPACT_WIDTH, WIDGET_COMPACT_HEIGHT)
    } else {
        (WIDGET_WIDTH, WIDGET_HEIGHT)
    }
}

#[derive(Debug, Clone, serde::Deserialize)]
pub struct EqualizerMessage {
    action: String,
    #[serde(rename = "equalizerEnabled", default)]
    equalizer_enabled: Option<bool>,
    #[serde(rename = "equalizerPreset", default)]
    equalizer_preset: Option<String>,
    #[serde(rename = "equalizerBands", default)]
    equalizer_bands: Option<Vec<f64>>,
    #[serde(rename = "equalizerPreamp", default)]
    equalizer_preamp: Option<f64>,
    #[serde(rename = "volumeBoost", default)]
    volume_boost: Option<f64>,
    #[serde(rename = "monoAudio", default)]
    mono_audio: Option<bool>,
    #[serde(rename = "audioNormalization", default)]
    audio_normalization: Option<bool>,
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
    theme: Option<String>,
    #[serde(rename = "launchAtStartup", default)]
    launch_at_startup: Option<bool>,
    #[serde(rename = "notificationsEnabled", default)]
    notifications_enabled: Option<bool>,
    #[serde(rename = "globalHotkeysEnabled", default)]
    global_hotkeys_enabled: Option<bool>,
    #[serde(rename = "discordEnabled", default)]
    discord_enabled: Option<bool>,
    #[serde(rename = "discordHidePaused", default)]
    discord_hide_paused: Option<bool>,
    #[serde(rename = "discordShowProgress", default)]
    discord_show_progress: Option<bool>,
    #[serde(rename = "discordMusicButtonPaused", default)]
    discord_music_button_paused: Option<bool>,
    #[serde(rename = "widgetCompact", default)]
    widget_compact: Option<bool>,
    #[serde(rename = "widgetOpacity", default)]
    widget_opacity: Option<f64>,
    #[serde(rename = "widgetLocked", default)]
    widget_locked: Option<bool>,
    #[serde(rename = "sleepTimerMinutes", default)]
    sleep_timer_minutes: Option<i64>,
}

pub enum UserEvent {
    Music(MusicData),
    ThumbnailResolved {
        cache_key: String,
        image_url: String,
    },
    Tray(TrayIconEvent),
    Menu(MenuEvent),
    HotKey(u32),
    SleepTimerTick {
        token: u64,
        remaining_secs: u64,
    },
    SleepTimerElapsed {
        token: u64,
    },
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
    Network(String),
    InternetCheckResult {
        manual: bool,
        result: Result<(), updates::ConnectionProblem>,
    },
}

#[derive(Debug, Clone)]
struct UpdateUiState {
    info: updates::UpdateInfo,
    stage: String,
    error: Option<String>,
}

struct TrayState {
    _tray: TrayIcon,
    now_playing_item: MenuItem,
    open_item: MenuItem,
    settings_item: MenuItem,
    equalizer_item: MenuItem,
    prev_item: MenuItem,
    play_pause_item: MenuItem,
    next_item: MenuItem,
    copy_link_item: MenuItem,
    open_song_item: MenuItem,
    shortcuts: Submenu,
    shortcuts_info: MenuItem,
    show_music_item: CheckMenuItem,
    show_ad_item: CheckMenuItem,
    exit_item: MenuItem,
}

struct AppState {
    window: Window,
    webview: WebView,
    network: WebView,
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
    network_problem: Option<updates::ConnectionProblem>,
    network_checking: bool,
    media_hotkeys_registered: bool,
    sleep_counter: Arc<AtomicU64>,
    sleep_active: bool,
    sleep_remaining_secs: u64,
    last_notified_track: Option<String>,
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

    let now_playing_item = MenuItem::with_id(
        "now_playing",
        i18n::tr(lang, "tray_now_playing_none"),
        false,
        None,
    );
    let open_item = MenuItem::with_id("open", i18n::tr(lang, "tray_open"), true, None);
    let settings_item = MenuItem::with_id("settings", i18n::tr(lang, "tray_settings"), true, None);
    let equalizer_item =
        MenuItem::with_id("equalizer", i18n::tr(lang, "tray_equalizer"), true, None);
    let prev_item = MenuItem::with_id("prev", i18n::tr(lang, "tray_prev"), false, None);
    let play_pause_item =
        MenuItem::with_id("play_pause", i18n::tr(lang, "tray_pause"), false, None);
    let next_item = MenuItem::with_id("next", i18n::tr(lang, "tray_next"), false, None);
    let copy_link_item =
        MenuItem::with_id("copy_link", i18n::tr(lang, "tray_copy_link"), false, None);
    let open_song_item =
        MenuItem::with_id("open_song", i18n::tr(lang, "tray_open_song"), false, None);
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
    let separator_d = PredefinedMenuItem::separator();
    let separator_e = PredefinedMenuItem::separator();

    let menu = Menu::with_items(&[
        &now_playing_item,
        &separator_a,
        &open_item,
        &settings_item,
        &equalizer_item,
        &separator_b,
        &prev_item,
        &play_pause_item,
        &next_item,
        &separator_c,
        &copy_link_item,
        &open_song_item,
        &separator_d,
        &shortcuts,
        &show_music_item,
        &show_ad_item,
        &separator_e,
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
        now_playing_item,
        open_item,
        settings_item,
        equalizer_item,
        prev_item,
        play_pause_item,
        next_item,
        copy_link_item,
        open_song_item,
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
    tray.equalizer_item
        .set_text(i18n::tr(lang, "tray_equalizer"));
    tray.prev_item.set_text(i18n::tr(lang, "tray_prev"));
    tray.next_item.set_text(i18n::tr(lang, "tray_next"));
    tray.copy_link_item
        .set_text(i18n::tr(lang, "tray_copy_link"));
    tray.open_song_item
        .set_text(i18n::tr(lang, "tray_open_song"));
    tray.shortcuts.set_text(i18n::tr(lang, "tray_shortcuts"));
    tray.shortcuts_info
        .set_text(i18n::tr(lang, "tray_shortcut_main"));
    tray.show_music_item
        .set_text(i18n::tr(lang, "tray_show_music"));
    tray.show_ad_item.set_text(i18n::tr(lang, "tray_show_ad"));
    tray.exit_item.set_text(i18n::tr(lang, "tray_exit"));
    let _ = tray._tray.set_tooltip(Some(i18n::tr(lang, "tray_tooltip")));
}

fn sync_tray_now_playing(state: &AppState) {
    let Some(tray) = &state.tray else {
        return;
    };
    let cfg = current_config(&state.config);
    let lang = config_language(&cfg);
    let data = state
        .music
        .current
        .as_ref()
        .filter(|data| !data.name.is_empty());
    if let Some(data) = data {
        let artist = if data.artists.is_empty() {
            i18n::tr(lang, "unknown_artist").to_string()
        } else {
            data.artists.clone()
        };
        let track = format!("{} - {}", data.name, artist);
        let prefix = if data.is_paused {
            i18n::tr(lang, "tray_paused_prefix")
        } else {
            i18n::tr(lang, "tray_playing_prefix")
        };
        tray.now_playing_item.set_text(format!("{prefix}: {track}"));
        tray.play_pause_item.set_text(if data.is_paused {
            i18n::tr(lang, "tray_play")
        } else {
            i18n::tr(lang, "tray_pause")
        });
        tray.prev_item.set_enabled(true);
        tray.play_pause_item.set_enabled(true);
        tray.next_item.set_enabled(true);
        tray.copy_link_item.set_enabled(true);
        tray.open_song_item.set_enabled(true);
        let _ = tray
            ._tray
            .set_tooltip(Some(format!("Youtube Music - {track}")));
    } else {
        tray.now_playing_item
            .set_text(i18n::tr(lang, "tray_now_playing_none"));
        tray.play_pause_item.set_text(i18n::tr(lang, "tray_pause"));
        tray.prev_item.set_enabled(false);
        tray.play_pause_item.set_enabled(false);
        tray.next_item.set_enabled(false);
        tray.copy_link_item.set_enabled(false);
        tray.open_song_item.set_enabled(false);
        let _ = tray._tray.set_tooltip(Some(i18n::tr(lang, "tray_tooltip")));
    }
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
        "theme": config.theme,
        "launchAtStartup": config.launch_at_startup,
        "notificationsEnabled": config.notifications_enabled,
        "globalHotkeysEnabled": config.global_hotkeys_enabled,
        "discordEnabled": config.discord_enabled,
        "discordHidePaused": config.discord_hide_paused,
        "discordShowProgress": config.discord_show_progress,
        "discordMusicButtonPaused": config.discord_music_button_paused,
        "widgetCompact": config.widget_compact,
        "widgetOpacity": config.widget_opacity,
        "widgetLocked": config.widget_locked,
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
        "preamp": config.equalizer_preamp,
        "boost": config.volume_boost,
        "mono": config.mono_audio,
        "normalization": config.audio_normalization,
    })
}

fn sync_equalizer_page(state: &AppState) {
    let cfg = current_config(&state.config);
    let payload = serde_json::json!({
        "enabled": cfg.equalizer_enabled,
        "preset": cfg.equalizer_preset,
        "bands": cfg.equalizer_bands,
        "preamp": cfg.equalizer_preamp,
        "boost": cfg.volume_boost,
        "mono": cfg.mono_audio,
        "normalization": cfg.audio_normalization,
        "language": config_language(&cfg),
        "theme": cfg.theme,
    });
    if let Ok(json) = serde_json::to_string(&payload) {
        let script = format!("window.applyEqualizerPage && window.applyEqualizerPage({json});");
        let _ = state.equalizer.evaluate_script(&script);
    }
}

fn sync_theme_to_webviews(state: &AppState) {
    let cfg = current_config(&state.config);
    let theme = serde_json::to_string(&cfg.theme).unwrap_or_else(|_| "\"graphite\"".to_string());
    let script = format!("window.applyTheme && window.applyTheme({theme});");
    for webview in [
        &state.titlebar,
        &state.widget,
        &state.settings,
        &state.equalizer,
        &state.network,
    ] {
        let _ = webview.evaluate_script(&script);
    }
}

fn sync_widget_config(state: &AppState) {
    let cfg = current_config(&state.config);
    let payload = serde_json::json!({
        "compact": cfg.widget_compact,
        "locked": cfg.widget_locked,
        "opacity": cfg.widget_opacity,
        "theme": cfg.theme,
    });
    if let Ok(json) = serde_json::to_string(&payload) {
        let script = format!("window.applyWidgetConfig && window.applyWidgetConfig({json});");
        let _ = state.widget.evaluate_script(&script);
    }
    #[cfg(windows)]
    {
        use tao::platform::windows::WindowExtWindows;
        system::set_window_opacity(state.widget_window.hwnd(), cfg.widget_opacity);
    }
}

fn apply_widget_window_size(state: &AppState, compact: bool) {
    let (width, height) = widget_size(compact);
    state
        .widget_window
        .set_inner_size(tao::dpi::LogicalSize::new(width, height));
}

fn sync_sleep_timer_ui(state: &AppState, active: bool, remaining_secs: u64) {
    let payload = serde_json::json!({
        "active": active,
        "remaining": remaining_secs,
    });
    if let Ok(json) = serde_json::to_string(&payload) {
        let script = format!("window.setSleepTimer && window.setSleepTimer({json});");
        let _ = state.settings.evaluate_script(&script);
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

fn sync_network_overlay(state: &AppState) {
    let payload = serde_json::json!({
        "problem": state
            .network_problem
            .map(|problem| problem.as_str())
            .unwrap_or("offline"),
        "checking": state.network_checking,
    });
    if let Ok(json) = serde_json::to_string(&payload) {
        let script = format!("window.setNetworkState && window.setNetworkState({json});");
        let _ = state.network.evaluate_script(&script);
    }
}

fn sync_network_language(state: &AppState) {
    let cfg = current_config(&state.config);
    let lang = config_language(&cfg);
    let script = format!("window.setLanguage && window.setLanguage(\"{lang}\");");
    let _ = state.network.evaluate_script(&script);
}

fn sync_network_theme(state: &AppState) {
    let cfg = current_config(&state.config);
    let theme = serde_json::to_string(&cfg.theme).unwrap_or_else(|_| "\"graphite\"".to_string());
    let script = format!("window.applyTheme && window.applyTheme({theme});");
    let _ = state.network.evaluate_script(&script);
}

fn show_network_overlay(state: &AppState) {
    let (_, music_rect) = webview_rects(&state.window);
    let _ = state.network.set_bounds(music_rect);
    let _ = state.network.set_visible(true);
    sync_network_overlay(state);
    let _ = state.network.focus();
}

fn hide_network_overlay(state: &AppState) {
    let _ = state.network.set_visible(false);
    if state.settings_open {
        let _ = state.settings.focus();
    } else if state.equalizer_open {
        let _ = state.equalizer.focus();
    } else {
        let _ = state.webview.focus();
    }
}

fn start_internet_check(proxy: &EventLoopProxy<UserEvent>, manual: bool) {
    let check_proxy = proxy.clone();
    thread::spawn(move || {
        let result = updates::check_internet_connection();
        let _ = check_proxy.send_event(UserEvent::InternetCheckResult { manual, result });
    });
}

fn handle_network_action(state: &mut AppState, action: &str, proxy: &EventLoopProxy<UserEvent>) {
    match action {
        "network_ready" => {
            sync_network_language(state);
            sync_network_theme(state);
            sync_network_overlay(state);
        }
        "retry" => {
            if state.network_checking {
                return;
            }
            state.network_checking = true;
            sync_network_overlay(state);
            start_internet_check(proxy, true);
        }
        "dismiss" => {
            if state.network_checking {
                return;
            }
            state.network_problem = None;
            state.network_checking = false;
            sync_network_overlay(state);
            hide_network_overlay(state);
        }
        _ => {}
    }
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
    sync_network_language(state);
    sync_settings_page(state);
    sync_equalizer_page(state);
    sync_tray_now_playing(state);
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
        sync_widget_config(state);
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
            sync_widget_config(state);
        }
        "drag" => {
            let cfg = current_config(&state.config);
            if !cfg.widget_locked {
                let _ = state.widget_window.drag_window();
            }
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
    sync_sleep_timer_ui(state, state.sleep_active, state.sleep_remaining_secs);
    sync_update_overlay(state);
    let _ = state.settings.focus();
}

fn close_settings(state: &mut AppState) {
    if state.update_ui.is_some() {
        return;
    }
    state.settings_open = false;
    let _ = state.settings.set_visible(false);
    if state.network_problem.is_some() {
        let _ = state.network.focus();
    } else {
        let _ = state.webview.focus();
    }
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
    if state.network_problem.is_some() {
        let _ = state.network.focus();
    } else {
        let _ = state.webview.focus();
    }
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
            if let Some(preamp) = message.equalizer_preamp {
                cfg.equalizer_preamp = if preamp.is_finite() {
                    preamp.clamp(-12.0, 12.0)
                } else {
                    0.0
                };
            }
            if let Some(boost) = message.volume_boost {
                cfg.volume_boost = if boost.is_finite() {
                    boost.clamp(1.0, 2.0)
                } else {
                    1.0
                };
            }
            if let Some(mono) = message.mono_audio {
                cfg.mono_audio = mono;
            }
            if let Some(normalization) = message.audio_normalization {
                cfg.audio_normalization = normalization;
            }
            let changed = cfg.equalizer_enabled != old.equalizer_enabled
                || cfg.equalizer_preset != old.equalizer_preset
                || cfg.equalizer_bands != old.equalizer_bands
                || cfg.equalizer_preamp != old.equalizer_preamp
                || cfg.volume_boost != old.volume_boost
                || cfg.mono_audio != old.mono_audio
                || cfg.audio_normalization != old.audio_normalization;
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
            sync_sleep_timer_ui(state, state.sleep_active, state.sleep_remaining_secs);
            sync_update_overlay(state);
        }
        "close_settings" => close_settings(state),
        "settings" => apply_settings_message(state, &message),
        "sleep_timer" => {
            start_sleep_timer(state, message.sleep_timer_minutes.unwrap_or(0), proxy);
        }
        "export_settings" => export_settings(state),
        "import_settings" => import_settings(state),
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

fn set_backup_status(state: &AppState, status: &str) {
    let script = format!("window.setBackupStatus && window.setBackupStatus(\"{status}\");");
    let _ = state.settings.evaluate_script(&script);
}

fn export_settings(state: &AppState) {
    let lang = config_language(&current_config(&state.config));
    let Some(path) = rfd::FileDialog::new()
        .set_title(i18n::tr(lang, "backup_export_title"))
        .set_file_name("ytmusic-discord-rpc-settings.json")
        .add_filter("JSON", &["json"])
        .save_file()
    else {
        return;
    };
    let cfg = current_config(&state.config);
    let result = serde_json::to_string_pretty(&cfg)
        .map_err(|err| err.to_string())
        .and_then(|json| std::fs::write(&path, json).map_err(|err| err.to_string()));
    match result {
        Ok(()) => set_backup_status(state, "exported"),
        Err(err) => {
            eprintln!("[backup] export failed: {err}");
            set_backup_status(state, "error");
        }
    }
}

fn sanitize_config(mut cfg: Config) -> Config {
    cfg.language = i18n::normalize_lang(&cfg.language).to_string();
    cfg.close_action = match cfg.close_action.as_str() {
        "exit" => "exit".to_string(),
        "widget" => "widget".to_string(),
        _ => "tray".to_string(),
    };
    cfg.minimize_action = match cfg.minimize_action.as_str() {
        "tray" => "tray".to_string(),
        "widget" => "widget".to_string(),
        _ => "minimize".to_string(),
    };
    cfg.theme = match cfg.theme.as_str() {
        "obsidian" | "slate" | "ivory" => cfg.theme.clone(),
        _ => "graphite".to_string(),
    };
    cfg.volume_boost = if cfg.volume_boost.is_finite() {
        cfg.volume_boost.clamp(1.0, 2.0)
    } else {
        1.0
    };
    cfg.widget_opacity = if cfg.widget_opacity.is_finite() {
        cfg.widget_opacity.clamp(0.3, 1.0)
    } else {
        1.0
    };
    cfg.equalizer_preamp = if cfg.equalizer_preamp.is_finite() {
        cfg.equalizer_preamp.clamp(-12.0, 12.0)
    } else {
        0.0
    };
    for band in cfg.equalizer_bands.iter_mut() {
        *band = if band.is_finite() {
            band.clamp(-12.0, 12.0)
        } else {
            0.0
        };
    }
    cfg
}

fn import_settings(state: &mut AppState) {
    let lang = config_language(&current_config(&state.config));
    let Some(path) = rfd::FileDialog::new()
        .set_title(i18n::tr(lang, "backup_import_title"))
        .add_filter("JSON", &["json"])
        .pick_file()
    else {
        return;
    };
    let result = std::fs::read_to_string(&path)
        .map_err(|err| err.to_string())
        .and_then(|content| {
            serde_json::from_str::<Config>(&content).map_err(|err| err.to_string())
        });
    match result {
        Ok(cfg) => {
            apply_config_everywhere(state, sanitize_config(cfg));
            set_backup_status(state, "imported");
        }
        Err(err) => {
            eprintln!("[backup] import failed: {err}");
            set_backup_status(state, "error");
        }
    }
}

fn apply_config_everywhere(state: &mut AppState, cfg: Config) {
    save_config(&cfg);
    {
        let mut locked = state.config.lock().unwrap_or_else(|e| e.into_inner());
        *locked = cfg.clone();
    }

    if let Some(tray) = &state.tray {
        tray.show_music_item.set_checked(cfg.show_music_button);
        tray.show_ad_item.set_checked(cfg.show_ad_button);
    }
    system::set_launch_at_startup(cfg.launch_at_startup);
    sync_media_hotkeys(state, cfg.global_hotkeys_enabled);
    apply_language(state, &cfg.language);
    sync_theme_to_webviews(state);
    state
        .widget_window
        .set_always_on_top(cfg.widget_always_on_top);
    apply_widget_window_size(state, cfg.widget_compact);
    sync_widget_config(state);
    set_widget_visible(state, cfg.widget_visible);
    if let Some(bounds) = &cfg.window_bounds {
        if bounds.width >= 720.0 && bounds.height >= 480.0 {
            state
                .window
                .set_inner_size(PhysicalSize::new(bounds.width as u32, bounds.height as u32));
        }
        if let (Some(x), Some(y)) = (bounds.x, bounds.y) {
            state
                .window
                .set_outer_position(PhysicalPosition::new(x as i32, y as i32));
        }
    }
    sync_equalizer_page(state);
    apply_equalizer_to_music(state);
    let _ = state.discord_tx.send(DiscordCommand::Refresh);
    sync_settings_page(state);
    sync_sleep_timer_ui(state, state.sleep_active, state.sleep_remaining_secs);
    sync_tray_now_playing(state);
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
    if let Some(theme) = &message.theme {
        cfg.theme = match theme.as_str() {
            "obsidian" | "slate" | "ivory" => theme.clone(),
            _ => "graphite".to_string(),
        };
    }
    if let Some(value) = message.launch_at_startup {
        cfg.launch_at_startup = value;
    }
    if let Some(value) = message.notifications_enabled {
        cfg.notifications_enabled = value;
    }
    if let Some(value) = message.global_hotkeys_enabled {
        cfg.global_hotkeys_enabled = value;
    }
    if let Some(value) = message.discord_enabled {
        cfg.discord_enabled = value;
    }
    if let Some(value) = message.discord_hide_paused {
        cfg.discord_hide_paused = value;
    }
    if let Some(value) = message.discord_show_progress {
        cfg.discord_show_progress = value;
    }
    if let Some(value) = message.discord_music_button_paused {
        cfg.discord_music_button_paused = value;
    }
    if let Some(value) = message.widget_compact {
        cfg.widget_compact = value;
    }
    if let Some(value) = message.widget_opacity {
        if value.is_finite() {
            cfg.widget_opacity = value.clamp(0.3, 1.0);
        }
    }
    if let Some(value) = message.widget_locked {
        cfg.widget_locked = value;
    }

    let buttons_changed =
        cfg.show_music_button != old.show_music_button || cfg.show_ad_button != old.show_ad_button;
    let discord_changed = cfg.discord_enabled != old.discord_enabled
        || cfg.discord_hide_paused != old.discord_hide_paused
        || cfg.discord_show_progress != old.discord_show_progress
        || cfg.discord_music_button_paused != old.discord_music_button_paused;
    let language_changed = cfg.language != old.language;
    let theme_changed = cfg.theme != old.theme;
    let widget_top_changed = cfg.widget_always_on_top != old.widget_always_on_top;
    let widget_visibility_changed = cfg.widget_visible != old.widget_visible;
    let widget_compact_changed = cfg.widget_compact != old.widget_compact;
    let widget_style_changed = widget_compact_changed
        || cfg.widget_opacity != old.widget_opacity
        || cfg.widget_locked != old.widget_locked;
    let startup_changed = cfg.launch_at_startup != old.launch_at_startup;
    let hotkeys_changed = cfg.global_hotkeys_enabled != old.global_hotkeys_enabled;

    save_config(&cfg);
    {
        let mut locked = state.config.lock().unwrap_or_else(|e| e.into_inner());
        *locked = cfg.clone();
    }

    if let Some(tray) = &state.tray {
        tray.show_music_item.set_checked(cfg.show_music_button);
        tray.show_ad_item.set_checked(cfg.show_ad_button);
    }
    if startup_changed {
        system::set_launch_at_startup(cfg.launch_at_startup);
    }
    if hotkeys_changed {
        sync_media_hotkeys(state, cfg.global_hotkeys_enabled);
    }
    if widget_top_changed {
        state
            .widget_window
            .set_always_on_top(cfg.widget_always_on_top);
    }
    if widget_compact_changed {
        apply_widget_window_size(state, cfg.widget_compact);
    }
    if widget_style_changed {
        sync_widget_config(state);
    }
    if theme_changed {
        sync_theme_to_webviews(state);
    }
    if language_changed {
        apply_language(state, &cfg.language);
        sync_tray_now_playing(state);
    }
    if buttons_changed || discord_changed {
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
    if state.network_problem.is_some() {
        show_network_overlay(state);
    }
    if state.settings_open {
        let _ = state.settings.focus();
    } else if state.equalizer_open {
        let _ = state.equalizer.focus();
    } else if state.network_problem.is_some() {
        let _ = state.network.focus();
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
        let keys = [
            hotkey_show_window(),
            hotkey_play_pause(),
            hotkey_next(),
            hotkey_prev(),
        ];
        let _ = manager.unregister_all(&keys);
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
    let _ = state.network.set_bounds(music_rect);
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
        "songUrl": data.song_url,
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

fn hotkey_show_window() -> HotKey {
    HotKey::new(Some(Modifiers::CONTROL | Modifiers::SHIFT), Code::KeyM)
}

fn hotkey_play_pause() -> HotKey {
    HotKey::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::Space)
}

fn hotkey_next() -> HotKey {
    HotKey::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::ArrowRight)
}

fn hotkey_prev() -> HotKey {
    HotKey::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::ArrowLeft)
}

fn media_hotkeys() -> [HotKey; 3] {
    [hotkey_play_pause(), hotkey_next(), hotkey_prev()]
}

fn sync_media_hotkeys(state: &mut AppState, enabled: bool) {
    if enabled == state.media_hotkeys_registered {
        return;
    }
    let Some(manager) = &state.hotkey_manager else {
        return;
    };
    let keys = media_hotkeys();
    if enabled {
        let mut registered = 0;
        for key in &keys {
            match manager.register(*key) {
                Ok(()) => registered += 1,
                Err(err) => eprintln!("[hotkey] failed to register media shortcut: {err}"),
            }
        }
        state.media_hotkeys_registered = registered == keys.len();
        if !state.media_hotkeys_registered {
            let _ = manager.unregister_all(&keys);
        }
    } else {
        let _ = manager.unregister_all(&keys);
        state.media_hotkeys_registered = false;
    }
}

fn start_sleep_timer(state: &mut AppState, minutes: i64, proxy: &EventLoopProxy<UserEvent>) {
    let token = state.sleep_counter.fetch_add(1, Ordering::SeqCst) + 1;
    if minutes <= 0 || minutes > 24 * 60 {
        state.sleep_active = false;
        state.sleep_remaining_secs = 0;
        sync_sleep_timer_ui(state, false, 0);
        return;
    }
    let total_secs = (minutes * 60) as u64;
    state.sleep_active = true;
    state.sleep_remaining_secs = total_secs;
    sync_sleep_timer_ui(state, true, total_secs);

    let counter = state.sleep_counter.clone();
    let sleep_proxy = proxy.clone();
    thread::spawn(move || {
        let mut remaining = total_secs;
        loop {
            if counter.load(Ordering::SeqCst) != token {
                break;
            }
            let _ = sleep_proxy.send_event(UserEvent::SleepTimerTick {
                token,
                remaining_secs: remaining,
            });
            if remaining == 0 {
                break;
            }
            thread::sleep(std::time::Duration::from_secs(1));
            remaining = remaining.saturating_sub(1);
        }
        if counter.load(Ordering::SeqCst) == token {
            let _ = sleep_proxy.send_event(UserEvent::SleepTimerElapsed { token });
        }
    });
}

fn current_song_url(state: &AppState) -> String {
    state
        .music
        .current
        .as_ref()
        .map(|data| {
            if data.song_url.is_empty() {
                MUSIC_URL.to_string()
            } else {
                data.song_url.clone()
            }
        })
        .unwrap_or_else(|| MUSIC_URL.to_string())
}

fn copy_song_link(state: &AppState) {
    let url = current_song_url(state);
    let result = arboard::Clipboard::new().and_then(|mut clipboard| clipboard.set_text(url));
    if let Err(err) = result {
        eprintln!("[clipboard] failed to copy link: {err}");
    }
}

fn open_song_url(state: &AppState) {
    let url = current_song_url(state);
    if let Err(err) = open::that(url) {
        eprintln!("[open] failed to open song url: {err}");
    }
}

fn maybe_notify_track(state: &mut AppState, data: &MusicData) {
    let cfg = current_config(&state.config);
    if !cfg.notifications_enabled || data.name.is_empty() || data.is_paused {
        return;
    }
    let key = format!("{}|{}", data.name, data.artists);
    if state.last_notified_track.as_deref() == Some(key.as_str()) {
        return;
    }
    state.last_notified_track = Some(key);
    let title = data.name.clone();
    let artist = data.artists.clone();
    let image_url = data.image_url.clone();
    thread::spawn(move || {
        if let Err(err) = system::show_track_notification(&title, &artist, &image_url) {
            eprintln!("[notify] failed to show notification: {err}");
        }
    });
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
    maybe_notify_track(state, &outcome.data);
    sync_tray_now_playing(state);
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
            sync_theme_to_webviews(state);
            let active = state.widget_visible;
            let script = format!("window.setWidgetActive && window.setWidgetActive({active});");
            let _ = state.titlebar.evaluate_script(&script);
        }
        "copy_link" => copy_song_link(state),
        "open_song" => open_song_url(state),
        "home" => {
            if state.settings_open {
                close_settings(state);
            }
            if state.equalizer_open {
                close_equalizer(state);
            }
            let _ = state
                .webview
                .evaluate_script("window.location.href = 'https://music.youtube.com/';");
            if state.network_problem.is_some() {
                let _ = state.network.focus();
            } else {
                let _ = state.webview.focus();
            }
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
    let Some(_instance_guard) = system::acquire_single_instance() else {
        let warning_cfg = current_config(&load_config());
        let lang = config_language(&warning_cfg);
        system::show_warning_dialog("Youtube Music", i18n::tr(lang, "single_instance_message"));
        return;
    };

    let is_dev = is_dev_mode();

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
        move |event: GlobalHotKeyEvent| {
            let _ = proxy.send_event(UserEvent::HotKey(event.id));
        }
    }));

    // Register the global shortcut (Ctrl+Shift+M) to show the main window.
    let hotkey_manager = GlobalHotKeyManager::new().ok();
    if let Some(manager) = &hotkey_manager {
        if let Err(err) = manager.register(hotkey_show_window()) {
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
    let startup_minimized = std::env::args().any(|arg| arg == "--minimized");
    let bounds = resolve_bounds(
        &startup_cfg,
        monitor_size.width as f64,
        monitor_size.height as f64,
    );
    let widget_visible_initial = startup_cfg.widget_visible;
    let widget_always_on_top = startup_cfg.widget_always_on_top;
    let (widget_width, widget_height) = widget_size(startup_cfg.widget_compact);
    let widget_position = startup_cfg.widget_position.clone().unwrap_or_else(|| {
        let width = (widget_width * monitor_scale).round() as i32;
        let height = (widget_height * monitor_scale).round() as i32;
        WidgetPosition {
            x: (monitor_pos.x + monitor_size.width as i32 - width - 24) as f64,
            y: (monitor_pos.y + monitor_size.height as i32 - height - 72) as f64,
        }
    });

    let media_hotkeys_registered_initial = if startup_cfg.global_hotkeys_enabled {
        if let Some(manager) = &hotkey_manager {
            let keys = media_hotkeys();
            let mut registered = 0;
            for key in &keys {
                if manager.register(*key).is_ok() {
                    registered += 1;
                }
            }
            let all_registered = registered == keys.len();
            if !all_registered {
                let _ = manager.unregister_all(&keys);
            }
            all_registered
        } else {
            false
        }
    } else {
        false
    };

    system::set_launch_at_startup(startup_cfg.launch_at_startup);
    system::ensure_aumid_registered();
    system::start_audio_session_branding();

    let mut window_builder = WindowBuilder::new()
        .with_title("Youtube Music")
        .with_decorations(false)
        .with_visible(!startup_minimized)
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

    let mut initial_eq_payload = equalizer_audio_payload(&startup_cfg);
    let session_token = format!(
        "{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0)
    );
    if let Some(map) = initial_eq_payload.as_object_mut() {
        map.insert("session".to_string(), serde_json::json!(session_token));
    }
    let initial_eq_json = serde_json::to_string(&initial_eq_payload).unwrap_or_else(|_| {
        r#"{"enabled":false,"preset":"flat","bands":[0,0,0,0,0,0,0,0,0,0],"preamp":0,"boost":1,"mono":false,"normalization":false,"session":"fallback"}"#.to_string()
    });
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

    let network_proxy = event_loop.create_proxy();
    let (_, network_rect) = webview_rects(&window);
    let network = wry::WebViewBuilder::new()
        .with_bounds(network_rect)
        .with_html(include_str!("network.html"))
        .with_visible(false)
        .with_ipc_handler(move |request| {
            if let Ok(value) = serde_json::from_str::<serde_json::Value>(request.body()) {
                if let Some(action) = value.get("action").and_then(|v| v.as_str()) {
                    let _ = network_proxy.send_event(UserEvent::Network(action.to_string()));
                }
            }
        })
        .build_as_child(&window)
        .expect("failed to create network webview");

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
        .with_title("Youtube Music Widget")
        .with_decorations(false)
        .with_resizable(false)
        .with_always_on_top(widget_always_on_top)
        .with_inner_size(tao::dpi::LogicalSize::new(widget_width, widget_height))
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

    #[cfg(windows)]
    {
        use tao::platform::windows::WindowExtWindows;
        system::set_window_opacity(widget_window.hwnd(), startup_cfg.widget_opacity);
    }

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

    // Test internet connectivity and check for updates in the background
    // so startup is never blocked.
    start_internet_check(&proxy, false);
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
        network,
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
        network_problem: None,
        network_checking: false,
        media_hotkeys_registered: media_hotkeys_registered_initial,
        sleep_counter: Arc::new(AtomicU64::new(0)),
        sleep_active: false,
        sleep_remaining_secs: 0,
        last_notified_track: None,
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
                        "equalizer" => {
                            show_main_window(&mut state);
                            open_equalizer(&mut state);
                        }
                        "prev" => evaluate_music_control(&state.webview, "previous"),
                        "play_pause" => evaluate_music_control(&state.webview, "play-pause"),
                        "next" => evaluate_music_control(&state.webview, "next"),
                        "copy_link" => copy_song_link(&state),
                        "open_song" => open_song_url(&state),
                        "show_music" => update_button_setting(&mut state, "show_music"),
                        "show_ad" => update_button_setting(&mut state, "show_ad"),
                        "exit" => handle_exit_request(&mut state, control_flow),
                        _ => {}
                    }
                }
                UserEvent::HotKey(id) => {
                    if id == hotkey_show_window().id() {
                        show_main_window(&mut state);
                    } else if state.media_hotkeys_registered {
                        if id == hotkey_play_pause().id() {
                            evaluate_music_control(&state.webview, "play-pause");
                        } else if id == hotkey_next().id() {
                            evaluate_music_control(&state.webview, "next");
                        } else if id == hotkey_prev().id() {
                            evaluate_music_control(&state.webview, "previous");
                        }
                    }
                }
                UserEvent::SleepTimerTick {
                    token,
                    remaining_secs,
                } => {
                    if state.sleep_active && state.sleep_counter.load(Ordering::SeqCst) == token {
                        state.sleep_remaining_secs = remaining_secs;
                        sync_sleep_timer_ui(&state, true, remaining_secs);
                    }
                }
                UserEvent::SleepTimerElapsed { token } => {
                    if state.sleep_active && state.sleep_counter.load(Ordering::SeqCst) == token {
                        let playing = state
                            .music
                            .current
                            .as_ref()
                            .map(|data| !data.is_paused && !data.name.is_empty())
                            .unwrap_or(false);
                        if playing {
                            evaluate_music_control(&state.webview, "play-pause");
                        }
                        state.sleep_counter.fetch_add(1, Ordering::SeqCst);
                        state.sleep_active = false;
                        state.sleep_remaining_secs = 0;
                        sync_sleep_timer_ui(&state, false, 0);
                    }
                }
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
                UserEvent::Network(action) => {
                    handle_network_action(&mut state, &action, &proxy);
                }
                UserEvent::InternetCheckResult { manual, result } => match result {
                    Ok(()) => {
                        state.network_checking = false;
                        if manual {
                            state.network_problem = None;
                            sync_network_overlay(&state);
                            hide_network_overlay(&state);
                            let _ = state.webview.evaluate_script(
                                "window.location.href = 'https://music.youtube.com/';",
                            );
                        }
                    }
                    Err(problem) => {
                        state.network_checking = false;
                        state.network_problem = Some(problem);
                        sync_network_overlay(&state);
                        if manual || state.window.is_visible() {
                            show_network_overlay(&state);
                        }
                    }
                },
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
