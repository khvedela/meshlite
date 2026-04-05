#!/usr/bin/env bash
set -euo pipefail

SCRIPT_PATH="${1:?script path required}"

if command -v k6 >/dev/null 2>&1; then
  k6 run "$SCRIPT_PATH"
else
  docker run --rm -i --network host -v "$(pwd):/work" -w /work grafana/k6 run "$SCRIPT_PATH"
fi

