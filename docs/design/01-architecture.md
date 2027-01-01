# 1. Architecture

## The shape in one page

**One company, one instance.** An instance is one Cloudflare Worker, one database and one file bucket. It serves one studio or a franchise of studios. Another company gets another instance, with its own database, bucket, secrets and address. No table has a "tenant" column, because no instance ever holds two companies.

**One release, two ways to host.** A company runs the release in its own Cloudflare account, or we run the same release in ours. The code does not know which. The only differences are which adapters are plugged in at start-up (section 9).

```
 Browser   iPhone, Android   Studio's own site   Agents (MCP)   Other software   Webhooks in
     \            |                 |                 |               |             |
      +-----------+-------- HTTPS, one API: /api/v1 and /mcp ---------+-------------+
                                 |
  ┌──────────────────────── instance Worker (Rust, wasm) ─────────────────────────┐
  │ edge: static app files, security headers, size and rate limits, file streams  │
  │                                 |                                             │
  │        CompanyStore: one Durable Object with SQLite (the authority)           │
  │        sign-in · permissions · commands · queries · live updates              │
  │        effects (outbox) · jobs (timers) · backups                             │
  └────────────┬───────────────────────────────────────────┬──────────────────────┘
               │ adapters behind ports                      │
     Stripe · Email · Push · Calendar · Meta · Stream     R2 bucket (files, masters, backups)
```

## Why one Durable Object

*Reports are asked of a second one that only copies ([section 32](32-slow-work.md)). It decides nothing.*

A studio's hardest rule is "never sell the last spot twice". A Durable Object runs one request at a time and has a real SQLite database beside the code, so a booking is: read, decide in Rust, write, in one synchronous transaction with no network in the middle. D1 was considered. It has no transaction that runs our code between reading and writing, so each rule would have to be squeezed into SQL conditions.

What it costs, and why that is acceptable:

