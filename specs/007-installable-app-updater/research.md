# Research: Installable app updater

## Update metadata source

**Decision**: Use the **GitHub Releases API** (`GET /repos/{owner}/{repo}/releases/latest`) as the primary update channel, with a documented fallback URL for a static **`update-manifest.json`** attached to each release (generated in the release workflow).

**Rationale**: Releases already publish `win2ap-{version}-x64-setup.exe` and `SHA256SUMS.txt` per [005 release-artifacts](../005-windows-user-installer/contracts/release-artifacts.md). The API returns tag name, body (release notes), and asset URLs without maintaining a separate version server. A static manifest reduces dependency on API rate limits and allows maintainers to pin `channel_url` in settings for forks or mirrors.

**Alternatives considered**:

| Alternative | Rejected because |
|-------------|------------------|
| RSS/Atom only | No structured asset URLs or checksum pairing |
| Custom version server | Extra hosting and ops; diverges from GitHub Releases truth |
| winget as sole updater | Out of scope for in-app flow; good future complement |

## Version comparison

**Decision**: Compare **semantic versions** derived from `CARGO_PKG_VERSION` (running build) against release tag `v{x.y.z}` (strip leading `v`). Pre-release tags (`-rc.1`) are treated as newer only when explicitly enabled in maintainer docs; consumer channel uses **stable releases only** (`draft`/`prerelease` ignored).

**Rationale**: Matches workspace `Cargo.toml` and installer `AppVersion` / filename convention.

**Alternatives considered**: Lexicographic compare on strings (error-prone for `0.10` vs `0.9`).

## Apply update mechanism

**Decision**: **Download official setup exe** to a user-writable temp directory, **verify SHA-256** against `SHA256SUMS.txt` from the same release, then **launch Inno Setup** with silent upgrade flags (`/VERYSILENT /SUPPRESSMSGBOXES /NORESTART` + `CloseApplications` already configured in `installer/win2ap.iss`). Main `win2ap.exe` **exits** before launching the installer; installer restarts the app via existing `[Run]` postinstall when not silent—or updater relaunches after silent install via scheduled `win2ap.exe` invocation.

**Rationale**: Reuses fixed `AppId` and `UsePreviousAppDir=yes` for in-place upgrade without a second packaging technology. Data remains under `%LOCALAPPDATA%\win2ap\` outside `{app}`.

**Alternatives considered**:

| Alternative | Rejected because |
|-------------|------------------|
| Delta/binary patch | High complexity; no existing infrastructure |
| zip swap in `{app}` | Bypasses uninstall registry, shortcuts, and Inno upgrade semantics |
| Separate updater MSI | New toolchain; duplicates Inno |

## Where updater logic lives

**Decision**: New **`win2ap-updater` module** inside `win2ap-core` (check, download, verify, spawn installer) with thin **tray + Settings UI** in `crates/win2ap`. Optional tiny **`win2ap-update-bootstrap.exe`** deferred unless silent self-restart proves unreliable in QA.

**Rationale**: Core holds HTTP, semver, paths, and logging; tray handles notifications and stream-deferral policy.

**Alternatives considered**: Shell-only PowerShell script (worse UX integration, harder stream gating).

## HTTP client

**Decision**: Add **`reqwest`** (blocking client, rustls, default-features minimized) to `win2ap-core` for release metadata, manifest, sums file, and setup exe download with progress callbacks.

**Rationale**: Windows 10+ TLS; async not required for infrequent update checks; ecosystem standard.

**Alternatives considered**: `ureq` (acceptable; reqwest chosen for redirect/progress maturity).

## User preferences and backoff

**Decision**: Persist **`updateCheckMode`** (`automatic` | `manual`) and **`updateState`** (last check, last result, offered version, failure streak) in `settings.json` with schema extension; automatic checks on tray startup and every 24h while running; exponential backoff cap 7 days after repeated failures.

**Rationale**: Meets spec FR-007–FR-009 without new files beyond settings contract.

## Stream-active gating

**Decision**: Expose session streaming state from existing `Session`/tray state; block **Apply update** until stream stopped, with optional “Stop streaming and update” single action.

**Rationale**: FR-010; avoids `CloseApplications=force` mid-stream without user consent.

## Integrity and signing

**Decision**: **Mandatory SHA-256** verification against release `SHA256SUMS.txt` before execute. **Authenticode** verification **optional** when setup is signed; unsigned builds remain supported with UI text pointing to official GitHub org/repo download page.

**Rationale**: Matches 005 signing-optional posture; FR-005 satisfied by checksums already published in CI.

## Release CI changes

**Decision**: Extend **`release.yml`** to attach **`update-manifest.json`** per release with fields: `version`, `tag`, `setupAssetName`, `sha256SumsUrl`, `setupDownloadUrl` (API asset URL or stable redirect pattern), `releaseNotesUrl`, `publishedAt`.

**Rationale**: Enables optional static channel URL and documents contract for clients.