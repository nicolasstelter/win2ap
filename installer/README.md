# win2ap Windows installer

Consumer packaging uses **Inno Setup 6**. Layout contract: [`specs/005-windows-user-installer/contracts/install-layout.md`](../specs/005-windows-user-installer/contracts/install-layout.md).

## Local build (maintainers)

Prerequisites: [Rust 1.89+](https://rustup.rs/), [Inno Setup 6](https://jrsoftware.org/isinfo.php) (`ISCC.exe` on PATH or default install path).

```powershell
cd $repoRoot
.\installer\stage-dist.ps1   # downloads VB-Audio Virtual Cable setup from vb-audio.com (network)
$ver = (Select-String -Path Cargo.toml -Pattern '^\s*version\s*=\s*"([^"]+)"' | Select-Object -First 1).Matches.Groups[1].Value
& "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe" "/DMyAppVersion=$ver" installer\win2ap.iss
```

Output: `dist\win2ap-{version}-x64-setup.exe` and staged files under `dist\staging\`.

Offline staging: place `VBCABLE_Setup_x64.exe` (from [VB-Cable driver pack](https://vb-audio.com/Cable/)) in `dist\staging\thirdparty\` and run with `WIN2AP_SKIP_VBCABLE_STAGE=1`.

The setup wizard offers an optional **Install VB-Audio Virtual Cable** task (on by default). It launches VB-Audio’s installer with Administrator rights; licensing is between you and VB-Audio.

## CI

Pushing a git tag `v{semver}` matching root `Cargo.toml` runs [`.github/workflows/release.yml`](../.github/workflows/release.yml) and attaches the setup exe to the GitHub Release.