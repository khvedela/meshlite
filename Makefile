APP_NAME := meshlite
ROOT := $(shell pwd)
WADM_MANIFEST := $(ROOT)/deploy/wadm/meshlite.yaml

.PHONY: build up down deploy undeploy validate smoke test-routing test-policy test-resilience test-recovery benchmark-baseline benchmark-mesh clean

build:
	./scripts/build-components.sh

up:
	docker compose up -d
	./scripts/wait-for-infra.sh
	./scripts/deploy.sh

down:
	-./scripts/undeploy.sh
	docker compose down --remove-orphans

deploy:
	./scripts/deploy.sh

undeploy:
	./scripts/undeploy.sh

validate:
	wash app validate $(WADM_MANIFEST)

smoke:
	./scripts/smoke.sh

test-routing:
	./scripts/test-routing.sh

test-policy:
	./scripts/test-policy.sh

test-resilience:
	./scripts/test-resilience.sh

test-recovery:
	./scripts/test-recovery.sh

benchmark-baseline:
	./scripts/run-k6.sh benchmarks/k6/baseline.js

benchmark-mesh:
	./scripts/run-k6.sh benchmarks/k6/routed.js

clean:
	rm -rf target build benchmarks/results/generated

