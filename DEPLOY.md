# Deploying MyTube

MyTube ships as one static binary plus a Node-built frontend. The
supported path is Docker Compose (app + queue worker + scheduler, one
shared volume); a bare-metal path is documented at the bottom.

## Quick start (Compose)

1. Clone the repo and copy the environment template:

   ```sh
   git clone https://github.com/sola-ryu/mytube-rust.git
   cd mytube-rust
   cp .env.example .env
   ```

2. Generate an application key and put it in `.env` (`APP_KEY=`):

   ```sh
   docker compose run --rm app mytube key:generate --show
   ```

   Also set `APP_URL` to the public URL the site will live at
   (e.g. `https://videos.example.com`).

3. Bring it up. The app service runs migrations on every start, so
   this is also the deploy command after a `git pull`:

   ```sh
   docker compose up -d --build
   docker compose ps        # app should be healthy (GET /up)
   docker compose logs -f app
   ```

4. Create the first admin user (registration is intentionally absent —
   users are created from the CLI, decision #3):

   ```sh
   docker compose exec app mytube user:add --name "Alan" --email you@example.com --admin
   # prompts for a password when --password is omitted
   ```

5. Open the site, sign in, and import from **/admin**: paste a video,
   playlist, or channel URL and submit. Watch the run on
   **/admin/queue**; videos missing local files are listed on
   **/admin/missing** with download buttons.

## What lives where

- `mytube-data` (volume) holds everything durable: the SQLite
  database (`storage/app/database.sqlite`) and the downloaded videos
  (`storage/app/videos`, plus their `.info.json` sidecars and
  thumbnails). Back this volume up; the containers themselves are
  disposable.
- The app container runs as a non-root `mytube` user and listens on
  port 8000. Put a reverse proxy (Traefik, nginx, Caddy) in front of
  it for HTTPS. The app trusts the proxy's `X-Forwarded-*` headers
  for the scheme, host, and client IP (see `TRUSTED_PROXIES` below),
  so generated links come out `https://` — `APP_URL` only gates
  which hosts the app answers for.
- The `worker` service runs `queue:work --queue=default,download
  --concurrency=1`: one worker, one job at a time. Downloads are
  capped at concurrency 1 by design (decision #5); do not raise
  `--concurrency` without revisiting that decision.
- The `scheduler` service runs `schedule:work`. The schedule is empty
  unless you set the opt-in cron vars in `.env` (see below).

## Environment variables that matter

| Variable | Default | Notes |
| --- | --- | --- |
| `APP_URL` | `http://localhost:8000` | Public URL; set it for real deploys. |
| `APP_KEY` | — (required) | Generate with `mytube key:generate --show`. |
| `DATABASE_URL` | `sqlite:storage/app/database.sqlite?mode=rwc` | Portable types only; Postgres/MySQL work too. |
| `YTDL_DOWNLOAD_DIR` | `storage/app/videos` | Where downloads and sidecars land (inside the volume). |
| `YTDL_PATH` | `yt-dlp` | In the image: `/usr/local/bin/yt-dlp` (pinned 2026.11.23). |
| `SEARCH_ENGINE` | `database` | Or `meilisearch` (see below). |
| `VIDEO_FILE_PLAYBACK` | `proxy` | Or `direct` (see below). |
| `TRUSTED_PROXIES` | `172.16.0.0/12,10.0.0.0/8` | Reverse proxies whose `X-Forwarded-*` headers the app trusts (comma-separated IPs, CIDR networks, or `*`). The default covers the standard Docker bridge ranges, so Traefik in Docker works with no setting; set it explicitly for a proxy elsewhere. |
| `SERVER_IDLE_TIMEOUT` | `75` (framework); `120` in compose | Seconds before the server closes an idle connection. Keep it above your reverse proxy's upstream idle timeout (Traefik defaults to 90s) so the proxy never reuses a connection the app has already closed; `0` disables idle closing. Raise it past 120 if your proxy's timeout is higher. |
| `SCHEDULE_PLAYLIST_REFRESH` | — (off) | Cron expr, e.g. `0 3 * * *`, runs `import:refresh-playlists`. |
| `SCHEDULE_DELETE_MISSING` | — (off) | Cron expr, e.g. `0 4 * * 0`, runs `import:delete-missing`. |

## Private playlists (cookies)

The app passes no `--ignore-config` to yt-dlp, so a global yt-dlp
config is honoured. To import private playlists, mount a yt-dlp config
into the app container — it runs as user `mytube` (home
`/home/mytube`), so the config goes under that home:

```yaml
# in docker-compose.yml, under app/worker (both need it: imports and
# downloads run in different services):
volumes:
  - mytube-data:/app/storage/app
  - ./yt-dlp-config:/home/mytube/.config/yt-dlp:ro
```

with `./yt-dlp-config/config` containing e.g.:

```
--cookies /home/mytube/.config/yt-dlp/cookies.txt
```

and the cookies file exported from your browser next to it. If the
cookies path is wrong, the fetch fails silently as an unauthenticated
request — double-check the path inside the container.

## Search (Meilisearch, optional)

Database search is the default and needs nothing extra. For
Meilisearch (typo tolerance, large libraries):

```sh
# in .env:
SEARCH_ENGINE=meilisearch
MEILISEARCH_HOST=http://meilisearch:7700
# MEILISEARCH_KEY=  (only if you set MEILI_MASTER_KEY on the service)

docker compose --profile search up -d
docker compose exec app mytube search:index
docker compose exec app mytube search:import Video
docker compose exec app mytube search:import Channel
docker compose exec app mytube search:import Playlist
```

Re-run the three `search:import` commands after switching engines or
rebuilding the index. No Meilisearch port is published by default —
the app reaches it on the internal network; publish `7700` only if
you want the dashboard, and set a master key in that case.

## Thumbnails and direct links (reverse proxy)

The app serves video files itself at `/stream/{video}` (proxy mode,
the default), but it has **no static/media route** — thumbnails and
direct links are plain URLs built from your prefix config, so your
reverse proxy must serve the media volume at that prefix. With
`VIDEO_FILE_PLAYBACK=direct` and e.g.:

```
VIDEO_FILE_FILESYSTEM_PREFIXES=/storage/Videos
VIDEO_FILE_URL_PREFIXES=https://videos.example.com/media/
```

serve the volume at `/media/` (nginx example):

```nginx
location /media/ {
    alias /var/lib/docker/volumes/mytube-rust_mytube-data/_data/videos/;
}
```

The exact host path depends on where your Docker volume lives
(`docker volume inspect mytube-rust_mytube-data`). Sidecar thumbnails
are mapped through the same prefixes by `import:thumbnails`.

Generated thumbnails (`generate:thumbs`, `storage/app/thumbs/`
inside the same volume) are served at `/thumbs/` — same shape, no
app route involved:

```nginx
location /thumbs/ {
    alias /var/lib/docker/volumes/mytube-rust_mytube-data/_data/thumbs/;
}
```

## Bare metal (no Docker)

```sh
cargo build --release
npm ci && npm run build
./target/release/mytube migrate --force
./target/release/mytube            # serves on 127.0.0.1:8000
```

Run alongside it, under your process manager:

```sh
./target/release/mytube queue:work --queue=default,download --concurrency=1
```

and one cron entry for the scheduler (only needed if you set the
`SCHEDULE_*` vars):

```
* * * * * cd /path/to/mytube-rust && ./target/release/mytube schedule:run >> /dev/null 2>&1
```

Install `yt-dlp` and `ffmpeg` (for `ffprobe`) on the host and set
`YTDL_PATH` if they are not on `PATH`. ffprobe is a fallback only:
metadata comes from the `.info.json` sidecar first, and
`import:metadata --no-ffprobe` skips it entirely.

## Upgrading

```sh
git pull
docker compose up -d --build
```

The app service migrates on start; restart the worker and scheduler
with it (Compose does this when the image changes). The database is
SQLite in the volume, so there is no separate database to upgrade.
