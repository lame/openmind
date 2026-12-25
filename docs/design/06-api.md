# 6. The API

One HTTPS API under `/api/v1` serves the website, the phone apps, the widget and other software. The types are Rust structs in `crates/contract`. From them the build writes `openapi.json`, and from that the TypeScript types. Both generated files are checked in, and a hook fails if they are out of date.

## Conventions

| Topic | Rule |
|---|---|
| Reads | `GET`, with a version tag. Lists use `?after=<cursor>&limit=` and answer `{ "items": [], "next": null }` |
| Changes | `POST` to a named action, such as `/bookings/{id}/cancel`. We name what the person means, not which field to patch |
| Repeats | Every change needs an `Idempotency-Key` header. The same key and body gives the first answer again. The same key with another body is refused |
| Two people editing | Changes to an existing thing carry the `version` that was seen. A stale one is refused with `changed_meanwhile` |
| Times | Instants as `2027-01-05T14:30:00Z`, together with the studio's zone. Days as `2027-01-05` |
| Money | `{ "amount": 12000, "currency": "USD" }`, whole cents |
| Unions | Tagged with `"type"`. A new variant may appear at any time, so clients must have a fallback |

**Problems.** Each failure has one shape:

```rust
pub struct Problem {
    pub code: ProblemCode,                 // closed list: "class_full", "needs_forms", "changed_meanwhile" ...
    pub status: u16,
    pub params: BTreeMap<String, Param>,   // facts for the sentence: numbers, days, ids
    pub fields: Vec<FieldProblem>,         // for a form: which field, and why
    pub reference: String,                 // to find it in the logs
}
```

The app turns `code` into a sentence in the person's language. The server sends no English prose.

## Versions and old apps

Phones update late, and a self-hosted instance may be updated late too. So both sides say what they can do:

- `GET /api/instance` answers with the name, brand, languages, `api: { oldest: 1, newest: 1 }`, and a list of `features` such as `video`, `memberships` or `live`.
- Inside `v1` we only add. A test compares `openapi.json` with the last release and fails on a removal, a changed type or a new required input.
- The app hides what an instance does not list. An app that is too old shows "please update". A `v2` would run beside `v1` for at least 12 months.

## Routes

`P` public, `C` a signed-in client (or guardian), `S` staff with the named permission, `!` needs a recent strong sign-in.

| Area | Routes |
|---|---|
| Instance | `GET /instance` P · `GET /health` P |
| Sign-in | `POST /auth/email/start` P · `POST /auth/email/finish` P · `POST /auth/passkey/start`, `/finish` P · `POST /auth/passkeys/add` C! · `POST /auth/sign-out` C · `GET /auth/sessions` C · `POST /auth/sessions/{id}/end` C |
| Me | `GET /me` C · `POST /me/update` C · `GET /me/schedule`, `/me/passes`, `/me/orders`, `/me/messages` C · `POST /me/consents` C · `POST /me/devices` C · `POST /me/export` C! · `POST /me/erase` C! |
| Schedule | `GET /schedule?studio&from&to&service&instructor` P · `GET /sessions/{id}` P · `GET /sessions/{id}/options` C (can I book, and with what) |
| Booking | `POST /bookings` C · `POST /bookings/{id}/cancel`, `/accept-offer`, `/decline-offer` C · `POST /course-runs/{id}/enrol` C · `GET /appointments/times` P · `POST /appointments` C · `POST /rentals/request` C |
| Shop | `GET /products` P · `POST /checkout` C · `GET /orders/{id}` C · `POST /orders/{id}/check` C · `POST /payment-methods/session` C · `POST /payment-methods/{id}/remove` C · `POST /gift-cards/look-up` C |
| Membership | `POST /memberships/{id}/freeze`, `/unfreeze`, `/end`, `/change-method` C |
| Desk | `GET /desk/today` S schedule.view · `POST /sessions/{id}/check-in`, `/undo-check-in` S attendance.edit · `POST /desk/sale` S sales.create · `POST /desk/walk-in` S sales.create |
| Schedule edit | `POST /series`, `/series/{id}/change-from`, `/series/{id}/end` S schedule.edit · `POST /sessions`, `/sessions/{id}/change`, `/cancel` S schedule.edit · `POST /sessions/{id}/ask-substitute` S schedule.own · `POST /substitutions/{id}/take`, `/approve` S |
| Clients | `GET /people?search&segment` S people.view · `GET /people/{id}` S people.view · `POST /people`, `/people/{id}/update`, `/people/merge` S people.edit · notes, tags, forms S people.edit · `POST /people/{id}/give-pass`, `/adjust-pass` S passes.adjust |
| Offer | services, rooms, products, prices, discounts, forms: list, create, change, archive S offer.edit |
| Money | `POST /orders/{id}/refund` S money.refund! · `GET /money/orders`, `/money/payouts`, `/money/statement` S money.view · `POST /money/expenses`, `/money/close-month` S money.edit · `GET /money/export` S money.export! |
| Pay | `GET /pay/statements` S pay.view or own · `POST /pay/agreements` S pay.edit! · `POST /pay/statements/{id}/hold`, `/release`, `/mark-paid` S pay.release! |
| Messages | threads and posts C, S messages.reply · templates, campaigns S messages.campaign · `POST /campaigns/{id}/approve` S messages.approve |
| Video | `GET /videos` P · `POST /videos/{id}/play` P or C · `POST /videos/{id}/progress` C · upload: `POST /uploads`, `PUT /uploads/{id}/parts/{n}`, `POST /uploads/{id}/finish` S video.edit · `POST /live/{id}/join` C |
| Social | posts: list, create, approve, cancel S social.edit, social.approve |
| Reports | `GET /reports/{name}?from&to&studio` S reports.view |
| Tasks | list, create, done S |
| Settings | company, studios, roles S company.edit! · connections: start, finish, test, switch on, remove S connections.edit! |
| Import | runs, mappings, rows, apply, cut over, undo S import.run! |
| Upkeep | `GET /upkeep/health`, `/upkeep/effects`, `/upkeep/jobs` S upkeep.view · `POST /upkeep/effects/{id}/settle` S upkeep.act! · backups S upkeep.act! |
| Live updates | `GET /live-updates` (WebSocket) C, S |
| Webhooks | `POST /hooks/{service}/{connection}` checked by signature |

## Roles

| Permission group | Owner | Admin | Manager | Front desk | Instructor | Bookkeeper | Marketer |
|---|---|---|---|---|---|---|---|
| Company, connections, roles, import | all | all but owners | | | | | |
| Schedule and offer | all | all | studio | view | own classes | | view |
| Clients | all | all | studio | studio, no sensitive notes | people in own classes: name, notes for instructors | names on orders | name, email, tags |
| Desk sales | all | all | studio | studio | | | |
| Refunds, pass changes | all | all | studio | up to a set amount | | refunds | |
| Money and reports | all | all | studio | | | all in scope | measures only |
| Pay | all | all | studio, view | | own statements | all in scope | |
| Messages, video, social | all | all | studio | reply | reply to own | | all in scope |

The table lives in `core::access` as data. A change to it is a reviewed diff.

## For other software

After launch: API keys with chosen permissions, and outgoing webhooks built on the same `effects` table. The API above is the product's own, so nothing new needs to be designed.
