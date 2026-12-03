# MyTube ideal rebuild — Phase 0 verification notes

**Date:** 2026-12-02
**Framework:** laravel-rust `=0.1.3` (0.1.4 exists in the registry; the rebuild pins 0.1.3 per the plan)
**Repo:** `sola-ryu/mytube-rust`, `main` — fresh scaffold, Inertia + Svelte.
The spike's Phase 0+1 work lives on the `rust-spike` branch (`f3a4b80`); its
`SPIKE-NOTES.md` is history there, not carried over. This file is the Phase 0
record for the ideal rebuild: the eight verification spikes (A–H) from
`~/workspace/mytube-ideal-rust-plan.md`, the drafted ideal schema, and the UI
lessons from the PHP/Vue app that shape the new Svelte design.

**Stop criteria:** none hit. Every spike answered yes, with the caveats
recorded below. Phase 1 may proceed to its gate review.

## Environment notes (sandbox, 2026-12-02)

- Rust toolchain is at `~/.cargo/bin` (not on the default `PATH` in exec
  shells — add it). Laravel CLI at `~/.laravel/bin`.
- **yt-dlp needs the proxy env vars SET in this sandbox.** Unset, it fails
  with `SSL: WRONG_VERSION_NUMBER`. Rust tests pass with proxies either way;
  cargo downloads need them set. (Python test runs need them unset — see
  `~/AGENTS.md`.)
- **`/tmp` is a 512M tmpfs and gets cleaned.** A `/tmp/mytube-php` clone
  vanished mid-task. Keep anything persistent under `~/workspace/`.
- **DATABASE_URL gotcha:** an early sed wrote a literal redaction string as
  the `DATABASE_URL` value, which broke the test run with "database
  connection `sqlite` doesn't name a database to test with" — the framework's
  refresh logic requires a parseable sqlite URL. Fixed by rewriting the line.
- First scaffold compile took ~6.5 minutes in the spike. Budget for it; do
  not kill slow builds early. Never pipe a build through `tail` — it masks
  the exit code.
- yt-dlp `2026.11.23` at `~/.local/bin/yt-dlp`. ffprobe `8.1.2` at
  `/usr/bin/ffprobe` (presence in the deployment environment unverified).
- PHP reference clone (read-only): `~/workspace/mytube-php-ref`
  (`Alanaktion/mytube` @ `5db0afc`). Spike evidence/fixtures:
  `~/workspace/phase0-evidence/`.

## Spike A — yt-dlp subprocess: YES

Spawn yt-dlp from Rust, `--dump-json` on one video URL per source, stream and
parse the JSON, handle a bad URL, a missing binary, a timeout, a non-zero
exit. 4/4 probe tests pass (throwaway `tests/spike_probe.rs`, deleted).

- YouTube `--dump-json` works live: `dQw4w9WgXcQ`, 78 keys, ~658 KB JSON.
- Bad URL exits 1 (`"This video is unavailable"`); non-video URL exits 1
  (HTTP 404); missing binary surfaces as io `NotFound`; timeout + kill via
  tokio works.
- Twitch: the default 20 s socket timeout is too short (timed out). With
  `--socket-timeout 60`, a channel videos list worked (1,629 entries) and a
  VOD `--dump-json` worked (`v2946364783`, 59 keys; `channel_id` None,
  `live_status: was_live`, `availability` None). **The import engine must
  pass a generous socket timeout, not the yt-dlp default.**
- Twitter / Floatplane live fetch **not verified** — no stable public URLs
  were available in the sandbox. The extractors exist in yt-dlp; verify in
  Phase 1 against Alan's real archive URLs. (YouTube-only in v1, so this does
  not block Phase 1.)
- `yt-dlp --version` is a reliable availability check; the import engine
  should run it at boot and warn clearly when the binary is missing.

**Implication:** one subprocess code path, `tokio::process::Command` with
`kill_on_drop(true)`, stdout streamed as JSON, stderr captured into
`ImportError` on failure. No per-source API clients.

## Spike B — JSON coverage (YouTube first): YES, all fields covered

PHP's `YouTubeClient` fields vs yt-dlp JSON:

