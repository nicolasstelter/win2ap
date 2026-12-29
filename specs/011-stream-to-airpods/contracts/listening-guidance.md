# Contract: Listening guidance copy

In-product strings for FR-009 / User Story 3. Implementations may shorten for tray balloons but must preserve meaning.

## Entry points

| Entry | When |
|-------|------|
| Stream to… empty or no personal device after search | First time or user taps **Why don’t I see my AirPods?** |
| Settings → Streaming → **Personal listening** | Always available |

## Primary message (Bluetooth-only setup)

**Title**: AirPods not listed?

**Body**:

win2ap sends audio to **AirPlay speakers on your Wi‑Fi** (Apple TV, HomePod, and some AirPods setups that appear there).

If your AirPods are paired to this PC **only with Bluetooth**, they will **not** show in this list. To hear the PC in those headphones, choose **AirPods** as the Windows sound output device instead.

win2ap does **not** replace Bluetooth headphones for PC playback.

## Secondary message (AirPods via Apple relay)

**Title**: When AirPods can appear here

**Body**:

AirPods sometimes show up as an AirPlay target when they are connected through an **Apple TV**, **HomePod**, **Mac**, or **iPhone** on the **same network**. Make sure that device is awake and on the same Wi‑Fi as this PC, then refresh the list.

## Actions

| Action | Behavior |
|--------|----------|
| **Got it** | Set `listeningGuidanceDismissed` true; hide until user opens help again |
| **Open Windows sound settings** | `ms-settings:sound` (or equivalent documented in quickstart) |
| **Refresh list** | Re-run discovery |

## Do not say

- That win2ap will stream over Bluetooth when only BT pairing exists
- That multi-room sync between ears and room speakers is guaranteed