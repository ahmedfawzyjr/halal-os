#!/bin/bash
# Builds halal-desktop-plasma_2.0.0_all.deb from desktop/plasma/ overlay assets.
set -euo pipefail

PLASMA_DIR="$(cd "$(dirname "$0")" && pwd)"
STAGE="/tmp/halal-desktop-plasma-pkg"
OUT="${1:-$PLASMA_DIR/halal-desktop-plasma_2.0.0_all.deb}"

rm -rf "$STAGE"
mkdir -p "$STAGE/DEBIAN"
mkdir -p "$STAGE/usr/share/color-schemes"
mkdir -p "$STAGE/usr/share/plasma/look-and-feel"
mkdir -p "$STAGE/usr/share/plasma/plasmoids"
mkdir -p "$STAGE/etc/xdg"

cat <<EOF > "$STAGE/DEBIAN/control"
Package: halal-desktop-plasma
Version: 2.0.0
Section: kde
Priority: optional
Architecture: all
Maintainer: Halal OS Core Team <core@halalos.org>
Description: Halal OS colours and defaults for KDE Plasma 5, and the Today widget
EOF

cp "$PLASMA_DIR/halal-emerald.colors" "$STAGE/usr/share/color-schemes/HalalEmerald.colors"
cp -r "$PLASMA_DIR/look-and-feel/org.halalos.emerald.desktop" "$STAGE/usr/share/plasma/look-and-feel/"
cp -r "$PLASMA_DIR/org.halalos.today" "$STAGE/usr/share/plasma/plasmoids/"
cp "$PLASMA_DIR/kdeglobals" "$STAGE/etc/xdg/kdeglobals"
cp "$PLASMA_DIR/kwinrc" "$STAGE/etc/xdg/kwinrc"

dpkg-deb --build "$STAGE" "$OUT"
rm -rf "$STAGE"
echo "Built $OUT"
