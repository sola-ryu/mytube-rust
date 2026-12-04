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

## Phase 3 record (2026-12-03)

Browsing + search with a new Inertia + Svelte UI. UI direction from
Alan (2026-12-03): the new UI does not have to match the old version —
clean, intuitive, maintainable; clear navigation and a good viewing
experience matter more than fidelity to the old PHP/Vue design. The
IDEAL-NOTES UI lessons are guardrails, not a template. Commits
`934a5df` (config/models/support), `dc7ba11` (handlers/routes/UI),
`d08c547` (tests), `2878eb6` (CI fix). CI green on `main`.

### Server side

- Routes (`src/routes/web.rs`): `/` home, `/search`, `/videos`,
  `/videos/{video}`, `/channels` (+ `/{channel}`,
  `/{channel}/videos`, `/{channel}/playlists`,
  `/{channel}/search`), `/playlists` (+ `/{playlist}`),
  `/stream/{video}`, `/manifest.json`, `/robots.txt`,
  `/opensearch.xml`, `/login` (GET/POST), `/logout` (POST), and the
  auth-gated `/favorites` (GET) + `POST
  /favorites/toggleVideo|togglePlaylist|toggleChannel`.
- Handlers re-base the spike's read-path behaviour onto the ideal
  schema (`src/http/handlers/`): home (18 recent videos, 6 playlists,
  5 channels), global search (videos 24 / playlists 18 / channels 15
  per page, plain lists, no pagination links — as in PHP), videos
  index with the validated filters and the portrait-resolution quirk,
  video show with `?playlist=` sidebar + related playlists, channel
  about/videos/playlists/search tabs, playlist index/show. The
  `#[model(searchable)]` search handlers use the ideal schema.
- The scaffold Welcome page is gone; `/` is the archive home.
- `MyTube` config gains `ALLOW_ROBOTS` (`robots`, default true) and
  `VIDEO_FILE_PLAYBACK` (`playback_mode`, default `proxy`, with
  `playback_is_direct()`).
- `Playlist` gains `first_item` (HasOne of_many, min position) and
  `source_link()`; `Video` gains `embed_url()` (YouTube/Twitch only).
- `handlers/support.rs` re-bases the spike's helpers: `format_time` /
  `format_description` (linkified HTML for `{@html}`),
  `sources_json`, `parse_bool`, `PlaylistCard` + durations computed
  from `PlaylistItem`s grouped in Rust (no raw SQL, uuid keys),
  `FileView`, `best_file` (highest resolution), `is_favorite`.

### Frontend (new design, not a copy of the old UI)

- `resources/js/layouts/Layout.svelte`: sticky header with wordmark,
  nav (Videos / Channels / Playlists / Favorites when logged in),
  global search, light/dark toggle (class-based, persisted in
  localStorage), log in/out, and the shared flash `status` banner.
- Pages: `Home`, `Search`, `Videos/Index` (filter toolbar with
  URL-state selects), `Videos/Show`, `Channels/Index|Show|Videos|
  Playlists|Search`, `Playlists/Index|Show`, `Favorites/Index`,
  `Auth/Login`. Components: `VideoCard`, `ChannelCard`,
  `PlaylistCard`, `Pagination`, `FavoriteButton`, `ChannelTabs`,
  `EmptyState`. Shared types in `resources/js/types/index.ts`.
- Video cards show local-file vs metadata-only state; the watch page
  plays the best file via the native `<video>` element, lists files
  for download, shows the playlist sidebar (auto-scrolls to the
  current item), and related playlists. Missing file degrades to the
  embed, explicitly labelled as an external player — never silently.
- Favorites toggle is an Inertia `router.post` with `uuid` + `value`
  (the desired state, as in PHP); the handler redirects back so the
  page re-renders with the updated `is_favorite` prop.

### Favorites + playback proxy

- Toggle endpoints set the favorite state rather than flipping it
  (`value` defaults true, as in PHP). Deviation from PHP: they answer
  with an Inertia redirect-back instead of `{uuid, value}` JSON, and
  an unknown uuid is a 404 instead of a 422 — the JSON contract had
  no other consumer, and the redirect is what the Inertia UI needs.
