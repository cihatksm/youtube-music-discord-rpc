use crate::config::SharedConfig;
use crate::models::MusicData;
use serde_json::{Value, json};
use std::io::{Read, Write};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub const DISCORD_CLIENT_ID_DEV: &str = "758385144947671083";
pub const DISCORD_CLIENT_ID_PROD: &str = "1380509208176365789";
const MUSIC_URL: &str = "https://music.youtube.com";
const AD_URL: &str = "https://cihatksm.com";
const SMALL_IMAGE_REPEAT_ONE: &str =
    "https://cdn.jsdelivr.net/gh/twitter/twemoji@14.0.2/assets/72x72/1f502.png";
const SMALL_IMAGE_REPEAT_ALL: &str =
    "https://cdn.jsdelivr.net/gh/twitter/twemoji@14.0.2/assets/72x72/1f501.png";
const SMALL_IMAGE_SHUFFLE: &str =
    "https://cdn.jsdelivr.net/gh/twitter/twemoji@14.0.2/assets/72x72/1f500.png";
const SMALL_IMAGE_PAUSED: &str =
    "https://cdn.jsdelivr.net/gh/twitter/twemoji@14.0.2/assets/72x72/23f8.png";

#[derive(Debug)]
pub enum DiscordCommand {
    SetMusic(MusicData),
    Refresh,
    Shutdown,
}

#[cfg(windows)]
mod transport {
    use std::fs::{File, OpenOptions};
    use std::io;

    pub type Stream = File;

    pub fn connect(index: u32) -> io::Result<Stream> {
        let path = format!(r"\\.\pipe\discord-ipc-{index}");
        OpenOptions::new().read(true).write(true).open(path)
    }
}

#[cfg(unix)]
mod transport {
    use std::io;
    use std::os::unix::net::UnixStream;

    pub type Stream = UnixStream;

    pub fn connect(index: u32) -> io::Result<Stream> {
        let base = std::env::var("XDG_RUNTIME_DIR")
            .or_else(|_| std::env::var("TMPDIR"))
            .unwrap_or_else(|_| "/tmp".to_string());
        UnixStream::connect(format!("{base}/discord-ipc-{index}"))
    }
}

#[cfg(not(any(windows, unix)))]
mod transport {
    use std::io;

    pub struct Stream;

    pub fn connect(_index: u32) -> io::Result<Stream> {
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "unsupported platform",
        ))
    }
}

fn write_frame(stream: &mut transport::Stream, opcode: u32, payload: &[u8]) -> std::io::Result<()> {
    let mut header = [0u8; 8];
    header[0..4].copy_from_slice(&opcode.to_le_bytes());
    header[4..8].copy_from_slice(&(payload.len() as u32).to_le_bytes());
    stream.write_all(&header)?;
    stream.write_all(payload)?;
    stream.flush()
}

fn read_frame(stream: &mut transport::Stream) -> std::io::Result<(u32, Vec<u8>)> {
    let mut header = [0u8; 8];
    stream.read_exact(&mut header)?;
    let opcode = u32::from_le_bytes([header[0], header[1], header[2], header[3]]);
    let len = u32::from_le_bytes([header[4], header[5], header[6], header[7]]) as usize;
    if len > 16 * 1024 * 1024 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "Discord IPC frame too large",
        ));
    }
    let mut body = vec![0u8; len];
    stream.read_exact(&mut body)?;
    Ok((opcode, body))
}

struct DiscordIpc {
    writer: std::sync::Mutex<transport::Stream>,
    connected: AtomicBool,
    nonce: AtomicU64,
}

impl DiscordIpc {
    fn connect(client_id: &str) -> Result<Self, String> {
        let mut last_err = String::from("Discord IPC pipe not found");
        for index in 0..10 {
            match transport::connect(index) {
                Ok(mut stream) => {
                    let handshake = json!({ "v": 1, "client_id": client_id }).to_string();
                    if let Err(err) = write_frame(&mut stream, 0, handshake.as_bytes()) {
                        last_err = err.to_string();
                        continue;
                    }

                    // Wait for the READY event from Discord.
                    let mut ready = false;
                    for _ in 0..5 {
                        match read_frame(&mut stream) {
                            Ok((_opcode, body)) => {
                                if let Ok(value) = serde_json::from_slice::<Value>(&body) {
                                    if value.get("evt").and_then(|v| v.as_str()) == Some("READY") {
                                        ready = true;
                                        break;
                                    }
                                }
                            }
                            Err(err) => {
                                last_err = err.to_string();
                                break;
                            }
                        }
                    }
                    if !ready {
                        continue;
                    }

                    return Ok(Self {
                        writer: std::sync::Mutex::new(stream),
                        connected: AtomicBool::new(true),
                        nonce: AtomicU64::new(1),
                    });
                }
                Err(err) => {
                    last_err = err.to_string();
                }
            }
        }
        Err(last_err)
    }

    fn is_connected(&self) -> bool {
        self.connected.load(Ordering::SeqCst)
    }

    fn mark_disconnected(&self) {
        self.connected.store(false, Ordering::SeqCst);
    }

