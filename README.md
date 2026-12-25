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
| `tools/complexity` | Counts the branches of every Rust function; more than 10 is refused |
| `docs/design` | The design and build plan. Start with its README |
| `docs/reuse-map.md` | What comes over from the Mat & Maternity code, in what order, and what stays behind |

## Commands

You need [rustup](https://rustup.rs) and Node. The Rust version is pinned in `rust-toolchain.toml`.

```bash
cargo test                                       # the rules
cargo clippy --workspace --all-targets -- -D warnings
cargo run -q -p openmind-complexity -- 10 crates tools   # no function over the cap
cd crates/api && npx wrangler@4 dev              # the Worker, on your machine
```

Nothing deploys yet: `crates/api/wrangler.jsonc` has no public address on purpose.

## License

[Elastic License 2.0](LICENSE). Copyright 2026 Ryan Kuhl ([lame](https://github.com/lame)).

In plain words, and without changing the license text:

- A studio, or a franchise, may run Openmind for itself, on its own account, for free, and may change it. Its staff and clients may use it.
- Someone may set it up for a studio in that studio's own account.
- **Nobody else may offer Openmind to others as a hosted or managed service.** That includes cloud providers.

The source can be read by everyone who gets it, but this is not an "open source" license in the usual sense.
