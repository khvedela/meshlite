#!/usr/bin/env bash
set -euo pipefail

for _ in $(seq 1 60); do
  if curl -fsS http://127.0.0.1:8222/healthz >/dev/null 2>&1; then
    break
  fi
  sleep 1
done

for _ in $(seq 1 60); do
  if wash get hosts >/dev/null 2>&1; then
    break
  fi
  sleep 1
done

for _ in $(seq 1 60); do
  if wash app list >/dev/null 2>&1; then
    exit 0
  fi
  sleep 1
done

echo "Timed out waiting for lattice control plane" >&2
exit 1
