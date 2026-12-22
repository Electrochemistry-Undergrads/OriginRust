#!/usr/bin/env bash
# Argos installer, updater and uninstaller for macOS and Linux. Windows uses install.ps1.
#
#   bash install.sh                install Argos, or update and repair it, then start it
#   bash install.sh --update       fetch the branch and rebuild if there are new commits
#   bash install.sh --status       show what is installed
#   bash install.sh --uninstall    remove Argos (keeps your files and Argos's settings)
#   bash install.sh --help         all options
#
# How it works, the folders it uses and what must stay stable: installer/README.md.
#
# Written for bash 3.2 (macOS). Everything is inside functions and main runs on the last line, so the whole
# file is read before anything runs: an update may replace this file while it runs.

set -euo pipefail

DEFAULT_REPO="https://github.com/Electrochemistry-Undergrads/OriginRust.git"
DEFAULT_BRANCH="main"
# What is built and installed. Keep in step with install.ps1. The desktop app (argos-app) is added per platform.
PACKAGES=(argos-cli argos-mcp argos-launcher)
BINARIES=(argos argos-mcp argos-launcher)
# A lock older than this (minutes) belongs to an update that died. The launcher uses the same limit.
LOCK_STALE_MINUTES=360

usage() {
  cat <<'EOF'
Usage: install.sh [options]

  (no options)          install Argos, or update and repair it, then start it
  --update              fetch the branch; rebuild and reinstall if there are new commits
  --background          with --update: no questions, output to logs/update.log (used by the launcher)
  --status              show what is installed
  --uninstall           remove Argos (keeps your files, Argos's settings, Git and Rust)
  --branch NAME         follow another branch of the repository (saved)
  --repo URL            download from another repository URL (saved)
  --auto-update on|off  check for updates when Argos starts (saved)
  --force               rebuild even when the installed version is current
  --yes                 install missing tools and answer yes without asking
  --no-launch           do not start Argos at the end
  --no-path             do not link argos and argos-mcp into ~/.local/bin
  --home DIR            install folder (default: see installer/README.md)
EOF
}

# ---------------------------------------------------------------------------------------------- output

say() {
  if ((background)); then
    printf '%s %s\n' "$(date '+%Y-%m-%d %H:%M:%S')" "$*"
  else
    printf '%s\n' "$*"
  fi
}

step() {
  if ((background)); then
    say "$*"
  elif [[ -t 1 ]]; then
    printf '\n\033[1m==> %s\033[0m\n' "$*"
  else
    printf '\n==> %s\n' "$*"
  fi
}

warn() {
  if ((background)) || [[ ! -t 2 ]]; then
    say "Warning: $*" >&2
  else
    printf '\033[33mWarning:\033[0m %s\n' "$*" >&2
  fi
}

die() {
  if ((background)) || [[ ! -t 2 ]]; then
    say "Error: $*" >&2
  else
    printf '\033[31mError:\033[0m %s\n' "$*" >&2
  fi
  exit 1
}

# Asks a yes/no question on the terminal (also when the script itself is piped in). Default yes.
confirm() {
  if ((assume_yes)); then
    return 0
  fi
  if ((background)) || ! (: </dev/tty) 2>/dev/null; then
    die "$1 Run the installer again with --yes to agree."
  fi
  local answer=""
  printf '%s [Y/n] ' "$1"
  read -r answer </dev/tty || true
  case "$answer" in
    "" | y | Y | yes | Yes | YES) return 0 ;;
    *) return 1 ;;
  esac
}

# ---------------------------------------------------------------------------------------------- options

