use serde_json::Value;
use std::cmp::Ordering;
use std::path::{Path, PathBuf};
use std::time::Duration;

const GITHUB_REPOSITORY: &str = "cihatksm/youtube-music-discord-rpc";
const GITLAB_PROJECT_ENCODED: &str = "cihatksm%2Fyoutube-music-discord-rpc";
const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateInfo {
    pub new_version: String,
    pub url: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectionProblem {
    Offline,
    ServiceUnavailable,
}

impl ConnectionProblem {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Offline => "offline",
            Self::ServiceUnavailable => "service",
        }
    }
}

fn parse_version(value: &str) -> Option<Vec<u32>> {
    let trimmed = value.trim().trim_start_matches(['v', 'V']);
    if trimmed.is_empty() {
        return None;
    }
    let mut parts = Vec::new();
    for part in trimmed.split('.') {
        let digits: String = part.chars().take_while(|c| c.is_ascii_digit()).collect();
        if digits.is_empty() {
            return None;
        }
        parts.push(digits.parse::<u32>().ok()?);
    }
    if parts.is_empty() { None } else { Some(parts) }
}

fn compare_versions(a: &str, b: &str) -> Option<Ordering> {
    let mut left = parse_version(a)?;
    let mut right = parse_version(b)?;
    let len = left.len().max(right.len());
    left.resize(len, 0);
    right.resize(len, 0);
    Some(left.cmp(&right))
}

fn is_newer(candidate: &str, current: &str) -> bool {
    matches!(
        compare_versions(candidate, current),
        Some(Ordering::Greater)
    )
}

fn is_setup_asset(name: &str) -> bool {
    let lower = name.to_lowercase();
    lower.ends_with("-setup.exe") || lower.ends_with("setup.exe")
}

fn agent() -> ureq::Agent {
    let tls = ureq::tls::TlsConfig::builder()
        .provider(ureq::tls::TlsProvider::NativeTls)
        .build();
    let config = ureq::config::Config::builder()
        .timeout_global(Some(Duration::from_secs(10)))
        .tls_config(tls)
        .build();
    ureq::Agent::new_with_config(config)
}

fn get_text(agent: &ureq::Agent, url: &str, headers: &[(&str, &str)]) -> Result<String, String> {
    let mut request = agent.get(url);
    for (name, value) in headers {
        request = request.header(*name, *value);
    }
    let mut response = request.call().map_err(|err| err.to_string())?;
    response
        .body_mut()
        .read_to_string()
        .map_err(|err| err.to_string())
}

fn parse_github_release(text: &str) -> Option<UpdateInfo> {
    let value: Value = serde_json::from_str(text).ok()?;
    if value.get("draft").and_then(Value::as_bool) == Some(true)
        || value.get("prerelease").and_then(Value::as_bool) == Some(true)
    {
        return None;
    }
    let tag = value.get("tag_name")?.as_str()?;
    let version = tag.trim_start_matches(['v', 'V']);
    if !is_newer(version, CURRENT_VERSION) {
        return None;
    }
    let assets = value.get("assets")?.as_array()?;
    for asset in assets {
        let name = asset.get("name").and_then(Value::as_str).unwrap_or("");
        if !is_setup_asset(name) {
            continue;
        }
        if let Some(url) = asset.get("browser_download_url").and_then(Value::as_str) {
            return Some(UpdateInfo {
                new_version: version.to_string(),
                url: url.to_string(),
            });
        }
    }
    None
}

