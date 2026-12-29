# Contract: Release artifacts

## Release trigger (packaging CI)

| Event | Behavior |
|-------|----------|
| `git push` of tag `v{semver}` | **MUST** run release workflow: build installer, checksums, publish GitHub Release assets |
| Push to `main` / PR | **MUST NOT** produce consumer installer artifacts (Rust CI only) |
| `workflow_dispatch` | Optional for maintainer rehearsal; not a substitute for tag releases |

**Tag format**: `v` + `[workspace.package].version` from root `Cargo.toml` (example: tag `v0.2.0` when version is `0.2.0`).

**Failure**: Workflow **fails** if tag version ≠ `Cargo.toml` version or if Inno/build steps fail (no partial “release” without setup exe).

## Primary artifact

| Property | Value |
|----------|--------|
| Filename | `win2ap-{version}-x64-setup.exe` |
| `{version}` | `[workspace.package].version` from root `Cargo.toml` (e.g. `0.2.0`) |
| Architecture | x64 only (v1) |
| Installer engine | Inno Setup 6 output |

## Checksums file

| Property | Value |
|----------|--------|
| Filename | `SHA256SUMS.txt` |
| Format | One line per file: `{lowercase-sha256}  {filename}` (GNU coreutils style) |
| Contents | At minimum the setup exe; may include future zip artifacts |

## GitHub Release

Each **git tag release** (see trigger above) MUST attach:

1. `win2ap-{version}-x64-setup.exe`
2. `SHA256SUMS.txt`
3. `update-manifest.json` (in-app updater metadata; see `specs/007-installable-app-updater/contracts/update-manifest.json`)

Release description SHOULD include:

- Windows version requirements (10 1809+ / 11 x64)
- SmartScreen / signing status
- Link to `docs/INSTALL.md` on the release tag
- Source archive or tag URL for GPL corresponding source

## Optional (non-blocking v1)

| Artifact | Notes |
|----------|-------|
| Portable `win2ap-{version}-x64.zip` | Same layout as install root without uninstaller; documented as secondary for IT |
| Debug symbols `.pdb` | Separate optional download for crash diagnosis |

## Version display

Apps & Features **DisplayVersion** MUST equal `{version}` in the filename.