    fn send_command(&self, activity: Option<Value>) -> Result<(), String> {
        if !self.is_connected() {
            return Err("not connected".to_string());
        }
        let nonce = self.nonce.fetch_add(1, Ordering::Relaxed).to_string();
        let mut args = serde_json::Map::new();
        args.insert("pid".to_string(), json!(std::process::id()));
        if let Some(activity) = activity {
            args.insert("activity".to_string(), activity);
        }
        let payload = json!({
            "cmd": "SET_ACTIVITY",
            "args": args,
            "nonce": nonce,
        })
        .to_string();

        let mut writer = self
            .writer
            .lock()
            .map_err(|_| "writer lock poisoned".to_string())?;
        match write_frame(&mut writer, 1, payload.as_bytes()) {
            Ok(()) => Ok(()),
            Err(err) => {
                self.mark_disconnected();
                Err(err.to_string())
            }
        }
    }
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn log_dev(is_dev: bool, message: impl AsRef<str>) {
    if is_dev {
        println!("\x1b[32m</>\x1b[0m {}", message.as_ref());
    }
}

fn small_badge(data: &MusicData, paused: bool) -> Option<(&'static str, String)> {
    let repeat = data.repeat_mode.trim().to_ascii_uppercase();
    let repeat_one = matches!(repeat.as_str(), "ONE" | "SINGLE");
    let repeat_all = matches!(repeat.as_str(), "ALL" | "LIST" | "PLAYLIST");
    let shuffle = data.shuffle_on;

    if !paused && !repeat_one && !repeat_all && !shuffle {
        return None;
    }

    let image = if paused {
        SMALL_IMAGE_PAUSED
    } else if repeat_one {
        SMALL_IMAGE_REPEAT_ONE
    } else if repeat_all {
        SMALL_IMAGE_REPEAT_ALL
    } else {
        SMALL_IMAGE_SHUFFLE
    };

    let mut parts: Vec<&str> = Vec::new();
    if paused {
        parts.push("Paused");
    }
    if repeat_one {
        parts.push("Repeating one track");
    } else if repeat_all {
        parts.push("Repeating all");
    }
    if shuffle {
        parts.push("Shuffle on");
    }

    Some((image, parts.join(" • ")))
}

#[derive(Debug, Clone, Copy)]
struct PresenceOptions {
    hide_paused: bool,
    show_progress: bool,
    music_button_paused: bool,
}

impl Default for PresenceOptions {
    fn default() -> Self {
        Self {
            hide_paused: false,
            show_progress: true,
            music_button_paused: false,
        }
    }
}

#[cfg(test)]
fn build_activity(
    data: &MusicData,
    show_music_button: bool,
    show_ad_button: bool,
    paused: bool,
    anchors: Option<(i64, i64)>,
) -> Value {
    build_activity_with_options(
        data,
        show_music_button,
        show_ad_button,
        paused,
        anchors,
        PresenceOptions::default(),
    )
}

fn build_activity_with_options(
    data: &MusicData,
    show_music_button: bool,
    show_ad_button: bool,
    paused: bool,
    anchors: Option<(i64, i64)>,
    options: PresenceOptions,
) -> Value {
    let mut activity = serde_json::Map::new();
    activity.insert("name".to_string(), json!(data.name));
    activity.insert("type".to_string(), json!(2)); // Listening
    activity.insert("details".to_string(), json!(data.name));
    activity.insert("state".to_string(), json!(data.artists));
    activity.insert("instance".to_string(), json!(false));

    let mut assets = serde_json::Map::new();
    if !data.image_url.is_empty() {
        assets.insert("large_image".to_string(), json!(data.image_url));
    }
    if let Some((small_image, small_text)) = small_badge(data, paused) {
        assets.insert("small_image".to_string(), json!(small_image));
        assets.insert("small_text".to_string(), json!(small_text));
    }
    if !assets.is_empty() {
        activity.insert("assets".to_string(), Value::Object(assets));
    }

    if !paused && options.show_progress {
        if let Some((start, end)) = anchors {
            if end > start {
                activity.insert(
                    "timestamps".to_string(),
                    json!({ "start": start, "end": end }),
                );
            }
        }
    }

    let mut buttons = Vec::new();
    if show_music_button && (!paused || options.music_button_paused) {
        let url = if data.song_url.is_empty() {
            MUSIC_URL
        } else {
            data.song_url.as_str()
        };
        buttons.push(json!({ "label": "🎵 Youtube Music", "url": url }));
    }
    if show_ad_button {
        buttons.push(json!({ "label": "music 💖 cihatksm.com", "url": AD_URL }));
    }
    if !buttons.is_empty() {
        activity.insert("buttons".to_string(), Value::Array(buttons));
    }

    Value::Object(activity)
}

struct PresenceState {
    old: Option<MusicData>,
    anchor_start: Option<i64>,
    anchor_end: Option<i64>,
    pause_checker: i32,
    paused: bool,
    last_sample_ms: Option<i64>,
    no_track_samples: i32,
    options: PresenceOptions,
}

impl PresenceState {
    fn new() -> Self {
        Self {
            old: None,
            anchor_start: None,
            anchor_end: None,
            pause_checker: 0,
            paused: false,
            last_sample_ms: None,
            no_track_samples: 0,
            options: PresenceOptions::default(),
        }
    }

    fn set_options(&mut self, options: PresenceOptions) {
        self.options = options;
    }

    fn compute_anchors(data: &MusicData, now: i64) -> (i64, i64) {
        let max_secs = data.times.music_max.max(0.0);
        let mut now_secs = data.times.music_now.max(0.0);
        if max_secs > 0.0 && now_secs > max_secs {
            now_secs = max_secs;
        }
        let start = now - (now_secs * 1000.0) as i64;
        let end = start + (max_secs * 1000.0) as i64;
        (start, end)
    }

