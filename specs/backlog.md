# Backlog — deferred findings

Findings triaged as **defer**: real, but fixed later by decision (`workflows/feature-development.md`,
step 7) — a human's, or `auto` by the Approvals rule (a Low/Info finding still reported after
fix-2 lands here with `Deferred by: auto`). Nothing lands here without that decision; noise is rejected in the triage record, not parked here.

- A criterion moved out at the ship gate (R-08, `→ moved to B-<n>`) lands here too, by the
  human's ship decision; the entry names the spec and criterion.
- One entry per finding, newest last. Delete the entry in the commit of the work that closes it.
- An entry that grows into new behavior becomes a spec (`specs/active/`), not a fix.

<!-- Format (labels stay English):
- **B-<n>** — <finding, one line> — Source: spec <NNNN>, review round <n> (<file:line>) — Severity: <…>
  — Recommendation: <the reviewer's action> — Deferred by: <name, or auto>, <YYYY-MM-DD>, <why>
  A decision deferred at bootstrap (its REPORT) uses Source: bootstrap <YYYY-MM-DD>.
-->

- **B-1** — Worker kablolaması ve ayar uygulama yolu (`rebuild_current`/`Refresh`, `read_presence_settings`, reconnect `last_sent` sıfırlama) testle kanıtlı değil — Source: spec 0002, verify round 2 (`src/discord.rs:646-674, 689-701, 747-756, 765-777, 846-851`) — Severity: Low — Recommendation: `rebuild_current`/`read_presence_settings` testleri eklenip reconnect sıfırlaması saf yardımcıya taşınsın — Deferred by: auto, 2026-12-23, Low/Info round limit (2)
- **B-2** — Spec 0002 criterion↔test map satırları eksik/yanlış eşleşiyor (bütçe testi CB-1'de, CB-2'de yok; CB-1'de `supports_rich_presence_options` yok; PB-2 Refresh yolunu kapsamıyor) — Source: spec 0002, verify round 2 (`specs/plans/0002-plan.md:41-46`) — Severity: Info — Recommendation: bütçe testi CB-2/CB-3 satırlarına taşınsın, CB-1'e `supports_rich_presence_options` eklensin; L-3 kapanınca PB-2 ilgili testlerle güncellensin — Deferred by: auto, 2026-12-23, Low/Info round limit (2)
