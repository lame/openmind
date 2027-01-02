# 12. Build plan

What each milestone holds, and when it is done. How far the work is, and the finish line of v0.1, are in [docs/plan.md](../plan.md). The finish line moves some of M6 and M7 behind the first studio.

Each milestone ends with something that works from screen to database, is deployed to a test instance, and passes every gate. Pull requests stay small: one rule set, one port or one screen. No milestone starts before the "done when" list of the one before is met, except where the plan says two can run side by side.

Sizes compare milestones with each other. They are not time estimates.

## M0. Foundations (medium)

1. Quality gates of section 11, on the code from PR 1. `Cents` gets a private field.
2. Workspace layout and border checks. `core` basics: ids, money, bps, splitting, local time.
3. `ports` and `testkit`; `Database` over rusqlite and over the Durable Object; migration runner; the first migration (company, merchants, studios, people, effects, jobs, events, receipts). `sessions` comes in M1 with the ten tables it points to, because SQLite refuses a row whose parent table is missing.
4. `ServiceClient` with its behaviour tests.
5. The command registry, and from it OpenAPI, TypeScript types and MCP tools. A React shell that shows `/instance`.
6. **Spikes,** each a small throwaway test with a written answer: (a) Rust Durable Object with alarm, hibernating WebSocket and `transaction_sync` with rollback on our error; (b) recovery bookmarks through the raw binding; (c) a wasm Worker with a Durable Object in a Workers for Platforms namespace, with alarms; (d) deploying a prebuilt wasm release by button; (e) Capacitor app with push on real phones; (f) TypeScript 7 with typescript-eslint; (g) what a Rust panic does to the object, and whether a request can fail alone; (h) the size and start time of the wasm Worker, with a limit set in CI; (i) Workers Cache, on its own and in a namespace; (j) whole numbers from JavaScript stored exactly in STRICT columns; (k) `rmcp` in wasm, with the conformance tests; (l) a website at `www.` with its instance at `book.`, and one at an unrelated address, in Safari, Chrome, Firefox and the in-app browsers of Instagram and Facebook: the sign-in is renewed or lasts for the tab, and the payment box takes a card, Apple Pay, Google Pay and a bank's check; (m) hook times on real code.
7. Start the slow outside things: Apple and Google developer accounts, Meta app review, Google, YouTube and TikTok app checks, the Google Business Profile request, Mindbody developer access, sample exports, a Stripe platform account and Stripe's answers on Connect (section 13). **These need Ryan.**

**Done when:** a commit with an `any`, an 11-branch function, a failing test or a stale generated file is refused by the hook, each shown by a test of the hooks; the shell runs on a deployed Worker; every spike has an answer, and this design is changed where an answer differs.

## M1. Schedule, people and sign-in (large)

Sign-in with passkeys and authenticator, roles, `Need`. `app::preview`. Agent sign-in, scopes and `/mcp`, so from here each new command is an agent tool too. Company, studios, rooms, services, series, sessions, allocations. People, contacts, guardians, search. The schedule in public and in the office. The events table and live updates. The backup job and restore preview.

**Done when:** a studio's week can be built and seen on a phone; the clock-change tests pass; every route is tested with every role and scope; an assistant builds a studio's week by MCP and a person approves it; 200 mixed requests a second for 10 minutes meet the speed targets on a database of 100,000 people; a backup made under load is restored and equal.

## M2. Booking (large)

Products and passes given by staff (no payment yet), pass choice, booking, cancel, waitlist, holds, courses, private sessions (section 18: options, free times, requests, standing times, home visits), check-in, desk, forms and waivers. Service email with the first sender. Reminders.

**Done when:** the 50-for-one-seat test passes in the real runtime; crash tests lose and double nothing; a front desk can run a full made-up day; a guardian books for a child; a made-up business with no classes runs a full week of private sessions, and two clients who tap the same time get one booking; no public route shows a private session.

## M3. Money (large)

