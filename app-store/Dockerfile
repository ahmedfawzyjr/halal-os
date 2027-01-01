FROM golang:1.27.5-alpine AS builder
WORKDIR /src
COPY go.mod .
COPY *.go .
RUN CGO_ENABLED=0 GOOS=linux go build -trimpath -ldflags="-s -w" -o /out/app-store .

FROM alpine:3.20
RUN adduser -D -u 10001 halal && mkdir -p /var/lib/halal-os/store && chown -R halal:halal /var/lib/halal-os
USER halal
WORKDIR /var/lib/halal-os/store
COPY --from=builder /out/app-store /usr/local/bin/app-store
ENV HALAL_STORE_DATA_DIR=/var/lib/halal-os/store
ENV HALAL_BIND_ADDR=0.0.0.0
EXPOSE 8080
HEALTHCHECK --interval=30s --timeout=3s CMD wget -qO- http://127.0.0.1:8080/health || exit 1
ENTRYPOINT ["/usr/local/bin/app-store"]
