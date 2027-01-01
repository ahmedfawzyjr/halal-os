#!/bin/bash
# Checks a running stack started with: compose --profile monitoring up -d
set -euo pipefail

wait_for() { # <what> <command...>
    local what="$1"; shift
    for _ in $(seq 1 60); do
        if "$@" >/dev/null 2>&1; then echo "✔ $what"; return; fi
        sleep 2
    done
    echo "✖ $what" >&2
    "$@" >&2 || true
    exit 1
}
ask() { curl -fsS --max-time 5 "$@"; }
prometheus() { ask -G http://127.0.0.1:9090/api/v1/query --data-urlencode "query=$1" | grep -q '"value":\[[0-9.]*,"'"$2"'"\]'; }
loki() { ask -G http://127.0.0.1:3100/loki/api/v1/query_range --data-urlencode "query=$1" --data-urlencode since=1h | grep -q '"values":\[\['; }

for port in 8080 8082 8084 8088; do
    wait_for "the service on port $port answers" ask "http://127.0.0.1:$port/health"
done
wait_for "Prometheus reads all three services" prometheus 'sum(up)' 3
wait_for "Prometheus loaded the alerts" bash -c "curl -fsS http://127.0.0.1:9090/api/v1/rules | grep -q HalalServiceDown"
wait_for "Loki has the services' logs" loki '{container=~"halal-os.*"}'

now="$(date +%s)000000000"
ask -H 'Content-Type: application/json' http://127.0.0.1:4318/v1/metrics -d '{"resourceMetrics":[{"resource":{"attributes":[{"key":"service.name","value":{"stringValue":"smoke"}}]},"scopeMetrics":[{"metrics":[{"name":"halal_smoke","gauge":{"dataPoints":[{"asInt":"7","timeUnixNano":"'"$now"'"}]}}]}]}]}' >/dev/null
wait_for "An OpenTelemetry metric arrives in Prometheus" prometheus halal_smoke 7
ask -H 'Content-Type: application/json' http://127.0.0.1:4318/v1/logs -d '{"resourceLogs":[{"resource":{"attributes":[{"key":"service.name","value":{"stringValue":"smoke"}}]},"scopeLogs":[{"logRecords":[{"timeUnixNano":"'"$now"'","body":{"stringValue":"salam"}}]}]}]}' >/dev/null
wait_for "An OpenTelemetry log arrives in Loki" loki '{service_name="smoke"}'
wait_for "Grafana loaded the dashboard" bash -c "curl -fsS -u admin:admin 'http://127.0.0.1:3001/api/dashboards/uid/halal-os-v2-overview' | grep -q 'Service logs'"
