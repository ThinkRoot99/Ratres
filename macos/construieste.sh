#!/bin/sh
# Construiește Ratres-<versiune>-macos-<arhitectură>.dmg. Rulează pe macOS (GitHub Actions, .github/workflows/macos.yml),
# cu bibliotecile din MacPorts (/opt/local, făcute pentru macOS 13 Ventura, vezi workflow-ul) sau, dacă MacPorts lipsește,
# din Homebrew (brew install gtk4 libadwaita adwaita-icon-theme hicolor-icon-theme librsvg pkgconf; atunci pachetul cere
# macOS-ul Mac-ului pe care s-a construit).
# Folosire, din rădăcina proiectului: sh macos/construieste.sh
set -eu
cd "$(dirname "$0")/.."
ROOT=$PWD
VER=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
ARCH=$(uname -m)
if [ -x /opt/local/bin/port ]; then
    P=/opt/local; RSVG_PREFIX=$P; GTK_PREFIX=$P
else
    P=$(brew --prefix); RSVG_PREFIX=$(brew --prefix librsvg); GTK_PREFIX=$(brew --prefix gtk4)
fi
export RATRES_PREFIX=$P
# macOS-ul cel mai vechi pe care merge pachetul: MACOSX_DEPLOYMENT_TARGET (13.0 în workflow), altfel cel de acum
MINOS=${MACOSX_DEPLOYMENT_TARGET:-"$(sw_vers -productVersion | cut -d. -f1).0"}
export MACOSX_DEPLOYMENT_TARGET=$MINOS
OUT=$ROOT/macos/build
APP=$OUT/Ratres.app
C=$APP/Contents
R=$C/Resources

echo "== cargo build"
# headerpad: loc în program pentru căile spre Frameworks/, mai lungi decât cele din /opt/local/lib
RUSTFLAGS="${RUSTFLAGS:-} -C link-arg=-Wl,-headerpad_max_install_names" RATRES_PACHET=1 cargo build --release --locked

rm -rf "$OUT"
mkdir -p "$C/MacOS" "$C/Frameworks" "$R/share/icons" "$R/share/glib-2.0/schemas" "$R/lib"
cp target/release/ratres "$C/MacOS/ratres-bin"
cp macos/Ratres "$C/MacOS/Ratres"
chmod +x "$C/MacOS/Ratres"
sed -e "s/@VER@/$VER/g" -e "s/@MINOS@/$MINOS/g" macos/Info.plist > "$C/Info.plist"

# iconița, din SVG
SVG=data/icons/hicolor/scalable/apps/io.github.ThinkRoot99.Ratres.svg
IS=$OUT/Ratres.iconset
mkdir -p "$IS"
for s in 16 32 128 256 512; do
    rsvg-convert -w $s -h $s "$SVG" -o "$IS/icon_${s}x${s}.png"
    rsvg-convert -w $((s * 2)) -h $((s * 2)) "$SVG" -o "$IS/icon_${s}x${s}@2x.png"
done
iconutil -c icns "$IS" -o "$R/Ratres.icns"
rm -rf "$IS"

# iconițele GTK (Adwaita) și ale lui Ratres, schemele GSettings; -L: Homebrew pune legături relative, care în pachet
# n-ar mai duce nicăieri
cp -RL "$P/share/icons/Adwaita" "$R/share/icons/"
cp -RL "$P/share/icons/hicolor" "$R/share/icons/"
install -m644 "$SVG" "$R/share/icons/hicolor/scalable/apps/"
mkdir -p "$R/share/icons/hicolor/symbolic/apps"
install -m644 data/icons/hicolor/symbolic/apps/io.github.ThinkRoot99.Ratres-symbolic.svg "$R/share/icons/hicolor/symbolic/apps/"
# fișierele din Homebrew vin doar cu drept de citire, iar icon-theme.cache din Homebrew e vechi (trimite la fișiere
# care nu mai există, deci GTK nu mai găsea iconițele din stânga): îl facem din nou
chmod -R u+w "$R/share"
for t in Adwaita hicolor; do
    rm -f "$R/share/icons/$t/icon-theme.cache"
    gtk4-update-icon-cache -q -t -f "$R/share/icons/$t"
done
cp "$P/share/glib-2.0/schemas/"*.xml "$R/share/glib-2.0/schemas/" 2>/dev/null || true
glib-compile-schemas "$R/share/glib-2.0/schemas"

