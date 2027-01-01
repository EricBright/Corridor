# Packaging: Linux AppImage only

Corridor ships as a **Linux x86_64 AppImage** in the CiteWell convention: the
artifact set is `dist/Corridor-x86_64.AppImage`, its `.sha256`, and its
`.zsync`. Windows and macOS are not built and not supported.

The `.zsync` is not decoration: it is the differential-update metadata that
lets a future updater fetch only the changed blocks of a new build instead of
the whole image, and the owner asked for it by name on 2026-12-31. It costs
nothing to produce and is worthless to skip once anyone hosts the bundle.

## Prerequisites

| Tool | Why | Where it comes from |
|---|---|---|
| `appimagetool` | squashfs payload plus the runtime stub — the AppImage format itself | `/usr/local/bin`, installed |
| `mksquashfs` | the payload `appimagetool` packs | `/usr/bin`, installed |
| `zsyncmake` | emits the `.zsync` metadata | linuxbrew, installed |
| `zsync` | the client side an updater runs against a hosted copy | linuxbrew, installed |
| Rust toolchain | builds `gui/target/release/corridor`, the payload | `gui/cargo.sh`, cargo-home resolver |

Nothing downloads: every tool above is already on this machine, which is the
D2 supply-chain rule applied to packaging as well as to dependencies. A
machine missing one of them should install it deliberately, not have this
recipe fetch it.

## The recipe

Stage the AppDir outside the repo tree, package it, then write the two side
files from inside `dist/` so their recorded filenames match the image name.

```bash
# 1. Stage. Scratch lives in a fresh temp dir, never under build/ or the repo:
#    CiteWell's packaging once grew to 532 MB by copying a previous AppDir
#    from inside its own build tree into the application.
APPDIR="$(mktemp -d)/AppDir"
mkdir -p "$APPDIR/usr/bin" "$APPDIR/usr/share/icons/hicolor/256x256/apps"

# 2. The payload: the release binary and the CLI it facades over, both from
#    the committed tree. The GUI's AppImage branch looks for the CLI at
#    usr/lib/corridor/, and the CLI resolves its facts, profiles, and shipped
#    reference relative to its own script location, so the tree stages
#    unmodified; the execute bit is re-asserted because a stray copy might
#    not carry it.
bash gui/cargo.sh build --release
cp gui/target/release/corridor "$APPDIR/usr/bin/corridor"
mkdir -p "$APPDIR/usr/lib/corridor"
cp -r strata-dsh-corridor.sh lib facts profiles shipped "$APPDIR/usr/lib/corridor/"
chmod +x "$APPDIR/usr/lib/corridor/strata-dsh-corridor.sh"

# 3. Desktop integration, from the tracked icon asset.
cp gui/icons/corridor.png "$APPDIR/corridor.png"
cp gui/icons/corridor.png "$APPDIR/.DirIcon"
cp gui/icons/corridor.png "$APPDIR/usr/share/icons/hicolor/256x256/apps/corridor.png"

# 4. The launcher. A shell script that execs, not spawns, so signals and the
#    process group behave as a direct launch would — the property CiteWell's
#    Rust launcher exists for, obtained here without an extra build step.
cat > "$APPDIR/AppRun" <<'EOF'
#!/usr/bin/env bash
HERE="$(dirname "$(readlink -f "$0")")"
exec "$HERE/usr/bin/corridor" "$@"
EOF
chmod +x "$APPDIR/AppRun"

# 5. The desktop entry: freedesktop-spec conformant, and carrying the custom
#    keys AppImage managers read. The version is derived from the crate
#    manifest so the bundle cannot drift from the manifest that names it.
VERSION="$(sed -nE 's/^version = "([^"]+)"/\1/p' gui/Cargo.toml | head -1)"
cat > "$APPDIR/corridor.desktop" <<EOF
[Desktop Entry]
Type=Application
Version=1.5
Name=Corridor
Comment=Strata and DSH context corridor: status, corridors, baselines, watch
Keywords=context;window;corridor;strata;dsh;llm;
Exec=corridor
Icon=corridor
Terminal=false
Categories=Utility;
X-AppImage-Name=Corridor
X-AppImage-Version=$VERSION
X-AppImage-Arch=x86_64
EOF

# 6. Package with the update information embedded, then the two side files
#    from inside dist/. appimagetool -u also drops its own generated .zsync
#    into the current directory, so the packaging runs from the staging dir
#    and that stray lands in the scratch; the shipped .zsync is the one our
#    own zsyncmake emits, whose block size the regeneration check verifies.
mkdir -p dist
UPDINFO="gh-releases-zsync|EricBright|Corridor|latest|Corridor-*x86_64.AppImage.zsync"
OUT="$PWD/dist/Corridor-x86_64.AppImage"
STAGE="$(dirname "$APPDIR")"
(cd "$STAGE" && ARCH=x86_64 appimagetool -u "$UPDINFO" "$APPDIR" "$OUT")
(cd dist && sha256sum Corridor-x86_64.AppImage > Corridor-x86_64.AppImage.sha256)
(cd dist && zsyncmake Corridor-x86_64.AppImage)
```

