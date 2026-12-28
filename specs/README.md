# Feature specs

Specs under `001-*`, `002-*`, and `003-*` were written for the pre–Rust rewrite (C# tray + Node AirPlay sender). **Behavior is implemented in Rust** under `crates/win2ap-core` and `crates/win2ap`.

When validating today:

- Build per [README](../README.md) (`cargo build --release -p win2ap` → `target/release/win2ap.exe`).
- Prefer **contracts** (`contracts/*.md`, `settings-schema.json`) and **quickstart.md** over **plan.md** / **tasks.md** file paths, which still mention removed projects (`src/WinAirPlay`, `scripts/airplay-send.js`).

Active work may add new numbered specs (e.g. `004-*`) against the Rust codebase.