parse_args() {
  action=install
  background=0
  assume_yes=0
  force=0
  launch=1
  link_path=1
  stage2=0
  opt_branch=""
  opt_repo=""
  opt_auto=""
  opt_home=""
  other_options=0
  while (($#)); do
    case "$1" in
      --update) action=update ;;
      --background) background=1 ;;
      --status) action=status ;;
      --uninstall) action=uninstall ;;
      --branch) opt_branch="${2:?--branch needs a name}"; other_options=1; shift ;;
      --branch=*) opt_branch="${1#*=}"; other_options=1 ;;
      --repo) opt_repo="${2:?--repo needs a URL}"; other_options=1; shift ;;
      --repo=*) opt_repo="${1#*=}"; other_options=1 ;;
      --auto-update) opt_auto="${2:?--auto-update needs on or off}"; shift ;;
      --auto-update=*) opt_auto="${1#*=}" ;;
      --force) force=1; other_options=1 ;;
      --yes | -y) assume_yes=1 ;;
      --no-launch) launch=0; other_options=1 ;;
      --no-path) link_path=0; other_options=1 ;;
      --home) opt_home="${2:?--home needs a folder}"; shift ;;
      --home=*) opt_home="${1#*=}" ;;
      --stage2) stage2=1 ;;
      -h | --help) usage; exit 0 ;;
      *) usage >&2; echo >&2; die "Unknown option: $1" ;;
    esac
    shift
  done
  case "$opt_auto" in
    "" | on | off) ;;
    *) die "--auto-update takes on or off, not '$opt_auto'." ;;
  esac
  # The launcher passes --update --background; --background alone means the same.
  if ((background)) && [[ $action == install ]]; then
    action=update
  fi
}

# ---------------------------------------------------------------------------------------------- folders

