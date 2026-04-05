#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
PUBLIC_URL="${MESHLITE_PUBLIC_URL:-http://127.0.0.1:8000}"
ADMIN_URL="${MESHLITE_ADMIN_URL:-http://127.0.0.1:8001}"
API_KEY="${MESHLITE_API_KEY:-meshlite-demo-key}"

"$ROOT/scripts/set-weights.sh" 0 100 >/dev/null
"$ROOT/scripts/toggle-backend-v2-failure.sh" always_fail >/dev/null

for _ in $(seq 1 5); do
  curl -fsS "$PUBLIC_URL/api/protected" -H "x-api-key: $API_KEY" >/dev/null
done

health="$(curl -fsS "$ADMIN_URL/admin/health")"
echo "$health" | jq .
echo "$health" | grep '"circuit_state":"open"'
echo "$health" | grep '"active_backend":"backend-v1"'

