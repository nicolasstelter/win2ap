# Feature Specification: Updater for the Installable App

**Feature Branch**: `007-installable-app-updater`

**Created**: 2025-12-29

**Status**: Draft

**Input**: User description: "add an updater for the installable up."

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Learn when a newer version is available (Priority: P1)

An everyday Windows user installed win2ap from the official release page and runs it from the tray. When the project publishes a newer version, they want to know without reading GitHub or rebuilding from source. The app checks an official update channel periodically (and when they ask) and tells them plainly that a new version exists, what changed at a high level, and how to get it.

**Why this priority**: Discovery is the first step; without it users stay on old builds and miss fixes for streaming stability and security.

**Independent Test**: Point the update channel at a staged “newer” release metadata fixture → installed older build surfaces “update available” with version label and link to release notes → no developer tools required.

**Acceptance Scenarios**:

1. **Given** win2ap was installed from an official release and is running, **When** a newer official version is published on the configured release channel, **Then** the user is notified within a reasonable interval (see success criteria) without manually visiting the website.
2. **Given** an update is available, **When** the user opens update information from the tray, **Then** they see the new version identifier, a short summary or pointer to full release notes, and a clear next step to install.
3. **Given** the user is already on the latest published version, **When** they check for updates manually, **Then** they see a clear “up to date” message with the version they are running.

---

### User Story 2 - Install an update with one guided flow (Priority: P1)

When the user chooses to update, they expect the same trust model as the original installer: download from the official source, verify integrity, and upgrade in place without losing tray workflow, settings, or paired receivers. The process should require explicit confirmation before replacing the installed application.

**Why this priority**: This is the core value of an updater—safe in-place upgrade without git, cargo, or hunting for a new setup file.

**Independent Test**: Install version A via official installer → publish version B → user initiates update from tray → after completion, Installed apps shows B, settings and pairings remain, shortcuts launch the new build.

**Acceptance Scenarios**:

1. **Given** an update is available and the user confirms install, **When** the update completes successfully, **Then** the previously installed version is replaced and the product version shown in Windows Installed apps matches the new release.
2. **Given** the user had saved streaming preferences and paired receivers under their Windows profile, **When** update finishes, **Then** those preferences and pairings remain available without manual file copy.
3. **Given** the user declines or cancels during the update flow, **When** cancellation is acknowledged, **Then** the currently installed version continues to run and user data is unchanged.

---

### User Story 3 - Update safely while streaming (Priority: P2)

A user may have an active stream when an update is offered. The product should avoid corrupting audio state or leaving a half-updated install. The user receives guidance to finish or stop streaming before applying an update, or the update defers until the app can restart cleanly.

**Why this priority**: win2ap is a live audio tool; abrupt replacement mid-stream causes bad UX and support burden.

**Independent Test**: Start stream → trigger update → user sees deferral or graceful stop guidance → after stream ends and user proceeds, update completes successfully.

**Acceptance Scenarios**:

1. **Given** audio is actively streaming to a receiver, **When** the user starts an update, **Then** they are warned that streaming should stop first and are not left with a broken partial install if they choose to wait.
2. **Given** the user stops streaming and confirms update, **When** the updater applies the package, **Then** the tray app restarts (or prompts relaunch) into the new version without requiring the user to run the standalone installer manually from a browser download folder.

---

### User Story 4 - Power-user and offline behavior (Priority: P3)

Some users block background network access or prefer to update only on demand. Others reinstall manually from the website. The updater respects “check on startup only” / manual check preferences and fails clearly when offline or when the release channel cannot be reached—without spamming errors every few minutes.

**Why this priority**: Matches real Windows networks and avoids nuisance notifications.

**Independent Test**: Disable network → manual check shows offline guidance → re-enable → check succeeds; set “manual only” → no automatic prompts until user checks.

**Acceptance Scenarios**:

1. **Given** the PC has no internet, **When** the user checks for updates, **Then** they see a plain-language offline message and the app remains fully usable on the current version.
2. **Given** the user disabled automatic update checks in settings, **When** they use the app normally, **Then** no automatic update notification appears until they choose “Check for updates.”

---

### Edge Cases

