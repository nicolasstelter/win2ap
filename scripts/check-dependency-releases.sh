#!/usr/bin/env bash
# Fail when pinned deps are stale: IOPP git rev behind upstream, or crates.io ahead of workspace pins.
# Verify the full IOPP flow stack shares one git rev and matches Cargo.lock.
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

WORKSPACE_IOPP_CRATES=(iopp_ap)
IOPP_LOCK_CRATES=(
  iopp_ap iopp_alac iopp_core iopp_hap iopp_mdns iopp_ntp iopp_rtp iopp_rtsp iopp_wasapi
)

# Workspace deps with exact semver pins in root Cargo.toml (not git, not "1" / "0.*" ranges).
CRATES_IO_PINNED=(
  cidermill-airplay
  wasapi
  mdns-sd
  alac
  rubato
  tray-icon
  winit
)

IOPP_GIT_REPO="${IOPP_GIT_REPO:-iopp-kit/project}"

workspace_pin() {
  local crate="$1"
  grep -E "^[[:space:]]*${crate}[[:space:]]*=" Cargo.toml \
    | head -n1 \
    | sed -E 's/.*=\s*"([^"#]+)".*/\1/' \
    | tr -d '[:space:]'
}

workspace_iopp_rev() {
  local crate="$1"
  grep -E "^[[:space:]]*${crate}[[:space:]]*=" Cargo.toml \
    | head -n1 \
    | sed -nE 's/.*rev\s*=\s*"([^"]+)".*/\1/p'
}

lock_git_sha() {
  local source="$1"
  sed -nE 's/.*#([0-9a-f]{40}).*/\1/p' <<<"$source"
}

lock_version() {
  local crate="$1"
  awk -v crate="$crate" '
    $0 == "name = \"" crate "\"" { found=1; next }
    found && /^version = / { gsub(/"/, "", $3); print $3; exit }
  ' Cargo.lock
}

lock_git_source() {
  local crate="$1"
  awk -v crate="$crate" '
    $0 == "name = \"" crate "\"" { found=1; next }
    found && /^source = / { print; exit }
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

github_compare_ahead() {
  local base="$1"
  local head="$2"
  local url="https://api.github.com/repos/${IOPP_GIT_REPO}/compare/${base}...${head}"
  curl -fsS \
    -H "Accept: application/vnd.github+json" \
    -H "User-Agent: win2ap-dependency-check (https://github.com/nicolasstelter/win2ap)" \
    "$url" \
    | python3 -c "import sys, json; d=json.load(sys.stdin); print(d.get('ahead_by', 0))"
}

iopp_latest_release_tag() {
  curl -fsS \
    -H "Accept: application/vnd.github+json" \
    -H "User-Agent: win2ap-dependency-check (https://github.com/nicolasstelter/win2ap)" \
    "https://api.github.com/repos/${IOPP_GIT_REPO}/tags?per_page=100" \
    | python3 -c "
import json, re, sys
tags = json.load(sys.stdin)
semver = []
for t in tags:
    n = t.get('name', '')
    if re.fullmatch(r'v\d+\.\d+\.\d+', n):
        semver.append((n, t['commit']['sha']))
if not semver:
    sys.exit(2)
def key(item):
    return tuple(int(x) for x in item[0][1:].split('.'))
tag, sha = max(semver, key=key)
print(tag, sha)
"
}

check_iopp_newer_release() {
  local pinned="$1"
  local tag_info latest_tag latest_sha ahead
  if ! tag_info="$(iopp_latest_release_tag)"; then
    echo "::error::No v*.*.* release tags found on ${IOPP_GIT_REPO}"
    return 1
  fi
  latest_tag="${tag_info%% *}"
  latest_sha="${tag_info#* }"
  if [[ "$latest_sha" == "$pinned" ]]; then
    echo "iopp release: pinned=${pinned} latest_tag=${latest_tag} (current)"
    return 0
  fi
  ahead="$(github_compare_ahead "$pinned" "$latest_sha")"
  if [[ -z "$ahead" ]]; then
    echo "::error::Could not compare IOPP pin to tag ${latest_tag}"
    return 1
  fi
  echo "iopp release: pinned=${pinned} latest_tag=${latest_tag}@${latest_sha} ahead_by=${ahead}"
  if [[ "$ahead" -gt 0 ]]; then
    echo "::error::IOPP release ${latest_tag} (${latest_sha}) is newer than pinned rev ${pinned}. Bump iopp_ap rev and Cargo.lock."
    return 1
  fi
  echo "iopp release: pin is ahead of ${latest_tag} (pre-release / fork pin)"
  return 0
}

check_iopp_git_pin() {
  local crate rev locked source lock_sha failed=0
  local pinned_rev="" first_source=""

  for crate in "${WORKSPACE_IOPP_CRATES[@]}"; do
    rev="$(workspace_iopp_rev "$crate")"
    if [[ -z "$rev" ]]; then
      echo "::error::${crate} missing git rev in root Cargo.toml [workspace.dependencies]"
      failed=1
      continue
    fi
  done
  pinned_rev="$(workspace_iopp_rev iopp_ap)"
  if [[ -z "$pinned_rev" ]]; then
    return 1
  fi

  for crate in "${IOPP_LOCK_CRATES[@]}"; do
    locked="$(lock_version "$crate")"
    if [[ -z "$locked" ]]; then
      echo "::error::${crate} not found in Cargo.lock (run cargo build / cargo update -p iopp_ap)"
      failed=1
      continue
    fi
    source="$(lock_git_source "$crate")"
    if [[ -z "$source" ]]; then
      echo "::error::${crate} has no git source in Cargo.lock (expected git pin, not path-only patch)"
      failed=1
      continue
    fi
    lock_sha="$(lock_git_sha "$source")"
    if [[ -z "$lock_sha" ]]; then
      echo "::error::${crate} lock source missing git SHA: ${source}"
      failed=1
      continue
    fi
    if [[ "$pinned_rev" != "$lock_sha" && "$pinned_rev" != "${lock_sha:0:${#pinned_rev}}" ]]; then
      echo "::error::${crate} lock SHA (${lock_sha}) does not match iopp_ap pin (${pinned_rev}). Run: cargo update -p iopp_ap"
      failed=1
    fi
    if [[ -z "$first_source" ]]; then
      first_source="$source"
    elif [[ "$source" != "$first_source" ]]; then
      echo "::error::IOPP lock revisions differ for ${crate}. Run: cargo update -p iopp_ap"
      failed=1
    fi
    echo "${crate}: pin=${pinned_rev} lock=${locked} ${source}"
  done

  return "$failed"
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

failed=0
check_iopp_git_pin || failed=1

first_rev="$(workspace_iopp_rev iopp_ap)"
if [[ -n "$first_rev" ]]; then
  check_iopp_newer_release "$first_rev" || failed=1
fi

for crate in "${CRATES_IO_PINNED[@]}"; do
  if ! grep -qE "^[[:space:]]*${crate}[[:space:]]*=" Cargo.toml; then
    echo "::warning::Skipping ${crate}: not in [workspace.dependencies]"
    continue
  fi
  check_pinned_crate "$crate" || failed=1
done

if [[ "$failed" -ne 0 ]]; then
  exit 1
fi

echo "IOPP git pin OK; no newer upstream IOPP; pinned crates match lockfile and crates.io."