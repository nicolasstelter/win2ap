# Quickstart: Apple TV headphone route (MRP)

Routes **Heimkino** (or any paired Apple TV) to Bluetooth outputs (e.g. AirPods) **before** win2ap starts RAOP, so you do not open the TV remote for audio output each session.

## Build

```powershell
cargo build -p win2ap --features atv-mrp-route --release
cargo build -p atv_route_spike --release
```

## One-time: pair from the PC (PIN on TV)

Apple TV shows a **4-digit PIN on screen once** — type it in the terminal when prompted. No Siri Remote menus for pairing. After this, credentials persist; you do not pair again unless you revoke access on the TV.

```powershell
# tvOS 15+: pairs Companion + AirPlay (MRP has no LAN service); waits for PIN on stdin
cargo run -p atv_route_spike -- pair 192.168.178.117 --mrp-only
```

You may be prompted **twice** if AirPlay needs its own PIN. Or pass the first PIN on the command line:

```powershell
cargo run -p atv_route_spike -- pair 192.168.178.117 --mrp-only 4821
```

Check advertised protocols:

```powershell
cargo run -p atv_route_spike -- scan --host 192.168.178.117
```

Credentials: `%LOCALAPPDATA%\win2ap\atv_mrp.json` (same path win2ap uses when streaming).

## List output UIDs

AirPods must already be paired to the Apple TV over Bluetooth (Apple’s step, not win2ap). Listing UIDs uses MRP’s **active playback group**; see below if the list is only `Heimkino`.

```powershell
cargo run -p atv_route_spike -- outputs 192.168.178.117
```

Copy the identifier column into settings.

## Enable in `settings.json`

```json
"atvHeadphoneRoute": {
  "enabled": true,
  "appleTvSpeakerId": "192.168.178.117:7000",
  "outputDeviceUids": ["<uid-from-outputs>"],
  "strict": false
}
```

`appleTvSpeakerId` must match the speaker row id in win2ap (host:port for RAOP targets).

## Test route only

```powershell
cargo run -p atv_route_spike -- route 192.168.178.117 --uids <uid>
```

Then start a normal stream to Heimkino; with `enabled`, win2ap calls the same MRP command automatically — **no remote per session**.

### Capture AirPods UID from the PC

```powershell
cargo run -p atv_route_spike -- watch-outputs 192.168.178.117 --name AirPods
```

Leave this running ~2 minutes; open the AirPods case near the TV. If the TV auto-routes or reports a group change, the spike prints identifiers — copy the AirPods line into `outputDeviceUids`.

Snapshot at any moment: `cargo run -p atv_route_spike -- outputs 192.168.178.117`