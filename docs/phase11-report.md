# X5 Phase 11 report — Snapshots and self-heal

Goal: snapshot the editable layer before risky changes, check health at boot
and reload, and automatically restore the last good snapshot if an edit
breaks X5. Keep the store small using delta chunks.

Status: **done** on host tests and the Lenovo TB330FU (Android 14, arm64,
8 GB RAM). Build: `0.12.0-phase12` (versionCode 12), includes Phase 12.

## Deliverables

| Deliverable | Status |
|---|---|
| Snapshot store for the editable layer | Done: dedicated `files/x5-selfheal` store using the existing Rust `x5backup` delta engine via `--store`. |
| Take snapshot before changes / on command / by button | Done: clean boot and clean reload take a snapshot (skipped if unchanged); `SN` top-bar button tap takes one; `x5 snapshot take [label]`. |
| One-command restore | Done: `x5 snapshot restore latest` or `x5 snapshot restore <id>`; also `SN` long-press / `x5 snapshot status/list`, or the boot/reload self-heal. |
| Clean-boot marking | Done: boot snapshot recorded as last good after health checks pass. |
| Boot to last good snapshot on failure | Done: boot health check restores last good snapshot, or repairs defaults; shows a boot notice; records heal. |
| Snapshot commands + status in shell/top bar | Done: `x5 snapshot status|take|list|restore|keep|prune|health`; status line shows `snapshots=N latest=... size=... keep=N last-heal=...`. |
| Health checks | Done: base verify, required layer files, config JSON/colors + layout JSON (including split nodes), defaults repair. |
| Retention / pruning | Done: `x5 snapshot keep N` (default 5) and `x5 snapshot prune [--keep N] [--dry-run]`; `x5backup prune` removes old manifests and unreferenced chunks. |
| Tests | Done: `scripts/test-snapshots.sh` (layer-only snapshot, restore changed/missing files, delta size <100 KB, prune keep/dry-run, app state untouched); wired into `scripts/verify-release.sh --tests`. |

## Architecture

- Store path: `files/x5-selfheal` (`--store`), separate from the user backup
  store `files/x5-backup`. Only the editable layer is added as a path, so
  self-heal snapshots never touch rootfs, harnesses or user files. The
  immutable APK base is covered by `x5 layer verify` (Phase 10 base lock).
- `X5_HOME` is deliberately removed from the child environment when invoking
  `libx5backup.so`, so self-heal snapshots do not capture or overwrite app
  task state (`x5-state`), layout prefs or backup selections.
- Store uses content-defined chunks and manifests from the Phase 7 Rust
  engine: unchanged files share chunks; changed files add only new chunks.
  `keep` is stored in `files/x5-selfheal/keep` (default 5).
- `Snapshots.kt` parses manifest headers directly for status/list/detail and
  never loads snapshot payloads into the app process.
- Health checks in `Layer.kt`:
  - immutable base verify (errors reported as `base ...`; base failures are
    not "healed" by a layer snapshot);
  - required layer files present (`theme.json`, `terminal.json`,
    `browser.json`, `files.json`, `layout.json`, `shell/rc.sh`,
    `shell/guest-rc.sh`, `layouts/single.json`, `layouts/dev.json`);
  - config validation errors from `Theme`/`LayerConfig` (bad `#RRGGBB`,
    wrong palette length, search missing `{q}`, range errors, bad JSON);
  - layout JSON parse errors including split nodes.
- Boot flow: seed/reload layer, run health check. If unhealthy, restore the
  last good snapshot (excluding app state), else repair defaults; apply UI
  and record the heal. If healthy, take a `boot` snapshot when changed and
  mark it good. Base-only failures show a warning but do not revert the
  layer.
- Reload flow (`x5 layer reload`/`LY`/`layer reload`): health-checked. Clean
  reload applies layout/chrome and takes `reload` snapshot if changed.
  Broken layer auto-restores last good snapshot or defaults, records heal,
  applies UI, and returns `ok: layer reload failed (...); self-heal
  restored ...` so the user sees what happened without a crash. Base errors
  return `err:` and are not hidden by a layer restore.
- Onboarding: first launch shows a setup wizard (theme, layout preset,
  optional aliases), writes the layer files, reloads live, then marks setup
  done. `x5 setup` reopens it; `x5 setup reset` clears the done flag;
  `x5 setup guide`/`x5 guide`/`?` shows the quick guide.

## Device verification (TB330FU, release `0.12.0-phase12`)

- `x5 snapshot status` → 2 snapshots (boot + reload), latest id, keep=5,
  store path `files/x5-selfheal`, `last-heal=none`.
- Manual `x5 snapshot take before-break`; wrote broken `theme.json`; `x5
  layer reload` reported the bad color, restored the last good snapshot,
  and showed the self-heal/restore notice in the terminal (`phase11-selfheal.png`).
- Wrote invalid JSON `{broken` to `theme.json`, force-stopped and relaunched:
  boot self-heal restored the good theme, status showed
  `last-heal=...` and UI rendered normally (`phase11-boot-selfheal.png`).
- `SN` top-bar tap took a snapshot; long-press showed snapshot status
  (`phase11-snapshot-button.png`).
- `?` top-bar button and `x5 guide` opened the quick guide
  (`phase11-guide.png`); first-run wizard shown and completed with
  Amber + Single + aliases (`phase11-onboarding.png`, `phase12-onboarding.png`).
- Fresh-cleared install showed the wizard again; setup wrote layer files
  and completed without crashing.
- Host `scripts/test-snapshots.sh` PASS; included in `verify-release.sh --tests`.

## Bug found and fixed during verification

- First onboarding dialog build crashed with `ClassCastException:
  ViewGroup$LayoutParams cannot be cast to ViewGroup$MarginLayoutParams`
  because ScrollView/card children used plain `ViewGroup.LayoutParams` inside
  a `FrameLayout`. Fixed by using `FrameLayout.LayoutParams` for the scroll
  content; retested on device.

## Notes / limits

- Snapshots cover the editable layer only; user files and task state remain
  handled by the Phase 7 backup store.
- Self-heal runs once per boot/reload; if the last good snapshot is missing
  or invalid, defaults are repaired. A bad snapshot itself cannot loop.
- Low-end Android 8–11 real-device matrix remains open.
