use base64::Engine;
use serde_json::Value;
use std::time::Duration;

const REPOSITORY_NAME: &str = "cihatksm/youtube-music-discord-rpc";
const APP_LONGNAME: &str = "Youtube Music Discord RPC";
const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Clone)]
pub struct UpdateInfo {
    pub new_version: String,
    pub url: String,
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

fn get_text(agent: &ureq::Agent, url: &str) -> Option<String> {
    let mut response = agent.get(url).call().ok()?;
    response.body_mut().read_to_string().ok()
}

pub fn check_for_update() -> Option<UpdateInfo> {
    let agent = agent();
    let project_encoded = percent_encode(REPOSITORY_NAME);
    let repository_url = format!("https://gitlab.com/api/v4/projects/{project_encoded}");
    let repository: Value = serde_json::from_str(&get_text(&agent, &repository_url)?).ok()?;

    if repository
        .get("path_with_namespace")
        .and_then(|v| v.as_str())
        != Some(REPOSITORY_NAME)
    {
        return None;
    }

    let package_api_url = format!("{repository_url}/repository/files/package.json?ref=main");
    let package_fetch = get_text(&agent, &package_api_url)?;
    let package_data: Value = serde_json::from_str(&package_fetch).ok()?;
    let content = package_data.get("content")?.as_str()?;
    let cleaned: String = content.chars().filter(|c| !c.is_whitespace()).collect();
    let decoded = base64::engine::general_purpose::STANDARD
        .decode(cleaned)
        .ok()?;
    let package_json: Value = serde_json::from_slice(&decoded).ok()?;
    let new_version = package_json.get("version")?.as_str()?.to_string();

    if new_version == CURRENT_VERSION {
        return None;
    }

    let setup_relative = format!("versions/{APP_LONGNAME}-v{new_version}-Setup.exe");
    let setup_api_url = format!(
        "{repository_url}/repository/files/{}?ref=main",
        percent_encode(&setup_relative)
    );
    get_text(&agent, &setup_api_url)?;

    Some(UpdateInfo {
        url: format!(
            "https://gitlab.com/{REPOSITORY_NAME}/-/raw/main/versions/{}",
            percent_encode(&format!("{APP_LONGNAME}-v{new_version}-Setup.exe"))
        ) + "?ref_type=heads&inline=false",
        new_version,
    })
}

pub fn show_update_dialog(info: &UpdateInfo, lang: &str) {
    let result = rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Info)
        .set_title(APP_LONGNAME)
        .set_description(format!(
            "{}\n\n{}: {CURRENT_VERSION}\n{}: {}",
            crate::i18n::tr(lang, "update_message"),
            crate::i18n::tr(lang, "update_current"),
            crate::i18n::tr(lang, "update_new"),
            info.new_version
        ))
        .set_buttons(rfd::MessageButtons::YesNo)
        .show();

    if matches!(result, rfd::MessageDialogResult::Yes) {
        let _ = open::that(&info.url);
    }
}
