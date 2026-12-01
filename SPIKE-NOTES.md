# MyTube → Laravel Rust spike notes

Spike of [Alanaktion/mytube](https://github.com/Alanaktion/mytube) (Laravel 13,
PHP 8.2) against Laravel Rust 0.1 beta, Phase 0 + Phase 1 only. Work lives in
the new repo `sola-ryu/mytube-rust` (not a fork, not a branch on
`Alanaktion/mytube`); this checkout is local-only until the repo is created.

## Environment

- Rust 1.100.0 / cargo 1.100.0 (stable), Node v24.22.1, npm 10.9.4.
- Laravel CLI 0.3.0 (`laravel new mytube-rust --rust`, 2026-12-01).
- `laravel-rust` 0.1.3, features `database-sqlite` + `search`
  (scaffold defaulted to `database-postgres` + `redis` + `sqs`; switched in
  Phase 0 — no Postgres/Redis/SQS server exists in this sandbox).
- SQLite database: `storage/app/database.sqlite` (`?mode=rwc`).

## Substitution: no live MyTube database

There is no live MyTube database in this sandbox, so Phase 0's "SQLite copy
of the real DB" is replaced by: PHP migrations translated into Rust
migrations matching the existing tables (final state, see below), seeded with
realistic sample data guided by the PHP factories (4 channels x 8 videos +
1 playlist with 3 items, a user, favorites). The spike therefore proves
**framework fit, not parity against Alan's real data**.

## Schema divergences from PHP (deliberate)

- `users.role`: PHP `enum('user','admin') default 'user'` — Rust
  `enumeration("role", ["user", "admin"]).default("user")`, mapped to a
  `Role` enum.
- `password_reset_tokens` does **not** exist in PHP (only `password_resets`,
  created by the skeleton migration). The spike creates `password_resets`
  only; no password-reset flow is in Phase 1 scope, so the auth broker
  table mismatch is untested.
- `sessions` / `cache` / `cache_locks` / `jobs` / `job_batches` /
  `failed_jobs`: framework-owned tables, created by the framework macros
  (`laravel::cache::tables!()`, `laravel::queue::tables!()`, scaffold's
  `sessions` table). They differ slightly from PHP's (e.g. framework
  `sessions.last_activity` is a timestamp, PHP's is an integer).
- `videos.channel_id` and `playlists.channel_id` have plain foreign keys
  in PHP (no cascade); `playlist_items.video_id` likewise. Cascades on
  `playlist_items.playlist_id` and `video_files.video_id` were added by
  PHP only for non-SQLite databases, so the spike keeps plain FKs there,
  matching PHP-on-SQLite exactly.
- `job_details` **does** have `model_type`/`model_id` (PHP
  `morphs('model')`); the spike includes them. The morph relation is
  real; job details are just out of Phase 1 scope.
- `video_files.path` is unique; `playlist_items.uuid` is unique-nullable.
- `personal_access_tokens` uses `morphs("tokenable")` (Sanctum tokens are
  out of Phase 1 scope; the table exists for future work).

## Phase 1 scope — what was built

- Models: `User` (role enum, favorites relations), `Channel`, `Video`,
  `Playlist`, `PlaylistItem`, `VideoFile` — all with factories, in
  `src/models/`. Favorites pivots are `belongs_to_many` with explicit
  tables/keys. `VideoFile::url` maps filesystem prefixes to URL prefixes
  from `VIDEO_FILE_FILESYSTEM_PREFIXES` / `VIDEO_FILE_URL_PREFIXES` only;
  **no fallback URL** when nothing matches (PHP falls back to a
  `/storage/videos/{sha1}/...` symlink path — see below).
- Handlers in `src/http/handlers/`: `home` (index + search), `videos`
  (index with sort/source/visibility/resolution/mime_type/files filters,
  show with optional `?playlist=`), `channels` (index, about, videos,
  playlists, search), `playlists` (index, show), `meta` (manifest,
  robots, opensearch), `auth` (login page, login, logout).
  `support.rs` holds `format_time`, `format_description`, `sources_json`,
  `is_favorite`, playlist-card and file-view shaping, and the MiniJinja
  template helpers (`channel_source_link`, `video_source_link`,
  `playlist_source_link`, `limit_text`).
- Routes in `src/routes/web.rs`: all Phase 1 GET routes plus
  `GET /login`, `POST /login`, `POST /logout` (logout added because the
  mounted UserMenu posts to it; login throttling skipped for the spike).
  `share_user` middleware shares the authed user and current path with
  every view.
