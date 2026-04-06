#!/usr/bin/env bash
set -euo pipefail

SCRIPT_PATH="${1:?script path required}"
SCRIPT_NAME="$(basename "$SCRIPT_PATH")"

wait_for_url() {
  local url="$1"
  local timeout="${2:-60}"

  for _ in $(seq 1 "$timeout"); do
    if curl -fsS --max-time 2 "$url" >/dev/null 2>&1; then
      return 0
    fi
    sleep 1
  done

  echo "Timed out waiting for benchmark target: $url" >&2
  return 1
}

case "$SCRIPT_NAME" in
  baseline.js)
    wait_for_url "http://127.0.0.1:7003/api/direct"
    ;;
  routed.js|failure-recovery.js)
    wait_for_url "http://127.0.0.1:8000/api/hello"
    ;;
esac

if command -v k6 >/dev/null 2>&1; then
  k6 run "$SCRIPT_PATH"
else
  docker run --rm -i --network host -v "$(pwd):/work" -w /work grafana/k6 run "$SCRIPT_PATH"
fi
