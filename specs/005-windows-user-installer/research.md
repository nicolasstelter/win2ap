# Research: Windows user installer

## Installer technology

**Decision**: **Inno Setup 6** (`installer/win2ap.iss`) compiling a single `win2ap-{version}-x64-setup.exe`.

**Rationale**:

- Matches FR-012 **per-user** default via `PrivilegesRequired=lowest` (no elevation for typical home installs).
- Registers **Apps & Features** under HKCU uninstall key with version and uninstaller path.
- Supports optional desktop shortcut checkbox, license/notice pages, and Pascal `[UninstallDelete]` / `CurUninstallStepChanged` for Run-key cleanup.
- Widely used in open-source Windows projects; easy to run headlessly in GitHub Actions (`ISCC.exe`).

**Alternatives considered**:

| Option | Why not primary |
|--------|-----------------|
| **WiX MSI** | Strong for enterprise GPO; heavier toolchain; per-user MSI UX often still prompts for elevation on some paths. |
| **MSIX / Store** | Explicitly out of scope for v1 (spec assumption). |
| **Raw zip of `win2ap.exe`** | No Start menu, no uninstall entry, fails FR-004/FR-005/SC-001. |
| **cargo-wix** | Ties release to MSI model; less ergonomic for bundling `scripts/` and notice files. |

## Install location and layout

**Decision**: Default install dir `{localappdata}\Programs\win2ap` (Inno `{userpf}` or explicit `{localappdata}\Programs\win2ap`).

**Rationale**:

- Standard pattern for per-user apps (e.g. many Electron/VS Code user installs).
- `std::env::current_exe()` and HKCU Run registration (feature 003) stay consistent—auto-start always points at the installed exe.
- User data remains in `%LOCALAPPDATA%\win2ap\` via existing `AppPaths`—upgrade/uninstall do not require moving pairings.

**Shipped files** (see [contracts/install-layout.md](./contracts/install-layout.md)):

- `win2ap.exe` (release build, embedded icon via `embed-resource`)
- `scripts\setup-firewall.ps1` beside exe (`AppPaths::firewall_script` probes `exe_dir/scripts/` first)
- `LICENSE`, `NOTICE` (GPL attribution for `cidermill-airplay`)

## Version and naming

**Decision**: `AppVersion` / artifact version = `[workspace.package].version` in root `Cargo.toml` (currently `0.2.0`). CI reads version once (e.g. `cargo metadata`) and passes to Inno `/DMyAppVersion=...`.

**Rationale**: Single source of truth; matches FR-010 and support triage.

## Code signing

**Decision**: **Optional** Authenticode signing in release workflow when repository secrets provide a certificate; unsigned builds allowed initially with documented SmartScreen expectations (spec assumption).

**Rationale**: Signing certs cost money and require secret management; blocking releases on signing would delay FR-001. Release notes describe official download host and filename pattern.

**Alternatives**: Delay all releases until signing — rejected for time-to-user.

## CI / release pipeline

**Decision**: Add **`.github/workflows/release.yml`** triggered **only by pushing a new git release tag** (primary maintainer path). Optional `workflow_dispatch` for dry runs is allowed but must not replace tag-gated releases.

**Trigger**:

```yaml
on:
  push:
    tags:
      - 'v*.*.*'   # e.g. v0.2.0 — must match [workspace.package].version
```

**Pipeline steps** (on successful tag push):

1. `cargo build --release -p win2ap`
2. Stage `dist/` per install-layout contract
3. Install Inno Setup on `windows-latest`, run `ISCC /DMyAppVersion=... installer/win2ap.iss`
4. Emit `SHA256SUMS.txt` for setup exe (+ optional portable zip later)
5. Create or update the **GitHub Release** for that tag and attach artifacts

**Version gate**: CI MUST fail if tag name (without `v` prefix) does not equal `Cargo.toml` workspace `version`, so installer filename and Apps display version stay aligned.

**Rationale**: FR-001 requires published installer; tag push is the explicit “ship this version” signal and matches how users expect GitHub Releases to work. PR/push CI (`rust.yml`) remains build/test only—no installer build on every commit.

## Uninstall and auto-start cleanup

**Decision**: Inno uninstaller runs a script step that **deletes** `HKCU\...\Run` value `win2ap` if present (same contract as [003 windows-run-registration](../003-windows-autostart/contracts/windows-run-registration.md)).

**Rationale**: FR-006; avoids orphaned startup pointing at removed path. Does not delete `%LOCALAPPDATA%\win2ap\` by default (pairings/settings preserved per common desktop app behavior—document in user install guide).

## Upgrade / repair

**Decision**: Inno `UsePreviousAppDir=yes`, same `AppId` GUID, `CloseApplications` for `win2ap.exe` optional prompt on upgrade.

**Rationale**: FR-009 in-place upgrade; user data untouched because it lives outside install dir.

## First-run audio routing guidance

**Decision**: Reuse Settings UI VB-Cable detection string; add lightweight **first-run** tray balloon or settings prompt once per profile when `useVirtualOutput` default true and cable absent—persist dismiss flag in `settings.json` (`audioRoutingOnboardingDismissed`).

**Rationale**: FR-013 without installer-time bundling of VB-Cable; installer completion page may link to vb-audio.com as optional text only.

## End-user documentation

**Decision**: Add `docs/INSTALL.md` linked from README top; README keeps **Build** for developers, **Install** for consumers.

**Rationale**: FR-011 / SC-004.

## GPL / redistribution

**Decision**: Installer shows MIT `LICENSE` + `NOTICE`; completion page includes link to **source tag** on GitHub matching release version (corresponding source offer for GPL-family dependency chain).

**Rationale**: FR-007 and NOTICE file guidance; full vendored source tree not embedded in installer.