# Feature specs

Specs under `001-*`, `002-*`, and `003-*` were written for the pre–Rust rewrite (C# tray + Node AirPlay sender). **Behavior is implemented in Rust** under `crates/win2ap-core` and `crates/win2ap`.

When validating today:

- Build per [README](../README.md) (`cargo build --release -p win2ap` → `target/release/win2ap.exe`).
- Prefer **contracts** (`contracts/*.md`, `settings-schema.json`) and **quickstart.md** over **plan.md** / **tasks.md** file paths, which still mention removed projects (`src/WinAirPlay`, `scripts/airplay-send.js`).

**iPhone-like auto-streaming** (calibration + comparative acceptance): [`006-iphone-like-auto-stream/quickstart.md`](006-iphone-like-auto-stream/quickstart.md) and [`006-iphone-like-auto-stream/contracts/stability-benchmark.md`](006-iphone-like-auto-stream/contracts/stability-benchmark.md).

Older specs `001-*` / `002-*` remain historical; new validation should trace to **`006-*`** where they overlap.

**Integration stack governance** (layer ownership, orchestration purity, CI boundaries):
[`012-integration-stack/quickstart.md`](012-integration-stack/quickstart.md).