- **Release channel unreachable** (DNS failure, GitHub outage): User sees a retry-friendly message; automatic checks back off; manual check can be retried.
- **Corrupt or incomplete download**: Update does not replace the installed build; user sees failure reason and can retry; installed app remains runnable.
- **Integrity check failure** (checksum/signature mismatch): Update is aborted; user is told the package could not be verified and to download from the official release page.
- **Insufficient disk space**: Update fails before replacing files, with guidance to free space.
- **User lacks permission to modify install location**: Update explains that administrator approval or per-user install policy may be required, consistent with the original installer behavior.
- **Skipped versions** (user on 1.0, latest is 1.3): One step offers the latest published installer, not a chain of three prompts.
- **Downgrade attempt**: Not supported via updater; user is directed to uninstall/reinstall or official docs if they need an older build.
- **Same version re-published** (metadata bump only): Product does not treat identical version as an update loop.
- **Active stream + forced quit**: If the user forces quit during update, repair is possible by re-running update or official installer without duplicating startup entries (aligned with install feature repair behavior).

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: The installable win2ap MUST include an **in-product update experience** accessible from the tray (and/or Settings), distinct from asking users to clone the repository or run developer build commands.
- **FR-002**: The updater MUST determine availability by consulting an **official published release channel** (same source as consumer installer downloads), comparing the running product version to the latest published version.
- **FR-003**: Users MUST receive **explicit notification** when a newer version is available, including version identifier and access to release notes or an equivalent summary.
- **FR-004**: Installing an update MUST require **explicit user confirmation** before any replacement of installed application files begins.
- **FR-005**: The update process MUST **verify package integrity** using release-published verification data (e.g., checksum manifest supplied with the release) before applying an update; failed verification MUST abort without modifying the installed build.
- **FR-006**: Successful updates MUST **upgrade in place** for the same Windows user profile, preserving per-user application data (settings, pairings, log location semantics) unless release notes document a breaking migration that requires user acknowledgment in plain language.
- **FR-007**: Users MUST be able to **manually check for updates** at any time and see whether they are current, including the version string of the running install.
- **FR-008**: The product MUST support a **user preference** controlling whether automatic background checks run; when disabled, only manual checks occur.
- **FR-009**: Automatic checks MUST **back off** after repeated failures (network or channel errors) and MUST NOT show blocking error dialogs on every periodic attempt.
- **FR-010**: While audio streaming is active, the updater MUST **defer or warn** before applying an update so users are not left with undefined streaming state or a half-applied install.
- **FR-011**: After a successful update, the user MUST reach a **working tray application** on the new version without manually locating a downloaded setup file in arbitrary folders (shortcuts and Installed apps entry remain coherent).
- **FR-012**: Update failure MUST leave the **previous installed version runnable** whenever rollback is feasible; if not feasible, the user MUST receive clear recovery steps (retry update or run official installer repair).
- **FR-013**: The updater MUST NOT install unrelated software, toolbars, or optional bundles without explicit opt-in (consistent with installer policy).
- **FR-014**: Release metadata and update UI MUST remain accurate for **unsigned and signed** builds; authenticity guidance in release documentation still applies when signature verification is not available.
- **FR-015**: Telemetry or analytics for update funnels are **out of scope** unless added by a separate feature; only local logging needed for support MAY be written to existing user log locations.

### Key Entities *(include if feature involves data)*

- **Update channel metadata**: Published record of latest version, download location for the official installer, release notes reference, and integrity verification data for that artifact.
- **Local update state**: Last check time, result of last check, pending/offered version, user preference for automatic checks, and backoff state after errors.
- **Installed product version**: Version reported to the user and Windows Installed apps, used as the baseline for comparison.
- **Update session**: User-confirmed attempt to download, verify, and apply a specific target version, including outcome (success, cancelled, failed with reason).

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: In QA scenarios, **95%** of update attempts from version N to N+1 (official installer chain) complete with settings and at least one paired receiver retained without manual data copy.
- **SC-002**: Non-developer test participants can go from “update available” notification to a running tray icon on the new version in **under 3 minutes** on a typical home broadband connection, excluding time waiting for user to stop streaming.
- **SC-003**: When the release channel is healthy, **90%** of installations with automatic checks enabled receive an update-available indication within **24 hours** of a new release being published (assuming the app runs at least once during that window).
- **SC-004**: **100%** of simulated integrity-failure tests abort before modifying the installed application directory.
- **SC-005**: Support playbook for consumer installs no longer requires “download the new setup exe from GitHub and run it cold” as the **primary** upgrade path once this feature ships (manual download remains valid fallback).

## Assumptions

- Consumers already install win2ap via the **official Windows installer** feature (per-user default path, version visible in Installed apps).
- **Official releases** remain published on the project’s release page with versioned installer artifacts and published checksums (or equivalent integrity data).
- **In-place upgrade** reuses the same installation technology as the existing setup (running the newer official installer or equivalent silent upgrade mode), rather than inventing a parallel copy mechanism.
- **Microsoft Store / MSIX** auto-update is out of scope; update channel is the same as direct download releases.
- Users may still **manually download** an installer; the in-app updater is the recommended path, not the only path.
- **Breaking migrations** are rare; when they occur, release notes and an in-flow acknowledgment are sufficient for v1—automatic data transformation without user notice is not assumed.
- **Administrator elevation** rules match the original installer: per-user installs update within user-writable scope; machine-wide installs follow the same elevation pattern as initial install.