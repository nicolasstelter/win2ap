# Implementation Plan: Updater for the Installable App

**Branch**: `007-installable-app-updater` | **Date**: 2025-12-29 | **Spec**: [spec.md](./spec.md)

**Input**: Feature specification from `/specs/007-installable-app-updater/spec.md`

## Summary

Add an **in-app updater** for the Inno-installed consumer build: periodic and manual **GitHub Release** checks, user-visible **update available** state, **SHA-256–verified** download of the official setup exe, **silent Inno upgrade** with stable `AppId`, and **settings/pairing preservation** under `%LOCALAPPDATA%\win2ap\`. Tray and Settings expose check/apply; streaming must stop before apply. Release CI publishes **`update-manifest.json`** alongside existing setup and sums.

## Technical Context

**Language/Version**: Rust 1.89 (workspace); Inno Setup 6 for apply step (existing `installer/win2ap.iss`)

**Primary Dependencies**: `reqwest` (blocking, TLS) in `win2ap-core`; `semver` crate for version compare; existing tray/egui Settings UI; GitHub Releases API or static manifest

**Storage**: User prefs + check state in `settings.json`; downloads under `%TEMP%\win2ap-updates\`; app data unchanged at `AppPaths::data_dir()`

**Testing**: Unit tests for semver, sums parsing, backoff; manual [quickstart.md](./quickstart.md); optional mock manifest URL env for dev

**Target Platform**: Windows 10 1809+ x64, Windows 11 x64 (installed build only; portable/dev exe may hide or noop updater)

**Project Type**: Desktop tray application + release metadata extension

**Performance Goals**: Background check completes in &lt;5s on typical broadband; download dominated by setup size; no impact on streaming CPU path when idle

**Constraints**: HTTPS only; explicit user confirm before install; no telemetry; MSIX/Store out of scope; downgrade unsupported

**Scale/Scope**: New `win2ap-core` updater module, Settings + tray hooks, settings schema extension, `release.yml` manifest generation, docs touch in `docs/INSTALL.md`

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

Project constitution (`.specify/memory/constitution.md`) is still a template — **not ratified**. Interim gates:

| Gate | Status |
|------|--------|
| Reuse Inno install / same `AppId` for upgrade | Pass |
| User data outside `{app}` (upgrade-safe) | Pass |
| Single-instance exit before installer | Pass (design in [updater-flow.md](./contracts/updater-flow.md)) |
| New outbound HTTPS (release checks) | **Justified** — core user value for consumer installs |
| Test-first constitution | **Waived** — unit tests + quickstart |

**Post-design re-check**: Pass; `reqwest` and release manifest justified vs manual-only downloads (spec SC-005).

## Project Structure

### Documentation (this feature)

```text
specs/007-installable-app-updater/
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/
│   ├── update-manifest.json
│   ├── settings-schema-extension.json
│   └── updater-flow.md
├── checklists/requirements.md
└── tasks.md                    # Phase 2 — /speckit-tasks
```

### Source Code (repository root)

```text
crates/win2ap-core/src/
├── updater/
│   ├── mod.rs                  # check, download, verify, spawn installer
│   ├── manifest.rs             # GitHub API + static JSON
│   ├── semver.rs               # compare current vs latest
│   └── sha256_sums.rs          # parse SHA256SUMS.txt
├── settings.rs                 # + updateCheckMode, updateLast*, failure streak
└── lib.rs                      # export updater API

crates/win2ap/src/
├── tray.rs                     # menu: Check for updates; notification
├── ui/settings.rs              # Updates section + apply progress
└── main.rs                     # schedule automatic check on tray start

installer/win2ap.iss              # optional: smoother /VERYSILENT upgrade UX

.github/workflows/release.yml   # emit update-manifest.json asset

docs/INSTALL.md                 # in-app updater as primary upgrade path

Cargo.toml                        # reqwest, semver workspace deps
```

**Structure Decision**: Updater logic in `win2ap-core` for testability; UI in `win2ap` tray/Settings; no separate updater exe in v1 unless QA requires bootstrap relaunch.

## Complexity Tracking

| Violation | Why Needed | Simpler Alternative Rejected Because |
|-----------|------------|-------------------------------------|
| Network dependency in tray app | Spec FR-002–FR-003 | Manual GitHub download fails SC-005 and 005 story 3 expectations |

## Phase 0 Output

See [research.md](./research.md) — channel (GitHub API + manifest), Inno silent upgrade, reqwest, semver, backoff, stream gating, checksum verification.

## Phase 1 Output

| Artifact | Path |
|----------|------|
| Data model | [data-model.md](./data-model.md) |
| Update manifest schema | [contracts/update-manifest.json](./contracts/update-manifest.json) |
| Settings extension | [contracts/settings-schema-extension.json](./contracts/settings-schema-extension.json) |
| Flow contract | [contracts/updater-flow.md](./contracts/updater-flow.md) |
| Validation guide | [quickstart.md](./quickstart.md) |

## Implementation sketch (for `/speckit-tasks`)

1. **`win2ap-core` updater module** — `check_for_update()`, `download_and_verify()`, `launch_installer()` per flow contract; env `WIN2AP_UPDATE_MANIFEST_URL` for tests.
2. **`settings.rs`** — serde fields with defaults; persist check results; backoff helper.
3. **Tray** — menu items + one-shot balloon/toast when new `updateOfferedVersion`; respect manual mode.
4. **Settings UI** — version label (existing), update mode, Check now, Install when available, link to `releaseNotesUrl`.
5. **Stream gate** — query session streaming flag before apply (wire to existing session/tray state).
6. **`release.yml`** — after building setup, write `update-manifest.json` from known URLs/version; upload as release asset; extend [005 release-artifacts](../005-windows-user-installer/contracts/release-artifacts.md) by reference in tasks.
7. **Tests** — semver ordering, sums line parse, backoff math; mock manifest fixture under `win2ap-core/tests/`.
8. **`docs/INSTALL.md`** — document automatic vs manual checks and fallback to browser download.