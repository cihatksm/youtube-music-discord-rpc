pub fn normalize_lang(lang: &str) -> &'static str {
    if lang.eq_ignore_ascii_case("tr") || lang.to_lowercase().starts_with("tr") {
        "tr"
    } else {
        "en"
    }
}

pub fn tr(lang: &str, key: &str) -> &'static str {
    let turkish = normalize_lang(lang) == "tr";
    match (turkish, key) {
        (false, "tray_open") => "Open Main Window",
        (true, "tray_open") => "Ana Pencereyi Aç",

        (false, "tray_settings") => "Settings...",
        (true, "tray_settings") => "Ayarlar...",

        (false, "tray_shortcuts") => "Shortcuts",
        (true, "tray_shortcuts") => "Kısayollar",

        (false, "tray_shortcut_main") => "Main Window: Ctrl+Shift+M",
        (true, "tray_shortcut_main") => "Ana Pencere: Ctrl+Shift+M",

        (false, "tray_show_music") => "Show Youtube Music Button",
        (true, "tray_show_music") => "YouTube Music Butonunu Göster",

        (false, "tray_show_ad") => "Show Ad Button",
        (true, "tray_show_ad") => "Reklam Butonunu Göster",

        (false, "tray_exit") => "Exit",
        (true, "tray_exit") => "Çıkış",

        (false, "tray_tooltip") => "YouTube Music Discord RPC - Running",
        (true, "tray_tooltip") => "YouTube Music Discord RPC - Çalışıyor",

        (false, "dialog_playing_title") => "YouTube Music Playing",
        (true, "dialog_playing_title") => "YouTube Music Çalıyor",

        (false, "dialog_playing_message") => {
            "Music is currently playing. Are you sure you want to exit the application?"
        }
        (true, "dialog_playing_message") => {
            "Müzik şu anda çalıyor. Uygulamadan çıkmak istediğinizden emin misiniz?"
        }

        (false, "dialog_playing_prefix") => "Playing",
        (true, "dialog_playing_prefix") => "Çalıyor",

        (false, "unknown_artist") => "Unknown",
        (true, "unknown_artist") => "Bilinmiyor",

        (false, "update_message") => "New version is available!",
        (true, "update_message") => "Yeni sürüm mevcut!",

        (false, "update_current") => "Current version",
        (true, "update_current") => "Mevcut sürüm",

        (false, "update_new") => "New version",
        (true, "update_new") => "Yeni sürüm",

        (_, _) => "",
    }
}