fn parse_gitlab_releases(text: &str) -> Option<UpdateInfo> {
    let value: Value = serde_json::from_str(text).ok()?;
    let releases = value.as_array()?;
    let mut best: Option<(Vec<u32>, UpdateInfo)> = None;

    for release in releases {
        let Some(tag) = release.get("tag_name").and_then(Value::as_str) else {
            continue;
        };
        let version = tag.trim_start_matches(['v', 'V']);
        if !is_newer(version, CURRENT_VERSION) {
            continue;
        }
        let Some(links) = release
            .get("assets")
            .and_then(|assets| assets.get("links"))
            .and_then(Value::as_array)
        else {
            continue;
        };
        for link in links {
            let name = link.get("name").and_then(Value::as_str).unwrap_or("");
            if !is_setup_asset(name) {
                continue;
            }
            let url = link
                .get("direct_asset_url")
                .and_then(Value::as_str)
                .or_else(|| link.get("url").and_then(Value::as_str));
            let Some(url) = url.filter(|url| url.starts_with("http")) else {
                continue;
            };
            let Some(parsed) = parse_version(version) else {
                continue;
            };
            let is_better = best
                .as_ref()
                .map(|(current, _)| parsed > *current)
                .unwrap_or(true);
            if is_better {
                best = Some((
                    parsed,
                    UpdateInfo {
                        new_version: version.to_string(),
                        url: url.to_string(),
                    },
                ));
            }
            break;
        }
    }

    best.map(|(_, info)| info)
}

fn github_latest(agent: &ureq::Agent) -> Result<Option<UpdateInfo>, String> {
    let url = format!("https://api.github.com/repos/{GITHUB_REPOSITORY}/releases/latest");
    let text = get_text(
        agent,
        &url,
        &[
            ("User-Agent", "ytmusic-discord-rpc"),
            ("Accept", "application/vnd.github+json"),
        ],
    )?;
    Ok(parse_github_release(&text))
}

fn gitlab_latest(agent: &ureq::Agent) -> Result<Option<UpdateInfo>, String> {
    let url = format!(
        "https://gitlab.com/api/v4/projects/{GITLAB_PROJECT_ENCODED}/releases?order_by=released_at&sort=desc&per_page=10"
    );
    let text = get_text(agent, &url, &[("Accept", "application/json")])?;
    Ok(parse_gitlab_releases(&text))
}

fn probe_tcp(host: &str, port: u16, timeout: Duration) -> bool {
    use std::net::{TcpStream, ToSocketAddrs};
    let Ok(addresses) = (host, port).to_socket_addrs() else {
        return false;
    };
    for address in addresses.take(3) {
        if TcpStream::connect_timeout(&address, timeout).is_ok() {
            return true;
        }
    }
    false
}

pub fn check_internet_connection() -> Result<(), ConnectionProblem> {
    #[cfg(debug_assertions)]
    {
        use std::sync::atomic::{AtomicBool, Ordering};
        static SIMULATED_ONCE: AtomicBool = AtomicBool::new(false);
        if std::env::var("YTM_SIMULATE_OFFLINE").ok().as_deref() == Some("1") {
            return Err(ConnectionProblem::Offline);
        }
        if std::env::var("YTM_SIMULATE_SERVICE_DOWN").ok().as_deref() == Some("1") {
            return Err(ConnectionProblem::ServiceUnavailable);
        }
        if std::env::var("YTM_SIMULATE_OFFLINE_ONCE").ok().as_deref() == Some("1")
            && !SIMULATED_ONCE.swap(true, Ordering::SeqCst)
        {
            return Err(ConnectionProblem::Offline);
        }
    }

    let timeout = Duration::from_secs(4);
    if probe_tcp("music.youtube.com", 443, timeout) {
        return Ok(());
    }
    if probe_tcp("www.google.com", 443, timeout) {
        return Err(ConnectionProblem::ServiceUnavailable);
    }
    Err(ConnectionProblem::Offline)
}

pub fn check_for_update() -> Result<Option<UpdateInfo>, String> {
    let agent = agent();
    let results = [github_latest(&agent), gitlab_latest(&agent)];
    let mut any_success = false;
    let mut best: Option<UpdateInfo> = None;

    for result in results {
        if let Ok(candidate) = result {
            any_success = true;
            if let Some(candidate) = candidate {
                let is_better = best
                    .as_ref()
                    .map(|current| is_newer(&candidate.new_version, &current.new_version))
                    .unwrap_or(true);
                if is_better {
                    best = Some(candidate);
                }
            }
        }
    }

    if !any_success {
        return Err("Update servers could not be reached".to_string());
    }
    Ok(best)
}

