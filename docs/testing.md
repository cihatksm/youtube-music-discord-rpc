# Testing

## The contract
- Every acceptance criterion maps to at least one test (criterion → test map lives in the plan).
- Tests assert **behavior**, not implementation details or mere status codes.
- The whole suite runs inside `scripts/check` - one command, everywhere.

## Frameworks & layout

- Rust birim testleri: yerleşik `cargo test`; testler ilgili modülün `#[cfg(test)]` bloğunda
  (`src/discord.rs`, `src/models.rs`, `src/music.rs`, `src/updates.rs`) yer alır.
- JavaScript: `node --check src/inject.js` sözdizimi kapısıdır; `tests/inject.test.mjs` (`node --test`) enjekte edilen scriptin metadata/oynatma durumunu davranışsal olarak doğrular. Canlı WebView davranışı geliştirme sırasında CDP (`--remote-debugging-port=9222`) ve elle doğrulanır.
- Doğrulama komutları `scripts/check.conf` içindedir: `js-syntax [fast]`, `js-test [fast]`, `fmt [fast]`, `test [fast]`.

## What must be tested

- Domain kuralları BR-1…BR-13'ten test edilebilir olanlar; özellikle:
  - Discord presence payload'ı (başlık, butonlar, repeat/shuffle badge, pause'da timestamp yokluğu,
    süre bilinmiyorken timestamp yokluğu, track-change anında paused davranışı).
  - `MusicData`/`Config` serde uyumluluğu, ekolayzer migrasyonu ve süre temizleme.
  - Güncelleme sürüm karşılaştırma, release parse etme ve bağlantı sorunu eşleme.
  - İnternet probe davranışı (çevrimdışı/servis kapalı ayrımı).
- UI durumları (başlık çubuğu boş/dolu, pause, widget, ayarlar, ağ/update overlay) `verify`
  aşamasında ekran görüntüsüyle kanıtlanır; mümkün olan mantık Rust/JS birim testine indirilir.
- Reklam engelleme davranışı eklenmemelidir; ilgili kural ihlali review'da engellenir.

## Test layers

1. **The cheapest test that proves the criterion.** Öncelik `cargo test` birim testleri; UI
   durumları için WebView/CDP ekran görüntüsü + gerekirse modül testi; tarayıcı e2e yok.
2. **e2e is optional, and budgeted.** Bu projede otomatik e2e yoktur; kritik kullanıcı yolculukları
   (uygulama açılışı, parça oynatma, Discord presence, update overlay) `verify` sırasında elle/CDP
   ile doğrulanır ve ekran görüntüsü kanıtı verilir.
3. **What exists runs in check.** Tüm birim testleri `./scripts/check` içinde koşar; check dışında
   kalan test kanıt sayılmaz.
4. **UI criteria** ekran görüntüsü ister (Evidence for UI criteria); ekran görüntüsü repoya konmaz.

## Protected-tests rule

Weakening asserts, deleting, or skipping tests to get green is forbidden. A red test triggers
`prompts/recovery/red-test.md` (R-02) - first decide what is wrong: code, test, or spec.

**Lists that grow.** Bir liste genişlediğinde test yalnızca kriterin gerektirdiği öğeleri doğrular;
tam liste davranışın kendisi değilse liste birebir sabitlenmez. Allow-list veya hassas alan
listelerinde ekleme ayrı mini-spec gerektirir.

## Characterization tests

Before refactoring untested code (`workflows/refactor.md`) and for brownfield change requests
(`workflows/change-request.md`, Preserved behavior), pin the current behavior first - warts
included. They are written from observation, not from what the code "should" do.

## Evidence for UI criteria

**The agent captures, the human looks.** Her UI kriteri için `verify` aşamasında uygulama
deterministik test modunda (debug build + gerekirse CDP) çalıştırılır, ilgili ekran/durumun ekran
görüntüsü geçici dizine alınır; repoya eklenmez, SHIP kapısından sonra silinir. Kanıt tablosunda
`S-1…S-n agent-captured, judged by <name> at SHIP, <date>` olarak anılır. Ajanın ulaşamadığı
gerçek cihaz/harici sistem durumlarında insan görüntü alır ve tablo bunu belirtir.

## Evidence policy

1. **Evidence is referenced, not stored.** Kanıt, test adı + `./scripts/check` komutudur; repoda
   yalnızca kriter→kanıt tablosu bulunur.
2. **Reproducible evidence is never filed.** Check çıktısı, log, coverage raporu repoya eklenmez.
3. **Non-reproducible evidence** PR açıklamasında veya SHIP kapısında gösterilir.
4. **Never clone or copy the repository inside its own working tree.** Geçici dizin dışarıda tutulur.
5. **There is no `evidence/` directory in this workspace.**

## Resource hygiene

- `node --check src/inject.js` ve `node --test tests/inject.test.mjs` kısa ömürlü süreçlerdir; daemon/artefakt bırakmaz.
- `cargo test` derleme çıktısını `.gitignore`'daki `target/` altına yazar, test ikilileri koşup çıkar;
  arka planda build daemon'ı bırakmaz. `scripts/check.conf` içinde resource hygiene yorumları vardır.
- `./scripts/residue` fast + full profillerinde çalıştırılır; çıktı `Residue: clean (fast + full)`
  olmalıdır.
- Veri kalıntısı: testler yalnızca kendi geçici/bellek içi durumlarını kullanır; kullanıcı config
  dosyasını değiştirmez.
- `scripts/check` ve `--fast` aynı 4 adımı çalıştırır (hepsi hızlı olduğu için `[fast]` etiketlidir);
  süreler check çıktısındaki ölçümlerden raporlanır.

## Two speeds, one contract

1. `./scripts/check` tek doğrulama kapısıdır; `--fast` hızlı geri bildirim içindir.
2. **Fast green is a working state; only full green is evidence.** Kanıt tablosu ve CI için
   `CHECK GREEN (full, ...)` gerekir.
3. Bu projede tüm adımlar hızlı olduğundan ikisi de aynı adımları koşar; ileride uzun süren
   entegrasyon/UI testleri eklenirse `[fast]` etiketi kaldırılıp full'a bırakılır.
4. Test bölme gerekirse seçiciyle (`--test`, filtre) yapılır; dosya listesiyle değil.
