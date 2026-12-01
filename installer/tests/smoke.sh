#!/usr/bin/env bash
# Smoke test of installer/install.sh and sheaf-launcher on macOS or Linux, inside a temporary folder.
#
#   bash installer/tests/smoke.sh [--keep]
#
# It installs from a local commit of this checkout (uncommitted changes included) into a temporary HOME,
# then checks: the installed files, --status, a background check with nothing new, the launcher starting
# an update when one is due, a commit that does not build, the lock, --auto-update off, and --uninstall.
# The real installation, ~/Applications and your PATH are not touched. The first build takes as long as a
# normal install (10 to 20 minutes); --keep leaves the temporary folder for inspection.
set -euo pipefail

root="$(cd "$(dirname "$0")/../.." && pwd)"
keep=0
[[ ${1:-} == --keep ]] && keep=1

export RUSTUP_HOME="${RUSTUP_HOME:-$HOME/.rustup}" CARGO_HOME="${CARGO_HOME:-$HOME/.cargo}"
export PATH="$CARGO_HOME/bin:$PATH"
tmp="$(mktemp -d "${TMPDIR:-/tmp}/sheaf-smoke.XXXXXX")"
export HOME="$tmp/home"
export SHEAF_APP_DIR="$tmp/Applications"
unset XDG_DATA_HOME SHEAF_HOME SHEAF_NO_UPDATE_CHECK CARGO_TARGET_DIR
mkdir -p "$HOME"

failures=0
pass() { printf '  ok    %s\n' "$*"; }
fail() { printf '  FAIL  %s\n' "$*"; failures=$((failures + 1)); }
check() { # description, command...
  local what="$1"
  shift
  if "$@" >/dev/null 2>&1; then pass "$what"; else fail "$what"; fi
}
section() { printf '\n== %s\n' "$*"; }

cleanup() {
  if ((keep)); then
    echo "Kept $tmp"
  else
    rm -rf "$tmp"
  fi
}
trap cleanup EXIT

if [[ "$(uname -s)" == Darwin ]]; then
  inst="$HOME/Library/Application Support/Sheaf/Installation"
  bindir="$SHEAF_APP_DIR/Sheaf.app/Contents/MacOS"
else
  inst="$HOME/.local/share/sheaf/installation"
  bindir="$inst/bin"
fi
log="$inst/logs/update.log"

# A repository with one commit holding this checkout as it is now.
repo="$tmp/repo"
git clone -q "$root" "$repo"
(cd "$root" && git ls-files -m -o --exclude-standard -z) | while IFS= read -r -d '' f; do
  mkdir -p "$repo/$(dirname "$f")"
  cp -p "$root/$f" "$repo/$f"
done
(cd "$root" && git ls-files -d -z) | while IFS= read -r -d '' f; do rm -f "$repo/$f"; done
commit_all() { git -C "$repo" add -A && git -C "$repo" -c user.name=smoke -c user.email=smoke@example.invalid commit -qm "$1" --allow-empty; }
git -C "$repo" checkout -q -b smoke-test
commit_all "smoke: working tree"
head_of() { git -C "$repo" rev-parse HEAD; }
installed() { sed -n 's/^commit=//p' "$inst/state/installed.txt" 2>/dev/null || true; }
installer() { bash "$repo/installer/install.sh" "$@"; }
age_last_check() { touch -t 200001010000 "$inst/state/last-check"; }
checks_started() { grep -c 'Update check started' "$log" 2>/dev/null || true; }
# Waits until the installed commit is $1 and no update holds the lock.
wait_installed() {
  local i
  for ((i = 0; i < 360; i++)); do
    if [[ "$(installed)" == "$1" && ! -d $inst/update.lock ]]; then return 0; fi
    sleep 5
  done
  return 1
}
edit_launcher_comment() { printf '\n// smoke test edit %s\n' "$1" >>"$repo/crates/launcher/src/main.rs"; }

section "Install (this takes a while)"
installer --repo "$repo" --branch smoke-test --no-launch --yes
check "installed commit is the test commit" test "$(installed)" == "$(head_of)"
for b in sheaf sheaf-mcp sheaf-launcher; do
  check "$b is installed" test -x "$bindir/$b"
done
check "the installer copied itself" test -x "$inst/install.sh"
check "settings follow the test branch" grep -q '^branch = smoke-test$' "$inst/settings.conf"
check "sheaf is linked into ~/.local/bin" test "$(readlink "$HOME/.local/bin/sheaf")" == "$bindir/sheaf"
check "the installed CLI runs" "$bindir/sheaf" --help
check "the installed MCP server runs" "$bindir/sheaf-mcp" --version
app_installed=0
if [[ -x $bindir/sheaf-app ]]; then
  app_installed=1