- `GET /stream/{video}` (`src/http/handlers/stream.rs`): streams the
  best local file via `File::new` (Range/conditional support native,
  404 for a missing file). Auth is checked in the handler, not by the
  `Authenticate` middleware, so guests always get a plain 401 instead
  of a login redirect — a redirect is useless to a `<video>` element.
  In `direct` playback mode the watch page links the best file's
  prefix-mapped URL instead and never uses the proxy.

### Meilisearch flip (ideal schema) — verified end-to-end 2026-12-03

- Meilisearch 1.15.2 (fresh local binary, `~/.local/bin/meilisearch`,
  data in `/tmp/meili-data`, since removed). `search:index` created
  `videos` / `playlists` / `channels` (primary key `uuid`);
  `search:import Video|Channel|Playlist` imported 134 / 1 / 1 rows.
  Settings pushed: videos searchable `[title, description]`,
  filterable `[uuid, channel_id, published_at]`, sortable
  `[published_at, uuid]`; playlists filterable `[uuid, channel_id]`,
  sortable `[created_at, uuid]`.
- Live through the app server (`SEARCH_ENGINE=meilisearch`):
  `/search?q=framerate` found "dat framerate",
  `/search?q=Flight` found the "Flight Simulator" playlist,
  `/channels/{uuid}/search?q=framerate` found the video
  (channel-scoped search exercises the filterable `channel_id`),
  `/search?q=zzzznope` returned nothing, home still 200. No errors
  in the server log.
- The flip surfaced two missing search marks on the ideal models,
  fixed in the models: `Video.channel_id` and
  `Playlist.channel_id` need `#[search(filterable)]` for
  channel-scoped search, `Playlist.created_at` and
  `Channel.published_at` need `#[search(sortable)]` for search
  ordering. (The spike's ported schema had these marks; the ideal
  schema did not.)

### Tests — the re-based suite is the gate: all 42 re-based, none dropped

- Re-based (view/rendered-HTML assertions became component + prop
  assertions; section headings and empty-state copy live in Svelte,
  not in the server payload): home 4, videos 12, channels 8,
  playlists 5, meta 4, auth 5, api 1, video_file_url 3.
- New: favorites 7 (guest redirect, index, attach/detach,
  default-attach, unknown-uuid 404, playlist + channel toggles),
  stream 5 (guest 401, no-file 404, full GET, Range 206 + seek,
  direct-link mode). Full suite: 103 tests green, `cargo fmt
  --check` clean, clippy 0 warnings, `npm run build` +
  `npm run types:check` + `npm run check` green.
