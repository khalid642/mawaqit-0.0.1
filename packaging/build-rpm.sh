#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(dirname "$SCRIPT_DIR")"
BUILDS_DIR="$REPO_ROOT/builds"
TOPDIR="$REPO_ROOT/.rpmbuild"

echo "==> Mawaqit RPM builder"
echo "    Repo:   $REPO_ROOT"
echo "    Output: $BUILDS_DIR"

mkdir -p "$BUILDS_DIR"
mkdir -p "$TOPDIR"/{BUILD,BUILDROOT,RPMS,SOURCES,SPECS,SRPMS}

VERSION="$(grep '^Version:' "$SCRIPT_DIR/mawaqit.spec" | awk '{print $2}')"
TARBALL="$TOPDIR/SOURCES/mawaqit-$VERSION.tar.gz"

echo "==> Creating source tarball $TARBALL"
tar -czf "$TARBALL" \
    --transform "s|^\.|mawaqit|" \
    --exclude="./.git" \
    --exclude="./target" \
    --exclude="./.rpmbuild" \
    --exclude="./builds" \
    -C "$REPO_ROOT" .

echo "==> Running rpmbuild"
rpmbuild \
    --define "_topdir $TOPDIR" \
    --define "_rpmdir $BUILDS_DIR" \
    --define "_srpmdir $BUILDS_DIR" \
    -ba "$SCRIPT_DIR/mawaqit.spec"

echo ""
echo "==> RPMs written to $BUILDS_DIR:"
find "$BUILDS_DIR" -name "*.rpm" -printf "    %f\n"