`appimagetool` reads the desktop entry's `Name` for the bundle's internal
name; the filename is set by the argument, so the CiteWell-shaped
`Corridor-x86_64.AppImage` holds either way.

## What goes inside

| Path | Content |
|---|---|
| `AppRun` | the shell launcher; execs the bundled binary |
| `corridor.desktop` | desktop entry: spec conformant (see below), carrying the `X-AppImage-Name`, `X-AppImage-Version`, and `X-AppImage-Arch` keys that AppImage managers read; the version is derived from `gui/Cargo.toml` |
| `corridor.png`, `.DirIcon` | icon at the bundle root and the dir icon link |
| `usr/bin/corridor` | the release binary — about 21 MB stripped |
| `usr/share/icons/hicolor/256x256/apps/corridor.png` | icon-theme entry |
| `usr/lib/corridor/` | the CLI the GUI facades over: the script plus `lib/`, `facts/`, `profiles/`, and `shipped/`, staged unmodified so the CLI's own path resolution finds them inside the bundle |

The binary links against the **system** graphics stack — Vulkan, Wayland,
X11 — and the bundle does not carry those libraries. That is a deliberate
trade: bundling the GPU stack would add tens of megabytes and a second source
of driver-version skew on a machine that already has working drivers. The
consequence is honest and should be stated rather than discovered: the bundle
runs on a machine with the same graphics stack this one has, and a machine
without it will fail at launch, not at install.

## Conformance, and the key that is not there

The desktop entry passes `desktop-file-validate`, freedesktop's own conformance tool, with no warnings and no errors, and it carries the three custom keys the AppImage project defines for desktop integration. Two decisions inside it deserve a sentence each, because both are traps that cost a rebuild to find.

The first is the key managers read for the version. Gear Lever and its peers do not guess: they read `X-AppImage-Version` from the embedded desktop entry, and an entry without the key shows up in the manager with no version at all. The AppImage project defines that key and its siblings (`X-AppImage-Name`, `X-AppImage-Arch`) in its desktop-integration reference; the recipe derives `X-AppImage-Version` from `gui/Cargo.toml`, so the bundle's version cannot drift from the manifest that names it.

The second is the key that is not there. The package should point back to its repository, and the first draft of this recipe answered with the desktop entry's `URL=` key. The validator rejects that: `URL` is defined only for `Type=Link`, and a conformant `Type=Application` entry has no homepage field at all. Conformance won, and the home link lives where strangers actually look: the README, the release notes, and the repository's About section. Should a manager-side homepage ever become worth carrying, the spec-legal carrier is a private `X-` key; no consumer reads one today, so none is carried.

## The update pointer

Gear Lever's default update source does not scan directories or guess repositories: it reads the `.upd_info` ELF section embedded in the AppImage, which the AppImage spec defines and `appimagetool -u` writes. The spec allows exactly one transport per image, and the recipe embeds the GitHub Releases transport: `gh-releases-zsync|EricBright|Corridor|latest|Corridor-*x86_64.AppImage.zsync`. The `latest` tag is the spec's special value for the newest GitHub Release, prereleases excluded, and the filename carries the spec's `*` wildcard, so a manager resolves the `.zsync` of whichever release is newest instead of a URL frozen at build time. CiteWell, the owner's published reference project, ships the same shape.

