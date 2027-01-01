FROM golang:1.27.5-alpine AS builder
WORKDIR /src
COPY go.mod .
COPY *.go .
RUN CGO_ENABLED=0 GOOS=linux go build -trimpath -ldflags="-s -w" -o /out/cloud-orchestrator .

FROM alpine:3.20
RUN adduser -D -u 10001 halal && mkdir -p /var/lib/halal-os/cloud && chown -R halal:halal /var/lib/halal-os
USER halal
WORKDIR /var/lib/halal-os/cloud
COPY --from=builder /out/cloud-orchestrator /usr/local/bin/cloud-orchestrator
ENV PORT=8082
ENV HALAL_BIND_ADDR=0.0.0.0
ENV HALAL_CLOUD_DATA_DIR=/var/lib/halal-os/cloud
EXPOSE 8082
HEALTHCHECK --interval=30s --timeout=3s CMD wget -qO- http://127.0.0.1:8082/health || exit 1
ENTRYPOINT ["/usr/local/bin/cloud-orchestrator"]
