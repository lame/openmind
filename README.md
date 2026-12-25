# Openmind

Studio management on one platform: scheduling for classes and instructors, client communication,
tags and tracking, analytics, financial statements, hosted video and live sessions, and social
media. A faster, more cohesive alternative to Mindbody.

The backend is Rust on Cloudflare Workers. One front end is to serve the web and the iPhone and
Android apps; it is not started yet.

## Layout

| Path | What it is |
|---|---|
| `crates/core` | The rules: money, days and time zones, signed links, busy feeds. No network, storage or clock |
| `crates/api` | The Cloudflare Worker. Today it answers only `/api/health` |
| `docs/reuse-map.md` | What comes over from the Mat & Maternity code, in what order, and what stays behind |

## Commands

You need [rustup](https://rustup.rs) and Node. The Rust version is pinned in `rust-toolchain.toml`.

```bash
cargo test                                       # the rules
cargo clippy --all-targets -- -D warnings
cd crates/api && npx wrangler@4 dev              # the Worker, on your machine
```

Nothing deploys yet: `crates/api/wrangler.jsonc` has no public address on purpose.
