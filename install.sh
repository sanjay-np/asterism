#!/bin/sh
# Asterism installer.
#
#   curl -fsSL https://raw.githubusercontent.com/sanjay-np/asterism/main/install.sh | sh
#
# Installs for the current user only (no root): the program in ~/.local/bin, Settings in the
# app launcher, its icon, a systemd user unit (not enabled), and a config file if there's none.
# It takes the prebuilt program from the latest GitHub release, and builds from source when
# there's no release for this machine or the prebuilt one can't run here.
#
# Options: see usage() below, or run it with --help (after `sh -s --` when piped).
#
# Everything is inside main(), called on the last line, so a download cut short runs nothing.

set -eu

REPO="sanjay-np/asterism"
MIN_RUST="1.88"

# Kept here rather than read back from the script's own comments: piped into sh, $0 is "sh"
usage() {
    cat <<'END'
Asterism installer

  curl -fsSL https://raw.githubusercontent.com/sanjay-np/asterism/main/install.sh | sh -s -- [OPTIONS]

Options:
  --source        build from source even if a release exists
  --version TAG   install that release (e.g. v0.1.0) instead of the latest
  --prefix DIR    install under DIR instead of ~/.local
  --uninstall     remove what this script installed (your settings stay)
  --purge         with --uninstall, remove your settings, state and cache too
  -h, --help      show this

The same can be set with ASTERISM_PREFIX, ASTERISM_VERSION and ASTERISM_REF (the branch or
tag a source build uses: the chosen version if there is one, else main).
END
}

say() { printf '\033[1m==>\033[0m %s\n' "$*"; }
note() { printf '    %s\n' "$*"; }
warn() { printf '\033[33mwarning:\033[0m %s\n' "$*" >&2; }
die() { printf '\033[31merror:\033[0m %s\n' "$*" >&2; exit 1; }
has() { command -v "$1" >/dev/null 2>&1; }

# A file from the web to a path, with whichever of curl or wget is here (main checks that one
# is, so a missing tool isn't lost in a caller's silenced error output)
fetch() {
    if has curl; then
        curl -fsSL --retry 2 -o "$2" "$1"
    else
        wget -q -O "$2" "$1"
    fi
}

# Whether version $1 (like 1.91.0) is at least $2 (like 1.88)
at_least() {
    [ "$(printf '%s\n%s\n' "$2" "$1" | sort -V | head -n 1)" = "$2" ]
}

# The distribution's package for libxkbcommon's development files, for the hint
xkb_package() {
    if has pacman; then echo "pacman -S libxkbcommon"
    elif has apt-get; then echo "apt install libxkbcommon-dev pkg-config build-essential"
    elif has dnf; then echo "dnf install libxkbcommon-devel pkgconf gcc"
    elif has zypper; then echo "zypper install libxkbcommon-devel pkg-config gcc"
    elif has xbps-install; then echo "xbps-install libxkbcommon-devel pkg-config gcc"
    else echo "your distribution's libxkbcommon development package"
    fi
}

# The distribution's package for a C compiler, for the hint
cc_package() {
    if has pacman; then echo "pacman -S base-devel"
    elif has apt-get; then echo "apt install build-essential"
    elif has dnf; then echo "dnf install gcc"
    elif has zypper; then echo "zypper install gcc"
    elif has xbps-install; then echo "xbps-install base-devel"
    else echo "your distribution's gcc or clang package"
    fi
}

# The prebuilt program: true if it was unpacked into $1 and runs on this machine
try_release() {
    dir=$1
    arch=$(uname -m)
    asset="asterism-$arch-linux.tar.gz"
    if [ -n "$VERSION" ]; then
        base="https://github.com/$REPO/releases/download/$VERSION"
    else
        base="https://github.com/$REPO/releases/latest/download"
    fi
    say "Looking for a prebuilt Asterism for $arch"
    if ! fetch "$base/$asset" "$dir/$asset" 2>/dev/null; then
        note "none found"
        return 1
    fi
    if fetch "$base/$asset.sha256" "$dir/$asset.sha256" 2>/dev/null; then
        expected=$(cut -d ' ' -f 1 "$dir/$asset.sha256")
        actual=$(sha256sum "$dir/$asset" | cut -d ' ' -f 1)
        [ "$expected" = "$actual" ] || die "the download's checksum doesn't match; try again later"
    else
        warn "the release has no checksum; installing without checking it"
    fi
    tar -xzf "$dir/$asset" -C "$dir"
    [ -x "$dir/asterism/asterism" ] || die "the release archive has no program in it"
    # Built against an older glibc and libxkbcommon; ldd says if this machine lacks either
    if has ldd && ldd "$dir/asterism/asterism" 2>&1 | grep -q "not found"; then
        note "it can't run here:"
        ldd "$dir/asterism/asterism" 2>&1 | grep "not found" | sed 's/^/      /'
        return 1
    fi
    SOURCE_DIR="$dir/asterism"
    PROGRAM="$dir/asterism/asterism"
    return 0
}

