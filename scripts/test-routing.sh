#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
PUBLIC_URL="${MESHLITE_PUBLIC_URL:-http://127.0.0.1:8000}"
API_KEY="${MESHLITE_API_KEY:-meshlite-demo-key}"

"$ROOT/scripts/set-weights.sh" 90 10 >/dev/null

tmp="$(mktemp)"
for _ in $(seq 1 200); do
  curl -fsS "$PUBLIC_URL/api/protected" -H "x-api-key: $API_KEY" >>"$tmp"
  printf '\n' >>"$tmp"
done

v1_count="$(grep -c '"backend":"backend-v1"' "$tmp" || true)"
v2_count="$(grep -c '"backend":"backend-v2"' "$tmp" || true)"
echo "90/10 observed: v1=$v1_count v2=$v2_count"
test "$v2_count" -ge 5
test "$v2_count" -le 40

"$ROOT/scripts/set-weights.sh" 50 50 >/dev/null
>"$tmp"
for _ in $(seq 1 200); do
  curl -fsS "$PUBLIC_URL/api/protected" -H "x-api-key: $API_KEY" >>"$tmp"
  printf '\n' >>"$tmp"
done
v1_count="$(grep -c '"backend":"backend-v1"' "$tmp" || true)"
v2_count="$(grep -c '"backend":"backend-v2"' "$tmp" || true)"
echo "50/50 observed: v1=$v1_count v2=$v2_count"
test "$v2_count" -ge 70
test "$v2_count" -le 130

