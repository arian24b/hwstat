#!/bin/sh
set -e

ROOT_DIR=$(pwd)
VERSION=${1:-0.1.0}
ARCH=${2:-amd64}
BIN_PATH=${3:-"$ROOT_DIR/target/release/hwstat"}
WORK_DIR=$(mktemp -d)

mkdir -p "$ROOT_DIR/dist"

cp -R "$ROOT_DIR/packaging/deb/." "$WORK_DIR"

sed -i "s/__VERSION__/${VERSION}/" "$WORK_DIR/DEBIAN/control"
sed -i "s/__ARCH__/${ARCH}/" "$WORK_DIR/DEBIAN/control"

install -m 755 "$BIN_PATH" "$WORK_DIR/usr/bin/hwstat"
chmod 755 "$WORK_DIR/DEBIAN/postinst"

dpkg-deb --build "$WORK_DIR" "$ROOT_DIR/dist/hwstat_${VERSION}_${ARCH}.deb"
rm -rf "$WORK_DIR"