# modulele pentru poze (gdk-pixbuf) și pentru tipărire (GTK), dacă Homebrew le are ca fișiere separate
PLUGINS=""
ORIG=""
PIXDIR=$(pkg-config --variable=gdk_pixbuf_moduledir gdk-pixbuf-2.0 || true)
mkdir -p "$R/lib/gdk-pixbuf-2.0/loaders"
# ale lui gdk-pixbuf (dacă are module separate) și cel pentru SVG, de la librsvg: fără el, iconițele din temă
# (fișiere .svg) nu se văd
for d in "$PIXDIR" "$RSVG_PREFIX/lib/gdk-pixbuf-2.0/2.10.0/loaders"; do
    [ -n "$d" ] || continue
    for f in "$d"/*.so; do
        [ -e "$f" ] && [ ! -e "$R/lib/gdk-pixbuf-2.0/loaders/$(basename "$f")" ] && cp "$f" "$R/lib/gdk-pixbuf-2.0/loaders/" && ORIG="$ORIG $f"
    done
done
chmod -R u+w "$R/lib"
if ls "$R"/lib/gdk-pixbuf-2.0/loaders/*.so >/dev/null 2>&1; then
    for f in "$R"/lib/gdk-pixbuf-2.0/loaders/*.so; do PLUGINS="$PLUGINS $f"; done
fi
echo "module pentru poze: $(ls "$R/lib/gdk-pixbuf-2.0/loaders/" | tr '\n' ' ')"
PB="$GTK_PREFIX/lib/gtk-4.0/4.0.0/printbackends"
if ls "$PB"/*.so >/dev/null 2>&1; then
    mkdir -p "$R/lib/gtk-4.0/4.0.0/printbackends"
    cp "$PB"/*.so "$R/lib/gtk-4.0/4.0.0/printbackends/"
    for f in "$R"/lib/gtk-4.0/4.0.0/printbackends/*.so; do PLUGINS="$PLUGINS $f"; done
fi
chmod -R u+w "$R/lib"

# toate bibliotecile (MacPorts sau Homebrew) în pachet, cu căile schimbate spre Frameworks/
# shellcheck disable=SC2086
python3 macos/strange-biblioteci.py "$C/Frameworks" "$C/MacOS/ratres-bin" $PLUGINS

# lista modulelor pentru poze: se face din modulele originale (cele din pachet nu se pot deschide de aici, căile lor
# duc la Frameworks/ din Ratres.app), apoi căile lor devin @BUNDLE@, înlocuit la pornire (macos/Ratres)
: > "$R/lib/gdk-pixbuf-2.0/loaders.cache.in"
if [ -n "$ORIG" ]; then
    # shellcheck disable=SC2086
    gdk-pixbuf-query-loaders $ORIG | sed -E "s|^\"[^\"]*/([^/\"]+\.so)\"|\"@BUNDLE@/lib/gdk-pixbuf-2.0/loaders/\\1\"|" > "$R/lib/gdk-pixbuf-2.0/loaders.cache.in"
fi
echo "== lista modulelor pentru poze:"; grep '^"' "$R/lib/gdk-pixbuf-2.0/loaders.cache.in" || true
echo "== iconițele din stânga, în pachet:"; find "$R/share/icons" -name 'folder-symbolic*' -o -name 'mark-location-symbolic*' -o -name 'folder-open-symbolic*' | sed "s|$R/||"

# nicio legătură care iese din pachet
if find "$APP" -type l | while read -r l; do t=$(cd "$(dirname "$l")" && realpath "$(readlink "$l")" 2>/dev/null || echo lipsă); case "$t" in "$APP"*) ;; *) echo "legătură în afara pachetului: $l -> $t";; esac; done | grep .; then exit 1; fi

# nicio bibliotecă din pachet nu are voie să ceară un macOS mai nou decât $MINOS
python3 macos/verifica-minos.py "$APP" "$MINOS"

# Pe Apple Silicon, orice bibliotecă schimbată trebuie semnată din nou (semnătură locală, fără cont Apple).
codesign --force --deep --sign - "$APP"

# imaginea .dmg: Ratres.app și o scurtătură spre Applications, de tras una peste alta
D=$OUT/dmg
mkdir -p "$D"
cp -R "$APP" "$D/"
ln -s /Applications "$D/Applications"
DMG=$ROOT/macos/Ratres-$VER-macos-$ARCH.dmg
rm -f "$DMG"
hdiutil create -volname "Ratres $VER" -srcfolder "$D" -ov -format UDZO "$DMG" >/dev/null
echo "Gata: $DMG ($(du -h "$DMG" | cut -f1)), macOS $MINOS sau mai nou, $ARCH"
