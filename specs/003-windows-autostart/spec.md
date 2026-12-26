# Feature Specification: Auto-Start at Windows Sign-In

**Feature Branch**: `003-windows-autostart`

**Created**: 2025-12-26

**Status**: Draft

**Input**: User description: "I want an option to auto start win2ap when booting"

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Turn on auto-start (Priority: P1)

A user wants win2ap to be ready in the notification area after they sign in to Windows, without opening the app manually each day. They open win2ap settings (or an equivalent discoverable control), enable **Start with Windows** (or similarly labeled option), and continue using the PC. After the next sign-in, win2ap is already running in the tray and they can start streaming to their AirPlay receiver immediately.

**Why this priority**: This is the core outcome of the request—optional automatic launch at boot/sign-in for everyday tray users.

**Independent Test**: Enable the option, sign out and sign back in (or restart), and confirm win2ap appears in the notification area without manually starting it.

**Acceptance Scenarios**:

1. **Given** win2ap is installed for the current Windows user and auto-start is **off**, **When** the user enables start-with-Windows and saves, **Then** the preference is stored and the product confirms success (or shows a clear error if the system blocks the change).
2. **Given** auto-start is **on**, **When** the user signs in to Windows, **Then** win2ap launches for that user within a reasonable time after the desktop is available, without requiring an extra click to open the app first.
3. **Given** auto-start is **on**, **When** win2ap launches due to sign-in, **Then** it behaves like a normal tray session (notification icon visible, no unexpected full-screen or modal blocking desktop use).

---

### User Story 2 - Turn off auto-start (Priority: P2)

A user no longer wants win2ap to launch automatically (temporary project, shared PC, or troubleshooting). They disable the same option in settings. After the next sign-in, win2ap does not start unless they open it manually.

**Why this priority**: Opt-in features must be reversible; users expect a single toggle to fully stop future automatic launches.

**Independent Test**: With auto-start enabled, disable it, restart or sign in again, and verify win2ap is absent until manually launched.

**Acceptance Scenarios**:

1. **Given** auto-start is **on**, **When** the user disables start-with-Windows and saves, **Then** future sign-ins do not launch win2ap automatically.
2. **Given** auto-start was just disabled, **When** the user signs in, **Then** manually starting win2ap still works normally with all other saved preferences intact.

---

### User Story 3 - Accurate on/off state in the UI (Priority: P3)

A user opens settings to check whether auto-start is enabled. The toggle reflects reality—even if they (or another tool) changed Windows startup entries outside win2ap, or a previous enable failed partially.

**Why this priority**: Prevents confusion and support issues ("I thought it was on" / duplicate startup entries).

**Independent Test**: Enable via win2ap, confirm toggle is on; remove startup via Windows settings if possible, reopen win2ap settings, and confirm the toggle shows off or offers to re-sync.

**Acceptance Scenarios**:

1. **Given** the user opens the auto-start control, **When** the screen loads, **Then** the shown on/off state matches whether Windows is currently configured to launch win2ap at sign-in for this user.
2. **Given** enabling auto-start fails (policy, permissions, or path issue), **When** the user attempts to turn it on, **Then** the toggle does not falsely show "on" and the user sees a plain-language reason and what to try next.

---

### Edge Cases

- **Corporate or locked-down PC**: Group policy blocks user startup entries—user sees a clear failure message; app continues to work when started manually; preference may remain "desired on" but UI explains it is not active.
- **Executable moved or reinstalled**: User enabled auto-start, then moved or updated the install path—on next toggle or settings open, product detects mismatch and offers to repair auto-start for the current install location.
- **Multiple Windows user accounts**: Auto-start applies only to the profile where the user enabled it; other users are unaffected.
- **Manual duplicate startup**: User also added win2ap via Task Manager or another utility—product avoids leaving conflicting duplicate entries where possible and documents that only one controlled entry is managed by win2ap.
- **Fast boot / delayed tray**: Icon may appear shortly after desktop; auto-started instance must not show repeated error balloons merely because networking or audio devices are still initializing.
- **Already running**: If win2ap is already running at sign-in (e.g., user never closed it), a second automatic launch must not create a confusing duplicate tray experience (single instance per user).

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: Users MUST be able to enable or disable **automatic launch at Windows sign-in** from a discoverable place in the tray application (dedicated settings surface or clearly labeled menu item).
- **FR-002**: The product MUST **persist** the user's auto-start preference for the same Windows user profile across application restarts.
- **FR-003**: When auto-start is **enabled**, the product MUST register so that win2ap starts automatically for that user at sign-in without administrator approval.
- **FR-004**: When auto-start is **disabled**, the product MUST remove that registration so win2ap does not start automatically at sign-in.
- **FR-005**: The settings UI MUST show the **current effective state** (whether sign-in launch is actually active), not only the last saved preference, when the two can diverge.
- **FR-006**: If the system prevents changing startup registration, the product MUST show a **clear, non-technical error** and MUST NOT report success.
- **FR-007**: Launch due to auto-start MUST start win2ap in **tray-first mode** consistent with manual launch (no extra setup wizard unless first-run onboarding already applies).
- **FR-008**: Auto-start MUST NOT automatically begin AirPlay streaming or change streaming quality, delay, or receiver selection; it only ensures the application is available.
- **FR-009**: The product MUST use a **single-instance policy per user** so sign-in launch does not leave multiple competing tray icons for the same profile.
- **FR-010**: If the registered launch target no longer matches the running installation, the product MUST detect this when the user views or changes auto-start and MUST allow the user to update registration to the current install.

### Key Entities *(include if feature involves data)*

- **Auto-start preference**: User's choice to launch win2ap at sign-in (on/off), stored per Windows user profile.
- **Sign-in launch registration**: The association between the Windows user session and the win2ap program that should run at sign-in, including which program location is registered.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: A new user can find and enable auto-start in under 30 seconds after opening win2ap settings, without documentation.
- **SC-002**: After enabling auto-start, at least 95% of sign-in attempts (in manual QA across restart and sign-out/sign-in) result in a usable win2ap tray icon within 2 minutes of desktop availability, without manual launch.
- **SC-003**: After disabling auto-start, 100% of test sign-ins do not launch win2ap until the user starts it manually.
- **SC-004**: When startup registration fails, 100% of test attempts show an explanatory message and leave the UI showing "off" or "not active" (never a false success).
- **SC-005**: Support-related confusion ("app didn't start at boot" / "started twice") is reduced compared to users who must rely on external Windows startup tools, measured by zero duplicate-tray reports in structured test passes for this feature.

## Assumptions

- "When booting" means **when the user signs in to Windows** (after login), not at the system boot screen before any user session.
- Auto-start is **per Windows user profile**, uses **standard user-level startup** (no admin installer step required), and defaults to **off** for new installations.
- win2ap remains a **notification-area (tray) application**; auto-start does not imply opening streaming settings or connecting to a receiver.
- Users who need streaming immediately at sign-in may still start a stream manually or use separate automation; this feature scope is **application auto-start only**.
- Existing persisted settings (last receiver, quality, mute, etc.) apply when the user later starts streaming from the auto-started tray session.