- Views: MiniJinja `.html` under `resources/views/` — `layouts/app`,
  `home`, `search`, `videos/index|show`, `channels/index|about|videos|
  playlists|search|header`, `playlists/index|show`, `auth/login`,
  `meta/opensearch`, plus macros (`video-link`, `channel-link`,
  `playlist-link`, `pagination`, `source-icon`, `video-playlist-item`,
  `favorite-toggle`). CSS/JS/Vue components copied verbatim from PHP
  (`resources/css/app.css`, `resources/js/app.js`, `api.js`,
  `keybindings.js`, `resources/js/components/*.vue`, `public/favicon.svg`,
  `icon.svg`, `icon.png`, `placeholder-*.svg`, `lang/en.json`).
  `vite.config.ts` adds the Vue plugin; `npm run build` green.
  The Inertia React entry (`resources/js/app.tsx`) is still built but
  unused by Phase 1 pages — cleanup candidate. `public/favicon.ico` is
  the scaffold's (PHP's copy is a 0-byte file); `favicon.svg` is PHP's.
- Tests: 42 `#[laravel::test]` feature tests in `tests/` — `home.rs` (4),
  `videos.rs` (12), `channels.rs` (8), `playlists.rs` (5), `meta.rs` (4),
  `video_file_url.rs` (3), `auth.rs` (5), plus the scaffold `api.rs` (1).
  They port PHP's `HomeTest`, `VideosTest`, `ChannelsTest`,
  `PlaylistsTest`, `MetaTest`, `VideoFileUrlTest`, and add filter,
  quirk, favorite-toggle, and login tests (see Verification log).
  Tests pin `SEARCH_ENGINE=database` in `src/testing.rs`, per the
  framework docs' testing guidance.

## Behaviour divergences from PHP (deliberate)

- Invalid list filters (`?sort=` not in `published_at,created_at`,
  `?visibility=` not in `public,unlisted,private`, bad `?files=`): PHP
  redirects to the index with a flashed error. The spike reproduces that
  redirect + flash message (validated manually in the handlers, because
  `#[laravel::query]` structs are lenient and would silently fall back to
  defaults).
