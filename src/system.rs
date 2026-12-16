pub const APP_AUMID: &str = "com.cihatksm.youtube-music-discord-rpc";
const APP_DISPLAY_NAME: &str = "Youtube Music";
const RUN_VALUE_NAME: &str = "Youtube Music";
const LEGACY_RUN_VALUE_NAME: &str = "YouTube Music Discord RPC";
const SINGLE_INSTANCE_MUTEX: &str = "Local\\com.cihatksm.youtube-music-discord-rpc-single-instance";

pub struct SingleInstanceGuard {
    #[cfg(windows)]
    handle: Option<windows::Win32::Foundation::HANDLE>,
}

impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        #[cfg(windows)]
        if let Some(handle) = self.handle.take() {
            use windows::Win32::Foundation::CloseHandle;
            unsafe {
                let _ = CloseHandle(handle);
            }
        }
    }
}

pub fn show_warning_dialog(title: &str, message: &str) {
    #[cfg(windows)]
    {
        use windows::Win32::UI::WindowsAndMessaging::{
            FindWindowW, HWND_TOPMOST, MB_ICONWARNING, MB_OK, MB_SETFOREGROUND, MB_TOPMOST,
            MessageBoxW, SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW, SetForegroundWindow, SetWindowPos,
        };
        use windows::core::PCWSTR;

        let title: Vec<u16> = title.encode_utf16().chain(std::iter::once(0)).collect();
        let message: Vec<u16> = message.encode_utf16().chain(std::iter::once(0)).collect();
        let dialog_title: Vec<u16> = title.clone();
        std::thread::spawn(move || {
            let class: Vec<u16> = "#32770\0".encode_utf16().collect();
            for _ in 0..50 {
                std::thread::sleep(std::time::Duration::from_millis(50));
                unsafe {
                    if let Ok(hwnd) =
                        FindWindowW(PCWSTR(class.as_ptr()), PCWSTR(dialog_title.as_ptr()))
                    {
                        let _ = SetWindowPos(
                            hwnd,
                            Some(HWND_TOPMOST),
                            0,
                            0,
                            0,
                            0,
                            SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW,
                        );
                        let _ = SetForegroundWindow(hwnd);
                        break;
                    }
                }
            }
        });
        unsafe {
            MessageBoxW(
                None,
                PCWSTR(message.as_ptr()),
                PCWSTR(title.as_ptr()),
                MB_OK | MB_ICONWARNING | MB_SETFOREGROUND | MB_TOPMOST,
            );
        }
    }
    #[cfg(not(windows))]
    {
        let _ = rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Warning)
            .set_title(title)
            .set_description(message)
            .set_buttons(rfd::MessageButtons::Ok)
            .show();
    }
}

pub fn acquire_single_instance() -> Option<SingleInstanceGuard> {
    #[cfg(windows)]
    {
        use windows::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError};
        use windows::Win32::System::Threading::CreateMutexW;
        use windows::core::PCWSTR;

        let name: Vec<u16> = SINGLE_INSTANCE_MUTEX
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        unsafe {
            let handle = match CreateMutexW(None, false, PCWSTR(name.as_ptr())) {
                Ok(handle) => handle,
                Err(_) => return Some(SingleInstanceGuard { handle: None }),
            };
            if GetLastError() == ERROR_ALREADY_EXISTS {
                let _ = CloseHandle(handle);
                return None;
            }
            Some(SingleInstanceGuard {
                handle: Some(handle),
            })
        }
    }
    #[cfg(not(windows))]
    {
        Some(SingleInstanceGuard {})
    }
}

#[cfg(windows)]
fn hidden_command(program: &str) -> std::process::Command {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x08000000;
    let mut command = std::process::Command::new(program);
    command.creation_flags(CREATE_NO_WINDOW);
    command
}

#[cfg(windows)]
fn run_reg(args: &[&str]) -> bool {
    hidden_command("reg")
        .args(args)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}

