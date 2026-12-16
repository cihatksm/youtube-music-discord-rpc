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
        (true, "tray_show_music") => "Youtube Music Butonunu Göster",

        (false, "tray_show_ad") => "Show Ad Button",
        (true, "tray_show_ad") => "Reklam Butonunu Göster",

        (false, "tray_now_playing_none") => "Not playing",
        (true, "tray_now_playing_none") => "Çalmıyor",

        (false, "tray_equalizer") => "Equalizer",
        (true, "tray_equalizer") => "Ekolayzer",

        (false, "tray_prev") => "Previous Track",
        (true, "tray_prev") => "Önceki Parça",

        (false, "tray_play") => "Play",
        (true, "tray_play") => "Oynat",

        (false, "tray_pause") => "Pause",
        (true, "tray_pause") => "Duraklat",

        (false, "tray_next") => "Next Track",
        (true, "tray_next") => "Sonraki Parça",

        (false, "tray_copy_link") => "Copy Song Link",
        (true, "tray_copy_link") => "Şarkı Bağlantısını Kopyala",

        (false, "tray_open_song") => "Open in Browser",
        (true, "tray_open_song") => "Tarayıcıda Aç",

        (false, "tray_playing_prefix") => "Playing",
        (true, "tray_playing_prefix") => "Çalıyor",

        (false, "tray_paused_prefix") => "Paused",
        (true, "tray_paused_prefix") => "Duraklatıldı",

        (false, "backup_export_title") => "Export Settings",
        (true, "backup_export_title") => "Ayarları Dışa Aktar",

        (false, "backup_import_title") => "Import Settings",
        (true, "backup_import_title") => "Ayarları İçe Aktar",

        (false, "tray_exit") => "Exit",
        (true, "tray_exit") => "Çıkış",

        (false, "tray_tooltip") => "Youtube Music - Running",
        (true, "tray_tooltip") => "Youtube Music - Çalışıyor",

        (false, "single_instance_message") => {
            "Youtube Music is already running.\n\nCheck the system tray to open the existing window."
        }
        (true, "single_instance_message") => {
            "Youtube Music zaten çalışıyor.\n\nMevcut pencereyi açmak için sistem tepsisini kontrol edin."
        }

        (false, "dialog_playing_title") => "Youtube Music Playing",
        (true, "dialog_playing_title") => "Youtube Music Çalıyor",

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
