use crate::models::{Config, WindowBounds};
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

pub const APP_ID: &str = "com.cihatksm.youtube-music-discord-rpc";

pub type SharedConfig = Arc<Mutex<Config>>;

fn config_dir() -> PathBuf {
    if cfg!(target_os = "windows") {
        if let Ok(appdata) = std::env::var("APPDATA") {
            return PathBuf::from(appdata).join(APP_ID);
        }
    } else if cfg!(target_os = "macos") {
        if let Ok(home) = std::env::var("HOME") {
            return PathBuf::from(home)
                .join("Library")
                .join("Application Support")
                .join(APP_ID);
        }
    } else {
        if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
            return PathBuf::from(xdg).join(APP_ID);
        }
        if let Ok(home) = std::env::var("HOME") {
            return PathBuf::from(home).join(".config").join(APP_ID);
        }
    }
    PathBuf::from(".").join(APP_ID)
}

pub fn config_path() -> PathBuf {
    config_dir().join("config.json")
}

pub fn load_config() -> SharedConfig {
    let path = config_path();
    let config = fs::read_to_string(&path)
        .ok()
        .and_then(|content| serde_json::from_str::<Config>(&content).ok())
        .unwrap_or_default();
    Arc::new(Mutex::new(config))
}

pub fn save_config(config: &Config) {
    let path = config_path();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(config) {
        let _ = fs::write(path, json);
    }
}

pub fn default_bounds(screen_width: f64, screen_height: f64) -> WindowBounds {
    let (width, height) = if screen_height <= 720.0 {
        (screen_width, screen_height)
    } else if screen_height <= 1080.0 {
        (
            (screen_width / 3.0 * 2.0).floor(),
            (screen_height / 3.0 * 2.0).floor(),
        )
    } else {
        ((screen_width / 2.0).floor(), (screen_height / 2.0).floor())
    };
    WindowBounds {
        width,
        height,
        x: None,
        y: None,
    }
}

pub fn resolve_bounds(config: &Config, screen_width: f64, screen_height: f64) -> WindowBounds {
    config
        .window_bounds
        .clone()
        .filter(|b| b.width >= 200.0 && b.height >= 200.0)
        .unwrap_or_else(|| default_bounds(screen_width, screen_height))
}
