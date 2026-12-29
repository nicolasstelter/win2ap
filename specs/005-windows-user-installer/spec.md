# Feature Specification: Installable Windows App for Everyday Users

**Feature Branch**: `005-windows-user-installer`

**Created**: 2025-12-28

**Status**: Draft

**Input**: User description: "i wanna package it as an installable app for a normal windows user, not just for developers."

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Install and launch from the tray (Priority: P1)

A non-technical Windows user hears about win2ap and wants system audio on their Apple TV. They download an official installer from the project’s release page, run it, accept licenses if prompted, and finish setup without installing Rust, Git, or any developer tools. They open win2ap from the Start menu (or desktop shortcut if offered), see the notification-area icon, and can start streaming using the same tray actions they would expect from any small utility.

**Why this priority**: This is the core gap today—shipping a build path that only developers can follow blocks the majority of intended users.

**Independent Test**: On a clean Windows 10/11 64-bit VM with no Rust toolchain, complete install → launch → tray visible → user can open Settings and Discover/stream per existing product behavior.

**Acceptance Scenarios**:

1. **Given** a PC without win2ap and without a Rust development environment, **When** the user runs the official installer and completes it with default options, **Then** win2ap is installed in a standard application location and appears in the user’s application list (Start menu).
2. **Given** installation completed successfully, **When** the user launches win2ap from Start, **Then** the tray application starts without requiring command-line steps or manual copying of `target\release\win2ap.exe`.
3. **Given** the user just installed win2ap, **When** they open Settings from the tray menu, **Then** firewall help and log location guidance remain available without hunting for a source repository folder.

---

### User Story 2 - Uninstall cleanly and keep user data predictable (Priority: P2)

A user decides to remove win2ap. They use **Settings → Apps → Installed apps** (or equivalent) and uninstall win2ap. The application files and shortcuts are removed; the user is informed whether personal data (saved receivers, settings, logs) is kept or removed according to a clear choice or documented default.

**Why this priority**: Trustworthy uninstall is required for “real app” perception and avoids orphaned startup entries or duplicate installs.

**Independent Test**: Install → use app (create settings) → uninstall → verify entry gone from Apps list, shortcuts removed, and documented data handling matches spec.

**Acceptance Scenarios**:

1. **Given** win2ap is installed, **When** the user uninstalls through Windows, **Then** the uninstall completes without errors in normal test environments and win2ap no longer appears in the installed-apps list.
2. **Given** the user had enabled **Start with Windows** (see feature 003), **When** they uninstall win2ap, **Then** sign-in auto-launch for win2ap is not left behind as a broken startup entry.
3. **Given** uninstall finishes, **When** the user reinstalls later, **Then** they can use win2ap again without manual cleanup of old binaries in arbitrary folders.

---

### User Story 3 - Upgrade without losing everyday settings (Priority: P2)

An existing user receives a newer version. They run the new installer (or in-app update flow if provided). Their tray workflow, saved streaming preferences, and paired receivers continue to work without re-cloning a repository or rebuilding.

**Why this priority**: Non-developer users will not maintain a git checkout; upgrades must feel like any other Windows desktop app.

**Independent Test**: Install version A → configure settings and pair a receiver → install version B over the top → launch and confirm settings/receivers still present (same user profile).

**Acceptance Scenarios**:

1. **Given** win2ap is already installed for the same Windows user, **When** the user runs a newer official installer, **Then** the product upgrades in place and the previous version’s shortcuts still launch the updated app.
2. **Given** settings and pairings exist under the product’s per-user data location, **When** upgrade completes, **Then** those preferences remain available unless the release notes explicitly document a breaking migration (which must be surfaced to the user in plain language).

---

### User Story 4 - First-run guidance for audio routing (Priority: P3)

A user installs win2ap but has never used VB-Audio Virtual Cable. During or after install, they receive clear, optional guidance that the app works best with virtual audio cable software (or loopback mode if they choose it), including where to get it and that it is a separate install—not buried in a README for developers.

**Why this priority**: README today assumes technical readers; everyday users hit silence or wrong device without onboarding.

**Independent Test**: Fresh install on VM without VB-Cable → user sees concise guidance → can reach vendor/download info and return to streaming setup from the tray app.

**Acceptance Scenarios**:

1. **Given** first launch after install, **When** virtual cable is not detected (if the product can detect absence), **Then** the user sees a short, dismissible explanation and a link or instructions to install recommended audio routing software.
2. **Given** the user dismisses guidance, **When** they open Settings later, **Then** they can still find the same audio-routing help without reinstalling.

---

### User Story 5 - Install for multiple profiles on one PC (Priority: P3)

A household PC has separate Windows accounts. Each person who wants win2ap installs it while signed in to their own account (or uses an installer mode appropriate for that). Each account’s streaming settings and pairings remain separate.

**Why this priority**: Matches how `%LOCALAPPDATA%` data already works and avoids one user overwriting another’s receivers.

**Independent Test**: Two Windows user accounts → install/launch under each → verify separate settings stores and tray sessions per user.

**Acceptance Scenarios**:

1. **Given** two Windows user profiles on one machine, **When** each user installs and uses win2ap in their own session, **Then** each user’s preferences and pairings do not appear in the other user’s app session.

---

### Edge Cases

