#!/usr/bin/env bash
# Enforces specs/012-integration-stack/contracts/orchestration-import-denylist.md
set -euo pipefail
cd "$(dirname "$0")/.."
cargo test -p win2ap-core --test integration_stack_boundary -- --nocapture