- Video: `id`, `channel_id`, `title`, `description`, visibility
  (`availability` + PHP's own `normalizeVisibility`, default public),
  duration as **int seconds** (better than PHP's ISO 8601),
  `published_at` via `timestamp` / `upload_date`,
  `is_livestream` via `is_live` / `live_status`.
- Channel: `id`, `title`, `description`, `custom_url`, `country`,
  `published_at`, thumbnails — all present.
- Channel metadata must use PHP's exact approach:
  `--dump-single-json --skip-download --flat-playlist --playlist-end 1`
  (30 keys; `id` is the handle, e.g. `@RickAstleyYT` — the canonical id is
  in `channel_id`; 9 thumbnails). **Never run a bare `--dump-json` on a
  channel URL** — it dumps full video JSONs (25–33 MB).
- One video hit YouTube's bot-gate mid-enumeration (`"Sign in to confirm
  you're not a bot"`). The import engine must treat per-item bot errors as
  **retryable / partial failures** (`ImportError`), not fatal — a channel
  import that hits the gate partway must keep what it got and record the
  rest as failed, not roll back.
- PHP already has a `YtDlpClient` with the proven patterns
  (`--dump-single-json`, `--flat-playlist --playlist-end 1`,
  `--flat-playlist --get-id`, `getPublishedAt` timestamp→upload_date,
  `getThumbnailUrl` by width). The ideal version promotes this existing
  fallback to the only path.

**Implication:** no PHP field needs a `Source`-plugin implementation in v1
(decision #2 stands — yt-dlp only, trait ready for later sources).

## Spike C — channel/playlist enumeration: YES

`yt-dlp --flat-playlist --dump-json` on a YouTube channel uploads playlist:

- Uploads playlist id is `UU` + channel id minus `UC`
  (`UUuAXFkgsw1L7xaCfnd5JJOw`); an attempt with three U's got HTTP 400 —
  the `UU` prefix replaces `UC`, it is not prepended to the full id.
- 445 lines, ~8 s, no pagination issues. **The first line is a video entry,
  not a playlist object** — entries carry `playlist_*` fields. Parse
  accordingly; do not expect a header object.
- Flat entries include duration, `channel_id`, thumbnails, `timestamp`,
  `view_count`, `availability`, `live_status` — enough to upsert video rows
  without a second fetch per video.

**`--download-archive` role (leftover, answered):** it is a download-side
idempotency ledger — yt-dlp records downloaded video ids in a file and skips
listed ones. It has **no role in metadata imports**: import idempotency
comes from the `(source_type, external_id)` upserts + `ImportRun` records.
For downloads, the `VideoFile` row is the record of truth, but an archive
file is a cheap second layer that survives a lost/corrupt DB. Whether the
download job passes `--download-archive` is a **Phase 2 decision**, not a
Phase 0 blocker.

## Spike D — filesystem scan: YES

Walk a directory of real archive files (yt-dlp naming:
`%(uploader)s/%(upload_date)s - %(title)s [%(id)s].%(ext)s`), match `[id]`s,
parse sidecar `.info.json`.

- Real 1-file archive scanned in 20 ms. Synthetic 500-entry dir: 13.2 s in
  debug mode, dominated by parsing ~330 MB of sidecar JSON.
- **A sidecar `.info.json` is ~617 KB/video, of which `automatic_captions`
  is 469 KB and `formats` 117 KB.** Recommendation, adopted into the schema
  below: **strip `automatic_captions` at import** (≥75% reduction). Whether
  `formats` is kept or stripped is a **Phase 1 decision** (it is the only
  place that records per-format availability; the derived columns don't
  need it).
- `[id]`-in-filename matching is as reliable as PHP's. Files with no sidecar
  still match by id and import with derived columns only (metadata
  backfilled later by `import:metadata` / ffprobe fallback — see spike E).

## Spike E — file metadata: sidecar-first, ffprobe fallback

ffprobe vs sidecar on a real downloaded file (360p rickroll, 9.09 MB):

| | ffprobe | sidecar `.info.json` |
|---|---|---|
| width × height | 640×360 | 640×360 |
| duration | 213.04 s | 213 (int) |
| size | 9,094,159 B | `filesize` None, `filesize_approx` 9,119,316 (off by ~25 KB) |

**Decision:** sidecar-first for width/height/duration; **filesystem stat
for size** (the sidecar's `filesize_approx` is approximate by name); ffprobe
fallback only when no sidecar exists. ffprobe presence in the deployment
environment is unverified — the import engine must not hard-require it.

## Spike F — download job shape: YES

One queued download job end-to-end (throwaway `src/jobs/spike_download.rs`
+ `src/console/spike_download.rs`, deleted):

- Framework default job timeout is 60 s per attempt, configurable via
  `#[job(timeout = ...)]`. Cancellation happens at `.await` points; a
  `failed` hook and a `failed_jobs` table exist.
- Negative test (timeout 5 s): the job failed with `"the job ran longer
  than its timeout of 5s"`, 1 `failed_jobs` row, **no orphaned yt-dlp**
  (`kill_on_drop(true)` works), no `.part` file left (killed before media
  data was written).
- Success run (timeout 30 min): completed in 12.45 s; mp4 + `.info.json` +
  `.webp` on disk; jobs table empty.
- `queue:work --queue=download` verified (`--concurrency` default 1,
  `--max-jobs`, `--stop-when-empty`).
- **`.part` resume-vs-delete is a Phase 2 decision** (yt-dlp leaves
  `.part` and resumes with `--continue` by default; the job wrapper must
  pick one deliberately).

**Implication:** the database queue + worker model fits minutes-long yt-dlp
runs. Download jobs get an explicit long timeout (30 min in the probe);
concurrency 1 on the `download` queue per decision #5.

## Spike G — auth shape: YES

Docs + scaffold inspection (no feature code built):

- Scaffold has a `User` model + `users` migration + session guard in
  `src/app.rs`. Login/registration/logout routes are left to the app — the
  spike's Phase 1 built login/logout; the ideal rebuild builds login/logout
  only (no registration route).
- **No `user:add` command exists — Phase 1 must add it** (decision #3:
  CLI user add / password reset, admin/user roles, no mail).
- No mailer is configured; password resets / email verification are opt-in
  framework features. **Nothing in the framework requires a mailer for
  session auth** — the app boots and serves with no mail config and no
  `password_resets` table.

## Spike H — playback proxy: YES, Range support is native

Verified empirically with a throwaway handler + 5 tests
(`tests/spike_stream.rs`, deleted after the run — 5/5 passed). The
framework docs confirm `File::new` / `File::download` "support conditional
and range requests, so browsers can cache the file and resume interrupted
downloads", with a 404 if the file is missing; this probe proved it live:

- `GET` with `Range: bytes=0-99` → **206 Partial Content**,
  `Content-Range: bytes 0-99/9094159`, `Content-Type: video/mp4`,
  `Content-Length: 100`.
- Full `GET` → 200, `Content-Length: 9094159` (the whole 9.09 MB file).
- Missing file → **404**.
- Route guarded with the `Authenticate` middleware: a guest gets **401
  Unauthorized** (rendered through the Inertia Error page) — exactly what
  the plan asked for, and better than a redirect for a `<video>` element,
  which would receive an HTML login page as "video". An authenticated user
  streams with 200.
- Framework warning, adopted as a rule: **never build a `File` path from
  untrusted user input** (`..` / leading `/` reads arbitrary files). The
  real endpoint looks the path up from the database by the video's internal
  `uuid` (identity rule below) — the route parameter is never a filesystem
  path.
- Test-client note: `TestResponse` has no raw-bytes accessor (`text()` /
  `json()` only); header assertions (`content-range`, `content-length`,
  `content-type`) are the verification path for binary responses.

**Implication:** the playback proxy is `File::new(path)` behind the
`Authenticate` middleware — no manual chunked response, no
`X-Accel-Redirect`. The direct-link prefix mappings stay as a config
alternative (decision from the spike, carried over).

## Search flip re-verification (plan item 10)

The spike proved the engine flip live on 0.1.3 (Meilisearch 1.15.2, zero
handler changes). On the fresh scaffold: the `search` feature is enabled in
`Cargo.toml`, `SEARCH_ENGINE` is unset so the `database` engine is the
default, and the docs confirm the flip is env-only — "Your model
definitions and search queries stay the same across engines." No searchable
model exists in the fresh scaffold yet, so the flip **on the ideal schema**
is a Phase 1 gate item (Phase 1's models carry `#[model(searchable)]`).

## Drafted ideal schema

From the plan's model table, updated with the spike answers. Raw yt-dlp
`.info.json` is stored as a JSON column on video/channel — nothing is lost
at import, fields are re-derivable, the schema stays stable while sources
evolve. Cost: one JSON column per video/channel; SQLite handles it; search
indexes only the derived columns.

**Identity rule:** every entity carries an internal `uuid` primary key
(also the route key) plus a `(source_type, external_id)` unique composite.
External ids are only unique *within* their source — a YouTube id and a
Twitch id may collide. Nothing — routes, file matching, imports — keys off
a bare external id. (This caught a real bug in the first draft, which had
used the source id as the video uuid, PHP-style.)

| Model | Key columns / relations | Notes |
|---|---|---|
| `User` | `name`, `email` unique, `password` (bcrypt), `role` enum (`user`, `admin`), `remember_token`; favorites pivots | CLI-managed only (spike G). No email verification, no password-reset tokens table, no 2FA. `personal_access_tokens` gone (Sanctum cut) |
| `Channel` | `uuid` (internal surrogate, route key), `source_type` enum (`youtube`, `twitch`, `twitter`, `floatplane`), `external_id` (unique only with `source_type`), `title`, `description`, `custom_url?`, `country?`, `thumbnail_url?`, `published_at?`, `metadata` JSON (raw source JSON); has-many Video / Playlist | Raw JSON is the source of truth, typed columns are derived from it |
| `Video` | `uuid` (internal surrogate, route key — NOT the source id), `channel_id?`, `source_type`, `external_id` (unique only with `source_type`), `title`, `description`, `visibility` enum (`public`, `unlisted`, `private`), `is_livestream`, `duration` (seconds, int), `published_at`, `thumbnail_url?`, `poster_url?`, `metadata` JSON (**the full yt-dlp `.info.json`**); has-many VideoFile; playlists pivot; favorites pivot | Drops PHP's legacy `file_path` column. **`metadata` is stored with `automatic_captions` stripped** (spike D — ≥75% smaller); `formats` kept-or-stripped is a Phase 1 decision |
| `Playlist` | `uuid`, `channel_id?`, `source_type`, `title`, `description`, `metadata` JSON?; items pivot | `PlaylistItem`: `playlist_id`, `video_id`, `position`, `uuid` unique-nullable (kept from PHP — stable item identity) |
| `VideoFile` | `video_id`, `path` unique, `mime_type`, `size?`, `width?`, `height?`, `duration?`; URL via prefix mappings only | Metadata is sidecar-first, filesystem stat for size, ffprobe fallback (spike E) |
| `ImportRun` | **New — replaces PHP's `JobDetail` morph.** `kind` enum (`url`, `playlist`, `channel`, `filesystem`, `download`), `source_type`, `subject` (URL or path), `status` enum (`pending`, `running`, `done`, `failed`), `items_imported`, `error?`, `user_id?`, started/finished at | The admin queue page reads this table, not the framework `jobs` table. One explicit table instead of a morph |
| `ImportError` | `uuid`, `source_type`, `reason` | Kept from PHP — the failed-import list with retry is genuinely useful admin surface |
| Favorites | `user_favorite_videos` / `_channels` / `_playlists` pivots | Kept, unchanged in shape. Toggle endpoints are Phase 3 (they were the spike's missing piece) |

Supporting tables: framework `sessions` / `cache` / `jobs` / `failed_jobs` /
`job_batches` (database queue + session/cache, as in the spike). No
`password_resets`, no `personal_access_tokens`, no Telescope tables.

## UI lessons from the PHP/Vue app

Read from `Alanaktion/mytube` @ `5db0afc` (`resources/views/*`,
`resources/js/components/*`). The new UI is Inertia + Svelte — new design,
not a port — but these are the behaviours worth keeping and the traps worth
not repeating. Focus: import, browse, watch — what MyTube *is* now.

### Keep

- **Watch page shape** (`videos/show.blade.php`): native `<video controls>`
  with a poster, channel chip (avatar + name) next to the title, favorite
  toggle + source link + download menu + admin menu in one action row,
  description as pre-wrapped text, and a **playlist sidebar that
  auto-scrolls to the current item**. That scroll-to-current is a small
  archive touch worth keeping — as component behaviour, not as the inline
  `<script>` in a `@section('head')` that PHP used for it.
- **Home as three recent-sections** (recent videos / playlists / channels)
  with responsive card grids and an "All X →" link each. A good archive
  landing pattern; keep the structure, redesign the cards.
- **Filters as URL query params.** The filter dialog is a GET form, so
  filter state is shareable and bookmarkable. Keep that in the Inertia
  version (URL state, no-reload updates) — do not move filter state into
  client-only state.
- **Archive-health filters.** The filter set is source, visibility, files
  (with / missing local files), resolution, format — and resolution/format
  auto-imply `files=1`. Filtering by "missing local files" is an archive
  feature, not a generic video-site feature; keep it first-class.
- **Bulk import as textareas.** The import form takes pasted lists of
  video/playlist URLs or IDs (tabs for Video / Playlist / Channel), and
  channel import has "import all playlists / all videos" checkboxes with
  per-source support caveats labelled "(Supported sources only)". Bulk paste
  is the archive workflow; keep it.
- **Visible background work.** `JobDetails` polls `/job-details` every
  2.5 s and shows a progress bar (`imported/count`) plus a link to the model
  being processed. Imports/downloads must never be a black box — the new
  design surfaces `ImportRun` progress where the user is, not only on
  `/admin/queue`.
- **Admin dashboard as archive health.** Counts (videos/channels/playlists),
  a Missing Files card, queue + logs links, and a warning banner when the
  queue driver is sync. Keep the health-first framing; the new queue page
  reads `ImportRun`, not the framework `jobs` table.
- **Dark mode throughout** (theme menu). Keep.

### Fix / do not repeat

- **The hybrid rendering mess.** Blade pages with islands of Vue mounted via
  `id="app-..."` divs (`app-channel-refresh`, `app-download`,
  `app-sort-filter`, `app-admin-import`) — each island is its own Vue app
  instance, state doesn't cross islands, mounting is fragile. Inertia +
  Svelte removes this entirely: one app, shared state. Never reintroduce
  per-island mounting.
- **i18n everywhere.** Every string goes through `__()` / `$t(...)` plus a
  `LangMenu` and six locale files. The rebuild is English-only (decision
  #6); the new UI drops the translation layer and the lang menu outright.
- **FilterDialog is 286 lines of repeated RadioGroup boilerplate** — five
  near-identical groups. In Svelte this collapses to a loop over a filter
  definition list. If a filter UI starts looking copy-pasted, it is wrong.
- **Embeds as the silent fallback.** When a video has no local file, PHP
  renders the remote embed (`config('app.embed')`) with no indication that
  the archive doesn't hold the media. The new design should make
  "metadata-only, no local file" an explicit state — with a download action
  — rather than silently embedding YouTube.
- **Multiple `<source>` elements per file.** The old player offers every
  file format at once. With the proxy + one best file, the new player
  offers a single source and keeps the rest behind the download menu.
- **Filter changes reload the page** (full GET form submit). Inertia keeps
  the URL state but updates without a reload.
- **JobDetails polls forever** (`setInterval(loadDetails, 2500)`, no
  backoff, no stop when idle). The new design polls only while a run is
  active, and stops when the queue is empty.
- **Two surfaces for the same archive-health concept.** "Missing Files" is
  a separate admin page + count, and "missing local files" is a browse
  filter. Unify: missing-file state visible on the cards themselves and
  filterable in one place, with the admin page linking to the same filtered
  browse view rather than maintaining its own list.
- **No watch-progress / resume state, no recent-activity feed.** The queue
  page is the only place background work is visible, and it is admin-only.
  The new design should surface import/download progress on the
  video/channel page it concerns, and give the home page a small
  recently-imported activity strip.

## Phase 1 record (2026-12-02)

- **`formats` is stripped at import** (Alan's decision, closes the Phase 0
  open item): `metadata::strip_metadata` removes `automatic_captions` and
  `formats` from the raw JSON before it is stored. Both are re-derivable
  from the sidecar `.info.json` if ever needed, and format URLs go stale
  anyway. Derived columns (title, duration, width/height, thumbnail) are
  computed *before* stripping, so nothing is lost. Verified by the
  stripping tests in `tests/import_metadata.rs` against Alan's real
  fixtures (7 and 9 `formats` entries removed).
- **No SQLite lock-in**: portable types/SQL only. The JSON column is
  stored as text and parsed in Rust; no SQLite-only functions anywhere.
  The `database-postgres` / `database-mysql` features are NOT enabled —
  Postgres/MySQL remain possible later by flipping the feature.
- **`ImportError` gained a `subject` column** (URL or filesystem path that
  failed) beyond the drafted schema — needed for `--retry` and the admin
  display. Errors upsert by `(source_type, subject)`.
- **Search flip** (item 10): models carry `#[model(searchable)]` and
  `#[search]` marks, but no searchable model existed at Phase 0; the flip
  on the ideal schema is a Phase 1 gate item — the `search` feature is
  enabled and `database` is the default engine, same as the spike.
- **ffprobe** is a best-effort fallback only (sidecar data wins); the
  engine never hard-requires it.

## Open items for Phase 1

- ~~`formats` in stored `.info.json`: keep or strip (spike D).~~ **Decided
  Phase 1: strip** (see Phase 1 record above).
- Twitter / Floatplane live fetch: verify against Alan's real archive URLs
  (spike A — extractors exist, untested live).
- ~~`--download-archive` on the download job: use it as a second idempotency
  layer or rely on `VideoFile` rows alone (spike C / Phase 2).~~ **Decided
  Phase 2: no archive file** (see Phase 2 record below).
- ~~`.part` resume-vs-delete on killed downloads (spike F / Phase 2).~~
  **Decided Phase 2: resume** (see Phase 2 record below).
- ffprobe presence in the deployment environment (spike E).
- Search flip on the ideal schema once `#[model(searchable)]` models exist
  (item 10).

## Phase 2 record (2026-12-03)

- **CI fix — in-memory SQLite for tests** (`b5e87cc`, pushed on its own
  before the download work): `refresh_database` borrows numbered copies
  ("slots") of the file-backed SQLite database, and two test boots racing
  on the same slot file deadlocked the `DELETE FROM refreshed_database`
  claim ("the SQLite database is locked by another connection's write,
  and the busy timeout passed"). It failed 4/4 CI runs while passing
  locally at default parallelism, and reproduced locally on iteration 1
  at `-j 8 -- --test-threads=8` — a timing race, not a bad test. Fix:
  `DATABASE_URL=sqlite::memory:` in `src/testing.rs` (`with_envs`
  overrides `.env` and CI's workflow env). An in-memory database has no
  slot: each pool gets its own database and migrates it at boot. Same
  engine, same migrations, no test weakened. Verified 5/5 at
  `-j 8 -- --test-threads=8` locally; CI run 47058032368 green (Rust +
  Frontend). No workflow change needed, no Postgres reintroduced.
- **`DownloadVideo` job** (`src/jobs/download_video.rs`, `src/import/downloader.rs`):
  queued on the `download` queue, 1h timeout (as PHP), `tries = 3` with
  backoff `[10s, 1min]` for transient failures. yt-dlp runs through the
  framework process facade (fakeable in tests, killed on timeout /
  cancellation) with the archive invocation: `-f
  bv*[vcodec^=avc1]+ba[acodec^=mp4a]/b[ext=mp4]/bv*+ba/b`,
  `--format-sort vcodec,aext`, `--merge-output-format mp4`, `--continue`,
  `--write-info-json --write-thumbnail --mtime --windows-filenames`,
  `-o <dir>/%(uploader)s/%(upload_date>%Y-%m-%d)s - %(title)s
  [%(id)s].%(ext)s`. The produced file is found by scanning the download
  dir for the video id and linked via `engine::import_video_file`
  (sidecar metadata wins, ffprobe fallback as in Phase 1).
- **Decisions (closing the Phase 0/Phase 2 deferrals)**:
  - `--download-archive`: **no**. `VideoFile` rows are the idempotency
    ledger — `download:missing` only queues videos without files, and a
    lost database is recovered by filesystem re-import, not by an
    archive file that can drift from the database.
  - `.part`: **resume, never delete**. yt-dlp runs with `--continue`
    (as PHP did), so a retry after a transient failure resumes the
    partial file. The disk-space guard subtracts existing `.part`
    bytes from the estimate.
- **Disk-space guard** (`downloader.rs`, `libc::statvfs`): estimate from
  stored `filesize`, else `filesize_approx`, else a 512 MiB default.
  `download:missing` refuses the whole backfill before queueing or
  downloading anything when the total does not fit; the job re-checks
  before spawning yt-dlp. Verified live: a 134-video backfill (66.5 GB
  estimated) was refused on a 511.9 MB tmpfs with a clear error.
- **Visibility**: every download has an `ImportRun` (`kind = download`,
  subject = the video URL), created `Pending` at dispatch time so a
  queued download is visible before the worker picks it up, then
  `Running` → `Done` (1 item) or `Failed` (reason in `run.error`).
  Failures upsert an `ImportError` by `(source_type, subject)`; a
  successful retry clears it. A run flips `Failed` → `Running` →
  `Done` across retries — the final state is the true one.
- **Overlap**: a cache lock per video (`download-video:<uuid>`, 1h TTL)
  drops a second download of the same video (PHP's
  `WithoutOverlapping(...)->dontRelease()`). A cache failure releases
  the job for a later retry instead of failing it. If a timed-out job
  is cancelled mid-download the lock is only released by expiry — the
  safe direction while yt-dlp shuts down.
- **Permanent vs transient failures**: no source link, full disk,
  missing binary, and yt-dlp succeeding without a file fail the job
  immediately (`attempt.fail` — the operator fixes the cause and
  retries by hand). yt-dlp exit codes and timeouts retry per
  `tries`/`backoff`. The `failed` hook re-records the failure for
  cancellations where `handle` never got to (e.g. the 1h timeout).
- **Queue + worker**: database queue (default `QUEUE_CONNECTION`,
  driver swappable, no Redis). Downloads run on the `download` queue;
  the worker uses default concurrency 1:
  `laravel queue:work --queue=download`. The overlap lock is the
  backstop for a second worker process or a double dispatch.
- **`download:missing`** (`src/console/download.rs`): inline by default,
  `--queue` dispatches, `--dir` overrides `YTDL_DOWNLOAD_DIR`
  (default `storage/app/videos`, see `.env.example`). Exit 1 when any
  download fails or the guard refuses.
- **Tests**: 9 new tests in `tests/downloads.rs` (queued dispatch on
  the `download` queue, inline end-to-end on fixture data, job
  end-to-end + previous-error clearing, failure visibility + `.part`
  kept, disk-space guard in command and job, overlap drop,
  already-downloaded skip). yt-dlp is faked with `process::fake`;
  the "downloaded" file is pre-placed where the `-o` template would
  put it. Note: `assert_ran_times` matches the *exact* command line,
  not a glob — count via `processes.ran()` instead. Full suite: 51
  tests green, `cargo fmt --check` clean, clippy 0 warnings.
- **Live verification (sandbox, 2026-12-03)**: real import + download
  of Alan's 2009 fixture video (`3U8utWFgIpA`, 16s) against a scratch
  copy of the dev DB. Inline: mp4 + `.info.json` + `.jpg` landed in
  `Alan/2009-11-11 - ... [id].mp4`, `VideoFile` linked (1,252,977
  bytes, 1280x720, 16s), run `Done`, previous `ImportError` cleared.
  Queued: job landed on the `download` queue, `queue:work
  --queue=download --stop-when-empty` picked it up, a transient
  failure retried per backoff and succeeded on attempt 2. Caveat:
  YouTube intermittently bot-gates this sandbox's datacenter IP
  ("Sign in to confirm you're not a bot") on media downloads —
  metadata fetches are unaffected. The gate is per-request (a direct
  yt-dlp run with the same args succeeded between two gated attempts),
  and the retry/backoff path handles it; on Alan's own machine it
  should not gate the same way. The real dev DB still holds the
  Phase 1 live-imported videos plus this one fixture video (gitignored).

## Open items for Phase 2

- A video deleted while its download is queued leaves its `Pending`
  run orphaned (the worker deletes the job without running it when the
  model row is gone). The Phase 4 admin page should prune or surface
  stale `Pending` runs.
- ffprobe presence in the deployment environment (spike E, carried over).
- Twitter / Floatplane live fetch (carried over).
