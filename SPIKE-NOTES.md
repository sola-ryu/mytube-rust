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
  Scout `database` driver. Meilisearch flip: see "Meilisearch" below.
- Embeds: `EMBED_MISSING=false` by default, as in PHP; embed HTML is only
  rendered when the video has no local files.
- `format_time` / `format_description` (PHP helpers) are re-implemented in
  Rust (`format_time` as a MiniJinja filter, `format_description` as a
  handler-side helper producing trusted HTML).
- Language menu: English only (`lang/en.json` copied); `?lang=` is
  accepted but ignored. The PHP app ships more locales.
- Favorite toggle: the Vue component mounts, but the `/favorites/toggle*`
  POST endpoints are Phase 2 (writes) and do not exist yet.
- Admin-only actions (import, refresh, delete) are not in Phase 1 scope;
  their Vue components are not mounted.

## Meilisearch

TODO: record result of the flip test here.

## Verification log

TODO: exact commands + results (`cargo fmt --check`, `cargo clippy`,
`cargo test`, `laravel dev` home-page check).

## What was easier / harder than PHP

TODO.

## Phase 1 go/no-go verdict

TODO (per the plan's success/stop criteria).
