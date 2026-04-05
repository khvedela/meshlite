#!/usr/bin/env bash
set -euo pipefail

ADMIN_URL="${MESHLITE_ADMIN_URL:-http://127.0.0.1:8001}"
V1="${1:?weight_v1 required}"
V2="${2:?weight_v2 required}"

curl -fsS -X POST "$ADMIN_URL/admin/weights" \
  -H 'content-type: application/json' \
  -d "{\"weight_v1\":${V1},\"weight_v2\":${V2}}"

