#!/usr/bin/env bash
set -euo pipefail

mkdir -p benchmarks/results/generated
{
  echo "# Generated Benchmark Summary"
  date
} > benchmarks/results/generated/summary.md

