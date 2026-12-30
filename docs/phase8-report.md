# X5 Phase 8 report — AI harness and agent optimizations

Goal: make agent CLI work optional, lightweight, resumable, and resource
bounded: an on-demand harness registry (OpenCode, Freebuff, Luna-ready
interface), an agent-ready guest environment, background task metadata/logs,
resume after app restart, and Phase 1 RSS/CPU limits — without bundling any
harness binary or credentials in the APK/rootfs.

Status: **complete** on the real arm64 tablet (Lenovo TB330FU, Android 14,
API 34, arm64-v8a, 8 GB RAM). Build: `0.8.0-phase8` (versionCode 9),
`arm64-v8a` only, `minSdk 26`, `targetSdk 35`.

Release: published GitHub release
[`v0.8.0-phase8`](https://github.com/PX-VOID/X5-workstation/releases/tag/v0.8.0-phase8)
with asset `x5-v0.8.0-phase8-arm64.apk`. The optimized release APK is
**5,512,440 B** (5.26 MiB), SHA-256
`ebe8b279fef01e522e344c7d2b2f8e66b17c6db26d3a72e5e42e68ea5e043643`.

## Deliverables

| Deliverable | Status |
|---|---|
| Optional harness registry | Done: Rust `x5-agent` crate (`libx5agent.so`) lists built-in `opencode`, `freebuff`, and `luna` plus custom `harness.json` entries. All harnesses install under `linux-home/.x5/harnesses`; nothing is bundled in the APK/rootfs. |
| OpenCode optional/working | Done: standalone musl installer/updater with pinned SHA-256 (`1.19.6`, tested newer `2.6.7` pin recorded), `preflight`, config dir `/root/.config/opencode`, legacy Phase 6 path fallback. TUI answered in a terminal and headless `run` completed on TB330FU. |
| Freebuff optional/working | Done: `0.2.39` installer downloads the official glibc/Bun aarch64 binary plus private glibc `2.44` loader/libc under the harness directory and runs it via the loader (no Alpine `gcompat` dependency). `preflight`, `freebuff --version`, and `freebuff doctor` (7 checks passed) verified on TB330FU. |
| Luna-ready adapter | Done: `luna` entry and wrapper with config `/root/.config/luna`; accepts a binary at `.x5/harnesses/luna/bin/luna` or a `harness.json` manifest, and prints a clear stub status until installed. Installing `luna` bundles/downloads nothing. |
| Agent-ready shell environment | Done: guest PATH starts with `/root/.x5/bin:/root/.local/bin`; exports `X5_AGENT_HOME`, `X5_HARNESS_HOME`, `X5_HARNESS`, `XDG_CONFIG_HOME`, `XDG_CACHE_HOME`, `XDG_DATA_HOME`, `XDG_STATE_HOME`; per-harness config env vars and managed wrappers. |
| Task metadata, logs, and status | Done: JSON metadata in `linux-home/.x5/agents/*.json`, logs in `.x5/agents/logs/*.log`; `run`, `list`, `status`, `log [--follow]`, `stop`/`kill`, `remove`; app top-bar `ag ...` summary and `AG` detailed notice; `x5 agent` / `x5 agents` proxy. |
| Backup state capture | Done: `state-dump` copies agent JSON metadata and capped (512 KiB) log tails into `x5-state/agents`; `state-restore` restores both alongside layout/terminal state. |
| Resume after app restart | Done: detached supervisor per task; `MainActivity` launches `x5agent resume all --quiet` on startup; stale running/queued tasks resume with `resumes` incremented and `attempt=2` logged. Verified across `am force-stop`/relaunch. |
| Resource limits | Done: RSS soft/hard caps per task from total RAM, max concurrent agents, nice +10 start, soft-limit nice +19, hard-limit SIGSTOP + 5 s grace then SIGKILL, CPU >90% for 30 s → nice +19; no `RLIMIT_AS`. Verified on device and host. |
| Exit criteria | Met: OpenCode works optionally; Freebuff supported as an optional harness; tracked task survives force-stop/relaunch and resumes; hard limit kills a 310 MB task under a 100 MB cap after grace; base APK adds only `libx5agent.so` (~240 KB compressed) and no harness/credentials. |

## Design and implementation

### Agent manager (`rust/x5-agent/`)

- `src/main.rs`: CLI, task lifecycle, detached supervisor, `/proc` monitor
  loop, flock single-supervisor guard, resume logic, limit enforcement.
- `src/harness.rs`: harness registry, managed wrappers, environment/preflight,
  verified pinned installers, default RAM-based limits.
- `src/task.rs`: lightweight line-oriented JSON task metadata under
  `linux-home/.x5/agents/*.json`; logs under `.x5/agents/logs/*.log`.
- `src/monitor.rs`: pure `std` + `libc` `/proc/<pid>/stat` and `/proc/<pid>/status`
  process-tree sampler; RSS/CPU aggregation, signal tree, `setpriority`,
  wait-status decoding, RAM detection.
- Each task has an id (`t-<epoch-ms>-<suffix>`), harness/title/cwd, argv and
  `resume_argv`, log path, soft/hard limits, RSS/peak/CPU, `limit_state`,
  `killed_by_limit`, `resumes`, `auto_resume`, pids, exit code, session/note.
- `x5agent run` checks the concurrency limit (`X5_AGENT_MAX` or RAM-based
  2/3/4), saves metadata, and spawns a detached `x5agent supervise <id>`
  supervisor (`setsid`). The supervised child gets its own process group,
  starts at nice +10, receives `X5_TASK_ID`/`X5_TASK_LOG` plus harness env,
  and writes stdout/stderr into the task log.
- Commands that are not host binaries/absolute paths are routed through
  `X5_LINUX_BIN` (Alpine proot), so `x5agent run -- opencode run ...` works
  without manual `linux` prefixes.
- The supervisor samples the process tree once per second:
  - soft RSS threshold → `limit_state=soft`, nice +19, warning once;
  - hard RSS threshold → `limit_state=hard`, `SIGSTOP` whole tree, log grace
    period (default 5 s, `X5_AGENT_GRACE_SEC` 1–60 s), then `SIGKILL`, status
    `killed`, `killed_by_limit=true`;
  - CPU above 90% for 30 s → nice +19 (`cpu_niced=true`).
  - No `RLIMIT_AS` is applied, so V8/Bun address-space reservations are safe.
- Per task, default caps are tuned by total RAM and can be overridden with
  `--soft`/`--hard` or `X5_AGENT_SOFT_MB`/`X5_AGENT_HARD_MB`:
  0–2048 MB → 200/256, 2049–3072 → 320/384, 3073–4096 → 400/512,
  4097–6144 → 768/1024, above 6144 → 1536/2304 MB.
- `resume <id>` restarts interrupted/killed/finished tasks explicitly;
  `resume all` only auto-resumes stale `running`/`queued` tasks with
  `auto_resume=true` and skips limit-killed tasks. `resume-argv <id> -- CMD`
  lets a harness supply a conversation-resume command; `--session ID`
  stores harness session metadata. `--no-resume` opts a task out of
  automatic resume.
- A per-task `flock` lock prevents concurrent supervisors for the same task.

### Harness installers and Luna interface

- Harnesses live only in `linux-home/.x5/harnesses/<id>` and wrappers in
  `linux-home/.x5/bin`; `ensureAgentLayout`/`bootstrap` creates directories
  and managed wrappers on first run. User-edited wrappers are left alone.
- **OpenCode**: standalone musl `opencode-linux-arm64-musl.tar.gz`, verified
  against pinned SHA-256 before extraction. `1.19.6` is default; `2.6.7`
  SHA-256 is also pinned. Update checks the latest GitHub release and falls
  back to the pinned version unless `X5_OPENCODE_SHA256` is supplied.
  Wrapper prefers `.x5/harnesses/opencode/bin/opencode`, then legacy
  `/root/.local/bin/opencode` / `/usr/local/bin/opencode` so existing Phase 6
  rootfs installs keep working until reinstalled.
- **Freebuff**: official glibc/Bun aarch64 archive plus the
  `glibc-2.44-r0-aarch64.apk` loader package, both checksum-verified. Only
  `ld-linux-aarch64.so.1`, `libc.so.6`, `libm.so.6`, `libdl.so.2` and
  `libpthread.so.0` are copied into `.x5/harnesses/freebuff/glibc`; the
  wrapper runs the binary explicitly through that loader with
  `--library-path`, avoiding Alpine `gcompat` (the Phase 6 failure).
  Config is `/root/.config/manicode`.
- **Luna**: built-in adapter with `/root/.config/luna`, `LUNA_CONFIG_DIR`,
  wrapper and `harness.json` support. Future Luna binaries/manifests are
  dropped into its harness directory; `x5agent harness list/info/env` and
  `run --harness luna` work without core changes.
- **Custom harnesses**: any `.x5/harnesses/<id>/harness.json` (fields `id`,
  `name`, `kind`, `version`, `binary`, `config_dir`, `wrapper`, `env_defs`,
  `notes`) is discovered, listed and wrapped automatically.
- `uninstall` removes the harness directory and managed wrapper; `--purge`
  also removes the harness config directory. OpenCode legacy cleanup is noted
  but never touches the rootfs automatically.

### App, shell, and terminal integration

- `MainActivity`: top-bar `ag` summary (`ag none`, `ag N run XM`,
  `ag N stale`, `ag 0/N`) polled every 2 s; `AG` button shows up to three
  task summaries with RSS/peak/limit state and log command. Sticky notice
  fix (`noticeUntil`) keeps notices visible until their timer expires.
  `resumeAgentTasksAsync()` runs `libx5agent.so resume all --quiet` at
  startup using the shared native app environment.
- `state-dump` captures `.x5/agents/*.json` plus log tails (capped 512 KiB)
  under `x5-state/agents`; `state-restore` copies them back.
- `ShellProcess.applyNativeEnv` centralizes app/native env (including
  `X5_AGENT_BIN`, `X5_AGENT_HOME`, `X5_HARNESS_HOME`) for shells, the
  resume helper and other native children.
- `x5sh`: `x5 agent ...` forwards to `X5_AGENT_BIN` with default `status`;
  `x5agent` and `agent` run tasks too. Optional `X5_AGENT_BIN` guard keeps
  host shells working.
- `x5-linux`: guest clean env includes harness/XDG vars and guest PATH
  starts with the harness wrapper dirs.
- `TerminalView`: bracketed paste (`DECSET 2004`), colon-form SGR colors
  (`38:2::r:g:b` / `38:5:n`), and DCS/APC/PM/SOS string skipping, improving
  agent TUIs while staying dependency-free.
- `LinuxRuntime`: creates the agent/harness/config layout and managed
  wrappers without adding any assets.

## Shell commands

```
x5agent bootstrap
x5agent env [harness]
x5agent harness list | info <name> | env <name> | preflight [name]
x5agent harness install|update|uninstall <name> [--force|--purge]
x5agent run [--harness NAME] [--title TEXT] [--cwd DIR]
            [--soft MB] [--hard MB] [--no-resume] [--session ID]
            [--note TEXT] -- CMD [ARG...]
x5agent list [--json]
x5agent status [id]
x5agent log <id> [lines] [--follow]
x5agent stop|kill <id> [--force]
x5agent resume <id> | resume all [--quiet]
x5agent resume-argv <id> -- CMD [ARG...]
x5agent remove <id>
```

Aliases in X5 shell: `x5agent ...`, `agent ...`, `x5 agent ...`,
`x5 agents ...`; `x5 agent` with no subcommand prints status.

## Verification

### Host checks

- `cargo test --workspace` passes after the final changes (all crates; test
  binaries for crates with no unit tests complete cleanly).
- Host smoke with `X5_LINUX_HOME=/tmp/opencode/host-agent-test`:
  - hard-limit test (`--soft 60 --hard 100` on a 300 MB allocation) →
    `status: killed`, `peak 311 MB`, `killed_by_limit true`,
    log shows `SIGSTOP ... 5s grace` then `SIGKILL`;
  - resume test: killed supervisor+child externally → task listed `stale`;
    `resume all` restarted it with `resumes=1`, `attempt=2`;
  - explicit stop marks task `stopped`; `remove` cleans metadata/log;
  - `x5agent status | head -1` no longer panics on broken pipes;
  - `--no-resume` opt-out verified.

### Device verification (Lenovo TB330FU)

Debug builds used for privileged `run-as` state inspection; release
`0.8.0-phase8` used for final screenshots, limits, resume, TUI, harness and
measurement checks.

- **Harness registry/install**:
  - `x5agent harness install opencode` installed `1.19.6` (~209 MB) with
    checksum verification; `version 1.19.6`, preflight ok.
  - `x5agent harness install freebuff` installed `0.2.39` + private glibc
    `2.44` (~134 MB); `preflight freebuff` reports runtime/rootfs/arch/guest
    tools/config/`loader=ok libc=ok binary=ok`; `freebuff --version` prints
    `0.2.39`; `freebuff doctor` reports `7 checks passed`.
  - `harness list/info/env`, `update`, `uninstall --purge` smoke-tested;
    uninstall removes only harness files/config, not rootfs.
  - OpenCode legacy fallback: temporarily moved the installed harness binary
    aside; `x5agent run --harness opencode -- opencode --version` fell back to
    the Phase 6 rootfs `/usr/local/bin/opencode` and printed `1.19.6`; then
    restored.
- **OpenCode runtime**:
  - `--version` peak 77–84 MB; headless `opencode run "reply with just OK"`
    completed (peak 557–564 MB);
  - interactive TUI started in a terminal pane, accepted `hi`, replied
    `Hi. What can I help you with?` (`phase8-opencode-tui.png`); process RSS
    ~610–724 MB after response, well under the 1536 MB soft cap on 8 GB.
- **Task lifecycle/resume**:
  - `x5agent run --title release-resume -- sleep 120` → top bar
    `ag 1 run 4M`; `am force-stop` + relaunch → supervisor/child restarted
    (`resumes: 1`, `attempt=2`, `status: running`, `alive: yes`)
    (`phase8-resume.png`).
- **Limits**:
  - hard-limit task (`--soft 60 --hard 100` allocating 300 MB) exceeded
    at 317,864 KB; log shows `SIGSTOP ... 5s grace` then `SIGKILL`; final
    `status: killed`, `peak 310 MB`, `killed_by_limit true`, `exit_code=9`
    (`phase8-limits.png`).
  - soft-limit test reached `limit_state=soft` with `cpu_niced=true` and
    log `nice +19 applied` (debug run).
  - CPU >90%/30 s path verified on host and device with a one-core Python
    spin: two consecutive samples at 98–99% triggered
    `CPU above 90% for 30s (now 99%); lowering priority to nice +19`;
    status showed `cpu_niced true` (`phase8-cpu.png`).
- **TUI/terminal fixes**: OpenCode TUI colors/box drawing/input work through
  bracketed paste, colon SGR and DCS/APC parsing.
- **App status**:
  - top bar shows `ag none` when idle, `ag 1 run 4M` while a task runs,
    `ag 0/1` after completion; `AG` shows detailed task notice for 3 s;
    `x5agent list` shows an empty task list (`phase8-status.png`,
    `phase8-tools.png`, `phase8-harnesses.png`).
  - `x5 agent` and `x5agents` shell forwarding verified.
- **Backup state capture**:
  - `state-dump` with one agent task wrote `x5-state/agents/*.json` and
    `agents/logs/*.log` (`agents=1 logs=1`);
  - deleted live metadata/logs, `state-restore` restored task list and log
    content (`phase8` state restore smoke).
- **Storage** (guest `du -sh` on release with both harnesses installed):
  OpenCode harness 209.0 MB, config 14.3 MB, Freebuff harness 133.9 MB,
  manicode config 7.5 KB, agents dir 14 KB; `/root` total 354.8 MB.
  Harness binaries live only in `linux-home`; no APK/rootfs additions.

### Measurements (release `0.8.0-phase8`, TB330FU)

| Metric | Phase 7 (`0.7.0-phase7`) | Phase 8 (`0.8.0-phase8`) |
|---|---|---|
| APK size | 5,267,243 B | **5,512,440 B** (+245,197 B) |
| `classes.dex` raw / deflated | 165,876 B / 82,309 B | 174,296 B / 86,321 B |
| `libx5agent.so` raw / deflated | — | 459,328 B / 240,036 B |
| Native libs in APK | 9 | 10 |
| Cold start, terminal-only (3 runs) | 406 ms median | **392 ms median** (393/389/392) |
| PSS at terminal prompt | ~27.4 MB | **~26.2 MB** (26,122–26,266 kB, 3 processes) |
| Harness storage on device | OpenCode ~209 MB (rootfs copy) | OpenCode 209 MB + Freebuff 134 MB + configs (~372 MB total) |
| OpenCode RSS | ~0.8–1.9 GB TUI | 77–84 MB `--version`, 557–564 MB headless, ~610–724 MB TUI after reply |
| Freebuff RSS | failed under gcompat | 107 MB `--version`, 155 MB `doctor` |

The +245 KB APK increase is essentially `libx5agent.so` (240,036 B
deflated); the Alpine asset stays 3,949,657 B raw. Harnesses remain optional
downloads and add zero base-runtime cost until installed. Release APK is
signed with the same local debug key for sideloading.

## Bugs found and fixed during the phase

- `x5agent status | head` panicked on SIGPIPE; restored default SIGPIPE in
  the CLI.
- Monitor alive check treated SELinux `EACCES` as dead; now `EPERM`/`EACCES`
  both count as alive.
- Duplicate default-limit branch in `parse_run_args` removed; limits resolve
  consistently.
- `MainActivity.showNotice` status line reverted early; added `noticeUntil`
  so `AG`/`BK` notices hold for the full 3 s.
- `LinuxRuntime` wrapper rewrite and `x5agent` managed-wrapper cleanup now
  preserve user-edited wrappers; added `.local/state` layout.
- Concurrent `resume`/`run` could start two supervisors for one task; added
  per-task `flock`.
- Freebuff Phase 6 failure was Alpine `gcompat`; fixed with a private glibc
  loader/libc under the harness dir.
- OpenCode Phase 6 install in rootfs vs new harness install in `linux-home`;
  wrapper prefers harness dir but falls back to legacy `.local/bin` and
  `/usr/local/bin`.
- OpenCode TUI rendering/input needed colon SGR colors, DCS/APC skipping and
  bracketed paste in `TerminalView`.
- `x5sh` had no `x5 agent`/`x5agent` dispatch; added forwarding and default
  `status`, plus env vars through `ShellProcess.applyNativeEnv` and `x5-linux`.
- `state-dump`/`state-restore` previously only carried a placeholder session
  file; now copy real task metadata and capped log tails.
- Per-sample CPU percentage math scaled `dticks / (hz * dt)` by 1000 before
  ×100, truncating sustained 98–100% CPU to 0%; fixed scaling to
  `(dticks * 100_000) / (hz * dt_ms)`, verified by host and device CPU-spin
  tests hitting nice +19 at 30 s.

## Open items / limits

- Resume restarts the tracked command via its saved argv/`resume_argv`; it
  does not checkpoint a harness's internal conversation. `--session` and
  `resume-argv` are provided for harnesses that support conversation resume.
- Limits are per-process-tree RSS sampled from `/proc` once per second, not
  cgroup/PSS enforcement; short spikes can overshoot before the next sample.
  Hard-limit kill has a 5 s SIGSTOP grace by design.
- Harnesses remain large (OpenCode ~209 MB, Freebuff ~134 MB) and heavy in
  RAM; both are optional on-demand installs. A legacy Phase 6 OpenCode copy
  in the rootfs can remain alongside a harness-installed copy; `uninstall`
  prints a note but does not delete rootfs files automatically.
- Freebuff is pinned to `0.2.39`/glibc `2.44`; other versions require
  `X5_FREEBUFF_SHA256`. OpenCode updates use pinned hashes or
  `X5_OPENCODE_SHA256`.
- Luna is an adapter/stub until the Luna binary/manifest is provided; no
  Luna-specific packaging or protocol is assumed yet.
- Agent UI is summary/detail notice + CLI (`x5agent log/status`), not a
  graphical task manager; low-end Android 8+ devices are still untested.
