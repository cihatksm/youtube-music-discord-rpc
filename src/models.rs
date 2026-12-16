use serde::{Deserialize, Deserializer, Serialize};
use std::fmt;

fn de_f64<'de, D>(deserializer: D) -> Result<f64, D::Error>
where
    D: Deserializer<'de>,
{
    struct NumVisitor;

    impl<'de> serde::de::Visitor<'de> for NumVisitor {
        type Value = f64;

        fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
            f.write_str("a number or numeric string")
        }

        fn visit_f64<E>(self, v: f64) -> Result<Self::Value, E> {
            Ok(v)
        }

        fn visit_i64<E>(self, v: i64) -> Result<Self::Value, E> {
            Ok(v as f64)
        }

        fn visit_u64<E>(self, v: u64) -> Result<Self::Value, E> {
            Ok(v as f64)
        }

        fn visit_str<E>(self, v: &str) -> Result<Self::Value, E>
        where
            E: serde::de::Error,
        {
            v.trim().parse::<f64>().or_else(|_| Ok(0.0))
        }

        fn visit_bool<E>(self, v: bool) -> Result<Self::Value, E> {
            Ok(if v { 1.0 } else { 0.0 })
        }

        fn visit_none<E>(self) -> Result<Self::Value, E> {
            Ok(0.0)
        }

        fn visit_unit<E>(self) -> Result<Self::Value, E> {
            Ok(0.0)
        }
    }

    deserializer.deserialize_any(NumVisitor)
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Times {
    #[serde(rename = "musicMin", default, deserialize_with = "de_f64")]
    pub music_min: f64,
    #[serde(rename = "musicMax", default, deserialize_with = "de_f64")]
    pub music_max: f64,
    #[serde(rename = "musicNow", default, deserialize_with = "de_f64")]
    pub music_now: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct MusicData {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub artists: String,
    #[serde(rename = "imageUrl", default)]
    pub image_url: String,
    #[serde(rename = "songUrl", default)]
    pub song_url: String,
    #[serde(rename = "shuffleOn", default)]
    pub shuffle_on: bool,
    #[serde(rename = "repeatMode", default)]
    pub repeat_mode: String,
    #[serde(rename = "isPlaying", default)]
    pub is_playing: Option<bool>,
    #[serde(default)]
    pub times: Times,
    #[serde(skip)]
    pub is_paused: bool,
}

impl MusicData {
    pub fn track_key(&self) -> String {
        format!("{}-{}", self.name, self.artists)
    }

    pub fn normalize(value: &str) -> String {
        value.trim().to_lowercase()
    }

    pub fn same_track(&self, other: &MusicData) -> bool {
        Self::normalize(&self.name) == Self::normalize(&other.name)
            && Self::normalize(&self.artists) == Self::normalize(&other.artists)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct WindowBounds {
    pub width: f64,
    pub height: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub x: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub y: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct WidgetPosition {
    pub x: f64,
    pub y: f64,
}

fn default_language() -> String {
    "en".to_string()
}

fn default_close_action() -> String {
    "tray".to_string()
}

fn default_minimize_action() -> String {
    "minimize".to_string()
}

fn default_true() -> bool {
    true
}

fn default_equalizer_preset() -> String {
    "flat".to_string()
}

fn default_equalizer_bands() -> [f64; 10] {
    [0.0; 10]
}

fn default_theme() -> String {
    "graphite".to_string()
}

fn default_widget_opacity() -> f64 {
    1.0
}

fn default_volume_boost() -> f64 {
    1.0
}

fn deserialize_equalizer_bands<'de, D>(deserializer: D) -> Result<[f64; 10], D::Error>
where
    D: Deserializer<'de>,
{
    let raw = Vec::<f64>::deserialize(deserializer)?;
    let clamp = |value: f64| {
        if value.is_finite() {
            value.clamp(-12.0, 12.0)
        } else {
            0.0
        }
    };
    let mut bands = [0.0; 10];
    if raw.len() == 5 {
        let old: Vec<f64> = raw.into_iter().map(clamp).collect();
        bands = [
            old[0],
            old[0],
            (old[0] + old[1]) / 2.0,
            old[1],
            (old[1] + old[2]) / 2.0,
            old[2],
            (old[2] + old[3]) / 2.0,
            old[3],
            (old[3] + old[4]) / 2.0,
            old[4],
        ];
    } else {
        for (index, band) in bands.iter_mut().enumerate() {
            *band = clamp(raw.get(index).copied().unwrap_or(0.0));
        }
    }
    Ok(bands)
}

fn deserialize_equalizer_preamp<'de, D>(deserializer: D) -> Result<f64, D::Error>
where
    D: Deserializer<'de>,
{
    let value = f64::deserialize(deserializer)?;
    Ok(if value.is_finite() {
        value.clamp(-12.0, 12.0)
    } else {
        0.0
    })
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    #[serde(rename = "showAdButton")]
    pub show_ad_button: bool,
    #[serde(rename = "showMusicButton")]
    pub show_music_button: bool,
    #[serde(rename = "windowBounds")]
    pub window_bounds: Option<WindowBounds>,
    #[serde(rename = "language", default = "default_language")]
    pub language: String,
    #[serde(rename = "closeAction", default = "default_close_action")]
    pub close_action: String,
    #[serde(rename = "minimizeAction", default = "default_minimize_action")]
    pub minimize_action: String,
    #[serde(rename = "widgetVisible", default)]
    pub widget_visible: bool,
    #[serde(rename = "widgetAlwaysOnTop", default = "default_true")]
    pub widget_always_on_top: bool,
    #[serde(rename = "widgetPosition", default)]
    pub widget_position: Option<WidgetPosition>,
    #[serde(rename = "equalizerEnabled", default)]
    pub equalizer_enabled: bool,
    #[serde(rename = "equalizerPreset", default = "default_equalizer_preset")]
    pub equalizer_preset: String,
    #[serde(
        rename = "equalizerBands",
        default = "default_equalizer_bands",
        deserialize_with = "deserialize_equalizer_bands"
    )]
    pub equalizer_bands: [f64; 10],
    #[serde(
        rename = "equalizerPreamp",
        default,
        deserialize_with = "deserialize_equalizer_preamp"
    )]
    pub equalizer_preamp: f64,
    #[serde(rename = "theme", default = "default_theme")]
    pub theme: String,
    #[serde(rename = "launchAtStartup", default)]
    pub launch_at_startup: bool,
    #[serde(rename = "notificationsEnabled", default = "default_true")]
    pub notifications_enabled: bool,
    #[serde(rename = "globalHotkeysEnabled", default)]
    pub global_hotkeys_enabled: bool,
    #[serde(rename = "volumeBoost", default = "default_volume_boost")]
    pub volume_boost: f64,
    #[serde(rename = "monoAudio", default)]
    pub mono_audio: bool,
    #[serde(rename = "audioNormalization", default)]
    pub audio_normalization: bool,
    #[serde(rename = "discordEnabled", default = "default_true")]
    pub discord_enabled: bool,
    #[serde(rename = "discordHidePaused", default)]
    pub discord_hide_paused: bool,
    #[serde(rename = "discordShowProgress", default = "default_true")]
    pub discord_show_progress: bool,
    #[serde(rename = "discordMusicButtonPaused", default)]
    pub discord_music_button_paused: bool,
    #[serde(rename = "widgetCompact", default)]
    pub widget_compact: bool,
    #[serde(rename = "widgetOpacity", default = "default_widget_opacity")]
    pub widget_opacity: f64,
    #[serde(rename = "widgetLocked", default)]
    pub widget_locked: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            show_ad_button: true,
            show_music_button: true,
            window_bounds: None,
            language: default_language(),
            close_action: default_close_action(),
            minimize_action: default_minimize_action(),
            widget_visible: false,
            widget_always_on_top: true,
            widget_position: None,
            equalizer_enabled: false,
            equalizer_preset: default_equalizer_preset(),
            equalizer_bands: default_equalizer_bands(),
            equalizer_preamp: 0.0,
            theme: default_theme(),
            launch_at_startup: false,
            notifications_enabled: true,
            global_hotkeys_enabled: false,
            volume_boost: 1.0,
            mono_audio: false,
            audio_normalization: false,
            discord_enabled: true,
            discord_hide_paused: false,
            discord_show_progress: true,
            discord_music_button_paused: false,
            widget_compact: false,
            widget_opacity: 1.0,
            widget_locked: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_old_file_gets_defaults_for_new_fields() {
        let cfg: Config =
            serde_json::from_str(r#"{ "showAdButton": false, "showMusicButton": true }"#).unwrap();
        assert!(!cfg.show_ad_button);
        assert!(cfg.show_music_button);
        assert_eq!(cfg.language, "en");
        assert_eq!(cfg.close_action, "tray");
        assert_eq!(cfg.minimize_action, "minimize");
        assert!(!cfg.widget_visible);
        assert!(cfg.widget_always_on_top);
        assert!(cfg.widget_position.is_none());
        assert!(!cfg.equalizer_enabled);
        assert_eq!(cfg.equalizer_preset, "flat");
        assert_eq!(cfg.equalizer_bands, [0.0; 10]);
        assert_eq!(cfg.equalizer_preamp, 0.0);
        assert_eq!(cfg.theme, "graphite");
        assert!(!cfg.launch_at_startup);
        assert!(cfg.notifications_enabled);
        assert!(!cfg.global_hotkeys_enabled);
        assert_eq!(cfg.volume_boost, 1.0);
        assert!(!cfg.mono_audio);
        assert!(!cfg.audio_normalization);
        assert!(cfg.discord_enabled);
        assert!(!cfg.discord_hide_paused);
        assert!(cfg.discord_show_progress);
        assert!(!cfg.discord_music_button_paused);
        assert!(!cfg.widget_compact);
        assert_eq!(cfg.widget_opacity, 1.0);
        assert!(!cfg.widget_locked);
    }

    #[test]
    fn config_migrates_five_band_equalizer_to_ten_bands() {
        let cfg: Config = serde_json::from_str(
            r#"{ "equalizerBands": [2, 1, 0, -1, -2], "equalizerPreamp": 3 }"#,
        )
        .unwrap();
        assert_eq!(
            cfg.equalizer_bands,
            [2.0, 2.0, 1.5, 1.0, 0.5, 0.0, -0.5, -1.0, -1.5, -2.0]
        );
        assert_eq!(cfg.equalizer_preamp, 3.0);
    }

    #[test]
    fn config_backup_roundtrip_preserves_fields() {
        let cfg = Config {
            language: "tr".to_string(),
            theme: "ivory".to_string(),
            volume_boost: 1.75,
            mono_audio: true,
            audio_normalization: true,
            equalizer_enabled: true,
            equalizer_preamp: -3.0,
            equalizer_bands: [-1.0, 0.0, 1.0, 2.0, 3.0, 4.0, 3.0, 2.0, 1.0, 0.0],
            ..Config::default()
        };
        let json = serde_json::to_string(&cfg).unwrap();
        let restored: Config = serde_json::from_str(&json).unwrap();
        assert_eq!(restored.language, "tr");
        assert_eq!(restored.theme, "ivory");
        assert_eq!(restored.volume_boost, 1.75);
        assert!(restored.mono_audio);
        assert!(restored.audio_normalization);
        assert!(restored.equalizer_enabled);
        assert_eq!(restored.equalizer_preamp, -3.0);
        assert_eq!(restored.equalizer_bands[9], 0.0);
    }

    #[test]
    fn config_serializes_settings_fields() {
        let cfg = Config {
            language: "tr".to_string(),
            close_action: "widget".to_string(),
            minimize_action: "widget".to_string(),
            widget_visible: true,
            widget_always_on_top: false,
            widget_position: Some(WidgetPosition { x: 10.0, y: 20.0 }),
            equalizer_enabled: true,
            equalizer_preset: "bass".to_string(),
            equalizer_bands: [6.0, 5.0, 4.0, 3.0, 2.0, 0.0, -1.0, -1.0, -2.0, -2.0],
            equalizer_preamp: 2.0,
            theme: "obsidian".to_string(),
            launch_at_startup: true,
            notifications_enabled: false,
            global_hotkeys_enabled: true,
            volume_boost: 1.5,
            mono_audio: true,
            audio_normalization: true,
            discord_enabled: false,
            discord_hide_paused: true,
            discord_show_progress: false,
            discord_music_button_paused: true,
            widget_compact: true,
            widget_opacity: 0.75,
            widget_locked: true,
            ..Config::default()
        };
        let value = serde_json::to_value(&cfg).unwrap();
        assert_eq!(value["language"], "tr");
        assert_eq!(value["closeAction"], "widget");
        assert_eq!(value["minimizeAction"], "widget");
        assert_eq!(value["widgetVisible"], true);
        assert_eq!(value["widgetAlwaysOnTop"], false);
        assert_eq!(value["widgetPosition"]["x"], 10.0);
        assert_eq!(value["equalizerEnabled"], true);
        assert_eq!(value["equalizerPreset"], "bass");
        assert_eq!(value["equalizerBands"][0], 6.0);
        assert_eq!(value["equalizerBands"][9], -2.0);
        assert_eq!(value["equalizerPreamp"], 2.0);
        assert_eq!(value["theme"], "obsidian");
        assert_eq!(value["launchAtStartup"], true);
        assert_eq!(value["notificationsEnabled"], false);
        assert_eq!(value["globalHotkeysEnabled"], true);
        assert_eq!(value["volumeBoost"], 1.5);
        assert_eq!(value["monoAudio"], true);
        assert_eq!(value["audioNormalization"], true);
        assert_eq!(value["discordEnabled"], false);
        assert_eq!(value["discordHidePaused"], true);
        assert_eq!(value["discordShowProgress"], false);
        assert_eq!(value["discordMusicButtonPaused"], true);
        assert_eq!(value["widgetCompact"], true);
        assert_eq!(value["widgetOpacity"], 0.75);
        assert_eq!(value["widgetLocked"], true);
    }
}
