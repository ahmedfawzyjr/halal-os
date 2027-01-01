FROM golang:1.27.5-alpine AS builder
WORKDIR /src
COPY go.mod .
COPY *.go .
RUN CGO_ENABLED=0 GOOS=linux go build -o /out/halal-microservices .

FROM alpine:3.20
RUN adduser -D -u 10001 halal && install -d -o halal /var/lib/halal-microservices
WORKDIR /app
COPY --from=builder /out/halal-microservices /app/halal-microservices
USER halal
ENV PORT=8084
ENV HALAL_BIND_ADDR=0.0.0.0
ENV HALAL_SERVICES_DATA_DIR=/var/lib/halal-microservices
EXPOSE 8084
CMD ["/app/halal-microservices"]
