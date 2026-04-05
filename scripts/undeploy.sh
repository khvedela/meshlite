#!/usr/bin/env bash
set -euo pipefail

wash app undeploy meshlite >/dev/null 2>&1 || true

