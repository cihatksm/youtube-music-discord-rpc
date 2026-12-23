# Spec 0002 — Discord presence doğruluğu ve senkronizasyonu (mini)

- Status: In progress
- Mode: lite
- Plan: `specs/plans/0002-plan.md`
- Self-critique: done
- Sensitive area: none
- Lane: bug
- Source: user-report-2026-12-23-discord-presence

## Intent

Discord'da gösterilen parça bilgileri ve ilerleme durumu, YouTube Music'te gerçekten çalan parçayla aynı olmalıdır. Kullanıcı şu anda yanlış veya gecikmeli başlık/sanatçı/kapak/bağlantı/süre, parça değişiminde eski bilgilerin taşınması ve müzik çalmadığı hâlde ilerlemeye devam eden bir sayaç görüyor. Bu hata düzeltmesi, Discord presence'ını gerçek medya durumunun güvenilir bir yansıması hâline getirir; pause rozeti eklemek bu spec'in dışındadır (spec 0003).

## Changed behavior

- [ ] CB-1 — Gerçek HTML5 medya öğesi duraklatılmış veya bitmişken Discord etkinliği ilerleme zaman damgası (`timestamps`) içermez; sayaç/ilerleme çubuğu ilerlemez. Duraklatılmış başlangıçta da zaman damgası üretilmez.
- [ ] CB-2 — Parça değiştiğinde Discord'daki başlık, sanatçı, albüm kapağı, şarkı bağlantısı ve toplam süre yeni parçayla eşleşir; en geç 2 saniye içinde yansır ve önceki parçanın hiçbir alanı (özellikle kapak ve süre) yeni parçaya karışmaz. Yeni parçanın kapağı henüz çözülmemişse önceki parçanın kapağı gösterilmez.
- [ ] CB-3 — Çalan bir parça yokken (parça bitmiş/durdurulmuş, oynatıcı çubuğu yok veya YouTube Music dışı bir sayfa açık) Discord etkinliği temizlenir; eski parça bilgisi veya ilerleyen sayaç kalmaz. Parça yok durumu ardışık iki örnekte (yaklaşık 3 saniye) sürerse temizlik en geç 3 saniye içinde yansır; kısa parça geçişleri etkinliği gereksiz yere temizlemez.
- [ ] CB-4 — Duraklatılan parça kaldığı yerden devam ettiğinde Discord'daki ilerleme doğru konumdan yeniden başlar; duraklatma sırasında geçen süre ilerlemeye eklenmez.

## Preserved behavior

- [ ] PB-1 — Çalan parçada zaman damgası başlangıcı/bitişi parça süresiyle tutarlıdır; ileri/geri sarma veya süre değişiminde ilerleme doğru konuma yeniden hızalanır.
- [ ] PB-2 — Repeat/shuffle küçük rozeti, müzik reklam butonu (`showAdButton`), müzik butonu (`showMusicButton`), `discordMusicButtonPaused`, `discordShowProgress`, `discordHidePaused` ve `discordEnabled` ayarları bugünkü anlamıyla çalışır.
- [ ] PB-3 — Aynı durum için gereksiz Discord güncellemesi gönderilmez; Discord bağlantısı kopup yeniden kurulduğunda güncel etkinlik yeniden yayınlanır.

## Out of scope

- Duraklatma rozeti / pause ikonu (spec 0003).
- Discord API'nin izin vermediği "ilerleme çubuğunu dondurma" davranışı; BR-7 uyarınca duraklatınca zaman damgası kaldırılır.
- Şarkı sözleri, geçmiş, scrobbling, kuyruk (BR-13).
- Reklam engelleme/atlatma/gizleme (BR-1).

## Definition of Done

- [ ] `scripts/check` green
- [ ] Independent review done; real findings fixed, noise rejected with written rationale, deferred ones in `specs/backlog.md`
- [ ] Criterion ↔ evidence table complete for CB-* **and** PB-* (UI: before/after screenshots, agent-captured, judged at SHIP)
- [ ] Spec moved to `specs/done/` (immutable there)