- Re-base notes: the spike had no seeders module on `main`, so the
  home test builds its records inline; the Twitch source-link
  assertion now uses `external_id` (the model method's actual input)
  rather than the spike's `uuid`; `acting_as` is a request-builder
  method (`app.get(..).acting_as(&user)`), not an `app` method; a
  custom-env app in a test needs `#[laravel::test(app = ...)]` so
  factory creates land in that app's database.
- CI: the first push failed only on `cargo fmt --check` (fixed before
  the next push); the tests push failed on the manifest test because
  CI has no `.env` so `APP_NAME` defaulted to "Laravel" — fixed by
  pinning `APP_NAME=MyTube` in `src/testing.rs` (`2878eb6`). CI green
  after that.

### Filter quirks

- Kept, because the ideal schema makes them free: `?resolution=
  portrait` matches landscape files (`height < width`); `?type=` on
  playlists is parsed and ignored, `?source=` decides. No quirk died
  with the port.

### Open items for Phase 3

- `Video.metadata` (the stored raw yt-dlp JSON) serializes into the
  watch page's props — harmless but heavy; trim the video prop in
  Phase 5 (or when a prop-shaping pass happens).
- Direct-link playback mode assumes the deployment's web server
  serves the mapped prefix; nothing verifies that mapping at boot.
- Twitter / Floatplane live fetch, ffprobe in deployment (carried over).
- Orphaned `Pending` ImportRuns when a video is deleted mid-download
  (Phase 4 admin, carried over).

## Phase 4 record (2026-12-03)

Admin + maintenance: the archive is now operable from the UI + CLI.
Commits `05abe66` (admin pages, jobs, tests) and `df26487`
(maintenance commands, ytdlp process port, tests). CI green on `main`
for both pushes.

### Admin pages (`src/http/handlers/admin.rs`, `resources/js/pages/Admin/`)

- Routes, all under `/admin` with `Authenticate` +
  `require_admin` (`src/http/middleware/mod.rs` — a signed-in
  non-admin gets a 403; the middleware example in the framework docs
  is the `ensure_role` pattern). `Admin` appears in the nav only for
  admins (`user.role === 'admin'` in `Layout.svelte`).
- `/admin` (dashboard): archive counts (videos/channels/playlists/
  missing files), the import forms, the 10 most recent runs, and the
  user list. Users are created with the `user:add` CLI command — no
  registration page, no mail, as decided.
- Import forms (PHP `AdminController`, same route paths
  `/admin/videos`, `/admin/playlists`, `/admin/channels`): video URLs
  import inline, one per line — a line that is not a video URL gets a
  `Failed` run + recorded error instead of aborting the batch;
  playlist URLs each dispatch a `ProcessPlaylistImport` job; the
  channel form dispatches one `ProcessChannelImport` with the
  videos/playlists checkboxes (both off by default, as in the PHP
  form — a bare submit just upserts the channel row).
- `/admin/missing`: videos without files, with the same sort/source
  filters as the videos index. Per-video Download button and a
  Download all button, both dispatching `DownloadVideo` jobs with the
  `download:missing` disk-space guard. A video that already has a
  file is a no-op, not a duplicate job.
- `/admin/queue`: the `ImportRun` list (25/page) + `ImportError`
  list (25/page) with retry buttons. Retrying a run re-dispatches
  its job for downloads/playlists/channels, or re-imports inline
  for a URL/filesystem run; retrying an error re-imports its subject
  (any URL kind, or the parent directory of a filesystem path) and
  drops the error row on success. Channel retries default to
  videos-only — the original form's flags are not stored on the run.
- Stale `Pending` runs (the Phase 3 leftover, fixed here): a run is
  stale when its download's video is gone (the worker discards jobs
  whose model row is gone, orphaning the run) or when it has sat
  `Pending` past the 1h job timeout. The queue page flags them with a
  `stale` badge and a Prune button deletes them. Pruning deletes the
  run row only, never a queued job.

### Queued import jobs (`src/jobs/`)

- `ProcessPlaylistImport` / `ProcessChannelImport` (default queue,
  tries 3, backoff 10s/1min, 1h timeout — same shape as
  `DownloadVideo`): the run is created `Pending` at dispatch so the
  queue page shows it immediately, flipped to `Running` in `handle`,
  finished by the engine. Failures record an `ImportError` and mark
  the run `Failed`; the `failed` hook is the backstop for a
  cancellation mid-import. `engine::create_pending_run` /
  `mark_running` are the shared helpers.
- `youtube_video_id` (`src/models/source_type.rs`) extracts a video
  id case-preservingly — YouTube ids are case-sensitive, and the
  first version lowercased the URL before slicing, which made every
  stale-check lookup miss (caught by the prune test).

### Maintenance commands (`src/console/maintenance.rs`)

- `import:delete-missing`: deletes `VideoFile` rows whose path is no
  longer on disk (PHP's `VideoFile::delete()` unlinks the file too;
  here the file is already gone, so only the row goes).
- `import:delete-duplicates`: per video with >1 file, a multiselect
  of files to keep (label `MP4 12.3 MiB - dir/base`), defaulting to
  the `--mime-type` / `--resolution` matches; with no options the
  default keeps everything, so a non-interactive run deletes nothing.
  Per-file confirm unless `--force`. Deletion removes the file from
  disk as well as the row, as in PHP.
- `import:metadata`: backfills `size` from the filesystem and
  width/height/duration via ffprobe for files missing them;
  `--no-ffprobe` skips the probe (long form only — `-n` is the
  console's reserved `--no-interaction` short; the first version
  used `#[arg(short, long)]` and the app refused to boot). Deviation
  from PHP: PHP only looked at files missing `size` (and, with
  ffprobe, `width`), so a file with a size but no dimensions was
  never probed — either gap qualifies here.
