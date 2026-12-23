# Conventions

## Language

- Chat language (interviews, sessions): Türkçe
- Document language (docs/, specs, plans, ADRs, review and verify reports): Türkçe
- Always English (protocol, not prose): ANEW core files, template headings and field labels,
  `Status:` values (Draft / Approved / In progress / Shipped), `Approved by / on:`, `Source:`,
  `Lane:` and its value `bug`.
- Code identifiers, branch names, commit messages: English
- Agent messages (handoff summaries, refusals, `Next:` lines): chat language; command names, file
  paths and protocol fields verbatim.
- Kullanıcıya görünen arayüz metinleri: `settings.html`/`titlebar.html`/`widget.html`/`network.html`
  içindeki EN/TR sözlükleri ve `i18n.rs` anahtarları üzerinden; serbest metin eklenmez.

## Language & framework versions

- Rust stable, edition 2024; bağımlılıklar `Cargo.toml` ve `Cargo.lock` ile sabitlenir.
- Masaüstü hedefi: Windows 10/11 + Microsoft Edge WebView2 Runtime; UI `tao` 0.38 + `wry` 0.58.
- JavaScript: WebView2 içinde çalışan bağımsız `src/inject.js`; sözdizimi `node --check` ile doğrulanır.
- Installer: NSIS 3.11 (`installer.nsi`); Node.js yalnızca sözdizimi/doğrulama betikleri için kullanılır,
  çalışma zamanı bağımlılığı değildir.

## Naming

- Rust modülleri/dosyaları `snake_case`; yapılar `PascalCase`; fonksiyonlar `snake_case`.
- HTML dosyaları küçük harf (`titlebar.html`, `settings.html`, `equalizer.html`, `widget.html`,
  `network.html`); JS değişkenleri `camelCase`.
- Config JSON alanları eski Electron sürümüyle uyumlu `camelCase` adları korur (`musicMax`,
  `imageUrl`, `discordEnabled`, `alwaysOnTop` vb.) ve serde `rename` ile eşlenir.
- Test adları davranışı anlatan `snake_case`; Rust testleri ilgili modül içindeki `#[cfg(test)]`
  bloğunda tutulur.
- Commit mesajları Conventional Commits + plan referansı (`fix(discord): ... [plan 0001/fix-1]`).

## Error handling

- Sınır fonksiyonları `Result<T, String>` veya `Option<T>` döner; kullanıcı akışında panik yoktur.
- Dosya/registry/HTTP hataları sessizce yutulmaz; geliştirici logu `log_dev(is_dev, ...)` ile
  yazılır, kullanıcıya gösterilecek hata ilgili dile çevrilir.
- JS tarafında DOM elemanı bulunamaması normal akıştır; opsiyonel okumalar `try/catch` veya
  güvenli `?.` ile yapılır, host'a yalnızca doğrulanmış veri gider.
- Config okuma başarısızsa varsayılan `Config::default()` kullanılır; bilinmeyen alanlar serde
  varsayılanlarıyla tolere edilir.

## Data rules

- Yapılandırma yolu: `%APPDATA%/com.cihatksm.youtube-music-discord-rpc/config.json`.
- `MusicData.times` değerleri sonlu ve negatif olmayan sayılara temizlenir; `musicMax <= 0` ise
  `musicNow` da `0` kabul edilir; `musicNow > musicMax` ise `musicMax`'a kırpılır.
- Toplam süre YouTube Music oynatıcı verisinden (`#movie_player` → `videoDetails.lengthSeconds`)
  birincil olarak alınır; ilerleme/konum öncelikle HTML5 medya öğesinden (`currentTime`,
  `readyState`) okunur, medya hazır değilse uydurma değer üretilmez.
- Ekolayzer bantları `[-12, 12]` dB'ye, pencere ölçüleri en az `200x200`'e, opaklık `[0,1]` aralığına
  kırpılır (`sanitize_config`).
- Tarih/saat değerleri Discord epoch milisaniyesiyle (`now_ms`) hesaplanır; süre saniye cinsidir.

## Known traps

- Playlist otomatik geçişinde DOM slider/time-info önceki şarkıyı gösterebilir - süre/ilerleme için
  medya öğesini kaynak al, süre bilinmiyorsa timestamp gönderme - from v1.0.11.
- Yeni şarkı geçici olarak `paused` gelebilir - track-change yolunda da pause kontrolü yap ve
  timestamp üretme - from v1.0.11.
- Windows Git'te script'lerin çalıştırma biti yoktur - `git add --chmod=+x scripts/... docs/ci/pre-push`
  kullan - from bootstrap.
- WebView2 üzerinde `mediaSession`/DOM durumu gecikebilir - `isPlaying` yoksa gerçek medya durumuna
  ve `mediaSession.playbackState`'e düş - from v1.0.11.
- `ureq` native-tls bazı Windows makinelerde sertifika zinciri hatası verebilir - internet testi TCP
  443 probe kullanır - from v1.0.9.
- `navigator.mediaSession.metadata` site tarafından yönetilir; enjekte script metadata'yı
  yazmamalı/geri okumamalıdır; `playbackState` yalnızca oynatma durumu fallback'i olarak
  okunabilir. Parça bilgisi için `#movie_player` `getPlayerResponse().videoDetails` ve
  `videodatachange` birincil kaynaktır, DOM yalnızca fallback'tir - from 0004.
- YouTube Music reklamları engellenmez - canlı ölçümlerde reklam bitmeden parça verisi ölçme - from
  v1.0.11.
- `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9222` yalnızca debug test aracıdır -
  üretim akışına dahil etme - from v1.0.11.

## Enforced by tooling

- `cargo fmt --check`: Rust biçimlendirmesi.
- `node --check src/inject.js`: enjekte edilen JS sözdizimi.
- `node --test tests/inject.test.mjs`: enjekte edilen JS metadata/oynatma davranış testleri.
- `cargo test`: model/migrasyon, zaman senkronu, Discord payload/pause, güncelleme ve internet
  testleri.
- `./scripts/doctor` / `./scripts/ci`: ANEW yapısı, spec/plan kapıları, test/kanıt kuralları.
- Testler korumalıdır; assert zayıflatma/silme/skip yasaktır.
