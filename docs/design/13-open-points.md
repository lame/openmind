# 13. Open points

## Choices for Ryan

None of these stops milestone 0. Each has a default that the plan uses until he says otherwise.

| Choice | Default in the plan | Needed by |
|---|---|---|
| License | **Decided by Ryan:** nobody else may host it as a service. Elastic License 2.0 does that, with no end date, and lets studios host it for themselves. The small packages for a studio's own website (`sdk`, `elements`, `edge`) are better under MIT, so any site can use them. Outside contributors would need to sign an agreement first. A lawyer should read it before the first outside studio | Done; MIT packages at M6 |
| Who is the first pilot | Mat & Maternity | M4, for real sample exports |
| Name, domain and store accounts for the shared app | "Openmind", if the name is free. Not checked | M5 |
| The exact price of the managed version | Cost plus: at least $25 a month, use at cost plus 30%, no share of sales. One studio already covers all fixed costs | M5 for the pilot, M12 for all |
| Which networks after Instagram, Facebook and Google Business | TikTok, YouTube, Threads, then Pinterest and LinkedIn. X and Bluesky if a studio asks | M8 |
| May an owner let an agent send or charge small amounts without asking each time | Yes, off by default, with daily limits the owner sets | M7 |
| Sell video and online group classes inside the iPhone app | No. On the web only | M10 |

## Checked, with source

Checked on 2026-12-25 in Cloudflare's documentation: Durable Object SQLite limits, alarms (one per object, at least once), 30-day recovery; Workers for Platforms prices, unlimited scripts, no gradual rollout, `caches.default` off; 500 Workers per paid account; Deploy button needs a public repository and creates R2 and Durable Objects; Stream binding with signed tokens and upload from a link; Cloudflare Email is for transactional mail only; Queue subscriptions for mail events; Cloudflare for SaaS on ordinary plans.

Checked in the `worker` crate 0.10 source: SQLite storage with `transaction_sync`, alarms, hibernating WebSockets. Not there: Workflows, recovery bookmarks, the Stream binding.

Checked by running: `schema.sql` and `control-schema.sql` load with all references resolving; the Rust blocks in section 4 compile; clippy's complexity lint stops a function over the limit.

## Not confirmed yet

Provider pages for Stripe, Mindbody, Arketa, Apple and Meta could not be opened from where this was written, so these rest on search summaries or general knowledge. **Each must be read at the source before the code that depends on it.**

| Point | If it is wrong | When |
|---|---|---|
| Alarms and Rust Durable Objects work inside a Workers for Platforms namespace | Managed instances stay ordinary Workers, as the first ones are, across several accounts when there are hundreds | M0 spike |
| Alarms reach the promised pace while requests are busy | Move the effect runner into a second object | M1 |
| Stripe Connect: direct charges with Stripe setting the processing price and no platform cost; existing accounts can be connected; saved cards stay usable when a studio leaves | Platform costs become a metered cost like any other. The port stays the same | M0, with Stripe |
| Stripe's approval of the platform; terms and sales tax on our invoice | Managed studios paste a restricted key, as self-hosted ones do | M5 |
| Stripe: creating webhook endpoints with a restricted key; how long keys are remembered (at least 24 h in the docs) | The person pastes the webhook secret; the look-up rule changes its hour | M3 |
| Mindbody: price and daily limit of calls, app approval by the studio, which lists exist, contents and price of the full export | More comes from files; the estimate screen changes | M4 |
| Arketa: fields and paging of the Partner API; credit and gift cards only in reports; who controls the Stripe account | More comes from files; clients re-enter cards | M4 |
| Both: whether their terms limit using the API to move away | Use files the studio exports itself | M4 |
| Workers Cache works inside a namespace | The front door caches | M0 spike |
| The wasm Worker is small enough and starts fast enough | Split the edge part from the object into two Workers | M0 spike |
| `rmcp` works in wasm | We write the small part of the protocol ourselves | M0 spike |
| A wait of one or two seconds for the nightly backup of 100 MB | Read in pages, with changed rows read again | M1 |
| Assistants in use support the newest MCP version and metadata-document clients | The version before, and clients registered by an admin | M1 |
| Apple: in-person classes by card; online group classes and recorded video need in-app purchase; links out allowed in the US | `sale_route` data changes | M9 |
| Apple and Google: one app for many studios, with a studio picker | Branded apps come sooner | M9 |
| Google and Meta: a sign-in broker for self-hosted instances | Self-hosters register their own app | M5, M8 |
| TikTok, YouTube, Threads, Pinterest, LinkedIn, Google Business: access, audits, limits | The hub plans and reminds; a person posts | M8 |
| Meta: scopes, daily limit of posts, reel rules, comments | Fewer post kinds | M8 |
| Resend and Twilio: terms, prices, sender registration | Another provider behind the same port | M2, M8 |

## Main risks

| Risk | What we do |
|---|---|
| The scope is large | Each milestone is useful alone. The pilot is after M7, not at the end. The hub, video and hosted sites are not needed for it |
| Rust on Workers has fewer users than TypeScript | The `worker` crate is named in two crates only. Rules, SQL and adapters are ordinary Rust and could move |
| One object per company is a bottleneck | Load test in M1, short job steps, a known way to split |
| Wrong books | Journal checks each night, an accountant's review in M7, "management accounts" wording |
| Old systems export bad data | Named problems on each row, rehearsals, zero-difference report |
| Self-hosted instances fall behind | One-click upgrades, 12-month support window, feature lists |
| An agent makes a costly mistake | Previews, change sets, daily limits, approval, history with undo |
| Networks change or refuse access | Each is one adapter; the reminder way always works |
| Commit hooks get slow and are skipped | A time budget, measured in CI |
