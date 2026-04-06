#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
MANIFEST="$ROOT/deploy/wadm/meshlite.yaml"

APP_NAME="$(
  awk '
    /^metadata:/ { in_metadata=1; next }
    in_metadata && /^[[:space:]]+name:/ { print $2; exit }
  ' "$MANIFEST"
)"
APP_VERSION="$(
  awk '
    /^[[:space:]]+version:/ { print $2; exit }
  ' "$MANIFEST"
)"

if [[ -z "$APP_NAME" || -z "$APP_VERSION" ]]; then
  echo "Failed to resolve application name/version from $MANIFEST" >&2
  exit 1
fi

"$ROOT/scripts/build-components.sh"
wash app validate "$MANIFEST"

if ! wash app put "$MANIFEST"; then
  echo "Replacing existing stored manifest for $APP_NAME@$APP_VERSION"
  wash app delete "$APP_NAME" "$APP_VERSION"
  wash app put "$MANIFEST"
fi

wash app deploy --replace "$MANIFEST"

for _ in $(seq 1 30); do
  if curl -fsS http://127.0.0.1:8001/admin/health >/dev/null 2>&1; then
    break
  fi
  sleep 1
done

"$ROOT/scripts/bootstrap.sh"
