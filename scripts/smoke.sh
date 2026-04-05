#!/usr/bin/env bash
set -euo pipefail

PUBLIC_URL="${MESHLITE_PUBLIC_URL:-http://127.0.0.1:8000}"
API_KEY="${MESHLITE_API_KEY:-meshlite-demo-key}"

echo "Smoke: public route"
curl -fsS "$PUBLIC_URL/api/hello" | jq .

echo "Smoke: protected route"
curl -fsS "$PUBLIC_URL/api/protected" -H "x-api-key: $API_KEY" | jq .

echo "Smoke: metrics"
curl -fsS http://127.0.0.1:9090/metrics | head -n 20

