#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"

"$ROOT/scripts/build-components.sh"
wash app validate "$ROOT/deploy/wadm/meshlite.yaml"
wash app put "$ROOT/deploy/wadm/meshlite.yaml"
wash app deploy meshlite

for _ in $(seq 1 30); do
  if curl -fsS http://127.0.0.1:8001/admin/health >/dev/null 2>&1; then
    break
  fi
  sleep 1
done

"$ROOT/scripts/bootstrap.sh"