pub fn set_launch_at_startup(enabled: bool) {
    #[cfg(windows)]
    {
        let key = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
        run_reg(&["delete", key, "/v", LEGACY_RUN_VALUE_NAME, "/f"]);
        if enabled {
            if let Ok(exe) = std::env::current_exe() {
                let value = format!("\"{}\" --minimized", exe.display());
                run_reg(&[
                    "add",
                    key,
                    "/v",
                    RUN_VALUE_NAME,
                    "/t",
                    "REG_SZ",
                    "/d",
                    &value,
                    "/f",
                ]);
            }
        } else {
            run_reg(&["delete", key, "/v", RUN_VALUE_NAME, "/f"]);
        }
    }
    #[cfg(not(windows))]
    {
        let _ = enabled;
    }
}

fn app_icon_file() -> Option<std::path::PathBuf> {
    let mut candidates = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("assets").join("icon.png"));
            candidates.push(dir.join("icon.png"));
            if let Some(parent) = dir.parent() {
                candidates.push(parent.join("assets").join("icon.png"));
            }
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd.join("assets").join("icon.png"));
    }
    candidates.push(
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("assets")
            .join("icon.png"),
    );
    if let Some(found) = candidates.into_iter().find(|path| path.exists()) {
        return Some(found);
    }
    let fallback = std::env::temp_dir().join("ytmusic-discord-rpc-icon.png");
    std::fs::write(&fallback, include_bytes!("../assets/icon.png")).ok()?;
    Some(fallback)
}

fn file_uri(path: &std::path::Path) -> Option<String> {
    let raw = path.to_string_lossy().replace('\\', "/");
    if raw.is_empty() {
        return None;
    }
    let mut encoded = String::from("file:///");
    for ch in raw.chars() {
        match ch {
            ' ' => encoded.push_str("%20"),
            '#' => encoded.push_str("%23"),
            '%' => encoded.push_str("%25"),
            '?' => encoded.push_str("%3F"),
            _ => encoded.push(ch),
        }
    }
    Some(encoded)
}

fn download_cover(url: &str) -> Option<std::path::PathBuf> {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return None;
    }
    let tls = ureq::tls::TlsConfig::builder()
        .provider(ureq::tls::TlsProvider::NativeTls)
        .build();
    let config = ureq::config::Config::builder()
        .timeout_global(Some(std::time::Duration::from_secs(5)))
        .tls_config(tls)
        .build();
    let agent = ureq::Agent::new_with_config(config);
    let mut response = agent
        .get(url)
        .header("User-Agent", "ytmusic-discord-rpc")
        .call()
        .ok()?;
    let bytes = response.body_mut().read_to_vec().ok()?;
    if bytes.len() < 100 {
        return None;
    }
    let ext = if url.contains(".png") { "png" } else { "jpg" };
    let path = std::env::temp_dir().join(format!("ytmusic-discord-rpc-cover.{ext}"));
    std::fs::write(&path, bytes).ok()?;
    Some(path)
}

pub fn ensure_aumid_registered() {
    #[cfg(windows)]
    {
        let key = format!(r"HKCU\Software\Classes\AppUserModelId\{APP_AUMID}");
        let _ = run_reg(&[
            "add",
            &key,
            "/v",
            "DisplayName",
            "/t",
            "REG_SZ",
            "/d",
            APP_DISPLAY_NAME,
            "/f",
        ]);
        let icon = app_icon_file().unwrap_or_else(|| std::env::current_exe().unwrap_or_default());
        let icon = icon.display().to_string();
        let _ = run_reg(&[
            "add", &key, "/v", "IconUri", "/t", "REG_SZ", "/d", &icon, "/f",
        ]);
        let _ = run_reg(&[
            "add",
            &key,
            "/v",
            "ShowInSettings",
            "/t",
            "REG_DWORD",
            "/d",
            "0",
            "/f",
        ]);
    }
}

