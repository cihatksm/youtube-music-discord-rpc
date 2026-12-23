# Security

## Secrets

- Secrets never enter the repo, specs, prompts, or chat. `.env` is gitignored; provide `.env.example`.
- Agents never print secret values, even when debugging.
- Projede Discord client ID'leri ve genel API adresleri dışında gizli anahtar tutulmaz; kullanıcının
  YouTube oturumu WebView2 profilinde kalır, uygulama bu çerez/token'ları okumaz veya dışarı göndermez.
- Kullanıcı ayar dosyası ve yedekleri kullanıcı verisi sayılır; loglara/chat'e ham içerik yazılmaz.

## Input & output

- Dışarıdan gelen her ayar/yedek `sanitize_config` ile doğrulanır: pencere ölçüleri, opaklık, ekolayzer
  bantları ve bilinmeyen değerler güvenli aralıklara kırpılır.
- WebView sayfaları arası iletişim JSON mesajlarıyla sınırlıdır; gelen mesaj türü ve alanları
  beklenen şemaya göre işlenir, bilinmeyen aksiyonlar yok sayılır.
- DOM'dan okunan parça bilgileri kullanıcıya/Discord'a aktarılmadan önce normalize/temizlenir;
  HTML'e kullanıcı verisi yazılırken mevcut `textContent`/kaçış desenleri korunur.
- Toast XML'i (`system.rs`) özel karakterler için kaçırılır; dosya/URL yolları yalnızca uygulamanın
  beklediği biçimde üretilir.
- Güncelleme kaynakları sabit GitHub/GitLab depo adresleridir; indirilen installer yalnızca
  `updates.rs` akışından, doğrulanan sürüm/asset adıyla çalıştırılır.
- Hata mesajları kullanıcıya çevrilmiş genel mesaj olarak gösterilir; dosya yolları, token veya
  ağ ayrıntıları sızdırılmaz.

## AuthN / AuthZ

- Uygulama tek kullanıcılı yerel masaüstü uygulamasıdır; sunucu tarafı yetkilendirme yoktur.
- Tek örnek kilidi (`Local\com.cihatksm.youtube-music-discord-rpc-single-instance`) aynı kullanıcı
  oturumunda ikinci örneği engeller.
- Discord IPC yalnızca yerel named pipe üzerinden çalışır; uzaktan bağlantı kabul edilmez.
- Yükseltilmiş yetki istenmez; installer kullanıcı bazlı `%LOCALAPPDATA%\Programs\Youtube Music`
  klasörüne kurar.

## Dependencies

- Yeni Rust bağımlılığı eklemek insan onayı gerektirir; lisans (MIT uyumlu), bakım durumu ve bilinen
  güvenlik açıkları kontrol edilir; mümkünse mevcut bağımlılıklar tercih edilir.
- Bağımlılıklar `Cargo.toml`/`Cargo.lock` ile sabitlenir; sürüm yükseltmeleri ayrı iş olarak ele alınır.
- JavaScript tarafında üçüncü taraf paket kullanılmaz; `node` yalnızca geliştirme/doğrulama aracıdır.
- Installer derlemesi NSIS 3.11 ile yapılır; harici indirme veya script çalıştırma eklenmez.

## Review lens

Security is a mandatory dimension of every independent review (see `prompts/review.md`), not a
separate afterthought phase.
