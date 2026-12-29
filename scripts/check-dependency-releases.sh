#!/usr/bin/env bash
# Fail when workspace-pinned crates have a newer release on crates.io.
# Verify path dependency on iopp_ap (not on crates.io).
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

need() {
  command -v "$1" >/dev/null 2>&1 || {
    echo "missing required command: $1" >&2
    exit 2
  }
}
need curl
need python3

workspace_pin() {
  local crate="$1"
  grep -E "^[[:space:]]*${crate}[[:space:]]*=" Cargo.toml \
    | head -n1 \
    | sed -E 's/.*=\s*"([^"#]+)".*/\1/' \
    | tr -d '[:space:]'
}

lock_version() {
  local crate="$1"
  awk -v crate="$crate" '
    $0 == "name = \"" crate "\"" { found=1; next }
    found && /^version = / { gsub(/"/, "", $3); print $3; exit }
  ' Cargo.lock
}

crates_io_latest() {
  local crate="$1"
  curl -fsS \
    -H "User-Agent: win2ap-dependency-check (https://github.com/nicolasstelter/win2ap)" \
    "https://crates.io/api/v1/crates/${crate}" \
    | python3 -c "import sys, json; print(json.load(sys.stdin)['crate']['max_version'])"
}

semver_gt() {
  printf '%s\n%s\n' "$1" "$2" | sort -V | tail -n1
}

check_pinned_crate() {
  local crate="$1"
  local pinned locked latest newer
  pinned="$(workspace_pin "$crate")"
  if [[ -z "$pinned" ]]; then
    echo "::error::Could not read workspace pin for ${crate} in Cargo.toml"
    return 1
  fi
  locked="$(lock_version "$crate")"
  if [[ -z "$locked" ]]; then
    echo "::error::${crate} not found in Cargo.lock (run cargo build / cargo update)"
    return 1
  fi
  latest="$(crates_io_latest "$crate")"
  if [[ -z "$latest" || "$latest" == "null" ]]; then
    echo "::error::crates.io returned no max_version for ${crate}"
    return 1
  fi

  echo "${crate}: workspace=${pinned} lock=${locked} crates.io=${latest}"

  local failed=0
  if [[ "$pinned" != "$locked" ]]; then
    echo "::error::${crate} lockfile (${locked}) does not match Cargo.toml pin (${pinned}). Run: cargo update -p ${crate}"
    failed=1
  fi
  newer="$(semver_gt "$pinned" "$latest")"
  if [[ "$newer" != "$pinned" && "$newer" == "$latest" ]]; then
    echo "::error::${crate} ${latest} is on crates.io (pinned ${pinned}). Bump workspace dependency and run tests."
    failed=1
  fi
  return "$failed"
}

check_iopp_path_dep() {
  local iopp_pkg iopp_root version_line
  iopp_pkg="$ROOT/../../coding/iopp/packages/iopp_ap/Cargo.toml"
  iopp_root="$ROOT/../../coding/iopp/Cargo.toml"
  if [[ ! -f "$iopp_pkg" ]]; then
    echo "::error::iopp_ap path missing (expected ../../coding/iopp/packages/iopp_ap from repo root). Clone iopp beside win2airplay."
    return 1
  fi
  version="$(awk '/^\[workspace\.package\]/{p=1;next} p&&/^version =/{gsub(/"/,"",$3); print $3; exit}' "$iopp_root" 2>/dev/null || true)"
  echo "iopp_ap: path=../../coding/iopp/packages/iopp_ap version=${version:-unknown}"
  return 0
}

failed=0
check_iopp_path_dep || failed=1
for crate in cidermill-airplay; do
  check_pinned_crate "$crate" || failed=1
done

if [[ "$failed" -ne 0 ]]; then
  exit 1
fi

echo "iopp path dependency present; pinned crates match lockfile and crates.io."