fn xml_escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

pub fn show_track_notification(title: &str, artist: &str, image_url: &str) -> Result<(), String> {
    #[cfg(windows)]
    {
        use windows::Data::Xml::Dom::XmlDocument;
        use windows::UI::Notifications::{ToastNotification, ToastNotificationManager};
        use windows::core::HSTRING;

        ensure_aumid_registered();

        let mut visual = String::new();
        visual.push_str("<text>");
        visual.push_str(&xml_escape(title));
        visual.push_str("</text>");
        if !artist.trim().is_empty() {
            visual.push_str("<text>");
            visual.push_str(&xml_escape(artist));
            visual.push_str("</text>");
        }
        if let Some(logo_uri) = app_icon_file().and_then(|path| file_uri(&path)) {
            visual.push_str("<image placement=\"appLogoOverride\" hint-crop=\"circle\" src=\"");
            visual.push_str(&xml_escape(&logo_uri));
            visual.push_str("\"/>");
        }
        if let Some(cover_uri) = download_cover(image_url).and_then(|path| file_uri(&path)) {
            visual.push_str("<image placement=\"hero\" src=\"");
            visual.push_str(&xml_escape(&cover_uri));
            visual.push_str("\"/>");
        }
        let xml = format!(
            "<toast duration=\"short\"><visual><binding template=\"ToastGeneric\">{visual}</binding></visual></toast>"
        );

        let document = XmlDocument::new().map_err(|err| err.to_string())?;
        document
            .LoadXml(&HSTRING::from(xml))
            .map_err(|err| err.to_string())?;
        let toast =
            ToastNotification::CreateToastNotification(&document).map_err(|err| err.to_string())?;
        let notifier =
            ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(APP_AUMID))
                .map_err(|err| err.to_string())?;
        notifier.Show(&toast).map_err(|err| err.to_string())
    }
    #[cfg(not(windows))]
    {
        let _ = (title, artist, image_url);
        Err("Notifications are only supported on Windows".to_string())
    }
}

fn app_icon_ico_file() -> Option<std::path::PathBuf> {
    let mut candidates = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("assets").join("icon.ico"));
            candidates.push(dir.join("icon.ico"));
            if let Some(parent) = dir.parent() {
                candidates.push(parent.join("assets").join("icon.ico"));
            }
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd.join("assets").join("icon.ico"));
    }
    candidates.push(
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("assets")
            .join("icon.ico"),
    );
    if let Some(found) = candidates.into_iter().find(|path| path.exists()) {
        return Some(found);
    }
    let fallback = std::env::temp_dir().join("ytmusic-discord-rpc-icon.ico");
    std::fs::write(&fallback, include_bytes!("../assets/icon.ico")).ok()?;
    Some(fallback)
}

#[cfg(windows)]
fn webview_descendant_process_ids() -> Vec<u32> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
        TH32CS_SNAPPROCESS,
    };

    let my_pid = std::process::id();
    let mut entries: Vec<(u32, u32, String)> = Vec::new();
    unsafe {
        let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return Vec::new();
        };
        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        if Process32FirstW(snapshot, &mut entry).is_ok() {
            loop {
                let end = entry
                    .szExeFile
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(entry.szExeFile.len());
                let name = String::from_utf16_lossy(&entry.szExeFile[..end]);
                entries.push((
                    entry.th32ProcessID,
                    entry.th32ParentProcessID,
                    name.to_ascii_lowercase(),
                ));
                if Process32NextW(snapshot, &mut entry).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snapshot);
    }

    let mut descendants = vec![my_pid];
    loop {
        let mut added = false;
        for (pid, parent, _) in &entries {
            if descendants.contains(parent) && !descendants.contains(pid) {
                descendants.push(*pid);
                added = true;
            }
        }
        if !added {
            break;
        }
    }
    descendants.retain(|pid| *pid != my_pid);
    descendants
}

