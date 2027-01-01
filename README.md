# Openmind

Studio management on one platform: scheduling for classes and instructors, client communication,
tags and tracking, analytics, financial statements, hosted video and live sessions, and social
media. A faster, more cohesive alternative to Mindbody.

The backend is Rust on Cloudflare Workers. One front end serves the web, and is to
serve the iPhone and Android apps too.

## Layout

| Path | What it is |
|---|---|
| `crates/core` | The rules: ids, money, shares, studio time, signed links, busy feeds. No network, storage or clock |
| `crates/contract` | What goes over the wire: requests, answers, problems |
| `crates/app` | Everything Openmind can do: one type for each command and query, and the one path that runs them |
| `crates/ports` | What is needed from the outside, as traits |
| `crates/platform` | The ports Cloudflare itself fulfils: database, clock, HTTP |
| `crates/adapters` | One client for every outside call; later one module for each provider |
| `crates/policy` | The rules of who may do what, and the engine that reads them. Only tests ask it so far |
| `crates/store` | The database: migrations and SQL |
| `crates/made-up` | A made-up Stripe, for the tests and for a try-out studio |
| `crates/testkit` | Fakes for the ports, and the tests each version of a port must pass |
| `crates/api` | The Cloudflare Worker and the company's Durable Object, with the one that has the copy for reports. It serves the web app, the API and `/mcp` for agents, all from the actions of `crates/app` |
| `crates/cloud` | The managed service: its rules, its database and its use of Cloudflare. Not yet run against a real account |
| `crates/control` | The Worker for operators: companies, releases, health, use and invoices. [How to run it](docs/managed-service.md) |
| `crates/front` | The Worker that passes each address to its company |
| `web` | The app in React, for clients and for staff |
| `packages/cli` | The command line tool `openmind`, for people and their assistants. [How to use it](packages/cli/README.md) |
| `packages/sdk` | Sign-in, booking and buying on a studio's own website. [How to use it](packages/sdk/README.md) |
| `generated` | Made from the list of actions by `npm run gen`: API description, agent tools, table of permissions |
| `tests/worker` | Tests inside Cloudflare's runtime, on your own machine. `journeys` follows each role through its work |
| `tests/browser` | Booking, paying, signing in, and the work of the desk, an instructor, a manager and a marketer, as a person does it, in the engines of Chrome, Safari and Firefox, on a computer and on a phone. Each screen on the way is checked for accessibility |
| `tools/complexity` | Counts the branches of every Rust function; more than 10 is refused |
| `tools/statements` | Lists every SQL statement of `crates/store`, for the check that PostgreSQL understands it too |
| `tools/gen` | Makes the files in `generated` |
| `deploy` | The installer for people who host Openmind themselves. It creates, checks, upgrades, repairs and restores an instance in their own Cloudflare account. Run in a real account with a new studio, not yet by anyone outside the project. For whoever uses it: [the guide](docs/guide/host-it-yourself.md) |
| `deploy/monitoring` | Dashboards and alerts for an installation, as files, and what receives its measurements. [How to set it up](docs/guide/monitoring.md) |
| `tools/board` | A page with the progress towards v0.1, read from the plan and the issues on GitHub. Only this computer can open it, or with `--address` also one of its networks |
| `tools/release` | Builds and signs a release: `docs/ci-and-releases.md` |
| `tools/offline-key` | Makes the offline key that opens the managed companies' root keys, and opens them: [the steps](docs/offline-key.md) |
| `tools/open-backup` | Opens a downloaded backup with the root key alone |
| `tools/gates` | The checks of our own that run before a commit |
| `tools/hooks` | Tests that bad commits are refused |
| `docs/plan.md` | **What is done, what is open, and what comes next.** Start here to go on with the work. Decisions are in `docs/decisions.md` |
| `docs/ci-and-releases.md` | How a change is checked, reviewed, merged and released |
| `docs/design` | The design and build plan. Start with its README |

## Commands

You need [rustup](https://rustup.rs) and Node 22.20 or newer (of 24, from 24.5 on) (CI uses Node 22.24.0). The Rust version is pinned in
`rust-toolchain.toml`. `npm install` also sets up the commit hooks.

```bash
npm install
cargo install worker-build@0.10.0 --locked   # compiles Rust for Cloudflare
npm run gate                   # everything a commit must pass
npm run format                 # fix the format
npm run board                  # the progress towards v0.1, at http://127.0.0.1:8788. It needs `gh`, signed in
npm run gen                    # after a change to an action: API description, web types, agent tools
node tools/gates/check-sql.ts  # does PostgreSQL understand our SQL too? It starts one itself; nothing to install
npm run test:worker            # only the tests inside Cloudflare's runtime
npm run setup:amazon           # once: a local copy of Amazon, for one of them. Without it that one is left out
npm run test:browser           # in real browsers. First: npx playwright install chromium webkit firefox
npm run test:hooks             # does the hook refuse bad commits? takes minutes
npm run check:packages         # is a package on a public list of vulnerabilities? needs `cargo install cargo-audit --version 0.23.0 --locked`
npm run build:cli              # the command line tool, as one file: packages/cli/dist/openmind.js
npm run load -- 600            # is it fast enough with 100,000 people? after worker-build --release
npm run load:import -- 100000 2000000 # and while a large studio moves in?
npm run load:rush              # and when booking opens at a large studio? about 12 minutes
npm run load:upgrade -- 0.1     # how long do the steps of an upgrade hold a large database?
cd crates/api && npx wrangler dev
```

A commit is refused for a type error, a lint, a function with more than 10 branches, a failing test,
a secret or a real person's details. Why each gate is there: `docs/design/11-quality-gates.md`. An
exception to a lint rule needs a row in `docs/lint-exceptions.md`, and a field or form that says nothing
while someone types needs one in `docs/untyped-fields.md`.

To run it yourself, `crates/api/.dev.vars` (never committed) needs two secrets. Make them with:

```bash
echo "ROOT_SECRET=$(openssl rand -base64 32 | tr '+/' '-_' | tr -d '=')" > crates/api/.dev.vars
echo "SETUP_CODE=$(openssl rand -hex 12)" >> crates/api/.dev.vars
echo "EMAIL_FROM=studio@example.com" >> crates/api/.dev.vars
```

Emails are not sent there: Wrangler writes each to a file and prints its path. News and offers need
`MARKETING_FROM` too, with `RESEND_KEY` or with `SES_KEY_ID`, `SES_SECRET_KEY` and `SES_REGION`. They would really go out, so leave them away unless you mean it.
All but the first two can also be set in the app, under Settings, Variables and secrets. What is set
there counts first: `docs/design/22-variables.md`.

How a change gets from a draft to `main`: `docs/ci-and-releases.md`.

Nothing deploys yet: `crates/api/wrangler.jsonc` has no public address on purpose.

## License

[Elastic License 2.0](LICENSE). Copyright 2026 Ryan Kuhl ([lame](https://github.com/lame)).

In plain words, and without changing the license text:

- A studio, or a franchise, may run Openmind for itself, on its own account, for free, and may change it. Its staff and clients may use it.
- Someone may set it up for a studio in that studio's own account.
- Anyone may read, copy, change and share the code, as long as this license goes with it.
- **Nobody else may offer Openmind to others as a hosted or managed service.** That includes cloud providers.

The source is public, but this is not an "open source" license in the usual sense. The license text decides;
this summary only explains it.

**Contributions:** please open an issue rather than a pull request. Code from outside cannot be merged
yet, because it needs a contributor agreement first. Never put real client details in an issue.
