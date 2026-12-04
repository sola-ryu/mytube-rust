# MyTube — Laravel Rust app (Inertia + Svelte).
#
# Multi-stage: Node builds the frontend assets, Rust builds the release
# binary, and the runtime image holds the binary plus yt-dlp and ffmpeg
# (ffprobe) — the two external tools the app shells out to. Migrations
# are built into the binary; `public/` and `resources/views/` are the
# only app directories the runtime image needs next to it.
#
# The binary is fully static (no system ssl/sqlite), so the runtime can
# be a slim Debian. The build and runtime images must share the same
# Debian release (trixie) so the binary's glibc matches.

# ---- Frontend: build the Inertia + Svelte assets -------------------
FROM node:24-alpine AS frontend
WORKDIR /build
COPY package.json package-lock.json ./
RUN npm ci
COPY vite.config.ts tsconfig.json ./
COPY resources/ ./resources/
COPY public/ ./public/
RUN npm run build

# ---- Backend: build the release binary ------------------------------
FROM rust:1.99-slim-trixie AS backend
WORKDIR /build
COPY Cargo.toml Cargo.lock ./
COPY .cargo/ ./.cargo/
# Fetch dependencies in their own layer so source edits don't refetch.
# Cargo.toml declares `[lib] name = "app"`, so the manifest only parses
# once src/lib.rs (and src/main.rs for the binary) exist — stub them
# here; the real sources are copied over them below.
RUN mkdir -p src && touch src/lib.rs src/main.rs
RUN cargo fetch
COPY src/ ./src/
COPY database/ ./database/
RUN cargo build --release
# The package name is `mytube`, so this is target/release/mytube.

# ---- Runtime ---------------------------------------------------------
FROM debian:trixie-slim
# ffmpeg provides ffprobe (metadata fallback); yt-dlp is pinned to the
# release verified against the app in the sandbox — bump deliberately.
# The downloaded `yt-dlp` file is a Python zipapp, so the image needs a
# Python interpreter or every invocation dies with exit 127
# (`env: 'python3': No such file or directory`).
ARG YTDLP_VERSION=2026.11.23
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl ffmpeg python3 \
    && curl -fsSL "https://github.com/yt-dlp/yt-dlp/releases/download/${YTDLP_VERSION}/yt-dlp" \
        -o /usr/local/bin/yt-dlp \
    && chmod +x /usr/local/bin/yt-dlp \
    && rm -rf /var/lib/apt/lists/*
RUN useradd --create-home --shell /usr/sbin/nologin mytube

WORKDIR /app
COPY --from=backend /build/target/release/mytube /usr/local/bin/mytube
COPY --from=frontend /build/public/ ./public/
COPY resources/views/ ./resources/views/
COPY storage/ ./storage/
RUN chown -R mytube:mytube /app/storage \
    && mkdir -p /app/storage/app/videos \
    && chown -R mytube:mytube /app/storage/app
USER mytube

ENV APP_ENV=production \
    APP_DEBUG=false \
    SERVER_HOST=0.0.0.0 \
    SERVER_PORT=8000 \
    DATABASE_URL="sqlite:storage/app/database.sqlite?mode=rwc" \
    YTDL_PATH=/usr/local/bin/yt-dlp \
    YTDL_DOWNLOAD_DIR=storage/app/videos

EXPOSE 8000
HEALTHCHECK --interval=30s --timeout=5s --start-period=10s \
    CMD curl -fsS http://127.0.0.1:8000/up || exit 1

# No arguments serves the app. Run migrations before first boot:
#   docker run --rm <image> mytube migrate --force
# (docker-compose.yml does this for the app service.)
CMD ["mytube"]
