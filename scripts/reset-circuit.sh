#!/usr/bin/env bash
set -euo pipefail

ADMIN_URL="${MESHLITE_ADMIN_URL:-http://127.0.0.1:8001}"
curl -fsS -X POST "$ADMIN_URL/admin/circuit-breaker/reset"