Deposits, invoices and payment after a session. Stripe with an own key, and the payment relay with its three tables as the first Worker of `crates/cloud`, checkout, saved methods, refunds, cash, discounts, tax, gift cards, credit. Memberships, billing and retries. The journal and its nightly checks. Receipts.

**Done when:** all "when things go wrong" cases of section 5 pass against a fake that misbehaves and against Stripe's test mode; a simulated year of 300 memberships has no gap, no double and balanced books; the clearing account equals Stripe's test balance; an instance that asks for another's account is refused.

## M4. Import (large; may start beside M3)

The engine, mapping screens and report; the CSV, Mindbody and Arketa readers; card links; cut-over and undo; the full export. Notes on clients, and joining two records of one person ([section 24](24-everyday-needs.md)), because old data brings doubles.

**Done when:** a rehearsal on a real studio's data, with its permission, balances to the cent; a second run changes nothing; the made-up large import keeps bookings under the speed target; an export from one instance loads into another and compares equal.

## M5. Hosting (medium)

The installer, signed releases, upgrade and roll back, doctor. The button. The managed service: control plane, front door, relay, rings. Moving between the two. Own domain names.

**Done when:** a person who does not code has a working self-hosted studio using only the written guide; upgrading from two releases back works; a managed company can be created, upgraded, exported, moved out and deleted without manual steps; invoices match a hand calculation, also when a provider's bill is higher than our meters.

## M6. Outside sites (large; may start beside M4)

The contract, its order of work and the trial are in [section 19](19-site-interface.md). Site settings and site sessions, with the marks of section 16 corrected first. The payment box. `sdk`, `edge`, the snapshot, rebuild calls, webhooks out, enquiry forms. The guide for agents, its examples, the try-out studio's made-up cards and mail, `check-site`. The feed element is taken out.

**Done when:** a new client books and pays in under 60 seconds on a static test site, on one with a server and on a real Wix site, without leaving it; agents new to Openmind pass the trial of section 19; all browsers of spike (l) work; the bad script of the tests gets nothing it should not; a preview of a real studio's site shows the schedule and prices from a `shadow` instance and the comparison with Mindbody has no difference.

## M7. Ready for the pilot (medium)

What a real studio cannot be without on its first day: instructor pay statements, the month's money report and close, expenses, accountant export, the "we have moved" announcement with consent rules, shifts, playbooks, referrals, class sync to Google Calendar, guest passes for workshops, help pages. Also from [section 24](24-everyday-needs.md): reports, fees for late cancels and no-shows, finding a substitute, messages that send themselves, text messages for studios that connect Twilio, and a card reader at the desk ([section 5](05-integrations.md)). Terms and the first plan of Openmind Cloud, if the pilot is hosted there. A security review of sign-in, money and agents.

The board, projects and time cards ([section 20](20-board-and-time.md)) are built ahead of the rest, because Ryan asked for them. Pay statements read the approved hours. They are built too: terms, statements, extras and salaries, with their place in the books ([section 2](02-domain.md)). So are bills, the report of a month and the files for the accountant.

**Done when:** made-up versions of the hardest pay terms match a hand calculation; an accountant has looked at the export; the reports match a count by hand on a made-up year; a fee is charged once and never without a yes; a substitute is found without a phone call; each message that sends itself goes once to a made-up client it is meant for, in their language, and to nobody else; with no Twilio account nothing is missing but the texts; a sale paid on a real reader is recorded once, also when the answer is lost or the client walks away; five people who do these jobs have tried the journeys of section 17; the pilot's checklist is green.

**→ Pilot: one real studio.** In `shadow` beside its old system from the end of M5. It cuts over after M7, when Ryan and the studio say so. Later milestones follow what the pilot shows.

## M8. Marketing hub (large)

Plans, ideas, composer, queue, approval, media, inbox, results. Instagram and Facebook first, reminders for the rest. The feed. A/B tests on outside sites and in emails, feature flags ([section 21](21-flags.md)). Campaigns, segments, recipes, short links, Mailchimp. Leads, the question after a visit, who may be leaving, and texts of marketing ([section 24](24-everyday-needs.md)). Then the other networks as their reviews pass.