    fn handle_music(
        &mut self,
        data: MusicData,
        show_music_button: bool,
        show_ad_button: bool,
        is_dev: bool,
    ) -> Option<Value> {
        if data.name.is_empty() {
            self.no_track_samples += 1;
            if self.no_track_samples >= 2 {
                self.old = None;
                self.anchor_start = None;
                self.anchor_end = None;
                self.pause_checker = 0;
                self.paused = false;
                self.last_sample_ms = None;
                return Some(Value::Null);
            }
            return None;
        }
        self.no_track_samples = 0;
        let current_time = now_ms();

        let is_initial = self.old.is_none();
        let old_name = self
            .old
            .as_ref()
            .map(|d| MusicData::normalize(&d.name))
            .unwrap_or_default();
        let old_artists = self
            .old
            .as_ref()
            .map(|d| MusicData::normalize(&d.artists))
            .unwrap_or_default();
        let new_name = MusicData::normalize(&data.name);
        let new_artists = MusicData::normalize(&data.artists);
        let track_changed = is_initial || old_name != new_name || old_artists != new_artists;
        let max_changed = !track_changed
            && self.old.is_some()
            && (self.old.as_ref().map(|d| d.times.music_max).unwrap_or(0.0) - data.times.music_max)
                .abs()
                > 1.5;

        if track_changed {
            if data.times.music_max > 0.0 {
                let (start, end) = Self::compute_anchors(&data, current_time);
                self.anchor_start = Some(start);
                self.anchor_end = Some(end);
                log_dev(
                    is_dev,
                    format!(
                        "Anchor reset ({}): start={}, duration={}s",
                        if is_initial {
                            "initial"
                        } else {
                            "track changed"
                        },
                        start,
                        data.times.music_max
                    ),
                );
            } else {
                self.anchor_start = None;
                self.anchor_end = None;
                log_dev(
                    is_dev,
                    format!(
                        "Anchor reset ({}): waiting for duration",
                        if is_initial {
                            "initial"
                        } else {
                            "track changed"
                        }
                    ),
                );
            }
            self.pause_checker = 0;
            self.paused = data.is_playing == Some(false);
            self.last_sample_ms = if self.paused {
                None
            } else {
                Some(current_time)
            };
        } else if max_changed {
            if self.paused || data.times.music_max <= 0.0 {
                self.anchor_start = None;
                self.anchor_end = None;
            } else {
                let (start, end) = Self::compute_anchors(&data, current_time);
                self.anchor_start = Some(start);
                self.anchor_end = Some(end);
            }
            log_dev(
                is_dev,
                format!(
                    "Anchor recomputed (duration changed): {}s",
                    data.times.music_max
                ),
            );
        }

        if is_initial {
            log_dev(is_dev, "Initial music payload, setting activity");
            if data.is_playing == Some(false) {
                self.paused = true;
                self.anchor_start = None;
                self.anchor_end = None;
                self.old = Some(data.clone());
                if self.options.hide_paused {
                    return Some(Value::Null);
                }
                return Some(build_activity_with_options(
                    &data,
                    show_music_button,
                    show_ad_button,
                    true,
                    None,
                    self.options,
                ));
            }
            let anchors = self.anchor_start.zip(self.anchor_end);
            let activity = build_activity_with_options(
                &data,
                show_music_button,
                show_ad_button,
                false,
                anchors,
                self.options,
            );
            self.old = Some(data);
            return Some(activity);
        }

        let is_equal_details = old_name == new_name && old_artists == new_artists;
        let explicit_playing = data.is_playing;

        if is_equal_details {
            let old_now = self.old.as_ref().map(|d| d.times.music_now).unwrap_or(-1.0);
            let is_paused_sample = match explicit_playing {
                Some(true) => false,
                Some(false) => true,
                None => (old_now - data.times.music_now).abs() < f64::EPSILON,
            };
            let pause_threshold = if explicit_playing == Some(false) {
                1
            } else {
                2
            };

            if is_paused_sample {
                self.pause_checker += 1;
                if self.pause_checker >= pause_threshold {
                    if !self.paused {
                        log_dev(is_dev, "Music Paused");
                        self.paused = true;
                        self.anchor_start = None;
                        self.anchor_end = None;
                        self.last_sample_ms = None;
                        self.old = Some(data.clone());
                        if self.options.hide_paused {
                            return Some(Value::Null);
                        }
                        return Some(build_activity_with_options(
                            &data,
                            show_music_button,
                            show_ad_button,
                            true,
                            None,
                            self.options,
                        ));
                    }
                    let visual_changed = self
                        .old
                        .as_ref()
                        .map(|old| {
                            old.shuffle_on != data.shuffle_on
                                || old.repeat_mode != data.repeat_mode
                                || old.image_url != data.image_url
                                || old.song_url != data.song_url
                        })
                        .unwrap_or(true);
                    self.last_sample_ms = None;
                    self.old = Some(data.clone());
                    if visual_changed && !self.options.hide_paused {
                        return Some(build_activity_with_options(
                            &data,
                            show_music_button,
                            show_ad_button,
                            true,
                            None,
                            self.options,
                        ));
                    }
                }
                return None;
            }

            self.pause_checker = 0;
            if self.paused || self.anchor_start.is_none() {
                if data.times.music_max > 0.0 {
                    let (start, end) = Self::compute_anchors(&data, current_time);
                    self.anchor_start = Some(start);
                    self.anchor_end = Some(end);
                    log_dev(
                        is_dev,
                        format!(
                            "Anchor computed (resume): start={}, duration={}s",
                            start, data.times.music_max
                        ),
                    );
                } else {
                    self.anchor_start = None;
                    self.anchor_end = None;
                }
            } else if let Some(last_sample) = self.last_sample_ms {
                let elapsed_secs = (current_time - last_sample) as f64 / 1000.0;
                let delta_secs = data.times.music_now - old_now;
                let discontinuity = (delta_secs - elapsed_secs).abs() > 2.5;
                if discontinuity && data.times.music_now >= 0.0 && data.times.music_max > 0.0 {
                    let (start, end) = Self::compute_anchors(&data, current_time);
                    self.anchor_start = Some(start);
                    self.anchor_end = Some(end);
                    log_dev(
                        is_dev,
                        format!(
                            "Anchor corrected (discontinuity): start={}, duration={}s",
                            start, data.times.music_max
                        ),
                    );
                }
            }
            self.paused = false;
            self.last_sample_ms = Some(current_time);
            let anchors = self.anchor_start.zip(self.anchor_end);
            let activity = build_activity_with_options(
                &data,
                show_music_button,
                show_ad_button,
                false,
                anchors,
                self.options,
            );
            self.old = Some(data);
            return Some(activity);
        }

        self.pause_checker = 0;
        log_dev(is_dev, "Music Changed");
        if data.is_playing == Some(false) {
            log_dev(is_dev, "Music Paused");
            self.paused = true;
            self.anchor_start = None;
            self.anchor_end = None;
            self.last_sample_ms = None;
            self.old = Some(data.clone());
            if self.options.hide_paused {
                return Some(Value::Null);
            }
            return Some(build_activity_with_options(
                &data,
                show_music_button,
                show_ad_button,
                true,
                None,
                self.options,
            ));
        }
        self.paused = false;
        self.last_sample_ms = Some(current_time);
        let anchors = self.anchor_start.zip(self.anchor_end);
        let activity = build_activity_with_options(
            &data,
            show_music_button,
            show_ad_button,
            false,
            anchors,
            self.options,
        );
        self.old = Some(data);
        Some(activity)
    }

