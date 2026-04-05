#!/usr/bin/env bash
set -euo pipefail

PUBLIC_URL="${MESHLITE_PUBLIC_URL:-http://127.0.0.1:8000}"
API_KEY="${MESHLITE_API_KEY:-meshlite-demo-key}"

status="$(curl -s -o /dev/null -w '%{http_code}' "$PUBLIC_URL/api/protected")"
test "$status" = "401"

status="$(curl -s -o /dev/null -w '%{http_code}' "$PUBLIC_URL/api/protected" -H "x-api-key: $API_KEY")"
test "$status" = "200"

