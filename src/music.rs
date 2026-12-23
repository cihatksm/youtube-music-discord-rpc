use crate::models::MusicData;
use std::collections::{HashMap, HashSet};
use std::time::Duration;

pub struct FetchRequest {
    pub cache_key: String,
    pub query: String,
}

pub struct UpdateOutcome {
    pub data: MusicData,
    pub is_paused: bool,
    pub fetch: Option<FetchRequest>,
}

pub struct MusicState {
    pub current: Option<MusicData>,
    cache: HashMap<String, String>,
    attempted: HashSet<String>,
}

impl MusicState {
    pub fn new() -> Self {
        Self {
            current: None,
            cache: HashMap::new(),
            attempted: HashSet::new(),
        }
    }

    pub fn has_valid_image(url: &str) -> bool {
        !url.is_empty()
            && !url.contains("data:image")
            && !url.contains("empty")
            && (url.contains("http://") || url.contains("https://"))
    }

    pub fn extract_video_id(song_url: &str) -> Option<String> {
        if song_url.is_empty() {
            return None;
        }
        if let Some(pos) = song_url.find("v=") {
            let rest = &song_url[pos + 2..];
            let id: String = rest
                .chars()
                .take_while(|c| *c != '&' && *c != '#')
                .collect();
            if is_video_id(&id) {
                return Some(id);
            }
        }
        let without_scheme = song_url
            .split_once("://")
            .map(|(_, rest)| rest)
            .unwrap_or(song_url);
        let path = without_scheme
            .split(['?', '#'])
            .next()
            .unwrap_or(without_scheme);
        let last = path.rsplit('/').next().unwrap_or("");
        if is_video_id(last) {
            return Some(last.to_string());
        }
        None
    }

    pub fn process(&mut self, mut data: MusicData) -> UpdateOutcome {
        if data.name.is_empty() {
            self.current = None;
            data.is_paused = true;
            return UpdateOutcome {
                data,
                is_paused: true,
                fetch: None,
            };
        }
        if !data.times.music_now.is_finite() || data.times.music_now < 0.0 {
            data.times.music_now = 0.0;
        }
        if !data.times.music_max.is_finite() || data.times.music_max < 0.0 {
            data.times.music_max = 0.0;
        }
        if data.times.music_max <= 0.0 {
            data.times.music_max = 0.0;
            data.times.music_now = 0.0;
        } else if data.times.music_now > data.times.music_max {
            data.times.music_now = data.times.music_max;
        }

        let is_paused = match data.is_playing {
            Some(playing) => !playing,
            None => match &self.current {
                Some(prev) => {
                    prev.same_track(&data)
                        && (prev.times.music_now - data.times.music_now).abs() < f64::EPSILON
                }
                None => false,
            },
        };
        data.is_paused = is_paused;

        if !Self::has_valid_image(&data.image_url) {
            let cache_key = data.track_key();
            let mut resolved: Option<String> = None;

            if let Some(video_id) = Self::extract_video_id(&data.song_url) {
                resolved = Some(format!(
                    "https://img.youtube.com/vi/{video_id}/hqdefault.jpg"
                ));
            }
            if resolved.is_none() {
                if let Some(cached) = self.cache.get(&cache_key) {
                    resolved = Some(cached.clone());
                }
            }

            match resolved {
                Some(url) => {
                    data.image_url = url;
                }
                None => {
                    self.current = Some(data.clone());
                    let fetch = if !self.attempted.contains(&cache_key) {
                        self.attempted.insert(cache_key.clone());
                        let query = if !data.song_url.is_empty() {
                            data.song_url.clone()
                        } else {
                            format!("{} {} official audio", data.name, data.artists)
                        };
                        Some(FetchRequest { cache_key, query })
                    } else {
                        None
                    };
                    return UpdateOutcome {
                        data,
                        is_paused,
                        fetch,
                    };
                }
            }
        }

        self.current = Some(data.clone());
        UpdateOutcome {
            data,
            is_paused,
            fetch: None,
        }
    }