fi
if [[ "$(uname -s)" == Darwin ]]; then
  check "the desktop app is in the bundle" test "$app_installed" == 1
  check "the bundle starts the launcher" grep -q '<string>sheaf-launcher</string>' "$SHEAF_APP_DIR/Sheaf.app/Contents/Info.plist"
  check "the bundle has its icon" test -f "$SHEAF_APP_DIR/Sheaf.app/Contents/Resources/Sheaf.icns"
  check "the bundle is signed" codesign --verify "$SHEAF_APP_DIR/Sheaf.app"
elif ((app_installed)); then
  check "the menu entry starts the launcher" grep -q "sheaf-launcher" "$HOME/.local/share/applications/sheaf.desktop"
else
  echo "  (the desktop app did not build on this Linux computer; its checks are skipped)"
fi

section "Status and a check with nothing new"
check "--status names the commit" sh -c "bash '$inst/install.sh' --status | grep -q '$(head_of | cut -c1-7)'"
installer --update --background
check "the background check says it is up to date" sh -c "tail -n 3 '$log' | grep -q 'up to date'"

section "The launcher starts an update when one is due"
# A stand-in app that records its arguments, so no window opens.
cat >"$tmp/stub-app" <<EOF
#!/bin/sh
printf '%s\n' "\$*" >"$tmp/app-args"
EOF
chmod 755 "$tmp/stub-app"
# Updates put the real app back, so the stand-in goes in again before each start.
stub_app() { cp -f "$tmp/stub-app" "$bindir/sheaf-app"; }
stub_app
edit_launcher_comment 1
commit_all "smoke: update"
age_last_check
before="$(checks_started)"
"$bindir/sheaf-launcher" one "two words"
check "the launcher passed the arguments to the app" test "$(cat "$tmp/app-args")" == "one two words"
if wait_installed "$(head_of)"; then pass "the background update installed the new commit"; else fail "the background update installed the new commit"; fi
check "one update check ran" test "$(checks_started)" == "$((before + 1))"
if ((app_installed)); then
  check "the update replaced the stand-in app" sh -c "! cmp -s '$tmp/stub-app' '$bindir/sheaf-app'"
fi
stub_app
before="$(checks_started)"
"$bindir/sheaf-launcher"
sleep 3
check "a recent check is not repeated" test "$(checks_started)" == "$before"

section "A commit that does not build"
good="$(installed)"
printf '\nthis is not rust\n' >>"$repo/crates/launcher/src/main.rs"
commit_all "smoke: broken"
broken="$(head_of)"
if installer --update --background; then fail "the update reports the failed build"; else pass "the update reports the failed build"; fi
check "the failing commit is remembered" test "$(cat "$inst/state/failed-commit")" == "$broken"
check "the installed version is kept" test "$(installed)" == "$good"
check "the kept launcher still works" "$bindir/sheaf-launcher"
installer --update --background
check "the failing commit is not built again" sh -c "tail -n 3 '$log' | grep -q 'did not build before'"
git -C "$repo" checkout -q HEAD~1 -- crates/launcher/src/main.rs
edit_launcher_comment 2
commit_all "smoke: fixed"
installer --update --background
check "the next good commit is installed" test "$(installed)" == "$(head_of)"
check "the failure is forgotten" test ! -e "$inst/state/failed-commit"
stub_app

section "The lock"
mkdir "$inst/update.lock"
sleep 600 &
holder=$!
echo "$holder" >"$inst/update.lock/pid"
installer --update --background
check "a background update steps aside" sh -c "tail -n 1 '$log' | grep -q 'nothing to do'"
age_last_check
before="$(checks_started)"
"$bindir/sheaf-launcher"
sleep 3
check "an update that is running is not started twice" test "$(checks_started)" == "$before"
kill "$holder" 2>/dev/null || true
wait "$holder" 2>/dev/null || true
installer --update --background
check "a lock whose process is gone is taken over" sh -c "tail -n 1 '$log' | grep -q 'up to date'"

section "Turning updates off"
installer --auto-update off
check "the setting is saved" grep -q '^auto_update = off$' "$inst/settings.conf"
age_last_check
before="$(checks_started)"
"$bindir/sheaf-launcher"
sleep 3
check "the launcher starts no update" test "$(checks_started)" == "$before"

section "Uninstall"
installer --uninstall --yes
check "the install folder is gone" test ! -e "$inst"
check "the command-line link is gone" test ! -e "$HOME/.local/bin/sheaf"
if [[ "$(uname -s)" == Darwin ]]; then
  check "the app bundle is gone" test ! -e "$SHEAF_APP_DIR/Sheaf.app"
else
  check "the menu entry is gone" test ! -e "$HOME/.local/share/applications/sheaf.desktop"
fi

echo
if ((failures)); then
  echo "$failures check(s) failed."
  keep=1
  exit 1
fi
echo "All checks passed."
