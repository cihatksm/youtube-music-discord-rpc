# Architecture

## System overview

Youtube Music, Windows 10/11 için Rust (edition 2024) ile yazılmış tek ikililik (monolit)
bir masaüstü uygulamasıdır. `tao` pencere olay döngüsünü, `wry` ise WebView2 üzerinden
`https://music.youtube.com` adresini ve yerel HTML arayüz sayfalarını barındırır. Uygulama
YouTube Music sayfasına `src/inject.js` enjekte ederek çalan parça bilgisini toplar; Discord
Rich Presence verisi manuel Discord IPC (named pipe) üzerinden gönderilir. Ekolayzer/ses zinciri
WebView içinde Web Audio ile, sistem entegrasyonları (tray, kısayollar, bildirimler, ses
karıştırıcısı markalama, tek örnek kilidi, otomatik başlatma) Windows API'leriyle yapılır.
Güncelleme kontrolü ve sessiz kurulum `updates.rs` + NSIS installer (`installer.nsi`) ile yürütülür.

## Modules / components and ownership

| Module | Single responsibility | Owns |
|---|---|---|
| `src/main.rs` | Uygulama durumu, pencere/WebView yaşam döngüsü, olay yönlendirme, ayarlar/ekolayzer/widget/güncelleme/ağ overlay akışları, tray ve kısayollar | `AppState`, pencere ve WebView örnekleri, kullanıcı ayarı değişikliklerinin uygulanması |
| `src/config.rs` | Yapılandırma yolunu çözümleme, okuma/yazma, varsayılan pencere ölçüleri | `%APPDATA%/com.cihatksm.youtube-music-discord-rpc/config.json`, `SharedConfig` |
| `src/models.rs` | Serde veri modelleri, eski ayar uyumluluğu/migrasyon, ekolayzer bant sınırlama | `Config`, `MusicData`, `Times`, `WindowBounds`, `WidgetPosition` |
| `src/music.rs` | Gelen parça verisini işleme, süre/ilerleme temizleme, albüm kapağı çözümleme ve önbellek | `MusicState`, `UpdateOutcome`, `FetchRequest` |
| `src/discord.rs` | Discord IPC bağlantısı, presence durumu, zaman damgası/ilerleme çapaları, pause ve repeat/shuffle rozetleri | Discord named pipe istemcisi, `PresenceState`, `PresenceOptions`, `DiscordCommand` |
| `src/inject.js` | YouTube Music DOM/medya öğesi okuma, başlık çubuğu ve widget'a veri gönderme, Web Audio ekolayzer/boost/normalizer zinciri, görünür ad düzeltmeleri | Sayfa içi scraper durumu, Web Audio düğümleri, localStorage ekolayzer senkronu |
| `src/system.rs` | Windows sistem entegrasyonları: tek örnek mutex'i, uyarı penceresi, tray/otomatik başlatma registry, AUMID, WinRT toast, ses oturumu markalama, pencere opaklığı | Windows registry değerleri, tek örnek kilidi, ses oturumu etiketleri |
| `src/updates.rs` | GitHub/GitLab release kontrolü, TCP internet testi, güncelleme indirme, installer başlatma | Güncelleme bilgisi, indirilen installer yolu, bağlantı sorunu türleri |
| `src/i18n.rs` | Tray/dialog/tek örnek metinlerinin EN/TR çevirisi | Çeviri anahtarları |
| `src/thumbbar.rs` | Windows görev çubuğu thumbnail medya butonları | Görev çubuğu düğmeleri ve pencere prosedürü kancası |
| `src/*.html` | Başlık çubuğu, ayarlar, ekolayzer, widget ve ağ overlay arayüzleri | Kendi görünüm durumları; ana süreçle yalnızca JSON mesajlarıyla konuşurlar |
| `build.rs` | Windows exe ikonu, manifest ve sürüm kaynakları | Gömülü Windows kaynakları |
| `installer.nsi` | NSIS kurulum/kaldırma, kısayollar, registry, sessiz kurulum ve otomatik yeniden başlatma | Kurulum klasörü, kısayollar, AUMID kayıtları |

## Communication rules

- WebView sayfaları Rust'a yalnızca `window.ipc.postMessage(JSON)` ile mesaj gönderir; Rust
  sayfalara `evaluate_script` ile JSON payload'ları ve tekil aksiyon çağrıları iletir.
- `inject.js` Rust'a parça verisini JSON olarak yollar; Rust `MusicState::process` sonucunu
  başlık çubuğu, widget, Discord worker'ı, tray ve bildirim akışlarına dağıtır.
- Ana iş parçacığı olayları `tao::event::EventLoopProxy<UserEvent>` üzerinden kuyruğa alır;
  Discord worker'ı kanal (`mpsc`) ile komut alır; paylaşılan ayarlar `Arc<Mutex<Config>>`
  üzerinden okunur/yazılır.
- Platforma özel kod `#[cfg(windows)]` arkasında tutulur; HTML sayfaları doğrudan dosya
  sistemi, registry veya Discord IPC'ye erişmez.

## Forbidden dependencies (make them testable)

- `discord.rs`, `updates.rs`, `system.rs` ve `models.rs` UI/WebView ayrıntılarına bağımlı olmamalı;
  veri ve komut arayüzleri üzerinden çalışmalı.
- `inject.js` Discord'a, dosya sistemine veya güncelleme akışına doğrudan erişmemeli; yalnızca
  sayfa verisini toplayıp host'a mesaj göndermeli.
- HTML görünümleri başka bir görünümün DOM'unu veya ayar dosyasını doğrudan değiştirmemeli;
  senkronizasyon ana süreçteki `sync_*`/`apply_*` fonksiyonlarından yapılmalı.
- `models.rs`/`config.rs` WebView veya Windows pencere öğelerine bağımlı olmamalı.

## Deliberately out of scope

- Reklam engelleme/atlatma/gizleme (kesinlikle yasak; kullanıcı kuralı).
- Senkron şarkı sözleri.
- Çalma geçmişi ve istatistikler.
- Last.fm / ListenBrainz scrobbling.
- Kuyruk görünümü.
- Resmi Linux/macOS dağıtımı (mevcut sürüm Windows-only).
