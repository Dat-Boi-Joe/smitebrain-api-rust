# Contributing to smitebrain-api

Thanks for your interest. `smitebrain-api` is an unofficial async Rust client
(reqwest + tokio) for the [SmiteBrain API](https://api.smitebrain.com/docs).
The OpenAPI spec is at <https://api.smitebrain.com/v1/openapi.json>.

The crate covers every operation in the API's OpenAPI document. The upstream
API is in beta, so its responses may still change; the README's Versioning
section says how the crate handles that.

## How to contribute

- Open an [issue](https://github.com/Dat-Boi-Joe/smitebrain-api-rust/issues)
  first for anything beyond a small fix, so the approach can be agreed before
  you write code.
- Send pull requests against `main`.
- Keep each pull request focused on one change.
- Describe what changed and how it was tested.

## Checks

CI runs these on Linux and Windows, and all three must pass:

```bash
cargo fmt --all -- --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
```

One live smoke test hits the real API and is skipped by default. It needs
network access and is never required in CI:

```bash
cargo test -- --ignored
```

## Testing

- Tests go through the public client only. Do not test private helpers.
- Tests run against a local mock HTTP server
  ([wiremock](https://crates.io/crates/wiremock)) that serves recorded real API
  responses, so they need no network.
- Fixtures live under `tests/fixtures` and are named with the release ID they
  were recorded from, for example
  `manifest.r1797556484-e85ff0bde96f4bb4.json`.
  Recorded error bodies do not depend on the release, so they get a
  descriptive name instead, for example `error.invalid-parameter.json`.
- A test that serves a hand-written body, because the real response could not
  be recorded, says so in its doc comment.
- Every new endpoint needs at least one such test. Write the failing test
  first, then the code that makes it pass.

- Assert the path and query string the mock server received, including that
  options left unset are not sent.
- Every new endpoint also gets a test that a prior ETag is sent as
  `If-None-Match` and that a 304 comes back as `Revalidated::NotModified`.

`tests/manifest.rs`, `tests/god_stats.rs` and `tests/revalidation.rs` show the
pattern.

### Recording fixtures

The API needs no key, but please be polite to it. The limits are 120 requests
per minute per IP, and 30 per minute shared across the bulk endpoints. Record a
response once and commit it rather than fetching it repeatedly.

## Design rules

- Async only. There is no blocking API.
- No caching in the library, neither on disk nor in memory.
- Response types are hand-written serde types. No generated code.
- Response types ignore unknown fields and stay forward-compatible, because the
  API is in beta.
- One client method per read endpoint.
- Required parameters are method arguments. Optional ones go in a per-endpoint
  options struct (`GodStatsOptions` is the model): every field is an `Option`,
  the struct implements `Default` and has a chainable setter per field, and a
  field left unset is not sent, so the API's default applies.
- An endpoint method is a plain `fn` that returns `Request<T>` and sends
  nothing itself. It builds the query and hands it to `Client::get` (or to
  `Request::new` with its own decode function, as `god_stats` does when it
  reads extra `meta` fields). Awaiting the request gives `Response<T>`.
- Conditional requests come from `Request::if_none_match`, which works for
  every endpoint: awaiting it gives `Revalidated<T>`, either `Fresh` data or
  `NotModified`. Do not add an ETag field to an options struct, an ETag
  argument, or a second method per endpoint, and do not report a 304 as an
  error.
- Endpoints that accept a release pin take it as `release` in their options.
- Request filters with a closed set of values are enums that can express
  only values the API accepts. String enums in responses also get an
  `Unknown(String)` catch-all.
- There is one `Error` enum with three families: `Api` (a non-success
  status, described by an `ApiError` parsed from the API's
  `application/problem+json` body), `Transport` and `Decode`. Do not add a
  variant per endpoint or per status. Every error code the API documents has
  an `ErrorCode` variant; a new one is added there, with a test in
  `tests/errors.rs`. A non-success response without a problem body is still
  an `Api` error that keeps its status. Rate limiting is an `Api` error
  carrying the `Retry-After` wait, not a variant of its own.
- Public items get doc comments with an example.
- Image and media URLs are used verbatim from responses, never constructed.

## Licence

The crate is licensed under either of
[Apache License, Version 2.0](LICENSE-APACHE) or [MIT licence](LICENSE-MIT) at
your option.

Unless you explicitly state otherwise, any contribution intentionally submitted
for inclusion in the work by you, as defined in the Apache-2.0 licence, shall be
dual licensed as above, without any additional terms or conditions.

## Data and game content

Stats come from SmiteBrain and are licensed CC BY 4.0. SMITE game names, text
and art belong to Hi-Rez Studios, so do not commit game art to this repository.
