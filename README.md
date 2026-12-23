# smitebrain-api

An unofficial async Rust client for the [SmiteBrain API](https://api.smitebrain.com/docs),
which serves a read-only SMITE 2 catalogue and ranked Conquest stats. No API key is needed.

Every operation in the API's OpenAPI document is implemented: the API home and catalogue, the manifest, the god and item catalogues, god, item, aspect, matchup and counter-pick stats, rank and patch trends, recent builds, the patch list and rank ladder, search and the name index, problem reports (feedback) and media download. The upstream API is still in
beta; see [Versioning](#versioning) for what that means for upgrades.

## Usage

```toml
[dependencies]
smitebrain-api = "1"
```

```rust
use smitebrain_api::{GodStatsOptions, GodStatsSort, GodsOptions, Rank, Role};

#[tokio::main]
async fn main() -> Result<(), smitebrain_api::Error> {
    let client = smitebrain_api::Client::new();
    let manifest = client.manifest().await?;
    println!("release {} on patch {}", manifest.release, manifest.data.current_patch);

    let gods = client.gods(GodsOptions::default()).await?;
    for god in &gods.data {
        println!("{} {} {:?}", god.id, god.name, god.icon);
    }

    // A jungle tier list at Master and above.
    let options = GodStatsOptions::new()
        .role(Role::Jungle)
        .sort(GodStatsSort::WinRateLowerBound)
        .min_games(50);
    let stats = client.god_stats(Rank::Master, options).await?;
    for god in &stats.data.gods {
        println!("{} {:?} over {} games", god.god, god.win_rate_lower_bound, god.games);
    }
    Ok(())
}
```

Each endpoint takes an options struct whose fields are all optional. Pass
`Default::default()` for the API's defaults, or set only what you need. Rank,
role, window and sort are enums.

To read several endpoints from one consistent data set, pin each request to
the release the manifest names, for example
`GodsOptions::new().release(manifest.release.clone())`. A pin stops working
when the API moves to a newer release; the request then fails with the
`ErrorCode::ReleaseExpired` API error (HTTP status 410) and you read the
manifest again.

Every call returns a `Response` holding the typed `data`, the `release` ID it
was computed from, and the `etag`, `cache_lifetime` and `rate_limit_policy`
(the `RateLimit-Policy` header, such as `120;w=60`, verbatim) the API sent, so
you can cache it yourself. The crate caches nothing and does not throttle
itself by the policy. The API catalogue (`api_catalog`) and feedback receipts
have no release, so they return their own result types with the same
metadata.

To check whether data you kept is still current, add `if_none_match` with its
`etag` before awaiting any call. The result is then either fresh data or a
not-modified outcome, which is a normal return value and not an error:

```rust
use smitebrain_api::{Client, GodsOptions, Revalidated};

async fn refresh(client: &Client, saved_etag: &str) -> Result<(), smitebrain_api::Error> {
    match client.gods(GodsOptions::default()).if_none_match(saved_etag).await? {
        Revalidated::Fresh(gods) => {
            println!("{} gods, new etag {:?}", gods.data.len(), gods.etag);
        }
        Revalidated::NotModified(unchanged) => {
            println!("unchanged, fresh for {:?}", unchanged.cache_lifetime);
        }
    }
    Ok(())
}
```

The client is async only and needs a Tokio runtime.

### Errors

Every call fails with one `Error` enum that has three families, so "the
network is down" can be told from "the API said no":

- `Error::Api` holds an `ApiError`: the API answered with a non-success
  status. Its `code` is an `ErrorCode` enum covering every code the API
  documents, with `Unknown` for any other, and it carries the API's `title`,
  `status`, `detail`, `retryable` flag, `invalid_params` and `suggestions`.
- `Error::Transport`: the request could not be sent or the response could not
  be read.
- `Error::Decode`: a success response was not the JSON the crate expects.

Rate limiting is an API error: a 429 has the code `ErrorCode::RateLimited` and
`retry_after` holds the wait the API asked for in its `Retry-After` header.
The crate does not retry unless you [switch retry on](#automatic-retry).

```rust
use smitebrain_api::{Client, Error, ErrorCode, GodStatsOptions, Rank};

async fn tier_list(client: &Client) {
    match client.god_stats(Rank::Master, GodStatsOptions::default()).await {
        Ok(stats) => println!("{} rows", stats.data.gods.len()),
        Err(Error::Api(problem)) => match &problem.code {
            ErrorCode::RateLimited => println!("wait {:?}", problem.retry_after),
            ErrorCode::StatsPending => println!("not published yet: {}", problem.detail),
            _ => println!("the API said no: {problem}"),
        },
        Err(Error::Transport(source)) => println!("could not reach the API: {source}"),
        Err(other) => println!("{other}"),
    }
}
```

### Reporting a problem

`Client::feedback` sends a problem report to the API operators. The summary and
category are required; the report is checked against the API's length limits
before anything is sent (`Error::InvalidFeedback`). Leave credentials and
personal information out of it.

```rust
use smitebrain_api::{Client, FeedbackCategory, FeedbackReport};

async fn report(client: &Client) -> Result<(), smitebrain_api::Error> {
    let report = FeedbackReport::new(FeedbackCategory::WrongData, "Win rate looks too high")
        .route("/v1/stats/gods");
    let receipt = client.feedback(report).await?;
    assert!(receipt.accepted);
    Ok(())
}
```

### Automatic retry

Retry is off by default: every failure goes straight to your code. To have
the client send a failed request again, give the builder a `RetryPolicy` with
the most attempts one request may take:

```rust
use std::time::Duration;

use smitebrain_api::{Client, RetryPolicy};

// At most three attempts, never waiting more than ten seconds at a time.
let policy = RetryPolicy::new(3).max_wait(Duration::from_secs(10));
let client = Client::builder().retry(policy).build();
```

- Retried: rate limiting (429), any error the API flags `retryable`, a 502,
  503 or 504 that came without the API's error body, and a request that got
  no complete answer (the connection failed or was dropped, or it timed out).
- Never retried: errors the API does not flag `retryable`, such as not found,
  an invalid parameter or an expired release pin, and responses that cannot
  be decoded.
- Before a retry the client waits for the response's `Retry-After`. Without
  that header it backs off: 500 ms, then doubling (`RetryPolicy::backoff`).
- No single wait exceeds `RetryPolicy::max_wait`, 60 seconds by default. If
  the API asks for longer, the error is returned instead of waited for.
- When the attempts run out you get the last error, unchanged.

Conditional requests, API catalogue requests and media downloads are retried
the same way. A feedback report is never retried, even with a policy set, so a
report cannot be filed twice.

The API allows 120 requests per minute per IP, and 30 per minute shared
across the bulk endpoints (`/v1/gods`, `/v1/items`, `/v1/stats/god-details`
and `/v1/recent-builds`). Retries count toward those limits like any other
request.

### Identifying your application

Every request carries a `User-Agent` naming this crate, its version and its
repository, for example
`smitebrain-api/1.0.1 (+https://github.com/Dat-Boi-Joe/smitebrain-api-rust)`,
so the API operators can tell who is calling. Append your own application's
name so it can be told apart from other users of the crate:

```rust
let client = smitebrain_api::Client::builder()
    .user_agent_suffix("my-tier-list/1.2")
    .build();
```

### Using your own reqwest client

To control proxies, timeouts or TLS, build a `reqwest::Client` and hand it
over. The crate still sets its own `User-Agent` on every request, replacing
one configured on your client.

```rust
let http = reqwest::Client::builder()
    .timeout(std::time::Duration::from_secs(10))
    .build()?;
let client = smitebrain_api::Client::builder().http_client(http).build();
```

## Tests

```bash
cargo test
```

Tests run the public client against a local mock server that serves recorded
API responses, so they need no network. One live smoke test is skipped by default:

```bash
cargo test -- --ignored
```

## Data licence and attribution

Stats come from SmiteBrain and are licensed CC BY 4.0. If you show them, credit
"Stats by smitebrain" with a link to <https://smitebrain.com>.

This project is not affiliated with or endorsed by SmiteBrain or Hi-Rez Studios.
SMITE game names, text and art belong to Hi-Rez Studios.

## Versioning

The crate follows [Semantic Versioning](https://semver.org). Within 1.x, an
upgrade never breaks code that compiled against an earlier 1.x release.

The SmiteBrain API is still in beta, so its responses may change. The crate is
built to absorb most of that without a breaking release: response types ignore
fields they do not know, enums that the API may extend keep an `Unknown`
variant, and public structs and enums are `#[non_exhaustive]`, so new fields
and variants arrive in minor releases. If the API removes or renames
something the crate exposes, the fix is a new major version.

Changes are listed in [CHANGELOG.md](CHANGELOG.md).

## Releasing

For maintainers. Pushing a tag such as `v1.0.0` runs the release workflow: it
checks that the tag matches the version in `Cargo.toml`, runs every CI check
and a packaging dry run, then publishes to crates.io and creates a GitHub
release with the matching section of the changelog as its notes. Nothing is
published if any step fails.

1. Bump `version` in `Cargo.toml`, run `cargo build` to update `Cargo.lock`,
   and add a section for the version to `CHANGELOG.md`.
2. Merge that to `main`.
3. Tag the merge commit and push the tag:

   ```bash
   git tag -a v1.0.0 -m "v1.0.0"
   git push origin v1.0.0
   ```

The workflow publishes with crates.io
[Trusted Publishing](https://crates.io/docs/trusted-publishing): crates.io
trusts this repository's `release.yml` running in the `crates-io` environment,
and hands it a short-lived token for each release. No crates.io token is stored
in the repository. A published version cannot be deleted from crates.io, only
yanked, so tag only when the release is ready.

## Contributing

Contributions are welcome. See [CONTRIBUTING.md](CONTRIBUTING.md) for the
checks, testing approach and design rules.

## Licence

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or
[MIT licence](LICENSE-MIT) at your option.
