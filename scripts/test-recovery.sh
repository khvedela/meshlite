#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
ADMIN_URL="${MESHLITE_ADMIN_URL:-http://127.0.0.1:8001}"
PUBLIC_URL="${MESHLITE_PUBLIC_URL:-http://127.0.0.1:8000}"
API_KEY="${MESHLITE_API_KEY:-meshlite-demo-key}"

"$ROOT/scripts/toggle-backend-v2-failure.sh" off >/dev/null
"$ROOT/scripts/reset-circuit.sh" >/dev/null
"$ROOT/scripts/set-weights.sh" 50 50 >/dev/null

for _ in $(seq 1 20); do
  curl -fsS "$PUBLIC_URL/api/protected" -H "x-api-key: $API_KEY" >/dev/null
done

health="$(curl -fsS "$ADMIN_URL/admin/health")"
echo "$health" | jq .
echo "$health" | grep '"circuit_state":"closed"'
echo "$health" | grep '"backend-v2"'