#[cfg(windows)]
fn brand_webview_audio_sessions_once(display_name: &[u16], icon_path: &[u16]) {
    use windows::Win32::Media::Audio::{
        IAudioSessionControl2, IAudioSessionManager2, IMMDeviceEnumerator, eConsole, eRender,
    };
    use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};
    use windows::core::{GUID, Interface, PCWSTR};

    let pids = webview_descendant_process_ids();
    if pids.is_empty() {
        return;
    }

    let clsid_enumerator = GUID::from_u128(0xBCDE0395_E52F_467C_8E3D_C4579291692E);
    unsafe {
        let Ok(enumerator) =
            CoCreateInstance::<_, IMMDeviceEnumerator>(&clsid_enumerator, None, CLSCTX_ALL)
        else {
            return;
        };
        let Ok(device) = enumerator.GetDefaultAudioEndpoint(eRender, eConsole) else {
            return;
        };
        let Ok(manager) = device.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) else {
            return;
        };
        let Ok(sessions) = manager.GetSessionEnumerator() else {
            return;
        };
        let count = sessions.GetCount().unwrap_or(0);
        for index in 0..count {
            let Ok(control) = sessions.GetSession(index) else {
                continue;
            };
            let Ok(control2) = control.cast::<IAudioSessionControl2>() else {
                continue;
            };
            let pid = control2.GetProcessId().unwrap_or(0);
            if !pids.contains(&pid) {
                continue;
            }
            let _ = control2.SetDisplayName(PCWSTR(display_name.as_ptr()), std::ptr::null());
            let _ = control2.SetIconPath(PCWSTR(icon_path.as_ptr()), std::ptr::null());
        }
    }
}

pub fn start_audio_session_branding() {
    #[cfg(windows)]
    {
        let display_name: Vec<u16> = format!("{APP_DISPLAY_NAME}\0").encode_utf16().collect();
        let icon_path: Vec<u16> = app_icon_ico_file()
            .map(|path| {
                path.to_string_lossy()
                    .encode_utf16()
                    .chain(std::iter::once(0))
                    .collect()
            })
            .unwrap_or_else(|| "icon.ico\0".encode_utf16().collect());
        std::thread::spawn(move || {
            use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
            unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            }
            loop {
                brand_webview_audio_sessions_once(&display_name, &icon_path);
                std::thread::sleep(std::time::Duration::from_secs(2));
            }
        });
    }
}

pub fn set_window_opacity(hwnd: isize, opacity: f64) {
    #[cfg(windows)]
    {
        use windows::Win32::Foundation::{COLORREF, HWND};
        use windows::Win32::UI::WindowsAndMessaging::{
            GWL_EXSTYLE, GetWindowLongW, LWA_ALPHA, SetLayeredWindowAttributes, SetWindowLongW,
            WS_EX_LAYERED,
        };
        let hwnd = HWND(hwnd as *mut core::ffi::c_void);
        let alpha = (opacity.clamp(0.25, 1.0) * 255.0).round() as u8;
        unsafe {
            let ex_style = GetWindowLongW(hwnd, GWL_EXSTYLE);
            if (ex_style as u32 & WS_EX_LAYERED.0) == 0 {
                SetWindowLongW(hwnd, GWL_EXSTYLE, ex_style | WS_EX_LAYERED.0 as i32);
            }
            let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), alpha, LWA_ALPHA);
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (hwnd, opacity);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_xml_text() {
        assert_eq!(
            xml_escape("A & B <C> \"D\" 'E'"),
            "A &amp; B &lt;C&gt; &quot;D&quot; &apos;E&apos;"
        );
    }

    #[test]
    fn builds_file_uri() {
        let uri = file_uri(std::path::Path::new(r"C:\Users\Test User\icon.png")).unwrap();
        assert_eq!(uri, "file:///C:/Users/Test%20User/icon.png");
    }
}