| Limit | Figure (Cloudflare docs, checked 2026-12-25) | Our use |
|---|---|---|
| Requests per object | about 1,000 a second (soft) | A 100-studio franchise with 100,000 clients peaks far below this. 200 mixed requests a second were tried with 100,000 people, on our own machine ([section 7](07-frontend.md#speed-targets)) |
| Database size | 10 GB | Rows only. Files and video are in R2 and Stream. The doctor page warns at 60% |
| CPU per request | 30 s | Reports count live, at most a year at a time, in short pieces ([section 32](32-slow-work.md#a-question-in-pieces)); long work is cut into job steps under 200 ms so bookings never wait behind it |
| One home region | Placed where whoever installs it says (`NEAR`), with the copy for reports beside it, and only without that near the first request. It cannot be moved | Far-away franchise studios see the round trip. Public pages are served from the edge cache |

**If a company outgrows one object,** or must keep its records elsewhere, there are two ways. The first is a PostgreSQL database in place of the object's own ([section 29](29-data-store.md)): designed, measured in part, and not built. A booking is slower there, but long reports and backups no longer hold it up, and there is room for more than 10 GB. The second is a split by studio group, along `studio_id`, with people and passes staying central. We do not build this now. We keep it possible with two rules that a test enforces: every scheduling table reaches a `studio_id`, and no query outside `reports` joins sessions of two studios.

## What is not used, on purpose

| Not used | Reason |
|---|---|
| Queues and cron triggers in the instance | Queued work must be saved in the same transaction as the change that needs it, and a queue outside the database cannot do that. So the effects table is needed anyway, and the object's alarm runs it. One thing fewer to install |
| D1 in the instance | One database is simpler to back up, move and reason about |
| Workflows | The Rust `worker` crate 0.10 has no binding for it |
| Stripe Connect in the instance | A self-hosted instance uses its company's own restricted key. Only the managed service uses Connect, in its payment relay, because the studio then signs in to Stripe instead of pasting a key, and we hold one key instead of hundreds (section 5). The Stripe account is the company's own in both, so moving between them moves no payment data |
| KV | No need: the store answers in one hop, and public reads use the edge cache |

## Code layout

```
crates/
  core/       Rules. Pure: no clock, network, storage or randomness.
  contract/   Request, answer and event types shared with the front end. Pure data.
  ports/      Traits for everything outside: storage, HTTP, payments, mail, push, video ...
  app/        Commands, queries, jobs and the effect runner. Uses core and ports only.
  policy/     The rules of who may do what, and the engine that reads them (section 27).
  store/      SQL repositories and migrations, written against ports::Database.
  adapters/   One module per outside service, all built on one ServiceClient.
  platform/   The ports Cloudflare itself fulfils: database, clock, HTTP, files, live updates.
  import/     Mindbody, Arketa and CSV readers, and the import engine.
  sites/      Turns page blocks into HTML. Pure.
  api/        The instance Worker: routes, MCP, the Durable Object, the one composition root.
  cloud/      The managed service's rules, database and Cloudflare API client.
  front/      The front door Worker: looks up the host, applies its door, passes the request on.
  control/    The control plane Worker: operators' calls, releases, operations and their alarm.
  made-up/    A made-up Stripe, for the tests and for a try-out studio.
  testkit/    Fakes for every port, builders with made-up data, the contract test suites.
web/          TypeScript app, shared by browser and phones (section 7).
packages/     Published to npm: sdk (typed client without a look), edge (for sites with a server).
mobile/       Capacitor projects for iOS and Android.
deploy/       TypeScript command-line installer for self-hosting (section 9).
```

Allowed dependencies, checked by a script in the commit hooks that reads `cargo metadata`:

```
core ← contract ← ports ← store, adapters, import, app ← api, cloud
ports ← policy, which nothing but the tests of app uses yet. Only policy names cedar-policy
ports ← made-up ← testkit, api
cloud ← front, control
core ← sites ← api
ports ← platform ← api, cloud, front, control
testkit may be used only as a dev-dependency; the tests of app also run on store and policy
```

`app` never names `store` or an adapter. `store` never names an adapter. Only `platform`, `api`, `cloud`, `front` and `control` name the `worker` crate, so every rule, query and connection is tested as ordinary Rust.

## A write, start to finish

1. The edge checks size, rate limit and origin, and forwards to the store.
2. The store finds the session, the person and their roles, and parses the body into a typed command.
3. One transaction: look for a receipt with the same idempotency key; load what the rule needs; call the pure rule; save changes, events, journal entries, effects and the receipt.
4. After the commit: answer the client, tell live screens, and set the alarm if an effect is due.
5. The effect runner calls the outside world and records the result in a second transaction.

**No outside call happens inside a transaction, and no change that needs an outside call is saved without its effect row.** So a crash at any point leaves either nothing, or a complete change with its work still queued.

Some effects have a person waiting for them, such as starting a card payment. These are the same rows with the class `waited_for`: the request claims the row right after the commit and runs it itself. If the request dies, the background runner takes over (section 4.4).

**The alarm cannot stop quietly.** Cloudflare retries a failing alarm six times and then gives up. So the alarm handler catches every error, and always sets the next alarm to the earliest due job or effect, and at most one hour ahead. Every request also checks that an alarm is set. The managed service watches the time of the last alarm of each instance, and `doctor` does it for a self-hosted one.

## Three parts, one system

The aim is one place for planning, booking, marketing and administration. The code follows that: marketing, sites and agents are not separate products with a sync between them. They are modules on the same database, the same commands and the same permissions. A post knows its class, a test knows its bookings, and an agent uses the same commands as a button. Sections 14 to 17 describe them.

## Live updates

The store accepts WebSockets with hibernation. Someone who signed in is tagged with what they may hear of: `person:<id>`, `session:<id>`, and for staff `office`, `schedule` and `people`, by their permissions. After each change the store looks at the new events and tells whoever they concern. A message is only the number of the newest event, never data. The screen then reads again through the normal API, so permissions are checked in one place. It waits up to a second first, so that many screens do not ask at the same moment.

The first message says where things stand. A screen that reconnects and finds another number reads again. Whoever gets or loses a role is disconnected, and comes back with the new tags. Whoever signs a device out ends its connection too.

## Public pages

`GET` answers for schedule, prices, instructors and public videos carry a version tag taken from the store's event counter. They are kept for 15 seconds, and served while a new one is fetched. The cache is Cloudflare's Workers Cache, which belongs to the Worker and also works on a `workers.dev` address. The feed of posts uses the Cache API under a name of its own instead (section 14), because its answers may be older. In the managed service the front door does it if the cache turns out not to work inside a namespace (spike in M0). Spots left are shown as "available", "few left" or "full" on cached pages; the booking command always decides from the store. Cached answers never depend on who is asking: a test asserts that a public route reads no session.