- `import:thumbnails`: videos with files but a missing thumbnail or
  poster get the sidecar image mapped through the prefix config,
  else the thumbnail URL from the sidecar `.info.json` — the same
  order the import engine uses. No ffmpeg generation in this phase
  (deferred, not cut). PHP's `orWhereNull` precedence quirk (the
  poster check applied to the whole query, not just videos with
  files) is not reproduced.
- `import:refresh-playlists`: every playlist through the registry,
  one run each — the generalization PHP's `youtube:update-playlists`
  TODO asked for. No source-specific code; a playlist with no source
  link is warned about and skipped. Exits 1 when any playlist fails.

### ytdlp source now uses `laravel::process::Process`

- `src/import/ytdlp.rs` spawned yt-dlp with a raw
  `tokio::process::Command`, bypassing the framework's process layer
  — so `process::fake` could never intercept fetches, and the
  refresh success path was untestable (its failure test passed
  vacuously, since a missing binary fails the same way). Both `run`
  and `version` now go through `Process`, mirroring the downloader's
  error mapping (missing binary, timeout, non-zero exit). No
  behaviour change for real fetches.

### Tests — 131 green

- New: admin 20 (guest redirects, non-admin 403, dashboard counts +
  users, inline video imports + rejection of a playlist URL, queued
  playlist/channel imports + rejection of a video URL, missing page +
  both download triggers, queue page, error/run retries incl. the
  gone-video 404, prune keeps the live run, stale flagging, and the
  two queued-job execution tests that run the jobs through the sync
  queue end to end), maintenance 8 (each command against re-imported
  data, incl. Alan's real fixture files; the refresh success test
  fakes both yt-dlp calls from `playlist-PLalanaktion-test.json`).
- Full suite: 131 tests green (was 103), `cargo fmt --check` clean,
  clippy 0 warnings, `npm run build` + `npm run types:check` green.
- Test notes: route-model binding keys off the model name — the
  retry routes needed `{import_run}` / `{import_error}`, not `{run}` /
  `{error}`; `assert_output_contains` is stdout while
  `assert_error_output_contains` is stderr (`console.line` vs
  `console.success`/`error`); a custom-env app in a test needs
  `#[laravel::test(app = ...)]`.

### Open items for Phase 4

- `Video.metadata` in watch-page props, direct-link mapping
  unverified at boot, Twitter / Floatplane live fetch, ffprobe in
  deployment (all carried over to Phase 5).
- The admin import forms accept URLs only — PHP also matched bare
  IDs (`matchId`); nobody has asked for bare IDs in the new UI.
- A channel retry defaults to videos-only (the original flags are
  not stored on the run); a playlist/channel job retry re-dispatches
  rather than resuming where the first attempt stopped.

## Phase 5 record (2026-12-03) — polish + ship; the ideal rebuild is done

All six plan items landed. Commits `e7e8f80` (props trim), `b5dac9f`
(Twitch source), and the ship commit below (scheduler, binary rename,
Docker, deploy docs). Full suite 144 tests green (was 131),
`cargo fmt --check` clean, clippy 0 warnings, `npm run build` +
`npm run types:check` + `npm run check` green, CI green on `main`.

### 1. Raw metadata trimmed from page props

`#[serde(skip_serializing)]` on the `metadata` fields of `Video`,
`Channel`, and `Playlist` — the Svelte types never declared `metadata`
(the only `metadata` in the frontend was `preload="metadata"` on the
`<video>` element, unrelated). New test
`the_show_page_props_carry_no_raw_metadata` (`tests/videos.rs`)
asserts the watch page and the index list carry no `metadata` key.
The download side is unchanged: the sidecar `.info.json` still lands
on disk and is still the metadata source.

### 2. i18n leftovers: nothing to remove

Verified, not deleted: no `LangMenu` anywhere in `resources/js` or
`src`, no `resources/lang` or any locale files, no `__()` /
translation calls — the only match was `toLocaleDateString` in
`resources/js/lib/format.ts`, which is the JS Intl API, not i18n
infrastructure. The spike's copy apparently never carried the menu
over. Decision #6 stands: English only until Laravel Rust has a
recommended i18n implementation.