pub fn download_update(info: &UpdateInfo) -> Result<PathBuf, String> {
    let agent = agent();
    let mut response = agent
        .get(&info.url)
        .header("User-Agent", "ytmusic-discord-rpc")
        .call()
        .map_err(|err| err.to_string())?;
    let bytes = response
        .body_mut()
        .read_to_vec()
        .map_err(|err| err.to_string())?;

    if bytes.len() < 2 || &bytes[0..2] != b"MZ" {
        return Err("Downloaded file is not a valid installer".to_string());
    }

    let safe_version: String = info
        .new_version
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let path = std::env::temp_dir().join(format!("Youtube Music-v{safe_version}-Setup.exe"));
    std::fs::write(&path, &bytes).map_err(|err| err.to_string())?;
    Ok(path)
}

pub fn launch_installer(path: &Path) -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        std::process::Command::new(path)
            .arg("/S")
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map(|_| ())
            .map_err(|err| err.to_string())
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        Err("Automatic installation is only supported on Windows".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_connection_problems_to_ui_keys() {
        assert_eq!(ConnectionProblem::Offline.as_str(), "offline");
        assert_eq!(ConnectionProblem::ServiceUnavailable.as_str(), "service");
    }

    #[test]
    fn compares_versions() {
        assert_eq!(parse_version("v1.0.0"), Some(vec![1, 0, 0]));
        assert_eq!(parse_version("2.3"), Some(vec![2, 3]));
        assert_eq!(parse_version("invalid"), None);
        assert!(is_newer("1.0.1", "1.0.0"));
        assert!(is_newer("1.1.0", "1.0.9"));
        assert!(!is_newer("1.0.0", "1.0.0"));
        assert!(!is_newer("0.2.6", "1.0.0"));
    }

    #[test]
    fn parses_github_release() {
        let json = r#"{
            "tag_name": "v9.1.0",
            "draft": false,
            "prerelease": false,
            "assets": [
                { "name": "notes.txt", "browser_download_url": "https://example.com/notes.txt" },
                { "name": "Youtube Music Discord RPC-v9.1.0-Setup.exe", "browser_download_url": "https://example.com/setup.exe" }
            ]
        }"#;
        let info = parse_github_release(json).expect("release");
        assert_eq!(info.new_version, "9.1.0");
        assert_eq!(info.url, "https://example.com/setup.exe");
    }

    #[test]
    fn ignores_prerelease_and_older_github_versions() {
        let prerelease = r#"{
            "tag_name": "v9.0.0",
            "draft": false,
            "prerelease": true,
            "assets": [{ "name": "app-setup.exe", "browser_download_url": "https://example.com/setup.exe" }]
        }"#;
        assert!(parse_github_release(prerelease).is_none());

        let older = r#"{
            "tag_name": "v0.1.0",
            "draft": false,
            "prerelease": false,
            "assets": [{ "name": "app-setup.exe", "browser_download_url": "https://example.com/setup.exe" }]
        }"#;
        assert!(parse_github_release(older).is_none());
    }

    #[test]
    fn parses_gitlab_releases() {
        let json = r#"[
            {
                "tag_name": "v1.2.0",
                "assets": {
                    "links": [
                        { "name": "readme", "url": "https://example.com/readme" },
                        { "name": "YouTube Music Discord RPC-v1.2.0-Setup.exe", "url": "https://example.com/gitlab-setup.exe" }
                    ]
                }
            }
        ]"#;
        let info = parse_gitlab_releases(json).expect("release");
        assert_eq!(info.new_version, "1.2.0");
        assert_eq!(info.url, "https://example.com/gitlab-setup.exe");
    }
}