build_from_source() {
    say "Building Asterism from source (a few minutes)"
    has git || die "git is needed to build from source"
    has cc || die "a C compiler (cc) is needed to link the program: $(cc_package)"
    if ! has cargo; then
        die "Rust is needed to build from source. Install it from https://rustup.rs, then run this again."
    fi
    rust=$(rustc --version 2>/dev/null | cut -d ' ' -f 2)
    if ! at_least "${rust:-0}" "$MIN_RUST"; then
        die "Rust $MIN_RUST or newer is needed (this is ${rust:-unknown}); run: rustup update stable"
    fi
    if has pkg-config && ! pkg-config --exists xkbcommon; then
        die "libxkbcommon's development files are missing: $(xkb_package)"
    fi

    src="$CACHE/source"
    if [ -d "$src/.git" ]; then
        note "updating $src"
        git -C "$src" fetch --quiet --depth 1 origin "$REF"
        git -C "$src" checkout --quiet --force FETCH_HEAD
    else
        rm -rf "$src"
        mkdir -p "$CACHE"
        git clone --quiet --depth 1 --branch "$REF" "https://github.com/$REPO.git" "$src"
    fi
    (cd "$src" && cargo build --release --locked)
    SOURCE_DIR="$src"
    PROGRAM="$src/target/release/asterism"
}

install_files() {
    say "Installing into $PREFIX"
    install -Dm755 "$PROGRAM" "$BIN"

    # Settings in the app launcher, starting this copy whatever the launcher's PATH is
    desktop="$DATA/applications/asterism-settings.desktop"
    mkdir -p "$(dirname "$desktop")"
    # Quoted, so a prefix with spaces stays one path (main refuses characters these quotes
    # would need escaped)
    sed "s|^Exec=asterism |Exec=\"$BIN\" |" "$SOURCE_DIR/contrib/asterism-settings.desktop" > "$desktop"
    install -Dm644 "$SOURCE_DIR/assets/logo/asterism.svg" "$DATA/icons/hicolor/scalable/apps/asterism.svg"

    # A user unit for sessions started by systemd, left for you to enable
    unit="$CONFIG/systemd/user/asterism.service"
    mkdir -p "$(dirname "$unit")"
    sed "s|^ExecStart=.*|ExecStart=\"$BIN\"|; /^# Installed by hand/d" "$SOURCE_DIR/contrib/asterism.service" > "$unit"
    has systemctl && systemctl --user daemon-reload 2>/dev/null || true

    # The documented example as a starting config, never over one you have
    if [ ! -e "$CONFIG/asterism/config.toml" ]; then
        install -Dm644 "$SOURCE_DIR/config.example.toml" "$CONFIG/asterism/config.toml"
        CONFIG_NEW=1
    fi
}

uninstall() {
    say "Removing Asterism"
    if has systemctl && systemctl --user is-enabled asterism.service >/dev/null 2>&1; then
        systemctl --user disable asterism.service >/dev/null 2>&1 || true
    fi
    for f in "$BIN" "$DATA/applications/asterism-settings.desktop" \
        "$DATA/icons/hicolor/scalable/apps/asterism.svg" "$CONFIG/systemd/user/asterism.service"; do
        # An if, not `[ … ] && …`: a missing last file would end the loop with status 1, and
        # set -e would stop the script there
        if [ -e "$f" ]; then rm -f "$f"; note "removed $f"; fi
    done
    if [ "$PURGE" = 1 ]; then
        for d in "$CONFIG/asterism" "${XDG_STATE_HOME:-$HOME/.local/state}/asterism" "$CACHE"; do
            if [ -e "$d" ]; then rm -rf "$d"; note "removed $d"; fi
        done
    else
        note "your settings stay in $CONFIG/asterism (--purge removes them)"
    fi
    if pgrep -x asterism >/dev/null 2>&1; then
        note "Asterism is still running; it stops with your session, or now with: pkill -x asterism"
    fi
    note "remember to take Asterism out of your compositor's startup and keybindings"
}