The first bundle of this project shipped a `zsync|` URL pinned to one release, and that was the wrong transport: the spec's own note on the zsync transport says its URL must not change from version to version, and a URL pinned at build time changes with every release. What remains true is stated rather than discovered. The transport assumes GitHub Releases for hosting, which is where this project publishes, image and `.zsync` alike. The pointer is unsigned, like the image itself; the `.zsync` block hashes are the integrity story. And the transport is a manager-facing convention: Gear Lever parses it and fills its Github source from it, while a bare zsync client has nothing to read until a manager resolves the URL.

## Verify

The run-level check is the nested session pointed at the bundle rather than
at the bare binary — the same harness, a different payload:

```bash
CORRIDOR_GUI=dist/Corridor-x86_64.AppImage bash gui/test-nested --seconds 5
```

Expect `app survived the full 5s`. This proves the bundle extracts and runs;
it does not prove pixels, which remain the owner's eyes or the open capture
route.

For the side files, verify rather than assume:

```bash
(cd dist && sha256sum -c Corridor-x86_64.AppImage.sha256)

# The .zsync carries block hashes of the exact image it was made from, so the
# local check is regeneration: copy the image with its mtime preserved (the
# metadata embeds the file's MTime, so a fresh copy would never match), run
# zsyncmake again, and compare byte for byte.
T=$(mktemp -d) && cp -p dist/Corridor-x86_64.AppImage "$T"/ \
  && (cd "$T" && zsyncmake Corridor-x86_64.AppImage >/dev/null 2>&1) \
  && cmp "$T/Corridor-x86_64.AppImage.zsync" dist/Corridor-x86_64.AppImage.zsync \
  && echo "zsync metadata matches the image"
```

The `sha256sum -c` must say OK and the `cmp` must be silent with the echo
after it; a mismatch means one file of the triple was rebuilt without the
other, which is the failure mode this triple exists to prevent. Both checks
were run on 2026-12-31 and both passed against the bundle above.

The entry inside the bundle is the entry that ships, so conformance is checked where the entry lives, not where it was written:

```bash
T=$(mktemp -d) && cp -p dist/Corridor-x86_64.AppImage "$T"/ && cd "$T" \
  && ./Corridor-x86_64.AppImage --appimage-extract '*.desktop' >/dev/null \
  && desktop-file-validate squashfs-root/corridor.desktop \
  && grep X-AppImage squashfs-root/corridor.desktop
```

The validator must stay silent and the `grep` must show `X-AppImage-Version` with the manifest's value.

The update information travels inside the image, so read it back the way a manager does:

```bash
readelf --string-dump=.upd_info --wide dist/Corridor-x86_64.AppImage | grep -oE '(gh-releases-zsync|zsync)\|.*'
```

The string must be the GitHub Releases transport: username `EricBright`, repository `Corridor`, tag `latest`, and a filename pattern matching the shipped `.zsync`.

The bundle must also carry the CLI it facades over, and that payload must run from inside the image, because the GUI only finds it through this layout:

```bash
T=$(mktemp -d) && cp -p dist/Corridor-x86_64.AppImage "$T"/ && cd "$T" \
  && ./Corridor-x86_64.AppImage --appimage-extract 'usr/lib/corridor/*' >/dev/null \
  && bash squashfs-root/usr/lib/corridor/strata-dsh-corridor.sh status 256k-corridor --json >/dev/null \
  && echo "bundled CLI runs inside the image"
```

The bundled script must exit clean on a read-only `status`; a failure here is the detection gap the recipe's payload step exists to close.

Why not run the `zsync` client as the check? Because it is a downloader, not
an offline verifier. Its block hashes are validated against bytes it fetches,
and a `.zsync` made without `-u` records a relative URL that has no referer
until something hosts the directory: run offline it reads the local seed to
100% — every block hash matching — and then fails resolving where to fetch
the rest, a confusing failure that proves nothing about the triple. Measured
2026-12-31; the first draft of this section documented exactly that broken
command, and this paragraph is the correction. The client earns its keep at
publish time, when an updater points it at a hosted copy; the recipe's
`zsyncmake` call records the relative URL that contract expects, and whoever
hosts the bundle keeps the image and its `.zsync` in the same public
directory — the whole meaning of that relative URL.

## Lifecycle

`dist/` is gitignored, like CiteWell's: artifacts are rebuilt from the tree,
never carried in git. The recipe is this file and the tracked icon asset;
rebuilding after any GUI change is steps 2 and 6 above, since the payload is
the only thing that moves.
