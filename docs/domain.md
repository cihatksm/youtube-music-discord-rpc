# Domain

## Ubiquitous language

| Term | Meaning | Notes / not to be confused with |
|---|---|---|
| Parça (Track) | YouTube Music'te o an çalan video/şarkı; başlık, sanatçı, kapak, URL, süre ve ilerleme içerir | Reklam videoları parça değildir; reklam engellenmez |
| MusicData | `inject.js` → Rust → Discord/UI arasında taşınan parça verisi | `Times` alt alanı `musicMin`, `musicMax`, `musicNow` taşır |
| Presence / Activity | Discord Rich Presence etkinliği: başlık, sanatçı, kapak, butonlar, zaman damgaları | Discord tamamen kapatılabilir (`discordEnabled`) |
| Pause | Medya öğesinin gerçek oynatma durumu (`isPlaying == false` veya `navigator.mediaSession.playbackState`) | UI'daki geçici yükleme durumuyla karıştırılmamalı |
| Anchor | Discord ilerleme çubuğu için hesaplanan `start`/`end` Unix-ms zaman damgası | Süre bilinmiyorsa anchor üretilmez |
| Titlebar | Özel başlık çubuğu: marka/ana sayfa butonu, şarkı bilgisi, medya kontrolleri, ilerleme, tema/dil, ayarlar/ekolayzer/widget butonları | Şarkı yokken "Nothing playing" yazmaz, medya kontrollerini gizler |
| Widget | Yüzen mini oynatıcı penceresi; kompakt mod, kilit, tema ve sürüklenebilir konum desteği | Ana pencereyi değiştirmez |
| Equalizer | 10 bantlı Web Audio EQ + preamp + boost + normalizer + mono + limiter zinciri | Ayarlar dosyasında bantlar `[-12, 12]` dB aralığında saklanır |
| Network overlay | Açılışta yapılan internet testi başarısız olunca gösterilen tema/dil destekli uyarı ekranı | "Try again" başarıda ana sayfayı yeniden yükler; "Continue anyway" devam eder |
| Update overlay | Yeni sürüm bulunduğunda gösterilen kapatılamaz monokrom güncelleme ekranı | Sürüm kendi indirir, sessizce kurar ve yeniden başlatır |
| Görünen ad | Kullanıcıya görünen uygulama adı | Her yüzeyde **Youtube Music** olmalıdır |

## Business rules

- **BR-1:** Reklam engelleme/atlatma/gizleme yapılmaz; reklamlar normal şekilde oynatılır.
- **BR-2:** Görünen uygulama adı tüm yüzeylerde (pencere, başlık çubuğu, bildirim, ses karıştırıcısı,
  Başlat menüsü, Windows arama, installer, kaldırma listesi) "Youtube Music" olmalıdır.
- **BR-3:** Uygulama tek örnek çalışır; ikinci açılış yerelleştirilmiş topmost uyarı gösterip çıkar.
- **BR-4:** Açılışta internet bağlantı testi yapılır; başarısızsa uygun uygulama içi uyarı gösterilir.
- **BR-5:** Discord presence `discordEnabled` ile tamamen kapatılabilir; kapalıyken bağlantı kesilir
  ve etkinlik temizlenir.
- **BR-6:** Discord başlığı doğrudan şarkı adıdır; repeat/shuffle durumu `small_image`/`small_text`
  ile gösterilir; duraklatıldığında `small_image` duraklatma simgesi, `small_text` `Paused` (+ aktif
  mod metni) olur; pause durumu gerçek medya durumundan gelir.
- **BR-7:** Discord ilerleme zaman damgaları yalnızca çalıyorken ve süre biliniyorken gönderilir;
  duraklatınca zaman damgası kaldırılır, yeni şarkı duraklatılmış gelirse zaman damgası üretilmez.
- **BR-8:** Toplam süre için YouTube Music oynatıcı verisi (`#movie_player` →
  `videoDetails.lengthSeconds`) birincil kaynaktır; şarkı ilerlemesi/konumu için gerçek HTML5 medya
  öğesi kaynak doğrudur; DOM slider/time-info yalnızca medya öğesi yoksa fallback'tir. Playlist
  otomatik geçişinde eski şarkının süresi yenisine karışmamalıdır.
- **BR-9:** Başlık çubuğunda şarkı yokken "Nothing playing" yazılmaz ve medya butonları görünmez;
  şarkı varken görünür ve tıklanabilir olur. Logo/ad/sürüm alanına tıklamak ana sayfaya döner.
- **BR-10:** Ayarlar EN/TR dil, kapatma/küçültme davranışı, Discord butonları, widget, always-on-top,
  tema, sistem entegrasyonları, güncelleme kontrolü, arama/filtreleme ve yedekleme içerir.
- **BR-11:** Güncelleme arayüzü uygulama içi, monokrom ve zorunludur; yeni sürüm indirilip sessizce
  kurulur ve uygulama yeniden başlatılır.
- **BR-12:** Installer metinleri İngilizce, kurulum kullanıcı bazlıdır ve icon gömülüdür.
- **BR-13:** Senkron şarkı sözleri, çalma geçmişi/istatistikler, Last.fm/ListenBrainz scrobbling ve
  kuyruk görünümü kapsam dışıdır.

## Key domain invariants

- Reklam engelleme kodu/özelliği hiçbir koşulda eklenmez.
- Aynı anda en fazla bir uygulama örneği çalışır.
- Pause durumunda veya süre bilinmiyorken Discord ilerleme çubuğu ilerlemez.
- Şarkı değişiminde önceki parçanın süre/ilerleme değerleri yeni parçaya taşınmaz.
- Görünen ad her yüzeyde "Youtube Music" kalır.
- Kullanıcı ayarı içe aktarımı `sanitize_config` sınırlamalarından geçmeden uygulanmaz.

## Sensitive areas

- **Güncelleme ve installer çalıştırma:** Harici GitHub/GitLab release'inden yürütülebilir installer
  indirilir ve çalıştırılır; sessiz kurulum uygulamayı kapatıp yeniden başlatır. Bu alandaki
  spec'lerde tüm kapılar insan onayındadır ve her kriter kasıtlı kırma ile kırmızı kanıtlanır.
- **WebView oturumu ve yerel yapılandırma:** Kullanıcının YouTube oturumu/çerezleri WebView2
  profilinde tutulur; ayarlar `%APPDATA%` altında saklanır ve yedekten içe aktarılabilir. Oturum
  verisi dışarı sızdırılmamalı, dışarıdan gelen ayar dosyası doğrulanmalıdır.