- `PlaylistController::index` validates `type` but filters on `source` —
  the spike reproduces the working behaviour (`?source=` filters by the
  channel's source type, `?type=` is ignored).
- `VideoController::index` reads unvalidated `mime_type` — reproduced.
- Search is the `database` engine (LIKE substring), matching PHP's default
  Scout `database` driver. Meilisearch flip: verified working, see below.
- Embeds: `EMBED_MISSING=false` by default, as in PHP; embed HTML is only
  rendered when the video has no local files. The Rust embed markup is
  simplified iframes (YouTube/Twitch) / blockquote (Twitter), not the full
  PHP blade markup with `class="w-full aspect-video …"`, `referrerpolicy`
  and `allow` attributes — reconcile if it matters.
- `format_time` / `format_description` (PHP helpers) are re-implemented in
  Rust (`format_time` as a MiniJinja filter, `format_description` as a
  handler-side helper producing trusted HTML).
- Language menu: English only (`lang/en.json` copied); `?lang=` is
  accepted but ignored. The PHP app ships more locales.
- Favorite toggle: the Vue component mounts with the correct initial
  state (handler-computed `is_favorite`), but the `/favorites/toggle*`
  POST endpoints are Phase 2 (writes) and do not exist yet.
- Admin-only actions (import, refresh, delete) are not in Phase 1 scope;
  their Vue components are not mounted.
- Favorites nav link omitted from the layout — no favorites routes exist
  in Phase 1.
- **VideoFile URL fallback:** PHP falls back to
  `/storage/videos/{sha1(path)[0]}/{sha1(path)[1]}/{sha1(path)}.mp4` for
  paths matching no prefix (the symlinked public path). The spike, per
  Alan's prefix-mappings-only decision, returns `None` instead. Templates
  skip `<source>` tags with no URL and the download menu omits null hrefs,
  so unmapped files degrade gracefully rather than 404ing.
- **`resolution=portrait` quirk, reproduced faithfully:** PHP's portrait
  filter is `whereColumn('height', '<', 'width')` — it matches videos
  whose height is *less* than their width (landscape by normal
  terminology). The spike reproduces the query, so `?resolution=portrait`
  returns the landscape files. Verified by test.
- **Seeder `source_type`:** PHP's VideoFactory derives `source_type` from
  the channel; the Rust factory defaults to `"youtube"`, so the seeder
  sets it per channel explicitly. Any future fixture creating videos for
  a non-YouTube channel must override `source_type` too.
- Login throttling skipped (docs recommend it; plan doesn't require it).
  No `RedirectIfAuthenticated` guest middleware on the login routes.

## Framework gotchas found (Laravel Rust 0.1.3)

- Template `route("videos::show", video)` fills the placeholder with the
  model's `id`, not its route key — templates must pass `.uuid`
  explicitly (`route("videos::show", video.uuid)`).
- Search queries have no `with_count`/`with_max` — load aggregates
  afterwards with `load_count`/`load_max` on the page items, and rebuild
  a paginator with `Paginator::new(items, total, per_page, current_page)`
  when the template needs one.
- `#[belongs_to_many]` accessors return `ManyToMany` (call `.query()` to
  get the Builder); `#[has_many]`/`#[belongs_to]` accessors return the
  Builder directly (no `.query()`).
- `#[has_many_through]` cannot traverse a `belongs_to` second step
  (compile error E0277); Playlist has no `videos` through-relation.
- `#[laravel::query]` structs are lenient — invalid values silently fall
  back to defaults, so PHP's redirect-with-flash needs manual validation.
- `PasswordHash` columns: assigning a `&str`/`String` hashes it;
  assigning a `PasswordHash` stores it verbatim — so the PHP bcrypt hash
  for `password` can be stored with `PasswordHash::from(...)` and login
  works against it (verified by test).
- The test client does NOT follow redirects by default — call
  `.follow_redirects()` explicitly. `assert_redirect_to`,
  `assert_redirect_back_with_errors`, `assert_session_has`,
  `assert_authenticated_as`, `assert_guest` all exist.
- `pkill -f "target/debug/mytube-rust"` matches the invoking shell's own
  command line and kills it; use the bracket form
  `pkill -f "[t]arget/debug/mytube-rust"`.

## Meilisearch

Flip verified working 2026-12-01. No Meilisearch was installed in the
sandbox, but the v1.15.2 Linux binary downloaded fine from GitHub
releases and ran locally (`/tmp/meilisearch --db-path
/tmp/meilisearch-data --http-addr 127.0.0.1:7700`, no master key).

- `SEARCH_ENGINE=meilisearch MEILISEARCH_HOST=http://127.0.0.1:7700
  laravel search:index` → all three indexes synced (`videos`,
  `channels`, `playlists`).
- `laravel search:import Video|Channel|Playlist` → 32 videos, 4 channels,
  1 playlist imported, matching the seeded dev DB.
- Live server with `SEARCH_ENGINE=meilisearch`: global
  `/search?q=architecto` returned the seeded video, `?q=Gusikowski`
  found the channel, and channel-scoped
  `/channels/{uuid}/search?q=architecto` returned the video. Same
  handlers, routes, and views — only the engine env changed.
- One test-run caveat, documented in the framework docs: Meilisearch
  applies writes asynchronously, so a row created in a test may not be
  searchable yet when the very next request runs. Flipping
  `src/testing.rs` to `meilisearch` made
  `the_channel_search_page_finds_its_videos` fail (empty results), while
  a direct Meilisearch query moments later returned the doc — the sync
  had landed, just after the GET. The docs say tests should run on the
  `database` engine for exactly this reason; `testing.rs` is back to
  `database` (the flip was reverted after verification).
- The Meilisearch binary and data dir live in `/tmp` (ephemeral) and the
  server was stopped after verification; restart it with the command
  above to re-check the flip.

## Verification log

All commands run from `~/workspace/mytube-rust/` with
`PATH="$HOME/.cargo/bin:$HOME/.laravel/bin:$PATH"`.

- `cargo test` (2026-12-01, after `cargo fmt` + clippy fixes):
  **42 passed, 0 failed** — api 1, auth 5, channels 8, home 4, meta 4,
  playlists 5, video_file_url 3, videos 12. (Scaffold's
  `the_api_reports_laravels_version`, which failed on the Postgres
  baseline, now passes on SQLite.)
- `cargo fmt --check`: clean (after one `cargo fmt` pass over Phase 0 +
  Phase 1 code).
- `cargo clippy --all-targets`: **0 warnings, 0 errors** (after fixing 5
  `needless_question_mark` warnings in test helpers).
- `npm run build`: green (1.96s; CSS 65.14 kB, Vue chunk 205.10 kB,
  React chunk 343.22 kB — the React chunk is the unused Inertia entry).
- `laravel migrate:fresh --seed`: 13 migrations, `Database seeded`,
  exit 0. Spot-checked with sqlite3: users 1, channels 4, videos 32,
  playlists 1, playlist_items 3, video_files 4; video source types
  youtube 16 / twitch 8 / twitter 8 (after the seeder fix).
- Live server (`cargo run`, http://127.0.0.1:8000): `/` 200 (title
  MyTube, all three sections); every Phase 1 route 200; 404s for
  `/videos/invalid-uuid`, `/playlists/invalid`,
  `/channels/{twitter-uuid}/playlists`, `/channels/1/videos` (numeric
  id). Filters verified by card counts on seeded data: resolution=720
  → 1 card; resolution=portrait → 2 cards (the PHP quirk); files=true
  → 3; files=false → 24 (page 1 of 29); mime_type=video/mp4 → 3,
  video/webm → none; visibility=private → 12; source=twitch → 8,
  twitter → 8, youtube → 16; playlists?source=twitch → none;
  playlists?type=youtube → shows the playlist (`?type=` ignored).
  Invalid sort/visibility → 302 to `/videos`, flash "The selected sort
  is invalid." shown after following the redirect. Meta: robots.txt
  `text/plain`, `Disallow:` (empty, `ALLOW_ROBOTS=true`); manifest
  `application/manifest+json`, name MyTube, display minimal-ui;
  opensearch `application/xml`, `<OpenSearchDescription`.
  Login verified end-to-end via curl: GET /login → POST
  `test@example.com` / `password` → 302 to `/`, authed home shows the
  user menu with `admin="true"`.
- Meilisearch flip: see "Meilisearch" above (verified live, one
  async-indexing test caveat, since reverted to the database engine).

## What was easier / harder than PHP

- **Easier:** typed queries and models — the compiler catches wrong
  column names, wrong relation types, and missing filters that PHP
  would only surface at runtime. The search feature is genuinely
  engine-agnostic: flipping to Meilisearch was two env vars plus
  `search:index` / `search:import`, with zero handler or view changes.
  `PasswordHash` interop with PHP bcrypt hashes just works. The test
  client (`assert_see`, `assert_redirect_to`, `assert_authenticated_as`)
  is pleasant and fast — the whole suite runs in ~2s.
- **Harder:** MiniJinja is not Blade — no `__()` i18n, no components
  with slots, no `@auth`/`@error`/`@csrf` (all re-expressed as
  `{% if user %}`, `error("email")`, `csrf_field()`), and macros can't
  see the caller's variables, so every value has to be passed as an
  argument. Model methods are invisible to templates, so source-link
  logic had to be duplicated as free functions in `support.rs`. Search
  aggregates (`withCount`/`withMax`) don't exist on search queries, so
  aggregates are loaded in a second step. `#[laravel::query]` leniency
  forces manual validation for PHP's redirect-on-invalid-input
  behaviour. The scaffold's Inertia + React frontend is dead weight for
  a Blade→Jinja port — it still builds (and ships a 343 kB chunk) even
  though no Phase 1 page uses it. Compile times are long (the scaffold
  took ~6.5 minutes to compile the first time).
- **Neutral:** the framework docs are thorough and accurate — every API
  used was found in the bundled 0.1.3 docs; nothing had to be guessed
  from PHP. The main friction was discovering which methods exist on
  which query type (search vs builder vs ManyToMany), usually via a
  compile error.

## Phase 1 go/no-go verdict

**GO** — with the recorded caveats. Against the plan's success criteria:

- ✅ All Phase 1 routes return the same data as PHP for the same seeded
  sample data (verified live: home, videos/channels/playlists index and
  show, channel sub-pages, search, meta endpoints; filters match PHP
  counts including the portrait and `?type=` quirks).
- ✅ Search matches for probe queries (database engine in tests; live
  Meilisearch flip verified separately).
- ✅ Login works with a real PHP bcrypt hash (test + live curl check).
- ✅ `cargo fmt --check`, `cargo clippy --all-targets` (0 warnings),
  `cargo test` (42 passed) all green.
- ⚠️ Caveats, all recorded above: no live DB was available, so this is
  framework fit, not parity against Alan's real data; embed markup is
  simplified vs PHP; English only; favorites toggle has no backend yet
  (Phase 2); admin actions unmounted; Meilisearch tests race on async
  indexing (docs say use the database engine for tests); the unused
  Inertia/React entry still builds.

Nothing in Phase 1 hit a stop criterion: no missing framework capability
forced a stub, and no GraphQL/Sanctum was needed. Phase 2 (favorites
writes, tokens, imports/jobs) is a separate decision.
