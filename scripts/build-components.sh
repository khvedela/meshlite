#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"

components=(
  "$ROOT/components/telemetry"
  "$ROOT/components/backend-v1"
  "$ROOT/components/backend-v2"
  "$ROOT/components/policy"
  "$ROOT/components/router"
  "$ROOT/components/admin"
  "$ROOT/components/frontend"
)

for component in "${components[@]}"; do
  echo "==> Building $(basename "$component")"
  wash build -p "$component/wasmcloud.toml"
done

