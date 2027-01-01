# Build from the repository root: docker build -f ai/Dockerfile .
FROM python:3.12-slim
RUN useradd --uid 10001 --create-home halal && install -d -o halal /var/lib/halal-os/ai
COPY ai /app/ai
COPY islamic /app/islamic
USER halal
WORKDIR /app/ai
ENV PYTHONUNBUFFERED=1 PYTHONPATH=/app:/app/islamic HALAL_AI_OFFLINE=1 HALAL_AI_DB_PATH=/var/lib/halal-os/ai/amina_knowledge.db
# Inside the container the port must be open to other containers; compose publishes it on the host's loopback only.
ENV HALAL_AI_ALLOW_REMOTE=1 HALAL_ALLOWED_HOSTS=amina
EXPOSE 8088
CMD ["python3", "local_engine.py", "--serve", "--port", "8088", "--host", "0.0.0.0"]