### 3. Re-verifications (live, scratch SQLite DB, 2026-12-03)

All live checks ran against a scratch database
(`/tmp/mytube-p5.sqlite`), not the dev DB, with yt-dlp 2026.11.23 and
the debug binary built from the Phase 5 code.

- **Search flips.** Database engine (default): the app served the
  scratch DB (5,917 videos) and `/search?q=climate` returned TED
  results; home and `/videos` returned 200. Meilisearch 1.15.2
  (binary at `~/.local/bin/meilisearch`): `search:index` synced, then
  `search:import` indexed 5,917 `Video` rows, 1 `Playlist`, 2
  `Channel`s; with `SEARCH_ENGINE=meilisearch` the same queries
  returned the same results, including channel-scoped search
  (`/channels/<ted-uuid>/search?q=climate`, which exercises the
  filterable `channel_id`). Both engines verified live on the ideal
  schema, twice over (Phase 3 + now).
- **Thumbnails in the container.** Mechanism verified, serving not
  boot-tested: `import:thumbnails` maps sidecar images through the
  prefix config to a URL, and the app has no static/media route — the
  deployment's reverse proxy must serve the media dir (DEPLOY.md has
  the nginx example). Docker is not installed in the sandbox
  (`docker: command not found`), so no image was built or booted
  here; what was verified instead: compose YAML parses (all four
  services, volumes, `search` profile), every `COPY` source in the
  Dockerfile exists, the base-image tags exist
  (`rust:1.99-slim-trixie`, `node:24-alpine`, `debian:trixie-slim`,
  `getmeili/meilisearch:v1.15.2`), the pinned yt-dlp release URL
  resolves, and `npm run build` succeeds with no `.env` present (the
  frontend build stage has none). The first real `docker build` is
  still unrun — that is the one unverified step in the ship.
- **ffprobe.** Present in the sandbox (`/usr/bin/ffprobe`, 8.1.2).
  The engine is sidecar-first with ffprobe as fallback, and
  `import:metadata --no-ffprobe` skips it — it is never hard-required.
  The Dockerfile installs `ffmpeg` (which provides ffprobe).
- **Large playlist (1000+ videos), live.** TED's uploads playlist
  (`UUAuUUnT6oDeKwE6v1NGQxug`, `playlist_count` 5,916 — the UU id
  derived from the channel meta, not guessed):
  `import:playlist-url` imported **5,917 items in ~86s** (5,916 videos
  + the playlist), run status `done`, 0 errors. Alan's 1200-video
  library import on his server proves library scale; this proves the
  single-playlist path at 5x the required order of magnitude.
- **Metadata-only import, live.** The Twitch VOD import below landed
  the video row with **0 `VideoFile` rows** — metadata-only end to
  end, no download involved.

### 4. Other sources: Twitch implemented (first verified source wins)

Live-fetch attempts, all against public content, no credentials,
no cookies:

- **Twitter/X:** `https://x.com/NASA` → `ERROR: Unsupported URL` —
  the yt-dlp extractor does not support profile URLs, and no stable
  public tweet URL was available to try instead. Not implemented.
- **Floatplane:** channel fetch works
  (`https://www.floatplane.com/channel/linustechtips/home` returned a
  playlist object with entries) — verified working, but out of scope
  per the stop criterion: the first verified source wins.
