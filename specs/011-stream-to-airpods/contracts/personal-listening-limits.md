# Contract: Personal listening limits (user-visible)

Honest limits for tray, settings, and help — aligned with spec edge cases and 008 multi-room honesty.

## What win2ap does

- Streams **Windows system audio** to **AirPlay receivers on your local network**.
- Treats **personal** targets (AirPods-class names) with **lower-latency defaults** when you have not set a per-device quality choice.
- Saves personal devices in the same **rooms** list as HomePod and Apple TV.

## What win2ap does not do (v1)

- **Stream to AirPods over Bluetooth alone** — use Windows sound output for BT-paired buds.
- **Show live AirPods battery** from Bluetooth advertisements on Windows.
- **Control noise cancellation or head tracking** on AirPods from the PC.
- **Keep ears and room speakers in perfect sync** when both are selected in multi-room.

## Multi-room warning (required before start)

When at least one **personal** and one **room** receiver are selected:

**Title**: Play in ears and room at once?

**Body**: Audio may reach your headphones and room speakers at slightly different times. This is normal; win2ap does not synchronize them.

**Buttons**: **Cancel** | **Play anyway**

## Failure messages (FR-010)

| Situation | User-facing summary |
|-----------|---------------------|
| Receiver busy on another Apple device | “AirPods are playing elsewhere. On your iPhone or Mac, switch AirPlay output, then try again.” |
| Receiver asleep / not on network | “Could not reach [name]. Wake the device or open the AirPods case near a relay, then retry.” |
| Pairing trust revoked | “Pairing expired. Remove and pair again.” |