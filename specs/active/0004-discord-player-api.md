# Spec 0004 — Discord presence'ının oynatıcı API'sinden beslenmesi (mini)

- Status: In progress
- Mode: lite
- Plan: `specs/plans/0004-plan.md`
- Self-critique: done
- Sensitive area: none
- Lane: bug
- Source: user-report-2026-12-23-discord-stale-track

## Intent

Discord'da bazen önceki parça ve ilerleyen bir sayaç görülüyor; YouTube Music'te ise başka bir parça çalıyor. Kök neden, enjekte edilen scriptin parça bilgisini yalnız DOM metninden okuması ve YouTube Music'in kendi oynatıcı verisini/olayını kullanmamasıdır. Bu düzeltme parça bilgisini YouTube Music oynatıcı API'sinden birincil kaynak olarak alır; DOM yalnızca yedek olarak kalır.

## Changed behavior

- [ ] CB-1 — Discord'daki başlık, sanatçı, albüm kapağı, şarkı bağlantısı ve toplam süre o an gerçekten çalan parçanın oynatıcı verisiyle eşleşir; DOM metni eski kalsa bile parça değişimi en geç 2 saniye içinde Discord'a yansır.
- [ ] CB-2 — Parça değişimi YouTube Music oynatıcı olayı (`videodatachange`) geldiğinde anında tetiklenir; periyodik yoklamayı beklemez.
- [ ] CB-3 — Oynatıcı API'si yoksa veya veri döndürmezse mevcut DOM/medya öğesi fallback'i ile parça bilgisi doğru biçimde üretilmeye devam eder.

## Preserved behavior

- [ ] PB-1 — Duraklatma zaman damgasının kaldırılması, pause rozeti, parça yokken etkinlik temizleme ve resume konumunun yeniden hızalanması (0002/0003) aynen çalışır.
- [ ] PB-2 — Discord butonları, repeat/shuffle rozetleri ve ayar bayrakları (`discordHidePaused`, `discordShowProgress`, `discordMusicButtonPaused`, `discordEnabled`) değişmez.
- [ ] PB-3 — Uygulama YouTube Music oturum/çerez verisini okumaz veya dışarı göndermez; yalnız sayfa içi oynatıcı verisini kullanır.

## Out of scope

- Google oturum katmanı (spec 0001).
- Reklam engelleme/atlatma/gizleme (BR-1).
- Discord API'nin izin vermediği dondurulmuş ilerleme çubuğu.

## Definition of Done

- [ ] `scripts/check` green
- [ ] Independent review done; real findings fixed, noise rejected with written rationale, deferred ones in `specs/backlog.md`
- [ ] Criterion ↔ evidence table complete for CB-* **and** PB-* (UI: before/after screenshots, agent-captured, judged at SHIP)
- [ ] Spec moved to `specs/done/` (immutable there)