- **SmartScreen / “Unknown publisher”**: Unsigned or newly signed builds may show Windows warnings—the release process MUST document what users should expect and how official builds are identified (e.g., publisher name, download source).
- **Insufficient disk space or blocked install path**: Installer fails early with a clear message; partial install is rolled back or repair is offered.
- **Install without administrator rights**: Per-user install succeeds where Windows allows; if elevation is required for a chosen option, the user is told why before aborting—not a silent failure.
- **Antivirus quarantine**: User sees troubleshooting guidance (restore from quarantine, report false positive) in support/release notes; installer verifies main executable presence before reporting success.
- **Corporate managed PC**: Install may be blocked by policy—user sees failure reason; portable/exe-only path may remain documented for IT, but out of scope for “default consumer installer.”
- **Repair install**: User runs installer again on a broken install—repair/reinstall restores shortcuts and registered uninstall entry without duplicating auto-start hooks.
- **Side-by-side with old manual copies**: User still has `win2ap.exe` in Downloads—installed version is the supported path; auto-start and shortcuts point to the installed location after repair.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: The project MUST publish a **ready-to-run Windows installer** for 64-bit Windows 10 (1809+) and Windows 11 that does not require Rust, Git, Cargo, Node.js, or .NET SDK on the target machine.
- **FR-002**: Installation MUST provide a **guided setup flow** (welcome, install location confirmation or sensible default, progress, completion) understandable by non-technical users.
- **FR-003**: After installation, users MUST be able to start win2ap from **Windows Start menu**; optional **desktop shortcut** MAY be offered as an install-time checkbox defaulting to a sensible choice (e.g., on for consumer builds).
- **FR-004**: The installed application MUST register with Windows so it appears in **Installed apps** with a human-readable name, version, and publisher string suitable for support and uninstall.
- **FR-005**: Users MUST be able to **uninstall** win2ap through Windows Installed apps; uninstall MUST remove application binaries and shortcuts created by the installer.
- **FR-006**: Uninstall MUST remove or reconcile **sign-in auto-start registration** managed by win2ap so orphaned startup entries do not remain.
- **FR-007**: Installer MUST ship **license and third-party notices** (including copyleft components) in a form users can read during or immediately after install, consistent with open-source obligations.
- **FR-008**: The install layout MUST include **supporting assets** the tray app already depends on at runtime (e.g., firewall setup script path resolution relative to install dir) so post-install Settings features work without a git checkout.
- **FR-009**: Upgrading by running a newer official installer MUST **preserve per-user data** (settings, pairings, logs location) for the same Windows profile unless a documented major migration requires user acknowledgment.
- **FR-010**: Release artifacts MUST be **versioned** and identifiable (product version visible in Installed apps and in About/Settings if present) so users and support can match binaries to release notes.
- **FR-016**: Consumer **installer packaging MUST run automatically** when maintainers push a new **git release tag** (e.g. `v0.2.0` aligned with product version), producing the published setup exe and checksums on the matching GitHub Release—not on every ordinary commit to the default branch.
- **FR-011**: Documentation for **end users** (not developers) MUST describe: system requirements, download location, install steps, uninstall steps, optional VB-Cable setup, and where settings/logs live—without requiring `cargo build`.
- **FR-012**: Installer MUST support **per-user installation** as the default consumer path so users without administrator accounts can still install where Windows policy allows.
- **FR-013**: First-run or in-app help MUST explain **recommended audio routing** (virtual cable vs loopback) in plain language with pointers to external download for VB-Cable when not bundled.
- **FR-014**: Installation MUST NOT silently install unrelated software (no bundled adware/toolbars); optional components, if any, require explicit opt-in.
- **FR-015**: If installation fails, the user MUST see a **plain-language failure message** and whether retry or freeing disk space/admin approval may help.

### Key Entities *(include if feature involves data)*

- **Release package**: A versioned, published installer file plus checksum or signature metadata supplied with the release for integrity verification.
- **Installation record**: Windows registration entry linking display name, version, install location, and uninstall command.
- **Per-user application data**: Existing user-scoped store for settings, pairings, and logs (unchanged in location semantics for upgrades).
- **Install-time choices**: Optional shortcuts, accepted license acknowledgment, and per-user vs elevated install scope when offered.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: In structured usability tests, **90%** of participants classified as “non-developer Windows users” complete first-time install and reach a visible tray icon in **under 5 minutes** without written developer docs.
- **SC-002**: **100%** of QA install/uninstall cycles on supported Windows versions leave no broken **Installed apps** entry after uninstall completes successfully.
- **SC-003**: **95%** of upgrade test cases (install older release → install newer release) retain saved settings and at least one paired receiver without manual file copy.
- **SC-004**: Support checklist: **zero** required steps involving `cargo`, `git clone`, or `target\release` path in the primary end-user install guide.
- **SC-005**: Within **30 days** of first published installer, feedback channels (issues/discussions) show reduced “how do I build/run” questions relative to the prior developer-only README flow (qualitative triage by maintainers).

## Assumptions

- Target audience is **home users and enthusiasts** on **64-bit Windows 10 1809+ / Windows 11**, same LAN as AirPlay receivers, consistent with existing product requirements.
- **VB-Audio Virtual Cable** remains a **separate third-party install** unless a future legal/packaging decision explicitly bundles it; this feature covers clear user guidance, not relicensing VB-Cable.
- **Microsoft Store / MSIX** distribution is **out of scope** for the initial installer release unless later specified; delivery is via **project release downloads** (e.g., GitHub Releases).
- **Code signing** is highly recommended for consumer trust but may ship unsigned initially; release documentation will state publisher identity and download source so users can judge authenticity.
- **CLI commands** remain available for power users from the installed binary path, but marketing and install UX center on the **tray application**, not the terminal.
- Per-user data continues to live under the existing **user-local application data** convention; installer does not migrate data from arbitrary manual exe locations automatically (user may re-pair once).
- **Auto-start at sign-in** behavior remains governed by the existing auto-start feature; installer must cooperate (correct paths for startup registration) but does not change streaming semantics at install time.