    pub fn apply_thumbnail(&mut self, cache_key: &str, image_url: String) -> Option<MusicData> {
        self.cache.insert(cache_key.to_string(), image_url.clone());
        if let Some(current) = &mut self.current {
            if current.track_key() == cache_key && !Self::has_valid_image(&current.image_url) {
                current.image_url = image_url;
                return Some(current.clone());
            }
        }
        None
    }
}

fn is_video_id(value: &str) -> bool {
    value.len() == 11
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

fn percent_encode(input: &str) -> String {
    let mut out = String::new();
    for byte in input.as_bytes() {
        let c = *byte as char;
        if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '~') {
            out.push(c);
        } else {
            out.push_str(&format!("%{:02X}", byte));
        }
    }
    out
}

fn build_agent() -> ureq::Agent {
    let tls = ureq::tls::TlsConfig::builder()
        .provider(ureq::tls::TlsProvider::NativeTls)
        .build();
    let config = ureq::config::Config::builder()
        .timeout_global(Some(Duration::from_secs(10)))
        .tls_config(tls)
        .build();
    ureq::Agent::new_with_config(config)
}

pub fn fetch_thumbnail(query: &str) -> Option<String> {
    let url = format!(
        "https://www.youtube.com/results?search_query={}",
        percent_encode(query)
    );
    let agent = build_agent();
    let mut response = agent
        .get(&url)
        .header("User-Agent", "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0 Safari/537.36")
        .header("Accept-Language", "en-US,en;q=0.9")
        .call()
        .ok()?;
    let html = response.body_mut().read_to_string().ok()?;
    let marker = "\"videoId\":\"";
    let start = html.find(marker)? + marker.len();
    let id: String = html[start..].chars().take(11).collect();
    if is_video_id(&id) {
        Some(format!("https://i.ytimg.com/vi/{id}/hqdefault.jpg"))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::Times;

    fn sample_data(name: &str, now: f64, song_url: &str, image_url: &str) -> MusicData {
        MusicData {
            name: name.to_string(),
            artists: "Artist".to_string(),
            image_url: image_url.to_string(),
            song_url: song_url.to_string(),
            shuffle_on: false,
            repeat_mode: "NONE".to_string(),
            is_playing: None,
            times: Times {
                music_min: 0.0,
                music_max: 200.0,
                music_now: now,
            },
            is_paused: false,
        }
    }

    #[test]
    fn extracts_video_ids_from_common_urls() {
        assert_eq!(
            MusicState::extract_video_id("https://music.youtube.com/watch?v=dQw4w9WgXcQ&list=abc"),
            Some("dQw4w9WgXcQ".to_string())
        );
        assert_eq!(
            MusicState::extract_video_id("https://youtu.be/dQw4w9WgXcQ?t=10"),
            Some("dQw4w9WgXcQ".to_string())
        );
        assert_eq!(
            MusicState::extract_video_id("https://music.youtube.com/watch?v=short"),
            None
        );
        assert_eq!(MusicState::extract_video_id(""), None);
    }

    #[test]
    fn validates_image_urls() {
        assert!(MusicState::has_valid_image("https://example.com/a.jpg"));
        assert!(!MusicState::has_valid_image(""));
        assert!(!MusicState::has_valid_image("data:image/png;base64,abc"));
        assert!(!MusicState::has_valid_image(
            "https://example.com/empty.png"
        ));
    }

    #[test]
    fn resolves_thumbnail_from_song_url() {
        let mut state = MusicState::new();
        let data = sample_data(
            "Song",
            1.0,
            "https://music.youtube.com/watch?v=dQw4w9WgXcQ",
            "",
        );
        let outcome = state.process(data);
        assert_eq!(
            outcome.data.image_url,
            "https://img.youtube.com/vi/dQw4w9WgXcQ/hqdefault.jpg"
        );
        assert!(outcome.fetch.is_none());
        assert!(!outcome.is_paused);
    }

    #[test]
    fn requests_fetch_when_image_missing_and_caches_result() {
        let mut state = MusicState::new();
        let data = sample_data("Song", 5.0, "", "");
        let outcome = state.process(data.clone());
        assert!(outcome.fetch.is_some());
        assert_eq!(outcome.data.image_url, "");

        let key = data.track_key();
        let updated = state
            .apply_thumbnail(
                &key,
                "https://i.ytimg.com/vi/dQw4w9WgXcQ/hqdefault.jpg".to_string(),
            )
            .expect("current track should be updated");
        assert_eq!(
            updated.image_url,
            "https://i.ytimg.com/vi/dQw4w9WgXcQ/hqdefault.jpg"
        );

        let again = state.process(data);
        assert!(again.fetch.is_none());
        assert_eq!(
            again.data.image_url,
            "https://i.ytimg.com/vi/dQw4w9WgXcQ/hqdefault.jpg"
        );
    }

    #[test]
    fn sanitizes_invalid_times() {
        let mut state = MusicState::new();
        let mut data = sample_data(
            "Song",
            250.0,
            "https://music.youtube.com/watch?v=dQw4w9WgXcQ",
            "https://example.com/a.jpg",
        );
        data.times.music_max = 200.0;
        let outcome = state.process(data);
        assert_eq!(outcome.data.times.music_now, 200.0);

        let mut unknown = sample_data(
            "Song 2",
            50.0,
            "https://music.youtube.com/watch?v=dQw4w9WgXcQ",
            "https://example.com/b.jpg",
        );
        unknown.times.music_max = 0.0;
        let outcome = state.process(unknown);
        assert_eq!(outcome.data.times.music_now, 0.0);
        assert_eq!(outcome.data.times.music_max, 0.0);
    }

    #[test]
    fn empty_track_skips_thumbnail_lookup() {
        let mut state = MusicState::new();
        let outcome = state.process(MusicData::default());
        assert!(outcome.fetch.is_none());
        assert!(outcome.is_paused);
        assert!(state.current.is_none());
    }

    #[test]
    fn deserializes_injected_playback_modes() {
        let payload = r#"{
            "name": "Song",
            "artists": "Artist",
            "imageUrl": "https://example.com/img.jpg",
            "songUrl": "https://music.youtube.com/watch?v=dQw4w9WgXcQ",
            "shuffleOn": true,
            "repeatMode": "ALL",
            "times": { "musicMin": "0", "musicMax": "180", "musicNow": "42" }
        }"#;
        let data: MusicData = serde_json::from_str(payload).unwrap();
        assert!(data.shuffle_on);
        assert_eq!(data.repeat_mode, "ALL");
        assert_eq!(data.times.music_now, 42.0);
        assert_eq!(data.times.music_max, 180.0);
    }

    #[test]
    fn explicit_playback_state_prevents_pause_flicker() {
        let mut state = MusicState::new();
        let mut first = sample_data(
            "Song",
            10.0,
            "https://music.youtube.com/watch?v=dQw4w9WgXcQ",
            "https://example.com/img.jpg",
        );
        first.is_playing = Some(true);
        assert!(!state.process(first.clone()).is_paused);
        // Two identical timestamps while the video is still playing must not look paused.
        assert!(!state.process(first.clone()).is_paused);

        let mut paused = first;
        paused.is_playing = Some(false);
        assert!(state.process(paused).is_paused);
    }

    #[test]
    fn detects_paused_state_from_unchanged_position() {
        let mut state = MusicState::new();
        let first = state.process(sample_data(
            "Song",
            10.0,
            "https://music.youtube.com/watch?v=dQw4w9WgXcQ",
            "https://example.com/img.jpg",
        ));
        assert!(!first.is_paused);

        let progressed = state.process(sample_data(
            "Song",
            11.0,
            "https://music.youtube.com/watch?v=dQw4w9WgXcQ",
            "https://example.com/img.jpg",
        ));
        assert!(!progressed.is_paused);

        let paused = state.process(sample_data(
            "Song",
            11.0,
            "https://music.youtube.com/watch?v=dQw4w9WgXcQ",
            "https://example.com/img.jpg",
        ));
        assert!(paused.is_paused);
    }
}
