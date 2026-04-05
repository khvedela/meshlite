#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
if [[ -f "$ROOT/.env" ]]; then
  set -a
  source "$ROOT/.env"
  set +a
fi

API_KEY="${MESHLITE_API_KEY:-meshlite-demo-key}"
WEIGHT_V1="${MESHLITE_WEIGHT_V1:-90}"
WEIGHT_V2="${MESHLITE_WEIGHT_V2:-10}"
FAILURE_MODE="${MESHLITE_BACKEND_V2_FAILURE_MODE:-off}"
ADMIN_URL="${MESHLITE_ADMIN_URL:-http://127.0.0.1:8001}"

curl -fsS -X POST "$ADMIN_URL/admin/weights" \
  -H 'content-type: application/json' \
  -d "{\"weight_v1\":${WEIGHT_V1},\"weight_v2\":${WEIGHT_V2}}" >/dev/null

curl -fsS -X POST "$ADMIN_URL/admin/failure-mode" \
  -H 'content-type: application/json' \
  -d "{\"mode\":\"${FAILURE_MODE}\"}" >/dev/null

curl -fsS -X POST "$ADMIN_URL/admin/policy" \
  -H 'content-type: application/json' \
  -d "{\"api_key\":\"${API_KEY}\"}" >/dev/null

