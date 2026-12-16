pub const APP_AUMID: &str = "com.cihatksm.youtube-music-discord-rpc";
const RUN_VALUE_NAME: &str = "YouTube Music Discord RPC";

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
            "YouTube Music Discord RPC",
            "/f",
        ]);
        if let Ok(exe) = std::env::current_exe() {
            let icon = exe.display().to_string();
            let _ = run_reg(&[
                "add", &key, "/v", "IconUri", "/t", "REG_SZ", "/d", &icon, "/f",
            ]);
        }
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
        if image_url.starts_with("https://") || image_url.starts_with("http://") {
            visual.push_str("<image placement=\"hero\" src=\"");
            visual.push_str(&xml_escape(image_url));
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
}
