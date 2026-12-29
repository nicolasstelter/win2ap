# Implementation Plan: Installable Windows App for Everyday Users

**Branch**: `005-windows-user-installer` | **Date**: 2025-12-28 | **Spec**: [spec.md](./spec.md)

**Input**: Feature specification from `/specs/005-windows-user-installer/spec.md`

## Summary

Ship a **per-user Inno Setup installer** and **GitHub Release** pipeline so non-developers can install win2ap from Start menu, uninstall via Windows Settings, and upgrade without losing `%LOCALAPPDATA%\win2ap\` data. Install layout places `scripts\setup-firewall.ps1` next to `win2ap.exe` for existing `AppPaths::firewall_script` resolution. Uninstaller removes HKCU Run value `win2ap`. Optional first-run onboarding flag in `settings.json` covers VB-Cable guidance.

## Technical Context

**Language/Version**: Rust 1.89 (workspace `rust-version`); Inno Setup 6 script for packaging; PowerShell on target PCs for firewall helper only

**Primary Dependencies**: Existing `win2ap` / `win2ap-core` crates; `embed-resource` for exe icon; CI Inno compiler (`ISCC.exe`)

**Storage**: Install dir `%LOCALAPPDATA%\Programs\win2ap\`; user data unchanged at `%LOCALAPPDATA%\win2ap\` (`AppPaths`)

**Testing**: Manual [quickstart.md](./quickstart.md); existing `cargo test -p win2ap-core`; release workflow smoke on `windows-latest`

**Target Platform**: Windows 10 1809+ x64, Windows 11 x64

**Project Type**: Desktop tray application + installer + release automation

**Performance Goals**: Installer build adds minutes to CI only; runtime unchanged

**Constraints**: Per-user install default (no admin); GPL/MIT notice in installer; no bundled VB-Cable; MSIX/Store out of scope v1

**Scale/Scope**: New `installer/` tree, `docs/INSTALL.md`, one GitHub workflow, small `AppSettings` field + onboarding UI touch

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

Project constitution (`.specify/memory/constitution.md`) is still a template — **not ratified**. Interim gates:

| Gate | Status |
|------|--------|
| Reuse existing paths, startup, single-instance | Pass |
| No new network services | Pass |
| User data outside install dir (upgrade-safe) | Pass |
| Minimal scope (no in-app updater v1) | Pass |
| Test-first constitution | **Waived** — quickstart + CI build |

**Post-design re-check**: Pass; Inno + release workflow justified vs zip-only (spec FR-004–FR-006).

## Project Structure

### Documentation (this feature)

```text
specs/005-windows-user-installer/
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/
│   ├── install-layout.md
│   ├── release-artifacts.md
│   ├── uninstall-cleanup.md
│   └── settings-schema-extension.json
├── checklists/requirements.md
└── tasks.md                    # Phase 2 — /speckit-tasks
```

### Source Code (repository root)

```text
installer/
└── win2ap.iss                  # NEW — Inno Setup definition + uninstall Run-key cleanup

docs/
└── INSTALL.md                  # NEW — end-user install/uninstall/VB-Cable

.github/workflows/
└── release.yml                 # NEW — build, stage, ISCC, SHA256, GitHub Release artifact

scripts/
└── setup-firewall.ps1          # existing — staged into install layout

crates/win2ap-core/src/
├── paths.rs                    # unchanged contract; install satisfies beside-exe script
└── settings.rs                 # + audio_routing_onboarding_dismissed

crates/win2ap/src/
├── tray.rs / ui/settings.rs    # first-run onboarding prompt (FR-013)
└── main.rs                     # unchanged tray entry

Cargo.toml                      # workspace version source for Inno / releases
README.md                       # Install section → docs/INSTALL.md
```

**Structure Decision**: Packaging lives in `installer/` + CI; application changes limited to onboarding flag and user docs.

## Complexity Tracking

> No constitution violations requiring justification.

## Phase 0 Output

See [research.md](./research.md) — installer technology (Inno Setup), layout, signing, CI, uninstall/Run-key cleanup, GPL notices.

## Phase 1 Output

| Artifact | Path |
|----------|------|
| Data model | [data-model.md](./data-model.md) |
| Install layout | [contracts/install-layout.md](./contracts/install-layout.md) |
| Release artifacts | [contracts/release-artifacts.md](./contracts/release-artifacts.md) |
| Uninstall cleanup | [contracts/uninstall-cleanup.md](./contracts/uninstall-cleanup.md) |
| Settings extension | [contracts/settings-schema-extension.json](./contracts/settings-schema-extension.json) |
| Validation guide | [quickstart.md](./quickstart.md) |

## Implementation sketch (for `/speckit-tasks`)

1. **`installer/win2ap.iss`** — `PrivilegesRequired=lowest`; `{localappdata}\Programs\win2ap`; ship exe, `scripts\`, LICENSE, NOTICE; Start + optional Desktop shortcuts; `AppVersion` from `/DMyAppVersion`; fixed `AppId` for upgrades; uninstall Pascal to delete HKCU Run `win2ap`.
2. **Stage script** — PowerShell `installer/stage-dist.ps1`: `cargo build --release -p win2ap`, copy artifacts per install-layout contract into `dist/`.
3. **`release.yml`** — **`on.push.tags: ['v*.*.*']`** only (see [release-artifacts.md](./contracts/release-artifacts.md)); verify tag matches `Cargo.toml` version; stage + Inno + `SHA256SUMS.txt`; attach to GitHub Release for that tag; optional `signtool` behind secret; optional `workflow_dispatch` for rehearsal only.
4. **`docs/INSTALL.md`** — Requirements, download, install, uninstall, data retention, VB-Cable, SmartScreen note.
5. **`README.md`** — Prominent **Install** link for non-developers; keep **Build** for contributors.
6. **`AppSettings`** — `audio_routing_onboarding_dismissed`; tray/settings first-run prompt when VB-Cable missing and flag false.
7. **Verify** — Execute [quickstart.md](./quickstart.md) on clean VM before tagging.