next_steps() {
    say "Asterism is installed: $BIN"
    if [ "${CONFIG_NEW:-0}" = 1 ]; then note "a starting config is in $CONFIG/asterism/config.toml"; fi
    case ":$PATH:" in
        *":$PREFIX/bin:"*) ;;
        *) warn "$PREFIX/bin isn't on your PATH: add it, or use the full path below" ;;
    esac

    # Already running: the new program takes over on a restart
    if [ -n "${WAYLAND_DISPLAY:-}" ] && "$BIN" msg ping 2>/dev/null | grep -q pong; then
        echo
        say "A shell is running. Restart it to use this version:"
        note "pkill -x asterism; setsid -f $BIN"
        return
    fi

    echo
    say "Start it with your session"
    if [ -n "${NIRI_SOCKET:-}" ]; then
        note "Add to ~/.config/niri/config.kdl (and take out your old bar or shell):"
        note "    spawn-at-startup \"$BIN\""
    elif [ -n "${HYPRLAND_INSTANCE_SIGNATURE:-}" ]; then
        note "Add to your Hyprland config (and take out your old bar or shell):"
        note "    exec-once = $BIN"
    else
        note "niri:      spawn-at-startup \"$BIN\""
        note "Hyprland:  exec-once = $BIN"
    fi
    note "or, with systemd: systemctl --user enable --now asterism.service"
    echo
    note "Then bind some keys, e.g. Mod+Space to: $BIN msg launcher"
    note "Keybindings, settings and more: https://github.com/$REPO#getting-started"
}

main() {
    PREFIX="${ASTERISM_PREFIX:-$HOME/.local}"
    VERSION="${ASTERISM_VERSION:-}"
    MODE=install
    FROM_SOURCE=0
    PURGE=0
    while [ $# -gt 0 ]; do
        case "$1" in
            --source) FROM_SOURCE=1 ;;
            --version) [ $# -ge 2 ] || die "--version needs a tag"; VERSION=$2; shift ;;
            --prefix) [ $# -ge 2 ] || die "--prefix needs a directory"; PREFIX=$2; shift ;;
            --uninstall) MODE=uninstall ;;
            --purge) PURGE=1 ;;
            -h|--help) usage; exit 0 ;;
            *) die "unknown option: $1 (try --help)" ;;
        esac
        shift
    done
    # A source build takes the chosen version too, however it was chosen
    REF="${ASTERISM_REF:-${VERSION:-main}}"

    [ "$(id -u)" != 0 ] || die "run this as yourself, not root: it installs for your user"
    [ "$(uname -s)" = Linux ] || die "Asterism runs on Linux only"

    # The path goes quoted into a desktop file and a systemd unit, and through sed: refuse what
    # those would need escaped (% is a specifier to both)
    case "$PREFIX" in
        *[\"\\\`\$%\|\&]*) die "the prefix can't contain any of: \" \\ \` \$ % | &" ;;
    esac
    BIN="$PREFIX/bin/asterism"
    CONFIG="${XDG_CONFIG_HOME:-$HOME/.config}"
    DATA="${XDG_DATA_HOME:-$HOME/.local/share}"
    CACHE="${XDG_CACHE_HOME:-$HOME/.cache}/asterism"

    if [ "$MODE" = uninstall ]; then
        uninstall
        return
    fi

    has curl || has wget || die "neither curl nor wget is installed"

    work=$(mktemp -d)
    trap 'rm -rf "$work"' EXIT INT TERM
    if [ "$FROM_SOURCE" = 1 ] || ! try_release "$work"; then
        build_from_source
    fi
    install_files
    next_steps
}

main "$@"
