# smitebrain-api

An unofficial async Rust client for the [SmiteBrain API](https://api.smitebrain.com/docs),
which serves a read-only SMITE 2 catalogue and ranked Conquest stats. No API key is needed.

> Early development: only the manifest, god catalogue and god stats list endpoints are implemented so far.

## Usage

Until the crate is published, depend on it from git:

```toml
[dependencies]
smitebrain-api = { git = "https://github.com/Dat-Boi-Joe/smitebrain-api-rust" }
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
when the API moves to a newer release; the request then fails with HTTP status
410 and you read the manifest again.

Every call returns a `Response` holding the typed `data`, the `release` ID it
was computed from, and the `etag` and `cache_lifetime` the API sent, so you can
cache it yourself. The crate caches nothing.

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

### Identifying your application

Every request carries a `User-Agent` naming this crate, its version and its
repository, for example
`smitebrain-api/0.1.0 (+https://github.com/Dat-Boi-Joe/smitebrain-api-rust)`,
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

## Contributing

Contributions are welcome. See [CONTRIBUTING.md](CONTRIBUTING.md) for the
checks, testing approach and design rules.

## Licence

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or
[MIT licence](LICENSE-MIT) at your option.
