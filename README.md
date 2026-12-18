# smitebrain-api

An unofficial async Rust client for the [SmiteBrain API](https://api.smitebrain.com/docs),
which serves a read-only SMITE 2 catalogue and ranked Conquest stats. No API key is needed.

> Early development: only the manifest and god catalogue endpoints are implemented so far.

## Usage

Until the crate is published, depend on it from git:

```toml
[dependencies]
smitebrain-api = { git = "https://github.com/Dat-Boi-Joe/smitebrain-api-rust" }
```

```rust
#[tokio::main]
async fn main() -> Result<(), smitebrain_api::Error> {
    let client = smitebrain_api::Client::new();
    let manifest = client.manifest().await?;
    println!("release {} on patch {}", manifest.release, manifest.data.current_patch);

    let gods = client.gods().await?;
    for god in &gods.data {
        println!("{} {} {:?}", god.id, god.name, god.icon);
    }
    Ok(())
}
```

Every call returns a `Response` holding the typed `data`, the `release` ID it
was computed from, and the `etag` and `cache_lifetime` the API sent, so you can
cache it yourself. The crate caches nothing.

The client is async only and needs a Tokio runtime.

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