**Done when:** a month can be planned, approved and published from one calendar; a post is published once when the answer is lost; a test on a site with the instance switched off shows the present version within 400 ms; `judge` agrees with known results; a marketing message without consent cannot be sent by any route; the pilot studio no longer needs Buffer or its feed service.

## M9. Phone apps (medium; may start after M5)

Capacitor shells, studio picker, push through the relay, links, offline roster, Tap to Pay and pocket card readers for staff, store listings.

Clients who check themselves in with a tag or a code at the desk were planned here. That is built on the web, and needs no app.

**Done when:** both apps are accepted by the stores; a phone with two studios gets the right pushes; an app one release behind works with a newer instance, and the reverse.

## M10. Video and live (large)

**Built, not yet tried with a real account:** uploads, the list, who may watch each video, locked playback, webinars and meetings with sign-up, emails, the live room, a pass as a thank-you, the numbers afterwards ([section 26](26-video-live.md)).

**Still to build:** classes of the schedule online, how far someone watched, collections, a broadcast to many, recordings, clips for posts, the original file in R2.

**Done when:** a 5 GB upload survives a lost connection; a link shared with a non-member does not play; a live class runs for 90 minutes with 30 people.

## M11. Hosted sites (medium)

Blocks, themes, editor, languages, releases, redirects, tests on pages, "Build me a site from my old one".

**Done when:** an owner and, separately, an assistant each build a five-page site in two languages from an empty instance; it scores in the green on the speed and accessibility checks; going back to an earlier release takes one tap.

## M12. General release (medium)

Outside security review, accessibility review, features left over (franchise settlement screens), legal pages, plans and billing for the managed service, a public status page, the license.

## The front desk that answers (medium; after M8)

An assistant for clients on the studio's website and by text, with the studio's own OpenRouter key. What it may do, its limits and its "done when" are in [section 24](24-everyday-needs.md).

## M13. When a studio needs it (many small parts)

Spots, equipment, extras, shared passes, bank payments, stock, bundles, commission, card fees, room rental, points, ClassPass, franchise fees and apps under a studio's name: the table in [section 24](24-everyday-needs.md). Each may start once the pilot runs, or before it if the pilot's studio cannot start without it.

**Done when,** for each: a studio that asked for it uses it, and a studio that does not need it sees nothing of it.

## Connections page (beside M3, M6 and M8)

One page to connect the apps a studio uses, with one press each ([section 23](23-connections.md)). Google Calendar first, then Mailchimp and Google Drive. QuickBooks follows the accountant export of M7, Zoom the live classes of M10. The class sync to Google Calendar of M7 and Mailchimp of M8 are built here.

**Done when:** each app on the page does its work after one press against a stand-in that misbehaves; taking the right back at the provider shows "Connect again" and loses nothing; no answer, log or export has a key; and, once there are accounts, the same with the real provider.

## Order, and why

```
M0 → M1 → M2 → M3 ─┬→ M4 ─┐
                   ├→ M5 ─┼→ M7 → pilot → M8 → M10 → M11 → M12
                   └→ M6 ─┘        M9 beside M8
```

- Import, hosting and outside sites come before phone apps, because without them no real studio can start, and a phone browser already works.
- Agents come in M1, not at the end. It costs little when each command is made for it, and much later on.
- Outside sites come before hosted sites, because studios already have a website, and the pilot does too.
- The hub comes right after the pilot, since the studio can keep its present tools until then. Nothing in it is needed to leave Mindbody.
- The front desk that answers needs the inbox, so it follows the hub. The parts of M13 wait for a studio that wants them.
- Video is late because it depends on passes and costs the most to run.

## How work is done

- One branch and pull request per step, with the scenario tests first. The thread that built it merges, as in [docs/ci-and-releases.md](../ci-and-releases.md).
- Every new port, table or permission changes this design in the same pull request.
- A decision that is costly to undo gets a line in [docs/decisions.md](../decisions.md), with the reason.
- A feature is merged off, and turned on by data when its "done when" is met.
