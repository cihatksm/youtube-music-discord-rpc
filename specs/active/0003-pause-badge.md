# Spec 0003 — Duraklatma rozeti (mini)

- Status: In progress
- Mode: lite
- Plan: `specs/plans/0003-plan.md`
- Self-critique: done
- Sensitive area: none
- Lane: change
- Source: user-report-2026-12-23-pause-badge

## Intent

Discord'da duraklatılan parçada ilerleme zaman damgası kalksa da kullanıcı durumun "duraklatıldı" olduğunu anlayamıyor. Discord Rich Presence API ilerleme çubuğunu dondurmadığı için (zaman damgası varken çubuk/sayaç ilerler), duraklatılmış durum küçük resimde bir duraklatma simgesi ve metinle gösterilir; böylece kullanıcı müziğin neden ilerlemediğini açıkça görür. Mevcut repeat/shuffle rozetleri çalarken aynen korunur.

## Changed behavior

- [ ] CB-1 — Müzik duraklatıldığında (gerçek medya durumu `paused`, ya da uygulama duraklatılmış parçayla açıldığında) Discord etkinliğinde `timestamps` bulunmaz; `small_image` duraklatma simgesini, `small_text` ise `Paused` metnini içerir.
- [ ] CB-2 — Duraklatma sırasında repeat/shuffle modu aktifse bilgisi kaybolmaz: `small_image` duraklatma simgesi (öncelikli), `small_text` ise `Paused • <mod metni>` biçiminde birleşik metin (örn. `Paused • Shuffle on`, `Paused • Repeating one track • Shuffle on`) olur.
- [ ] CB-3 — Müzik devam ettiğinde duraklatma simgesi/metni kalkar; aktifse repeat/shuffle rozeti bugünkü hâline döner ve ilerleme zaman damgası doğru konumdan geri gelir.

## Preserved behavior

- [ ] PB-1 — Çalan parçada repeat/shuffle rozetleri bugünkü gibi kalır: aynı ikonlar ve `Repeating one track`, `Repeating all`, `Shuffle on` metinleri; mod yoksa `small_image`/`small_text` eklenmez.
- [ ] PB-2 — `discordHidePaused` açıkken duraklatılmış parçada etkinlik tamamen kaldırılır (`null`) ve pause rozeti gösterilmez; `discordShowProgress`, `discordMusicButtonPaused`, `showMusicButton`, `showAdButton`, `discordEnabled` davranışları bugünkü gibi kalır.
- [ ] PB-3 — Parça yokken (spec 0002 CB-3) etkinlik temizlenir; duraklatma rozeti yanlışlıkla gösterilmez.

## Out of scope

- Discord API'nin izin vermediği "ilerleme çubuğunu dondurma" davranışı (BR-7 uyarınca duraklatınca zaman damgası kalkar).
- Başlık çubuğu/widget/sistem tepsisi gibi Discord dışı yüzeylerde değişiklik.
- Şarkı sözleri, geçmiş, scrobbling, kuyruk (BR-13); reklam engelleme (BR-1).

## Definition of Done

- [ ] `scripts/check` green
- [ ] Independent review done; real findings fixed, noise rejected with written rationale, deferred ones in `specs/backlog.md`
- [ ] Criterion ↔ evidence table complete for CB-* **and** PB-* (UI: before/after screenshots, agent-captured, judged at SHIP)
- [ ] Spec moved to `specs/done/` (immutable there)
