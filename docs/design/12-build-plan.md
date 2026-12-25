# 12. Build plan

Each milestone ends with something that works from screen to database, is deployed to a test instance, and passes every gate. Pull requests stay small: one rule set, one port or one screen. No milestone starts before the "done when" list of the one before is met, except where the plan says two can run side by side.

Sizes compare milestones with each other. They are not time estimates.

## M0. Foundations (medium)

1. Quality gates of section 11, on the code from PR 1. `Cents` gets a private field.
2. Workspace layout and border checks. `core` basics: ids, money, bps, splitting, local time.
3. `ports` and `testkit`; `Database` over rusqlite and over the Durable Object; migration runner; the first migration (company, studios, people, sessions, effects, jobs, events, receipts).
4. `ServiceClient` with its behaviour tests.
5. Contract to OpenAPI to TypeScript. A React shell that shows `/instance`.
6. **Spikes,** each a small throwaway test with a written answer: (a) Rust Durable Object with alarm, hibernating WebSocket and `transaction_sync` with rollback on our error; (b) recovery bookmarks through the raw binding; (c) a wasm Worker with a Durable Object in a Workers for Platforms namespace, with alarms; (d) deploying a prebuilt wasm release by button; (e) Capacitor app with push on real phones; (f) TypeScript 7 with typescript-eslint; (g) what a Rust panic does to the object, and whether a request can fail alone.
7. Start the slow outside things: Apple and Google developer accounts, Meta app review, Google app verification, Mindbody developer access, sample exports. **These need Ryan.**

**Done when:** a commit with an `any`, an 11-branch function, a failing test or a stale generated file is refused by the hook, each shown by a test of the hooks; the shell runs on a deployed Worker; every spike has an answer, and this design is changed where an answer differs.

## M1. Schedule, people and sign-in (large)

Sign-in, roles, `Need`. Company, studios, rooms, services, series, sessions, allocations. People, contacts, guardians, search. The schedule in public and in the office. The events table and live updates. The backup job and restore preview.

**Done when:** a studio's week can be built and seen on a phone; the clock-change tests pass; every route is tested with every role; 200 mixed requests a second for 10 minutes meet the speed targets on a database of 100,000 people; a backup made under load is restored and equal.

## M2. Booking (large)

Products and passes given by staff (no payment yet), pass choice, booking, cancel, waitlist, holds, courses, check-in, desk, forms and waivers. Service email with the first sender. Reminders.

**Done when:** the 50-for-one-seat test passes in the real runtime; crash tests lose and double nothing; a front desk can run a full made-up day; a guardian books for a child.

## M3. Money (large)

Stripe, checkout, saved methods, refunds, cash, discounts, tax, gift cards, credit. Memberships, billing and retries. The journal and its nightly checks. Receipts.

**Done when:** all "when things go wrong" cases of section 5 pass against a fake that misbehaves and against Stripe's test mode; a simulated year of 300 memberships has no gap, no double and balanced books; the clearing account equals Stripe's test balance.

## M4. Import (large; may start beside M3)

The engine, mapping screens and report; the CSV, Mindbody and Arketa readers; card links; cut-over and undo; the full export.

**Done when:** a rehearsal on a real studio's data, with its permission, balances to the cent; a second run changes nothing; the made-up large import keeps bookings under the speed target; an export from one instance loads into another and compares equal.

## M5. Hosting (medium)

The installer, signed releases, upgrade and roll back, doctor. The button. The managed service: control plane, front door, relay, rings. Moving between the two.

**Done when:** a person who does not code has a working self-hosted studio using only the written guide; upgrading from two releases back works; a managed company can be created, upgraded, exported, moved out and deleted without manual steps.

**→ First pilot: one real studio, after M5.** It runs beside its old system first (rehearsal and catch-up), then cuts over. Later milestones follow what the pilot shows.

## M6. Phone apps (medium; may start beside M4)

Capacitor shells, studio picker, push through the relay, links, offline roster, store listings.

**Done when:** both apps are accepted by the stores; a phone with two studios gets the right pushes; an app one release behind works with a newer instance, and the reverse.

## M7. Pay, statements and reports (medium)

Pay agreements, statements and release. Expenses, month close, profit and loss, pass value outstanding, franchise settlement, accountant export. Measures and the report screens.

**Done when:** made-up versions of the hardest pay terms match a hand calculation; every measure can be rebuilt and gives the same number; an accountant has looked at the export.

## M8. Communication and growth (medium)

Threads, campaigns, segments, tags kept by rules, automatic messages beyond the basics, Audience, referrals, attribution, tasks. Google Calendar. Substitutes.

**Done when:** a marketing message without consent cannot be sent by any route, shown by test; an erased person gets nothing, also after a restore.

## M9. Video, live and social (large)

Uploads, library, progress, pass-limited playback, interactive and broadcast live, recordings. Instagram and Facebook planning, publishing and counts.

**Done when:** a 5 GB upload survives a lost connection; a link shared with a non-member does not play; a post is published once when the answer to "publish" is lost.

## M10. General release (medium)

Outside security review, accessibility review, legal pages, plans and billing for the managed service, help pages, a public status page, the license.

## Order, and why

Import and hosting come before the phone apps, because without them no real studio can start, and a phone browser already works. Video is late because it depends on passes and is the most expensive to run. Money comes before import, since imported balances need a ledger to land in.

```
M0 → M1 → M2 → M3 → M5 → pilot → M7 → M8 → M9 → M10
             └→ M6      ↑
              M3 ─ M4 ──┘
```

## How work is done

- One branch and pull request per step, with the scenario tests first. Ryan merges.
- Every new port, table or permission changes this design in the same pull request.
- A decision that is costly to undo gets a short note in `docs/decisions/`, with what was turned down.
- A feature is merged off, and turned on by data when its "done when" is met.