set_paths() {
  case "$(uname -s)" in
    Darwin) platform=mac ;;
    Linux) platform=linux ;;
    *) die "This installer is for macOS and Linux. On Windows, run installer\\install.ps1 (or double-click 'Install Argos.cmd')." ;;
  esac
  [[ -n ${HOME:-} ]] || die "HOME is not set."

  if [[ $platform == mac ]]; then
    default_home="$HOME/Library/Application Support/Argos/Installation"
  else
    local data="${XDG_DATA_HOME:-}"
    [[ $data == /* ]] || data="$HOME/.local/share"
    default_home="$data/argos/installation"
  fi
  # The launcher runs HOME/install.sh with no --home, so a copy inside an install folder uses that folder.
  local own_dir
  own_dir="$(cd "$(dirname "${BASH_SOURCE[0]:-.}")" 2>/dev/null && pwd)" || own_dir=""
  if [[ -z $opt_home && -z ${ARGOS_HOME:-} && -n $own_dir && -d $own_dir/state && -d $own_dir/source ]]; then
    opt_home="$own_dir"
  fi
  argos_home="${opt_home:-${ARGOS_HOME:-$default_home}}"
  [[ $argos_home == /* ]] || argos_home="$PWD/$argos_home"
  argos_home="${argos_home%/}"

  src="$argos_home/source"
  state="$argos_home/state"
  logfile="$argos_home/logs/update.log"
  lockdir="$argos_home/update.lock"
  settings="$argos_home/settings.conf"

  if [[ $platform == mac ]]; then
    if [[ -n ${ARGOS_APP_DIR:-} ]]; then
      bundle="${ARGOS_APP_DIR%/}/Argos.app"
    elif [[ -s $state/app-bundle ]]; then
      bundle="$(cat "$state/app-bundle")"
    else
      bundle="$HOME/Applications/Argos.app"
    fi
    bindir="$bundle/Contents/MacOS"
  else
    bundle=""
    bindir="$argos_home/bin"
  fi

  # Tools installed by rustup, and Homebrew's, are not on the short PATH that apps started from the Finder get.
  PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH"
  if [[ $platform == mac ]]; then
    PATH="$PATH:/opt/homebrew/bin:/usr/local/bin"
  fi
  export PATH
}

# ---------------------------------------------------------------------------------------------- settings

write_default_settings() {
  [[ -f $settings ]] && return 0
  cat >"$settings" <<'EOF'
# Argos installer settings, read by the launcher and by updates. Comments go on their own lines.

# Check for updates when Argos starts: on or off.
auto_update = on
# Hours between update checks; 0 checks at every start.
check_hours = 1
# The branch of the repository to follow.
branch = main
EOF
}

# The value of a key in settings.conf (the last one wins), or $2.
setting() {
  local value=""
  if [[ -f $settings ]]; then
    value="$(sed -n "s/^[[:space:]]*$1[[:space:]]*=//p" "$settings" | tail -n 1 | sed 's/#.*//; s/^[[:space:]]*//; s/[[:space:]]*$//')"
  fi
  printf '%s' "${value:-$2}"
}

set_setting() {
  write_default_settings
  awk -v key="$1" -v value="$2" '
    $0 ~ "^[[:space:]]*" key "[[:space:]]*=" { if (!done) print key " = " value; done = 1; next }
    { print }
    END { if (!done) print key " = " value }
  ' "$settings" >"$settings.tmp"
  mv -f "$settings.tmp" "$settings"
}

# A key=value line of state/installed.txt.
installed_value() {
  [[ -f $state/installed.txt ]] || return 0
  sed -n "s/^$1=//p" "$state/installed.txt" | head -n 1
}

# ---------------------------------------------------------------------------------------------- lock

lock_is_stale() {
  local pid=""
  pid="$(cat "$lockdir/pid" 2>/dev/null || true)"
  if [[ -n $pid ]] && ! kill -0 "$pid" 2>/dev/null; then
    return 0
  fi
  if [[ -n "$(find "$lockdir" -maxdepth 0 -mmin +"$LOCK_STALE_MINUTES" 2>/dev/null)" ]]; then
    return 0
  fi
  # A lock without a pid after a minute: its owner died right after making it.
  [[ -z $pid && -n "$(find "$lockdir" -maxdepth 0 -mmin +1 2>/dev/null)" ]]
}

acquire_lock() {
  local waited=0
  while ! mkdir "$lockdir" 2>/dev/null; do
    if lock_is_stale; then
      rm -rf "$lockdir" || die "Could not remove the stale lock $lockdir."
      sleep 1
      continue
    fi
    if ((background)); then
      say "Another install or update is running; nothing to do."
      exit 0
    fi
    if ((waited == 0)); then
      say "Another install or update of Argos is running. Waiting for it to finish..."
    elif ((waited >= 1800)); then
      die "Another install or update has been running for 30 minutes. See $logfile, or try again later."
    fi
    sleep 5
    waited=$((waited + 5))
  done
  echo "$$" >"$lockdir/pid"
  have_lock=1
}

# shellcheck disable=SC2317  # called from the EXIT trap
release_lock() {
  if ((${have_lock:-0})); then
    rm -rf "$lockdir"
    have_lock=0
  fi
}

# ---------------------------------------------------------------------------------------------- tools

have() { command -v "$1" >/dev/null 2>&1; }

# 0 when version $1 >= $2 (dotted numbers; anything after a '-' is ignored).
version_at_least() {
  local IFS=.
  local -a a b
  read -r -a a <<<"${1%%-*}"
  read -r -a b <<<"${2%%-*}"
  local i x y
  for i in 0 1 2; do
    x="${a[i]:-0}"
    y="${b[i]:-0}"
    x="${x//[^0-9]/}"
    y="${y//[^0-9]/}"
    if ((10#${x:-0} > 10#${y:-0})); then return 0; fi
    if ((10#${x:-0} < 10#${y:-0})); then return 1; fi
  done
  return 0
}

rust_version() {
  rustc --version 2>/dev/null | awk '{print $2}' || true
}

wait_for_command_line_tools() {
  local waited=0
  say "A window asks to install Apple's Command Line Developer Tools: click Install, agree, and wait."
  say "This window continues when they are installed."
  until xcode-select -p >/dev/null 2>&1; do
    ((waited < 3600)) || die "The Command Line Developer Tools are still not installed. Install them (xcode-select --install) and run the installer again."
    sleep 10
    waited=$((waited + 10))
  done
}

# Checks the tools Argos needs to download and build. Interactive runs list what is missing and offer to
# install it; background runs only update Rust when it is too old. $1 is the Rust version the source needs
# (empty before the source is downloaded).
ensure_tools() {
  local need_rust="${1:-}" missing=() install_rust=0 clt=0

  if [[ $platform == mac ]]; then
    # /usr/bin/git and /usr/bin/cc exist even without the tools, as stubs that only offer to install them.
    if ! xcode-select -p >/dev/null 2>&1; then
      clt=1
      missing+=("Apple's Command Line Developer Tools (Git and a C compiler, about 1 GB; macOS asks you to confirm)")
    fi
  else
    local tool hint=()
    for tool in git cc curl; do
      have "$tool" || hint+=("$tool")
    done
    if ((${#hint[@]})); then
      die "Argos needs ${hint[*]}. Install them first, for example:
    sudo apt install git curl build-essential pkg-config      (Debian, Ubuntu)
    sudo dnf install git curl gcc pkgconf-pkg-config          (Fedora)"
    fi
  fi
  if ! have cargo || ! have rustc; then
    install_rust=1
    missing+=("Rust, from rustup.rs (about 600 MB, into ~/.cargo and ~/.rustup)")
  fi

  if ((${#missing[@]})); then
    ((background)) && die "Missing: ${missing[*]}. Run the installer from a terminal to install them."
    step "Argos needs some tools to build"
    local item
    for item in "${missing[@]}"; do
      say "  - $item"
    done
    confirm "Install them now?" || die "Cancelled. Nothing was installed."
    assume_yes=1
    if ((clt)); then
      step "Installing the Command Line Developer Tools"
      xcode-select --install >/dev/null 2>&1 || true
      wait_for_command_line_tools
    fi
    if ((install_rust)); then
      step "Installing Rust"
      have curl || die "curl is needed to install Rust."
      curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain stable ||
        die "Installing Rust failed. See https://rustup.rs to install it by hand."
      have cargo || die "Rust was installed but cargo is not in ${CARGO_HOME:-$HOME/.cargo}/bin."
    fi
  fi

  if [[ -n $need_rust ]]; then
    local have_version
    have_version="$(rust_version)"
    if ! version_at_least "$have_version" "$need_rust"; then
      if have rustup; then
        step "Updating Rust ($have_version is older than the $need_rust Argos needs)"
        rustup update stable || die "Updating Rust failed."
        have_version="$(rust_version)"
      fi
      version_at_least "$have_version" "$need_rust" ||
        die "Argos needs Rust $need_rust or newer, and this computer has $have_version. Update it (rustup update), or install Rust from https://rustup.rs."
    fi
  fi
}

# ---------------------------------------------------------------------------------------------- stage 1

# Clones the source, or moves it to the newest commit of the branch.
sync_source() {
  local branch="$1" repo="$2"
  if [[ ! -d $src/.git ]]; then
    if [[ -e $src ]]; then
      mv "$src" "$src.broken-$(date +%Y%m%d%H%M%S)"
    fi
    step "Downloading Argos ($branch)"
    ((background)) || say "If Git asks you to sign in to GitHub, use the account that can open the Argos repository."
    git clone --quiet --depth 1 --branch "$branch" "$repo" "$src" ||
      die "Could not download Argos from $repo (branch $branch). Check the internet connection and that your GitHub account can open the repository."
  else
    step "Checking for a new version of Argos ($branch)"
    if [[ -n $opt_repo ]]; then
      git -C "$src" remote set-url origin "$opt_repo"
    fi
    git -C "$src" fetch --quiet --depth 1 origin "$branch" ||
      die "Could not reach the Argos repository. Check the internet connection; if GitHub needs you to sign in again, run: \"$argos_home/install.sh\" --update"
    git -C "$src" checkout --quiet --force -B "$branch" FETCH_HEAD
    git -C "$src" clean -fdq
  fi
}

programs_present() {
  local b
  for b in "${BINARIES[@]}"; do
    [[ -x $bindir/$b ]] || return 1
  done
  [[ $platform != mac || -x $bindir/argos-app ]]
}

stage1() {
  mkdir -p "$argos_home" "$state" "$argos_home/logs"
  if ((background)); then
    if [[ -f $logfile ]] && (($(wc -c <"$logfile") > 1048576)); then
      tail -n 2000 "$logfile" >"$logfile.tmp" && mv -f "$logfile.tmp" "$logfile"
    fi
    exec >>"$logfile" 2>&1
    trap '' HUP
    export GIT_TERMINAL_PROMPT=0 GCM_INTERACTIVE=never
    export GIT_SSH_COMMAND="${GIT_SSH_COMMAND:-ssh -o BatchMode=yes}"
  fi
  write_default_settings
  if [[ -n $opt_auto ]]; then
    set_setting auto_update "$opt_auto"
    say "Update checks when Argos starts: $opt_auto."
    if [[ $action == install && -f $state/installed.txt ]] && ! ((other_options)); then
      return 0
    fi
  fi
  if [[ -n $opt_branch ]]; then
    set_setting branch "$opt_branch"
  fi
  local branch repo
  branch="$(setting branch "$DEFAULT_BRANCH")"
  repo="${opt_repo:-$DEFAULT_REPO}"

  if [[ $action == update && ! -d $src/.git ]] && ! ((background)); then
    say "Argos is not installed in $argos_home yet; installing it."
  fi
  if [[ $action == update && ! -d $src/.git ]] && ((background)); then
    die "Argos is not installed in $argos_home."
  fi

  acquire_lock
  touch "$state/last-check"
  ((background)) && say "Update check started (branch $branch)."
  ensure_tools ""
  sync_source "$branch" "$repo"

  local commit failed
  commit="$(git -C "$src" rev-parse HEAD)"
  if ((background)) && ! ((force)); then
    if [[ $commit == "$(installed_value commit)" ]] && programs_present; then
      say "Argos is up to date (${commit:0:7})."
      return 0
    fi
    failed="$(cat "$state/failed-commit" 2>/dev/null || true)"
    if [[ $commit == "$failed" ]]; then
      say "Commit ${commit:0:7} did not build before; waiting for a newer one."
      return 0
    fi
  fi

  local next="$src/installer/install.sh"
  [[ -f $next ]] || die "The downloaded source has no installer/install.sh."
  local forward=(--stage2 --home "$argos_home")
  ((assume_yes)) && forward+=(--yes)
  bash "$next" ${original_args[@]+"${original_args[@]}"} "${forward[@]}"
}

# ---------------------------------------------------------------------------------------------- stage 2

cargo_field() {
  sed -n "s/^$1[[:space:]]*=[[:space:]]*\"\\(.*\\)\"/\\1/p" "$src/Cargo.toml" | head -n 1
}

# Builds into source/target. Sets app_built.
build_programs() {
  export CARGO_TARGET_DIR="$src/target"
  unset CARGO_BUILD_TARGET
  local args=(build --release) p
  for p in "${PACKAGES[@]}"; do
    args+=(-p "$p")
  done
  ((background)) || say "The first build takes 5 to 20 minutes; later updates are faster."
  # One cargo run for everything, so shared crates are built once with one set of features.
  app_built=1
  if (cd "$src" && cargo "${args[@]}" -p argos-app); then
    return 0
  fi
  [[ $platform == linux ]] || return 1
  # The desktop app is newer on Linux than elsewhere (docs/tasks/T740-linux-desktop-app.md): go on without it.
  app_built=0
  warn "The desktop app did not build on this computer; building the command-line programs only. See docs/tasks/T740-linux-desktop-app.md."
  (cd "$src" && cargo "${args[@]}") || return 1
}

# Copies a program in so that a running copy keeps working: rename() over the old file is atomic.
put_program() {
  local from="$1" to="$2"
  cp -f "$from" "$to.new"
  chmod 755 "$to.new"
  mv -f "$to.new" "$to"
}

install_programs() {
  mkdir -p "$bindir"
  local b
  for b in "${BINARIES[@]}"; do
    [[ -f $CARGO_TARGET_DIR/release/$b ]] || die "The build did not make $b."
  done
  for b in "${BINARIES[@]}"; do
    put_program "$CARGO_TARGET_DIR/release/$b" "$bindir/$b"
  done
  if ((app_built)); then
    put_program "$CARGO_TARGET_DIR/release/argos-app" "$bindir/argos-app"
  fi
}

xml_escape() {
  local s="$1"
  s="${s//&/&amp;}"
  s="${s//</&lt;}"
  s="${s//>/&gt;}"
  printf '%s' "$s"
}

setup_mac_bundle() {
  local version="$1" env_block=""
  mkdir -p "$bundle/Contents/MacOS" "$bundle/Contents/Resources"
  cp -f "$src/crates/app/assets/icon/Argos.icns" "$bundle/Contents/Resources/Argos.icns"
  if [[ $argos_home != "$default_home" ]]; then
    env_block="  <key>LSEnvironment</key><dict><key>ARGOS_HOME</key><string>$(xml_escape "$argos_home")</string></dict>"
  fi
  cat >"$bundle/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>Argos</string>
  <key>CFBundleDisplayName</key><string>Argos</string>
  <key>CFBundleIdentifier</key><string>com.electrochemistry-undergrads.argos</string>
  <key>CFBundleExecutable</key><string>argos-launcher</string>
  <key>CFBundleIconFile</key><string>Argos</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>${version}</string>
  <key>CFBundleVersion</key><string>${version}</string>
  <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
  <key>LSApplicationCategoryType</key><string>public.app-category.education</string>
  <key>LSMinimumSystemVersion</key><string>11.0</string>
  <key>NSHighResolutionCapable</key><true/>
${env_block}
</dict>
</plist>
PLIST
  # A local ad-hoc signature, so macOS treats the bundle as one signed whole again after the files changed.
  if have codesign; then
    codesign --force --deep --sign - "$bundle" >/dev/null 2>&1 || warn "codesign failed; Argos still runs."
  fi
  # Tell Launch Services (Spotlight, Launchpad, the Dock) about the bundle and its icon now.
  local lsregister=/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister
  if [[ -x $lsregister ]]; then
    "$lsregister" -f "$bundle" >/dev/null 2>&1 || true
  fi
  touch "$bundle"
  printf '%s\n' "$bundle" >"$state/app-bundle"
}

# Desktop entry values: a quoted Exec argument escapes " ` $ and \, and the file format doubles \ again.
desktop_quote() {
  local s="$1"
  s="${s//\\/\\\\}"
  s="${s//\"/\\\"}"
  s="${s//\`/\\\`}"
  s="${s//\$/\\\$}"
  s="${s//\\/\\\\}"
  printf '"%s"' "$s"
}

setup_linux_menu() {
  local data="${XDG_DATA_HOME:-}"
  [[ $data == /* ]] || data="$HOME/.local/share"
  local apps="$data/applications" icons="$data/icons/hicolor/256x256/apps"
  mkdir -p "$apps" "$icons"
  cp -f "$src/crates/app/assets/icon/argos-256.png" "$icons/argos.png"
  cat >"$apps/argos.desktop.tmp" <<EOF
[Desktop Entry]
Type=Application
Name=Argos
GenericName=Data Analysis and Graphing
Comment=Scientific data analysis and graphing
Exec=$(desktop_quote "$bindir/argos-launcher") %F
Icon=argos
Terminal=false
Categories=Science;Education;DataVisualization;
StartupWMClass=argos
EOF
  mv -f "$apps/argos.desktop.tmp" "$apps/argos.desktop"
  if have update-desktop-database; then
    update-desktop-database "$apps" >/dev/null 2>&1 || true
  fi
}

link_command_line() {
  local links="$HOME/.local/bin" b
  mkdir -p "$links"
  for b in argos argos-mcp; do
    ln -sfn "$bindir/$b" "$links/$b"
  done
  case ":$PATH:" in
    *":$links:"*) ;;
    *) path_hint=1 ;;
  esac
}

notify_updated() {
  local title="Argos was updated" body="Restart Argos to use the new version."
  if [[ $platform == mac ]]; then
    /usr/bin/osascript -e 'on run argv' -e 'display notification (item 2 of argv) with title (item 1 of argv)' -e 'end run' \
      "$title" "$body" >/dev/null 2>&1 || true
  elif have notify-send; then
    notify-send "$title" "$body" >/dev/null 2>&1 || true
  fi
}

print_summary() {
  local version="$1" commit="$2"
  step "Argos $version (${commit:0:7}) is installed"
  if [[ $platform == mac ]]; then
    say "Open it from Applications, Launchpad or Spotlight (Cmd+Space, type Argos)."
    say "Drag it to the Dock to keep it there."
  elif ((app_installed)); then
    say "Open it from your applications menu (Argos)."
  else
    say "The desktop app could not be built on this computer; the command-line programs are installed."
  fi
  say "Argos checks for updates when it starts and installs them in the background."
  say ""
  say "  Update now:     \"$argos_home/install.sh\" --update"
  say "  Uninstall:      \"$argos_home/install.sh\" --uninstall"
  if ((link_path)); then
    say "  Command line:   argos, argos-mcp (in ~/.local/bin)"
  fi
  say "  AI assistants:  claude mcp add argos -- \"$bindir/argos-mcp\" --root /path/to/your/data"
  if ((link_path && ${path_hint:-0})); then
    say ""
    say "$HOME/.local/bin is not on your PATH. To use the argos command, add this line to ~/.zprofile or ~/.profile:"
    say "  export PATH=\"\$HOME/.local/bin:\$PATH\""
  fi
}

stage2() {
  [[ -d $src/.git ]] || die "No source in $src. Run the installer without --stage2."
  local need_rust version commit branch installed
  need_rust="$(cargo_field rust-version)"
  version="$(cargo_field version)"
  ensure_tools "$need_rust"
  commit="$(git -C "$src" rev-parse HEAD)"
  branch="$(git -C "$src" rev-parse --abbrev-ref HEAD)"
  installed="$(installed_value commit)"

  app_built=0
  app_installed=0
  if ((force)) || [[ $commit != "$installed" ]] || ! programs_present; then
    step "Building Argos ${version} (${commit:0:7})"
    if ! build_programs; then
      echo "$commit" >"$state/failed-commit"
      die "The build failed, so Argos keeps the version it had. The messages above say why."
    fi
    step "Installing"
    install_programs
  else
    say "Argos is up to date (${commit:0:7})."
  fi
  rm -f "$state/failed-commit"
  [[ -x $bindir/argos-app ]] && app_installed=1

  if [[ $platform == mac ]]; then
    setup_mac_bundle "$version"
  elif ((app_installed)); then
    setup_linux_menu
  fi
  if ((link_path)); then
    link_command_line
  fi
  cp -f "${BASH_SOURCE[0]}" "$argos_home/install.sh.new"
  chmod 755 "$argos_home/install.sh.new"
  mv -f "$argos_home/install.sh.new" "$argos_home/install.sh"
  {
    echo "commit=$commit"
    echo "branch=$branch"
    echo "version=$version"
    echo "date=$(date -u '+%Y-%m-%dT%H:%M:%SZ')"
    echo "subject=$(git -C "$src" log -1 --format=%s)"
  } >"$state/installed.txt"

  if ((background)); then
    if [[ $commit != "$installed" ]]; then
      say "Installed ${commit:0:7}: $(git -C "$src" log -1 --format=%s)"
      notify_updated
    fi
    return 0
  fi
  print_summary "$version" "$commit"
  if ((launch)) && [[ $action == install ]]; then
    if [[ $platform == mac ]]; then
      open "$bundle" || true
    elif ((app_installed)); then
      ARGOS_NO_UPDATE_CHECK=1 nohup "$bindir/argos-launcher" >/dev/null 2>&1 &
    fi
  fi
}

# ---------------------------------------------------------------------------------------------- status, uninstall

show_status() {
  if [[ ! -f $state/installed.txt ]]; then
    say "Argos is not installed in $argos_home."
    return 0
  fi
  say "Install folder:  $argos_home"
  say "Programs:        $bindir"
  say "Version:         $(installed_value version), commit $(installed_value commit | cut -c1-7) on $(installed_value branch)"
  say "                 $(installed_value subject)"
  say "Installed:       $(installed_value date)"
  say "Settings:        auto_update = $(setting auto_update on), check_hours = $(setting check_hours 1), branch = $(setting branch "$DEFAULT_BRANCH")"
  if [[ -f $state/last-check ]]; then
    local checked
    if [[ $platform == mac ]]; then
      checked="$(stat -f '%Sm' -t '%Y-%m-%d %H:%M' "$state/last-check" 2>/dev/null || echo '?')"
    else
      checked="$(date -r "$state/last-check" '+%Y-%m-%d %H:%M' 2>/dev/null || echo '?')"
    fi
    say "Last check:      $checked"
  fi
  if [[ -d $lockdir ]] && ! lock_is_stale; then
    say "An update is running now."
  fi
  if [[ -s $state/failed-commit ]]; then
    say "Not installed:   commit $(cut -c1-7 <"$state/failed-commit") did not build (see the log)."
  fi
  if [[ -f $logfile ]]; then
    say ""
    say "End of $logfile:"
    tail -n 20 "$logfile"
  fi
}

uninstall() {
  # Never remove a folder that does not look like an installation.
  case "$argos_home" in
    "" | / | "$HOME" | "$HOME/") die "Refusing to remove '$argos_home'." ;;
    *) ;;
  esac
  if [[ ! -d $src && ! -f $settings && ! -d $state ]]; then
    die "Argos is not installed in $argos_home."
  fi
  confirm "Remove Argos from this computer?" || die "Cancelled."
  acquire_lock

  local b link
  for b in argos argos-mcp; do
    link="$HOME/.local/bin/$b"
    if [[ -L $link && "$(readlink "$link")" == "$bindir/$b" ]]; then
      rm -f "$link"
    fi
  done
  if [[ $platform == mac ]]; then
    if [[ -f $bundle/Contents/MacOS/argos-launcher || -f $bundle/Contents/MacOS/argos-app ]]; then
      local lsregister=/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister
      if [[ -x $lsregister ]]; then
        "$lsregister" -u "$bundle" >/dev/null 2>&1 || true
      fi
      rm -rf "$bundle"
      say "Removed $bundle"
    fi
  else
    local data="${XDG_DATA_HOME:-}"
    [[ $data == /* ]] || data="$HOME/.local/share"
    if grep -qF "$bindir/argos-launcher" "$data/applications/argos.desktop" 2>/dev/null; then
      rm -f "$data/applications/argos.desktop" "$data/icons/hicolor/256x256/apps/argos.png"
      if have update-desktop-database; then
        update-desktop-database "$data/applications" >/dev/null 2>&1 || true
      fi
    fi
  fi
  cd /
  rm -rf "$argos_home"
  have_lock=0
  say "Removed $argos_home"
  say "Argos is uninstalled. Your projects and data, Argos's own settings and recovery files, Git and Rust are kept."
}

# ---------------------------------------------------------------------------------------------- main

main() {
  original_args=("$@")
  parse_args "$@"
  set_paths
  have_lock=0
  trap release_lock EXIT
  trap 'exit 130' INT
  trap 'exit 143' TERM
  if [[ $(id -u) == 0 ]] && ! ((stage2)); then
    warn "Running as root installs Argos for the root user only. Run the installer as yourself, without sudo."
  fi
  case "$action" in
    status) show_status ;;
    uninstall) uninstall ;;
    *)
      if ((stage2)); then
        stage2
      else
        stage1
      fi
      ;;
  esac
}

main "$@"; exit $?
