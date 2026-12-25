# What comes over from Mat & Maternity

Source: `lame/mat_and_maternity` at `8f766d8` (2026-12-25), a Hugo website plus an operations Worker
in JavaScript. It works beside Mindbody and has no booking engine, class packs or payments of its
own. **Openmind has to build those new.** What it does have is the layer around bookings.

Openmind starts with a clean history. Code is rewritten in Rust from the source's rules and tests,
not copied file by file.

"Live" below means the source's switch was on at that commit. "Off" means built and tested there but
never proven on real work, so treat it as a design to check, not a known-good behaviour.

## Already here

| Openmind | From | Changed on the way |
|---|---|---|
| `core/money.rs` | `scripts/ops/basics/money.mjs` | A `Cents` type instead of bare numbers |
| `core/days.rs` | `scripts/ops/basics/days.mjs` | Any studio's time zone, not only New York. A time that a clock change skips or repeats is refused |
| `core/signed.rs` | `scripts/ops/signed_links.mjs` | Refuses a short secret, and a part that holds the separator |
| `core/busy.rs` | `scripts/ops/ical.mjs` | No studio name or address in the feed |

## Next, by feature

Paths are under `scripts/ops/` unless they start with another folder.

| Feature | Bring over | State there | Notes |
|---|---|---|---|
| Sign-in and sessions | `functions/_lib/session.js`, `claims.js` | Off | Keep the server-side sessions, one-time tokens and fail-closed reads. Drop the Mindbody OAuth |
| Client records, tags | `clients/model.mjs`, `workers/ops/src/clients/schema.js` | Live | Keep visits, passes, consent and "forget me". Rename ids that came from Mindbody |
| Communication | `clients/due.mjs`, `clients/send.mjs`, `clients/mail_switch.mjs` | Email switch is a runtime setting, not checked | The rules for who is due a message and how often. Sending is through Mailchimp there |
| Referrals | `clients/referrals.mjs`, `docs/referrals.md` | Live | Self-contained rules |
| Instructor pay and financial statements | `statements.mjs`, `processing_fee.mjs`, `statement_templates.mjs` | Off | The most valuable rules there, and the most tied to one studio's agreements. Pay terms must become data first |
| Room rental and holds | `rental_slots.mjs`, `rental_holds.mjs` | Off | Useful once Openmind has its own calendar |
| Tasks and staff hours | `board/`, `workers/ops/src/board/` | Live in part | Large. People and lanes are fixed in code and must become data |
| Video library | `functions/_lib/stream.js`, `library.js` | Off | Cloudflare Stream, with a signed pass per video |
| Live sessions | `workshops/`, `assets/js/live-room.js` | Live | Cloudflare RealtimeKit. Keep the deletion of guests' details after a session |
| Instagram feed | `functions/api/instagram.js` | In use | Reading only, through Behold. Posting has to be built |
| Analytics | `dashboard/` | Live | Keep the measures. The readers are for Mindbody and the studio's own accounts |
| Backups | `backup.mjs`, `docs/ops-backups.md` | Backups live, restore off | Keep checked backups and the dry-run restore |
| Moving from Mindbody | `mindbody_api.mjs`, `functions/_lib/mindbody.js` | Live | Only for importing a studio's data |

## Stays behind

- **Client data.** `docs/visit_analytics/` holds an export with clients' names and email addresses.
  Never copy it, or use it for test data.
- **Studio records and settings:** `data/`, `content/`, `ops_config.mjs`, `playbooks.mjs`,
  `docs/superpowers/`, account ids and domains in `cloudflare.config.ts`.
- **The studio's brand:** photos, logo, website copy, the Hugo theme and templates.
- **Work that exists only because Mindbody is a separate system:** class sync, listing comparison,
  webhook health, pass grants through its API.

## Choices made for the start

- **Rules apart from Cloudflare.** `crates/core` runs and is tested without a Worker.
- **Front end (proposed, not started):** one TypeScript web app, wrapped for iPhone and Android with
  Capacitor, which has official push notifications.
- **Not decided:** whether Openmind serves one studio or many. No database tables exist yet, because
  that answer shapes every one of them.
