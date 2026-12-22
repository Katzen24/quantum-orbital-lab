FROM rust:1.97-slim-bookworm AS engine
WORKDIR /build
COPY engine/Cargo.toml engine/Cargo.lock ./
COPY engine/src ./src
RUN cargo build --release --locked --features python

FROM python:3.12-slim-bookworm AS app
ENV PYTHONDONTWRITEBYTECODE=1 PYTHONUNBUFFERED=1 PIP_NO_CACHE_DIR=1 HOST=0.0.0.0 PORT=8000 IN_CONTAINER=true
WORKDIR /app
COPY requirements.txt ./
RUN pip install -r requirements.txt
COPY --from=engine /build/target/release/liborbital_engine.so /usr/local/lib/python3.12/site-packages/orbital_engine.abi3.so
COPY web ./web
COPY agent ./agent
RUN useradd --create-home lab
USER lab
EXPOSE 8000
HEALTHCHECK --interval=10s --timeout=3s --start-period=5s \
  CMD ["python", "-c", "import urllib.request; urllib.request.urlopen('http://127.0.0.1:8000/healthz')"]
CMD ["python", "-m", "web"]

FROM app AS test
USER root
COPY requirements-dev.txt pyproject.toml ./
RUN pip install -r requirements-dev.txt
COPY tests ./tests
USER lab
CMD ["pytest", "-p", "no:cacheprovider"]