    fn rebuild_current(&self, show_music_button: bool, show_ad_button: bool) -> Option<Value> {
        let data = self.old.as_ref()?;
        if data.name.is_empty() {
            return None;
        }
        if self.paused {
            if self.options.hide_paused {
                Some(Value::Null)
            } else {
                Some(build_activity_with_options(
                    data,
                    show_music_button,
                    show_ad_button,
                    true,
                    None,
                    self.options,
                ))
            }
        } else {
            Some(build_activity_with_options(
                data,
                show_music_button,
                show_ad_button,
                false,
                self.anchor_start.zip(self.anchor_end),
                self.options,
            ))
        }
    }
}

pub fn spawn_discord_worker(
    client_id: String,
    config: SharedConfig,
    is_dev: bool,
) -> Sender<DiscordCommand> {
    let (tx, rx) = mpsc::channel::<DiscordCommand>();
    thread::spawn(move || {
        discord_worker_loop(client_id, config, is_dev, rx);
    });
    tx
}

fn read_presence_settings(config: &SharedConfig) -> (bool, bool, bool, PresenceOptions) {
    let cfg = config.lock().unwrap_or_else(|e| e.into_inner());
    (
        cfg.discord_enabled,
        cfg.show_music_button,
        cfg.show_ad_button,
        PresenceOptions {
            hide_paused: cfg.discord_hide_paused,
            show_progress: cfg.discord_show_progress,
            music_button_paused: cfg.discord_music_button_paused,
        },
    )
}

fn update_desired(desired: &mut Option<String>, enabled: bool, activity: Option<Value>) {
    if !enabled {
        *desired = None;
        return;
    }
    if let Some(activity) = activity {
        *desired = Some(activity.to_string());
    }
}

fn should_send_activity(
    last_sent: Option<&str>,
    desired: Option<&str>,
    since_last_send: Duration,
) -> Option<String> {
    let payload = desired?;
    if last_sent != Some(payload) || since_last_send >= Duration::from_secs(30) {
        Some(payload.to_string())
    } else {
        None
    }
}

fn discord_worker_loop(
    client_id: String,
    config: SharedConfig,
    is_dev: bool,
    rx: Receiver<DiscordCommand>,
) {
    let mut ipc: Option<DiscordIpc> = None;
    let mut next_retry = Instant::now();
    let mut presence = PresenceState::new();
    let mut desired: Option<String> = None;
    let mut last_sent: Option<String> = None;
    let mut last_send_time = Instant::now();
    let mut rpc_call_count: u64 = 0;
    let mut rpc_error_count: u64 = 0;
    let mut last_stats = Instant::now();
    let mut enabled = true;

    loop {
        let now = Instant::now();
        let (cfg_enabled, _, _, options) = read_presence_settings(&config);

        if !cfg_enabled {
            if enabled || ipc.is_some() {
                if let Some(client) = ipc.take() {
                    let _ = client.send_command(None);
                }
                update_desired(&mut desired, false, None);
                last_sent = None;
                presence.set_options(options);
            }
            enabled = false;
        } else {
            if !enabled {
                enabled = true;
                next_retry = Instant::now();
            }

            // Connection management
            if let Some(client) = &ipc {
                if !client.is_connected() {
                    log_dev(is_dev, "Discord RPC Disconnected - retrying...");
                    ipc = None;
                    last_sent = None;
                    next_retry = now + Duration::from_secs(10);
                }
            }
            if ipc.is_none() && now >= next_retry {
                match DiscordIpc::connect(&client_id) {
                    Ok(client) => {
                        log_dev(is_dev, "Discord RPC Connected");
                        ipc = Some(client);
                        last_sent = None;
                    }
                    Err(err) => {
                        log_dev(is_dev, format!("Discord RPC connection failed: {err}"));
                        next_retry = Instant::now() + Duration::from_secs(10);
                    }
                }
            }

            // Send pending activity if connected. Also refresh periodically so a
            // Discord restart is detected even when the activity did not change.
            if let (Some(client), Some(payload)) = (
                &ipc,
                should_send_activity(
                    last_sent.as_deref(),
                    desired.as_deref(),
                    last_send_time.elapsed(),
                ),
            ) {
                if last_sent.as_deref() != Some(payload.as_str()) {
                    rpc_call_count += 1;
                }
                match client.send_command(Some(
                    serde_json::from_str::<Value>(&payload).unwrap_or(Value::Null),
                )) {
                    Ok(()) => {
                        last_sent = Some(payload);
                        last_send_time = Instant::now();
                    }
                    Err(err) => {
                        rpc_error_count += 1;
                        log_dev(
                            is_dev,
                            format!("setActivity REJECTED #{rpc_error_count}: {err}"),
                        );
                    }
                }
            }
        }

        // Stats log every 60s (dev only)
        if is_dev && last_stats.elapsed() >= Duration::from_secs(60) {
            if rpc_call_count > 0 || rpc_error_count > 0 {
                log_dev(
                    is_dev,
                    format!(
                        "[RPC Stats/60s] calls: {}, rejected: {}",
                        rpc_call_count, rpc_error_count
                    ),
                );
                rpc_call_count = 0;
                rpc_error_count = 0;
            }
            last_stats = Instant::now();
        }

        match rx.recv_timeout(Duration::from_millis(200)) {
            Ok(DiscordCommand::Shutdown) => {
                if let Some(client) = ipc.take() {
                    let _ = client.send_command(None);
                }
                break;
            }
            Ok(DiscordCommand::SetMusic(data)) => {
                let (cfg_enabled, show_music, show_ad, options) = read_presence_settings(&config);
                presence.set_options(options);
                let activity = presence.handle_music(data, show_music, show_ad, is_dev);
                update_desired(&mut desired, cfg_enabled, activity);
            }
            Ok(DiscordCommand::Refresh) => {
                let (cfg_enabled, show_music, show_ad, options) = read_presence_settings(&config);
                presence.set_options(options);
                let activity = presence.rebuild_current(show_music, show_ad);
                update_desired(&mut desired, cfg_enabled, activity);
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::Times;

    fn sample_data(name: &str, artist: &str, now: f64, max: f64) -> MusicData {
        MusicData {
            name: name.to_string(),
            artists: artist.to_string(),
            image_url: "https://example.com/art.jpg".to_string(),
            song_url: "https://music.youtube.com/watch?v=dQw4w9WgXcQ".to_string(),
            shuffle_on: false,
            repeat_mode: "NONE".to_string(),
            is_playing: None,
            times: Times {
                music_min: 0.0,
                music_max: max,
                music_now: now,
            },
            is_paused: false,
        }
    }

    #[test]
    fn builds_playing_activity_with_buttons_and_timestamps() {
        let activity = build_activity(
            &sample_data("Song", "Artist", 10.0, 200.0),
            true,
            true,
            false,
            Some((1000, 201000)),
        );
        assert_eq!(activity["type"], 2);
        assert_eq!(activity["name"], "Song");
        assert_eq!(activity["details"], "Song");
        assert_eq!(activity["state"], "Artist");
        assert_eq!(
            activity["assets"]["large_image"],
            "https://example.com/art.jpg"
        );
        assert_eq!(activity["timestamps"]["start"], 1000);
        assert_eq!(activity["timestamps"]["end"], 201000);
        assert_eq!(activity["buttons"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn builds_paused_activity_without_timestamps_or_music_button() {
        let activity = build_activity(
            &sample_data("Song", "Artist", 10.0, 200.0),
            true,
            true,
            true,
            Some((1000, 201000)),
        );
        assert!(activity.get("timestamps").is_none());
        let buttons = activity["buttons"].as_array().unwrap();
        assert_eq!(buttons.len(), 1);
        assert_eq!(buttons[0]["url"], AD_URL);
    }

    #[test]
    fn respects_button_configuration() {
        let data = sample_data("Song", "Artist", 10.0, 200.0);
        let no_buttons = build_activity(&data, false, false, false, Some((1, 2)));
        assert!(no_buttons.get("buttons").is_none());

        let only_music = build_activity(&data, true, false, false, Some((1, 2)));
        let buttons = only_music["buttons"].as_array().unwrap();
        assert_eq!(buttons.len(), 1);
        assert_eq!(
            buttons[0]["url"],
            "https://music.youtube.com/watch?v=dQw4w9WgXcQ"
        );
    }

    #[test]
    fn explicit_playback_state_controls_pause_without_flicker() {
        let mut state = PresenceState::new();
        let mut data = sample_data("Song", "Artist", 10.0, 200.0);
        data.is_playing = Some(true);

        let initial = state
            .handle_music(data.clone(), true, true, false)
            .expect("initial activity");
        assert!(initial.get("timestamps").is_some());

        // Repeated samples with the same position while still playing must stay active.
        let same_position = state
            .handle_music(data.clone(), true, true, false)
            .expect("still playing activity");
        assert!(!state.paused);
        assert!(same_position.get("timestamps").is_some());

        let mut paused_data = data.clone();
        paused_data.is_playing = Some(false);
        let paused = state
            .handle_music(paused_data.clone(), true, true, false)
            .expect("paused activity immediately");
        assert!(state.paused);
        assert!(paused.get("timestamps").is_none());

        assert!(state.handle_music(paused_data, true, true, false).is_none());

        let mut resumed = data;
        resumed.is_playing = Some(true);
        resumed.times.music_now = 12.0;
        let resumed_activity = state
            .handle_music(resumed, true, true, false)
            .expect("resumed activity");
        assert!(!state.paused);
        assert!(resumed_activity.get("timestamps").is_some());
    }

    #[test]
    fn paused_mode_change_refreshes_badge() {
        let mut state = PresenceState::new();
        let mut data = sample_data("Song", "Artist", 10.0, 200.0);
        data.is_playing = Some(true);
        let initial = state
            .handle_music(data.clone(), true, true, false)
            .expect("initial activity");
        assert!(initial.get("timestamps").is_some());

        let mut paused = data.clone();
        paused.is_playing = Some(false);
        paused.repeat_mode = "ONE".to_string();
        let paused_activity = state
            .handle_music(paused.clone(), true, true, false)
            .expect("paused activity");
        assert!(paused_activity.get("timestamps").is_none());
        assert_eq!(paused_activity["assets"]["small_image"], SMALL_IMAGE_PAUSED);
        assert_eq!(
            paused_activity["assets"]["small_text"],
            "Paused • Repeating one track"
        );

        let mut paused_shuffle = paused.clone();
        paused_shuffle.repeat_mode = "NONE".to_string();
        paused_shuffle.shuffle_on = true;
        let updated = state
            .handle_music(paused_shuffle.clone(), true, true, false)
            .expect("paused badge update");
        assert!(updated.get("timestamps").is_none());
        assert_eq!(updated["assets"]["small_image"], SMALL_IMAGE_PAUSED);
        assert_eq!(updated["assets"]["small_text"], "Paused • Shuffle on");

        // Identical paused samples still collapse to no update.
        assert!(
            state
                .handle_music(paused_shuffle, true, true, false)
                .is_none()
        );
    }

    #[test]
    fn initial_paused_track_shows_pause_badge() {
        let mut state = PresenceState::new();
        let mut data = sample_data("Song", "Artist", 10.0, 200.0);
        data.is_playing = Some(false);
        let activity = state
            .handle_music(data, true, true, false)
            .expect("initial paused activity");
        assert!(activity.get("timestamps").is_none());
        assert_eq!(activity["assets"]["small_image"], SMALL_IMAGE_PAUSED);
        assert_eq!(activity["assets"]["small_text"], "Paused");
    }

    #[test]
    fn paused_activity_shows_pause_badge_and_combines_modes() {
        let mut data = sample_data("Song", "Artist", 10.0, 200.0);

        let plain = build_activity(&data, true, true, true, None);
        assert!(plain.get("timestamps").is_none());
        assert_eq!(plain["assets"]["small_image"], SMALL_IMAGE_PAUSED);
        assert_eq!(plain["assets"]["small_text"], "Paused");

        data.repeat_mode = "ALL".to_string();
        let repeat_all = build_activity(&data, true, true, true, None);
        assert_eq!(repeat_all["assets"]["small_image"], SMALL_IMAGE_PAUSED);
        assert_eq!(repeat_all["assets"]["small_text"], "Paused • Repeating all");

        data.repeat_mode = "ONE".to_string();
        data.shuffle_on = true;
        let combined = build_activity(&data, true, true, true, None);
        assert_eq!(combined["assets"]["small_image"], SMALL_IMAGE_PAUSED);
        assert_eq!(
            combined["assets"]["small_text"],
            "Paused • Repeating one track • Shuffle on"
        );
    }

    #[test]
    fn resume_restores_badge_and_timestamps() {
        let mut state = PresenceState::new();
        let mut data = sample_data("Song", "Artist", 10.0, 200.0);
        data.is_playing = Some(true);
        data.repeat_mode = "ONE".to_string();
        data.shuffle_on = true;
        let playing = state
            .handle_music(data.clone(), true, true, false)
            .expect("playing activity");
        assert!(playing.get("timestamps").is_some());
        assert_eq!(playing["assets"]["small_image"], SMALL_IMAGE_REPEAT_ONE);
        assert_eq!(
            playing["assets"]["small_text"],
            "Repeating one track • Shuffle on"
        );

        let mut paused = data.clone();
        paused.is_playing = Some(false);
        let paused_activity = state
            .handle_music(paused, true, true, false)
            .expect("paused activity");
        assert!(paused_activity.get("timestamps").is_none());
        assert_eq!(paused_activity["assets"]["small_image"], SMALL_IMAGE_PAUSED);
        assert_eq!(
            paused_activity["assets"]["small_text"],
            "Paused • Repeating one track • Shuffle on"
        );

        let mut resumed = data;
        resumed.is_playing = Some(true);
        resumed.times.music_now = 12.0;
        let resumed_activity = state
            .handle_music(resumed, true, true, false)
            .expect("resumed activity");
        assert!(resumed_activity.get("timestamps").is_some());
        assert_eq!(
            resumed_activity["assets"]["small_image"],
            SMALL_IMAGE_REPEAT_ONE
        );
        assert_eq!(
            resumed_activity["assets"]["small_text"],
            "Repeating one track • Shuffle on"
        );
        assert_ne!(
            resumed_activity["assets"]["small_image"],
            SMALL_IMAGE_PAUSED
        );
    }

    #[test]
    fn supports_rich_presence_options() {
        let mut state = PresenceState::new();
        state.set_options(PresenceOptions {
            hide_paused: true,
            show_progress: false,
            music_button_paused: true,
        });
        let mut data = sample_data("Song", "Artist", 10.0, 200.0);
        data.is_playing = Some(true);
        let playing = state
            .handle_music(data.clone(), true, true, false)
            .expect("playing activity");
        assert!(playing.get("timestamps").is_none());
        assert_eq!(playing["buttons"].as_array().unwrap().len(), 2);

        let mut paused = data;
        paused.is_playing = Some(false);
        let cleared = state
            .handle_music(paused, true, true, false)
            .expect("cleared activity");
        assert!(cleared.is_null());

        let mut paused_state = PresenceState::new();
        paused_state.set_options(PresenceOptions {
            hide_paused: false,
            show_progress: true,
            music_button_paused: true,
        });
        let mut paused_data = sample_data("Song", "Artist", 10.0, 200.0);
        paused_data.is_playing = Some(false);
        let paused_activity = paused_state
            .handle_music(paused_data, true, true, false)
            .expect("paused activity");
        assert!(paused_activity.get("timestamps").is_none());
        assert_eq!(paused_activity["buttons"][0]["label"], "🎵 Youtube Music");
    }

    #[test]
    fn shows_small_badge_for_repeat_and_shuffle_modes() {
        let mut data = sample_data("Song", "Artist", 10.0, 200.0);
        let normal = build_activity(&data, true, true, false, Some((1, 2)));
        assert!(normal["assets"].get("small_image").is_none());
        assert!(normal["assets"].get("small_text").is_none());

        data.repeat_mode = "ONE".to_string();
        let repeat_one = build_activity(&data, true, true, false, Some((1, 2)));
        assert_eq!(repeat_one["assets"]["small_image"], SMALL_IMAGE_REPEAT_ONE);
        assert_eq!(repeat_one["assets"]["small_text"], "Repeating one track");

        data.repeat_mode = "ALL".to_string();
        let repeat_all = build_activity(&data, true, true, false, Some((1, 2)));
        assert_eq!(repeat_all["assets"]["small_image"], SMALL_IMAGE_REPEAT_ALL);
        assert_eq!(repeat_all["assets"]["small_text"], "Repeating all");

        data.repeat_mode = "NONE".to_string();
        data.shuffle_on = true;
        let shuffle = build_activity(&data, true, true, false, Some((1, 2)));
        assert_eq!(shuffle["assets"]["small_image"], SMALL_IMAGE_SHUFFLE);
        assert_eq!(shuffle["assets"]["small_text"], "Shuffle on");

        data.repeat_mode = "ALL".to_string();
        let both = build_activity(&data, true, true, false, Some((1, 2)));
        assert_eq!(both["assets"]["small_image"], SMALL_IMAGE_REPEAT_ALL);
        assert_eq!(both["assets"]["small_text"], "Repeating all • Shuffle on");

        // Small badge is still attached even if artwork is missing.
        data.image_url.clear();
        let no_art = build_activity(&data, true, true, false, Some((1, 2)));
        assert!(no_art["assets"].get("large_image").is_none());
        assert_eq!(no_art["assets"]["small_image"], SMALL_IMAGE_REPEAT_ALL);
    }

    #[test]
    fn pause_resume_and_track_change_flow() {
        let mut state = PresenceState::new();

        let initial = state
            .handle_music(
                sample_data("Song A", "Artist", 10.0, 200.0),
                true,
                true,
                false,
            )
            .expect("initial activity");
        assert!(initial.get("timestamps").is_some());
        let start = state.anchor_start.unwrap();
        assert!(start > 0);
        assert_eq!(state.anchor_end.unwrap() - start, 200_000);

        let progressed = state
            .handle_music(
                sample_data("Song A", "Artist", 11.0, 200.0),
                true,
                true,
                false,
            )
            .expect("progressed activity");
        assert_eq!(progressed["timestamps"]["start"], start);
        assert_eq!(state.anchor_start, Some(start));

        // First duplicate sample is used to confirm the pause.
        assert!(
            state
                .handle_music(
                    sample_data("Song A", "Artist", 11.0, 200.0),
                    true,
                    true,
                    false
                )
                .is_none()
        );
        assert!(!state.paused);

        let paused = state
            .handle_music(
                sample_data("Song A", "Artist", 11.0, 200.0),
                true,
                true,
                false,
            )
            .expect("paused activity");
        assert!(state.paused);
        assert!(paused.get("timestamps").is_none());
        assert_eq!(state.anchor_start, None);
        assert_eq!(paused["buttons"].as_array().unwrap().len(), 1);

        // Further samples while paused do not resend the activity.
        assert!(
            state
                .handle_music(
                    sample_data("Song A", "Artist", 11.0, 200.0),
                    true,
                    true,
                    false
                )
                .is_none()
        );

        // Resuming recomputes anchors and restores timestamps.
        let resumed = state
            .handle_music(
                sample_data("Song A", "Artist", 12.0, 200.0),
                true,
                true,
                false,
            )
            .expect("resumed activity");
        assert!(!state.paused);
        assert!(resumed.get("timestamps").is_some());
        assert_eq!(resumed["buttons"].as_array().unwrap().len(), 2);

        // Track change resets the anchor.
        let changed = state
            .handle_music(
                sample_data("Song B", "Artist", 1.0, 300.0),
                true,
                true,
                false,
            )
            .expect("changed activity");
        assert_eq!(changed["details"], "Song B");
        let new_end = state.anchor_end.unwrap();
        let new_start = state.anchor_start.unwrap();
        assert_eq!(new_end - new_start, 300_000);
    }

    #[test]
    fn duration_change_recomputes_anchors() {
        let mut state = PresenceState::new();
        state
            .handle_music(
                sample_data("Song", "Artist", 10.0, 200.0),
                true,
                true,
                false,
            )
            .unwrap();
        let start = state.anchor_start.unwrap();
        let end_before = state.anchor_end.unwrap();
        state
            .handle_music(
                sample_data("Song", "Artist", 11.0, 250.0),
                true,
                true,
                false,
            )
            .unwrap();
        let new_start = state.anchor_start.unwrap();
        let new_end = state.anchor_end.unwrap();
        assert!(new_start < start);
        assert_eq!(new_end - new_start, 250_000);
        assert!(new_end > end_before);
    }

    #[test]
    fn track_change_while_paused_omits_progress_timestamps() {
        let mut state = PresenceState::new();
        let mut first = sample_data("Song A", "Artist", 10.0, 200.0);
        first.is_playing = Some(true);
        state.handle_music(first, true, true, false).unwrap();

        let mut next = sample_data("Song B", "Artist", 0.0, 150.0);
        next.is_playing = Some(false);
        let activity = state
            .handle_music(next, true, true, false)
            .expect("paused track change activity");
        assert_eq!(activity["details"], "Song B");
        assert!(activity.get("timestamps").is_none());
        assert!(state.paused);
        assert!(state.anchor_start.is_none());
        assert!(state.anchor_end.is_none());
    }

    #[test]
    fn missing_duration_omits_timestamps_until_known() {
        let mut state = PresenceState::new();
        let mut unknown = sample_data("Song", "Artist", 0.0, 0.0);
        unknown.is_playing = Some(true);
        let no_duration = state
            .handle_music(unknown, true, true, false)
            .expect("activity without duration");
        assert!(no_duration.get("timestamps").is_none());

        let mut known = sample_data("Song", "Artist", 2.0, 180.0);
        known.is_playing = Some(true);
        let with_duration = state
            .handle_music(known, true, true, false)
            .expect("activity with duration");
        let timestamps = &with_duration["timestamps"];
        assert!(timestamps.is_object());
        let start = state.anchor_start.unwrap();
        let end = state.anchor_end.unwrap();
        assert_eq!(end - start, 180_000);
    }

    #[test]
    fn corrects_anchor_after_discontinuity() {
        let mut state = PresenceState::new();
        let initial = state
            .handle_music(
                sample_data("Song", "Artist", 1429.0, 200.0),
                true,
                true,
                false,
            )
            .expect("initial activity");
        let first_start = state.anchor_start.unwrap();
        assert!(initial.get("timestamps").is_some());

        let corrected = state
            .handle_music(sample_data("Song", "Artist", 1.0, 200.0), true, true, false)
            .expect("corrected activity");
        let new_start = state.anchor_start.unwrap();
        assert!(new_start > first_start + 100_000);
        assert_eq!(state.anchor_end.unwrap() - new_start, 200_000);
        assert!(corrected.get("timestamps").is_some());
    }

    #[test]
    fn tiny_duration_fluctuations_do_not_rewrite_anchor() {
        let mut state = PresenceState::new();
        state
            .handle_music(
                sample_data("Song", "Artist", 10.0, 186.0),
                true,
                true,
                false,
            )
            .unwrap();
        let end = state.anchor_end.unwrap();
        state
            .handle_music(
                sample_data("Song", "Artist", 11.0, 187.0),
                true,
                true,
                false,
            )
            .unwrap();
        assert_eq!(state.anchor_end, Some(end));
    }

    #[test]
    fn pause_clears_anchors_and_resume_reanchors_to_media_position() {
        let mut state = PresenceState::new();
        let mut data = sample_data("Song", "Artist", 10.0, 200.0);
        data.is_playing = Some(true);
        let initial = state
            .handle_music(data.clone(), true, true, false)
            .expect("initial activity");
        assert!(initial.get("timestamps").is_some());
        let initial_start = state.anchor_start.unwrap();
        assert_eq!(state.anchor_end.unwrap() - initial_start, 200_000);

        let mut paused = data.clone();
        paused.is_playing = Some(false);
        let paused_activity = state
            .handle_music(paused, true, true, false)
            .expect("paused activity");
        assert!(paused_activity.get("timestamps").is_none());
        assert!(state.anchor_start.is_none());
        assert!(state.anchor_end.is_none());
        assert!(state.last_sample_ms.is_none());

        let mut resumed = data;
        resumed.is_playing = Some(true);
        resumed.times.music_now = 12.0;
        let before = now_ms();
        let resumed_activity = state
            .handle_music(resumed, true, true, false)
            .expect("resumed activity");
        let after = now_ms();
        assert!(resumed_activity.get("timestamps").is_some());
        let new_start = state.anchor_start.unwrap();
        let new_end = state.anchor_end.unwrap();
        assert!(new_start >= before - 12_000 - 100 && new_start <= after - 12_000 + 100);
        assert_eq!(new_end - new_start, 200_000);
        assert!(new_start < initial_start - 1_000);
    }

    #[test]
    fn clears_presence_after_two_empty_track_samples() {
        let mut state = PresenceState::new();
        let mut playing = sample_data("Song", "Artist", 10.0, 200.0);
        playing.is_playing = Some(true);
        assert!(state.handle_music(playing, true, true, false).is_some());

        let no_track = MusicData::default();
        assert!(
            state
                .handle_music(no_track.clone(), true, true, false)
                .is_none()
        );
        let cleared = state.handle_music(no_track, true, true, false);
        assert_eq!(cleared, Some(Value::Null));
        assert!(state.old.is_none());
    }

    #[test]
    fn no_track_counter_resets_when_a_track_returns() {
        let mut state = PresenceState::new();
        let mut first = sample_data("Song A", "Artist", 10.0, 200.0);
        first.is_playing = Some(true);
        assert!(state.handle_music(first, true, true, false).is_some());

        let no_track = MusicData::default();
        assert!(
            state
                .handle_music(no_track.clone(), true, true, false)
                .is_none()
        );

        let mut second = sample_data("Song B", "Artist", 5.0, 180.0);
        second.is_playing = Some(true);
        assert!(state.handle_music(second, true, true, false).is_some());

        assert!(
            state
                .handle_music(no_track.clone(), true, true, false)
                .is_none()
        );
        assert_eq!(
            state.handle_music(no_track, true, true, false),
            Some(Value::Null)
        );
    }

    #[test]
    fn desired_updates_follow_settings_and_reconnect_rules() {
        let mut desired = None;
        let activity = json!({ "name": "Song" });

        update_desired(&mut desired, true, Some(activity.clone()));
        assert_eq!(desired.as_deref(), Some(activity.to_string().as_str()));

        // Same payload: no update before the 30s refresh, periodic refresh after it.
        assert!(
            should_send_activity(
                desired.as_deref(),
                desired.as_deref(),
                Duration::from_secs(5)
            )
            .is_none()
        );
        assert!(
            should_send_activity(
                desired.as_deref(),
                desired.as_deref(),
                Duration::from_secs(30)
            )
            .is_some()
        );

        // Reconnect: last_sent is cleared, so the current desired payload is republished.
        assert_eq!(
            should_send_activity(None, desired.as_deref(), Duration::ZERO),
            desired
        );

        // Clearing the activity (CB-3) is carried as the "null" payload.
        update_desired(&mut desired, true, Some(Value::Null));
        assert_eq!(desired.as_deref(), Some("null"));

        // Unchanged handle_music result keeps the pending payload.
        update_desired(&mut desired, true, Some(Value::Null));
        assert_eq!(desired.as_deref(), Some("null"));
        let mut kept = Some("existing".to_string());
        update_desired(&mut kept, true, None);
        assert_eq!(kept.as_deref(), Some("existing"));

        // discordEnabled=false removes the pending activity and nothing is sent.
        update_desired(&mut desired, false, Some(activity));
        assert!(desired.is_none());
        assert!(should_send_activity(None, desired.as_deref(), Duration::ZERO).is_none());
    }
}
