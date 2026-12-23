# Changelog

All notable changes to this crate are listed here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the crate follows
[Semantic Versioning](https://semver.org).

## [1.0.1] - 2026-12-22

### Fixed

- `Client::manifest` no longer fails while a window's stats are pending, as
  after a new patch. The API sends that window's samples as `null`; it is now
  left out of `Scopes::samples`.
- A response body that breaks off is now an `Error::Transport` and is retried
  when a `RetryPolicy` is set, as the documentation already said. It was an
  `Error::Decode`, or for media a transport error, and was never retried.

## [1.0.0] - 2026-12-18

First release on crates.io. Covers every operation in the SmiteBrain API's
OpenAPI document (version 1.0.0-beta).

### Added

- The god and item catalogues, single god and item profiles, the patch list
  and the rank ladder.
- God, item, aspect, matchup and counter-pick stats, god stats by rank band,
  and rank and patch trends.
- Recent builds, in bulk and per god.
- Search and the name index.
- The manifest, the API home and the API catalogue.
- Problem reports (`Client::feedback`), never retried automatically.
- Media download by URL.
- Release pinning, ETag revalidation (`if_none_match`) and the response's
  cache lifetime and `RateLimit-Policy` on every result.
- Typed errors covering every documented API error code, with `Retry-After`.
- Opt-in automatic retry (`RetryPolicy`).
- A custom `reqwest::Client` and a `User-Agent` suffix for the caller's
  application.

[1.0.1]: https://github.com/Dat-Boi-Joe/smitebrain-api-rust/releases/tag/v1.0.1
[1.0.0]: https://github.com/Dat-Boi-Joe/smitebrain-api-rust/releases/tag/v1.0.0