- **Twitch: implemented.** `detect_twitch_url` in
  `src/models/source_type.rs` (mirrors PHP's Twitch `matchUrl`:
  `twitch.tv/videos/<digits>` → Video, `twitch.tv/<login>` or
  `<login>/videos` → Channel; excludes directory/search/login/signup/
  settings/videos/collections and non-twitch.tv hosts; collections
  NOT detected — no live collection was available to verify).
  `YtDlpSource` takes a `source_type` (`for_source(bin, type)`; `new`
  defaults to YouTube); the registry builds YouTube + Twitch +
  TestSource; `import:sources` lists Twitch. Twitch channel fetches
  normalize bare `twitch.tv/<login>` → `<login>/videos` (a bare URL
  returns the live stream object while live; `/videos` returns the
  videos playlist in both states). Engine fallback
  (`twitch_channel_from_json`): Twitch VOD JSON has no `channel_id`,
  so the channel is the uploader login — `uploader_id` for full VOD
  JSON, `playlist_id` for flat entries guarded by the
  `TWITCH_VIDEOS_LISTING_SUFFIX` (`" - All Videos sorted by Date"`)
  so a collection's entries never mis-key a channel. `parse_channel`
  strips the listing-title suffix (title becomes the login) and falls
  back `custom_url` to the login. `twitch_video_id` is canonical `v`
  + digits (PHP's `Str::start($id, 'v')`). Admin queue helpers
  generalized via a per-source `download_video_id` helper.
  Filesystem matching: `match_twitch_filename` (`-v<digits>` /
  `[v<digits>]`, 9–10 digits per PHP). Fixtures are real yt-dlp
  output (`tests/fixtures/twitch-vod-v2946364783.json`,
  `twitch-channel-shroud.json`, `twitch-channel-videos.jsonl`).
  Download format selector verified live for a Twitch VOD
  (1080p60 mp4 avc1.4D402A mp4a.40.2), so the existing downloader args
  work for Twitch.
- **Live through the real app (not just faked tests):**
  `import:url https://www.twitch.tv/videos/2946364783` imported the
  VOD (`twitch|v2946364783`, "100% CHAPTER 3 WILL BE FINISHED.",
  19,098s) with channel `twitch|shroud`; `import:channel-url
  https://www.twitch.tv/shroud` imported **1,631 items in ~17s**
  (1,630 VODs + channel). Twitch channels have no thumbnails in the
  `/videos` object (avatar-less channel rows in v1); Twitch channel
  `--playlists` enumeration has no Twitch equivalent and fails
  visibly as an ImportError; collections remain unverified and
  unimplemented.
- New tests: `tests/twitch.rs` (7) + 2 in
  `tests/import_metadata.rs` + Twitch filename tests +
  `import:sources` asserting Twitch.

### 5. Cleanup audit: no CLI-only gaps in the archive workflow

Submit → watch run → missing files download → browse, all in the UI:

- Submit: `/admin` forms POST `/admin/videos`, `/admin/playlists`,
  `/admin/channels`.
- Watch run: `/admin/queue` (runs + errors, retry run / retry error,
  prune stale runs).
- Missing files download: `/admin/missing` (per-video download +
  download-all) — the UI equivalent of `download:missing`.
- Browse: home / search / videos / channels / playlists / favorites.

CLI-only and deliberately so (not gaps in that workflow):
`import:filesystem` (bulk re-import, a migration/ops path, not a
daily workflow), the maintenance commands (`import:metadata`,
`import:thumbnails`, `import:delete-missing`,
`import:delete-duplicates`, `import:refresh-playlists` — the last two
are now schedulable), and `user:add` / `user:reset-password` (CLI by
decision #3).

### 6. Ship

- **Binary renamed** `mytube-fresh-tmp` → `mytube` (package name in
  `Cargo.toml`; the lib stays `app`). CI never referenced the old
  name. Commands are now `mytube serve`, `mytube queue:work`, etc.
- **Scheduler** (`src/console/mod.rs`, config in
  `src/config/mytube.rs`): two opt-in cron vars,
  `SCHEDULE_PLAYLIST_REFRESH` and `SCHEDULE_DELETE_MISSING`, both
  empty = off. When set, the scheduler runs
  `import:refresh-playlists` / `import:delete-missing` on that
  cadence. Verified with `schedule:list` (tasks shown with next-run
  times when set, "No scheduled tasks found." otherwise) and two
  tests in `tests/schedule.rs`. The scaffold `inspire` command and
  its hourly schedule entry are removed.
- **Dockerfile** (multi-stage): `node:24-alpine` builds the frontend
  assets; `rust:1.99-slim-trixie` builds the release binary; runtime
  is `debian:trixie-slim` (same Debian release as the build image so
  glibc matches) with `ffmpeg` (ffprobe) and yt-dlp pinned to
  2026.11.23, non-root `mytube` user, `HEALTHCHECK` on `/up`
  (verified 200 live). Migrations are built into the binary; the
  image carries `public/` (built assets) and `resources/views/` next
  to it, per the framework's deployment guide. `.dockerignore` keeps
  the context clean (no `.env`, no local DB/videos, no `target/`).
- **docker-compose.yml**: `app` (migrates `--force`, then serves on
  8000), `worker` (`queue:work --queue=default,download
  --concurrency=1` — one worker, one job at a time, so the download
  concurrency-1 rule holds), `scheduler` (`schedule:work`), plus
  optional `meilisearch` under the `search` profile (no published
  port on purpose). One shared volume, `mytube-data`, holds the
  SQLite DB and the videos.
- **DEPLOY.md**: quick start, first admin user, env-var table,
  private-playlist cookies (mount a yt-dlp config into the
  container's home — the app passes no `--ignore-config`, so Alan's
  global-config setup keeps working), Meilisearch profile + index
  commands, the reverse-proxy note for thumbnails/direct links,
  bare-metal deploy, upgrades.
- **`.env.example`** documents the MyTube vars (`SEARCH_ENGINE`,
  `VIDEO_FILE_PLAYBACK` + prefixes, `SCHEDULE_*`).
- **README.md** now opens with a MyTube section pointing at
  DEPLOY.md and IDEAL-NOTES.md (the rest is still the stock Laravel
  scaffold README).

### Open items after the rebuild (carried, not Phase 5 failures)

- The first real `docker build` + boot is still unrun (no Docker in
  the sandbox) — run it on a machine with Docker before calling the
  container path verified.
- Twitch collections unverified/unimplemented; Twitch channels have
  no thumbnails from the `/videos` object; Twitch channel
  `--playlists` has no equivalent.
- The admin import forms accept URLs only — PHP also matched bare IDs
  (`matchId`); nobody has asked for bare IDs in the new UI.
- A channel retry defaults to videos-only (the original flags are not
  stored on the run); a playlist/channel job retry re-dispatches
  rather than resuming where the first attempt stopped.
- Direct-link prefix mapping at boot is still unverified live (the
  mechanism is tested; the reverse-proxy half needs a real deploy).
- Twitter live fetch could not be verified (extractor rejects profile
  URLs); Floatplane live fetch works but was left out by the stop
  criterion.

## Follow-ups after Phase 5 (2026-12-03) — delete endpoints + `generate:thumbs`

Alan's order after the rebuild shipped: delete endpoints first, then
a minimal ffmpeg thumbnail generator. Both landed on `main` the same
day (commits `5ab834e` and the thumbs commit below), CI green.

### Delete endpoints

- **Routes** (all `DELETE`, `Authenticate` + `require_admin`, same
  pattern as the admin pages): `/videos/{video}` (`files` flag),
  `/channels/{channel}` (`playlist_videos` + `files`),
  `/playlists/{playlist}` (`videos` + `files`). Guests are redirected
  to `/login`; non-admins get 403. Flags ride in the query string —
  Inertia `router.delete` puts non-GET data in the request body, and
  the destroy handlers read them from the query (`parse_bool` accepts
  `1`/`true`/`on`/`yes`); an unparseable flag redirects back with an
  error. Each destroy redirects to its index with a flash message
  ("Video deleted." / "Channel deleted." / "Playlist deleted.").
- **`src/delete.rs`** holds the shared logic, mirroring PHP's model
  `delete()` methods: video deletes its files (+ the files on disk
  with the flag) and always unlinks its thumbnail/poster; channel
  deletes its playlists (with `videos=true, files` when
  `playlist_videos`) and videos (with `files`), then the playlist and
  video rows and the channel images; playlist deletes its items, or
  each item's video with the `files` flag. Per-video delete also
  removes the video from every playlist.
- **Deliberate differences from PHP:**
  - A stored thumbnail/poster/image value is only unlinked when it
    resolves to a **local** file under a media root (download dir,
    `storage/app`, configured filesystem prefixes, or the generated
    thumbs dir via the `/thumbs/` URL mapping). Remote URLs
    (e.g. `i.ytimg.com`) are never unlinked. The path is absolutized
    with lexical `.`/`..` normalization before the containment check.
  - Dependent rows (playlist items, favorites, files) are removed
    explicitly — the ideal schema has no `ON DELETE CASCADE`.
  - `ImportRun`/`ImportError` rows are left as history on delete (the
    queue page's Phase 4 pruning already flags stale `Pending` runs).
- **UI:** `resources/js/components/DeleteButton.svelte` — admin-only
  (reads the `auth.role` shared prop), a confirm step with checkboxes
  for the flags, then `router.delete` with the flags as a query
  string. Wired into `Videos/Show` (`files`), `Channels/Show`
  (`playlist_videos` + `files`), `Playlists/Show` (`videos` + `files`).
- **Tests:** `tests/delete.rs` (10 tests: rows-only and with-files
  video deletes, local-vs-remote thumbnail unlink, non-admin 403 +
  guest redirect, unknown-uuid 404, invalid flag redirect-back,
  channel full cascade and rows-only, playlist with-videos and
  rows-only). `Channel` gained the `favorite_users` BelongsToMany the
  other two models already had.

### `generate:thumbs`

- **Command:** `generate:thumbs {uuid?*}` — videos with a local file
  and a missing `thumbnail_url` or `poster_url`; with uuids, only
  those. One frame at 30% of the duration (10s when unknown), a
  480x360 thumbnail and a 1280x720 poster under
  `storage/app/thumbs/generated/{uuid}@360p.jpg` /
  `{uuid}@720p.jpg`, and the URLs set on the video. Message mirrors
  PHP: "Generated thumbnails for N videos." / "..., M failed." with a
  non-zero exit when any video failed.
- **`src/import/thumbs.rs`:** `generate()` takes the output dir and
  the ffmpeg/ffprobe binary names as parameters (the command passes
  `GENERATED_DIR`, `"ffmpeg"`, `"ffprobe"`; tests pass scratch dirs
  and bogus binary names). Each size is generated independently — a
  half-done video gets its missing size filled in, instead of PHP's
  behaviour of setting both URLs when only the 360p file existed.
  The fit is ffmpeg `scale=…:force_original_aspect_ratio=decrease,
  pad=…:black` in a single call per size (PHP's Intervention
  scale + black canvas, no new image dependency), through the
  framework process layer with the downloader's error mapping
  (`BinaryMissing` / `CommandFailed` / `TimedOut`), 120s timeout.
- **Deliberate differences from PHP:**
  - No YouTube-only restriction — ffmpeg doesn't care about the
    source, so Twitch videos with files qualify too.
  - Duration comes from the stored file/video columns first; ffprobe
    runs only when both are missing, and a missing ffprobe falls back
    to 10s (never hard-required, as in the import engine). A missing
    **ffmpeg** is fatal for the command: it reports clearly
    ("Cannot generate thumbnails: ffmpeg binary not found: ffmpeg")
    and exits 1.
  - Command only; no admin UI trigger.
- **Serving:** the app has no media route — `DEPLOY.md` now documents
  the `/thumbs/` nginx location (same volume, `thumbs/` under it).
  Delete's `local_path` maps `/thumbs/` URLs back to
  `storage/app/thumbs/`, so deleting a video with the files flag
  unlinks its generated thumbnails (covered by a test).
- **Tests:** `tests/thumbnails.rs` (7 tests). Real generation from a
  ffmpeg-made `testsrc` mp4 (JPEG magic + ffprobe-verified 480x360 /
  1280x720 + URLs set), skip when both URLs are present, skip when no
  files, uuid filtering, missing-ffmpeg `BinaryMissing`, ffprobe
  fallback to 10s with a bogus ffprobe, delete unlinking a generated
  thumbnail. Test mp4s are generated into the temp dir, never written
  into `tests/fixtures/`; the command's generated files land in the
  gitignored `storage/app/thumbs/generated/` and each test removes
  its own. (Test gotcha: the factory sets `duration` 60–3600s on both
  video and file, so the file duration must be overridden to the
  clip's length — a 30% seek past the clip's end makes ffmpeg exit 0
  with no output, which the generator reports as a failure. Also,
  `video_files.path` is unique, so two videos in one test need two
  copies of the clip.)
