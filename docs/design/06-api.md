# 6. The API

One HTTPS API under `/api/v1` serves the web app, the phone apps, studios' own websites, agents and other software. The types are Rust structs in `crates/contract`. From them the build writes `openapi.json`, and from that the TypeScript types. Both generated files are checked in, and a hook fails if they are out of date.

## Conventions

| Topic | Rule |
|---|---|
| Reads | `GET`, with a version tag. Lists use `?after=<cursor>&limit=` and answer `{ "items": [], "next": null }` |
| Changes | `POST` to a named action, such as `/bookings/{id}/cancel`. We name what the person means, not which field to patch |
| Ids | Part of the input like any other field: `POST /bookings/cancel` with `{ "booking_id": ... }`, `GET /people/one?person_id=...`. So a request, a query and an agent's tool call have the same input. The table below still writes `/bookings/{id}/cancel`, because it is easier to read |
| Repeats | Every change needs an `Idempotency-Key` header. The same key and body gives the first answer again. The same key with another body is refused |
| Two people editing | Changes to an existing thing carry the `version` that was seen. A stale one is refused with `changed_meanwhile` |
| Times | Instants as `2027-01-05T14:30:00Z`, together with the studio's zone. Days as `2027-01-05` |
| Money | Whole cents, such as `12000`. What holds the amounts says once in which `currency` they are, because one merchant has one currency |
| Unions | Tagged with `"type"`. One that is no more than a kind and a value names the value: `{ "type": "months", "count": 6 }`. A new variant may appear at any time, so clients must have a fallback |

**Problems.** Each failure has one shape:

```rust
pub struct Problem {
    pub code: ProblemCode,                 // closed list: "session_full", "changed_meanwhile" ...
    pub status: u16,
    pub params: BTreeMap<String, Param>,   // facts for the sentence: numbers, days, ids
    pub fields: Vec<FieldProblem>,         // for a form: which field, and why
    pub reference: String,                 // to find it in the logs
}
```

The app turns `code` into a sentence in the person's language. The server sends no English prose.

## Versions and old apps

Phones update late, and a self-hosted instance may be updated late too. So both sides say what they can do:

- `GET /api/instance` answers with the name, brand, languages, `api: { oldest: 1, newest: 1 }`, in `connection` whether a quantum computer could open this browser's connection later, and a list of `features` such as `videos` or `webinars`.
- Inside `v1` we only add. A test compares `openapi.json` with the last release and fails on a removal, a changed type or a new required input.
- The app hides what an instance does not list. An app that is too old shows "please update". A `v2` would run beside `v1` for at least 12 months.

## The upkeep door

For the installer, outside the studio's API and not in its description:

| Address | What it does |
|---|---|
| `GET /api/upkeep/state` | How the instance is: its release, whether its database is ready, what it was given, the newest good backup, and what a restore holds |
| `POST /api/upkeep/backup` | Asks for a backup, and answers with when it was asked for |
| `GET /api/upkeep/backups` | The backups in the bucket, whatever the database says |
| `GET /api/upkeep/restore?backup=` | What one would bring back, beside what is there now |
| `POST /api/upkeep/restore?backup=&without_backup=` | Puts it in the place of the data ([section 9](09-hosting.md)) |
| `POST /api/upkeep/held?then=send\|drop` | Lets go what a restore holds |

All need `Authorization: Bearer <key>`, a key of 32 random bytes in base64url that the installer makes for each visit. It puts an object named `upkeep/door/` and the SHA-256 of the key in the instance's bucket and removes it at the end, so that two visits do not disturb each other. An object older than an hour opens nothing. So only who may write to that bucket at Cloudflare gets in. The key is no secret of the Worker, because Cloudflare keeps secrets with each version of a Worker, and takes no new one after an older version was put back: that is just when the installer needs the door. Without the object, with a wrong key or without one, the answer is the same `not_found` as for any address that is not there. `RELEASE`, a plain variable, says which release runs.

## Routes

`P` public, `C` a signed-in client (or guardian), `S` staff with the named permission, `!` needs a recent strong sign-in and can never be done by an agent alone. The same registry makes these routes and the agent tools (section 15). `P` routes that only read may be called from any page. A studio's own site, at a listed origin, may also call what section 19 lists, with a site session. `S` routes and all others marked `OwnPages` it never may.

| Area | Routes |
|---|---|
| Instance | `GET /instance` P · `GET /health` P · `POST /set-up` P, once, with the installer's code |
| Sign-in | `POST /auth/email/start` P · `POST /auth/email/finish` P · `POST /auth/passkey/start`, `/finish` P · `POST /auth/password/sign-in` P · `POST /auth/password/set` C, just signed in · `POST /auth/second-step/start` C, `/finish` P · `POST /auth/outside/start`, `/finish` P · `POST /auth/outside/return` P, a form that Apple posts and we send on to our own page · `GET /sign-in-providers`, `POST /sign-in-providers/set`, `/remove` S connections · `GET /auth/passkeys` C · `POST /auth/passkeys/start`, `/finish` C, just signed in · `POST /auth/passkeys/remove` C! · `POST /auth/sign-out` C · `POST /auth/authenticator/start`, `/confirm` C, just signed in · `POST /auth/authenticator/remove`, `/auth/recovery-codes/renew` C! · `GET /auth/sessions` C · `POST /auth/sessions/{id}/end`, `/auth/sessions/end-others` C · `GET /auth/emails` C · `POST /auth/emails/start`, `/finish`, `/make-main`, `/remove` C, just signed in |
| Accounts | `GET /accounts?show&limit`, `/accounts/one?person_id` S people.edit · `POST /accounts/sign-out`, `/block`, `/allow` S people.edit, just signed in · `POST /accounts/reset-second-factor` S people.edit! · for someone who works here also roles.edit!, and for an owner only another owner |
| Me | `GET /me` C · `POST /me/update` C · `GET /me/favorites`, `POST /me/favorites/set` C: short names of actions and pages, in their order · `GET /me/family`, `/me/bookings`, `/me/reminders`, `/me/passes`, `/me/orders`, `/me/credit`, `/me/bills`, `/me/referrals`, `/me/messages` C · `POST /me/referrals/start` C · `GET /me/forms`, `/me/forms/one`, `POST /me/forms/sign` C · `POST /me/reminders/set` C · `POST /me/consents` C · `POST /me/devices` C · `GET /me/erasure`, `POST /me/erase` C! ([how](03-data-model.md#forgetting-a-person); to take the data along, the page reads the calls above) |
| Schedule | `GET /schedule?studio_id&from&to&service_id&instructor_id` P, 62 days at most · `GET /instructors` P · `GET /sessions/{id}` P |
| Booking | `GET /bookings/options` C (can I book, and with what) · `GET /bookings/fees` C (what a late cancel or a missed visit costs, for one booking exactly, and the card it can be charged to) · `POST /bookings/create` C, also to take an offered place · `POST /bookings/cancel` C, also to leave the waitlist or turn an offer down · `GET /bookings/change-to` C, the classes that a booked one can be changed to · `POST /bookings/change` C, `/desk/change` S bookings.edit · `GET /desk/late-cost` S bookings.edit, what a client would lose now · `GET /studios/booking-rules` P · `POST /studios/booking-rules/set` S offer.edit · `POST /company/go-live` S company.edit! · `GET /courses` P · `GET /courses/people`, `POST /courses/leave` S bookings.edit · `GET /appointments/options`, `/appointments/times` P · `POST /appointments/book`, `/move` C, `/book-for-client`, `/move-for-client` S bookings.edit or own · `POST /appointments/requests/create`, `/accept`, `/withdraw` C · `POST /appointments/requests/answer`, `/appointments/standing/start`, `/end` S bookings.edit or own · `POST /rentals/request` C · `GET /me/arrival?studio_id=` C (what the caller, and those they may book for, have there today, and whether they can check in now) · `POST /bookings/check-in` C. These two are for our own pages only, never for a website or an agent, because they say that someone stands in the studio |
| Shop | `GET /products` P, what can be bought today · `POST /checkout/start`, `/check`, `/leave` C, the caller's own order; from a site, `start` also gives the ticket for the payment box, and `POST /checkout/box` a new one; `/checkout/box/…` are the calls of the box itself, with that ticket alone (section 19) · `GET /checkout/card-form` C, read from Stripe each time · `GET /payment-methods` C · `GET /payment-methods/form` C, to save a card without paying, read from Stripe each time · `POST /payment-methods/check`, `/use`, `/remove` C · `GET /gift-cards/code` C, the buyer, or S sales.create if the desk sold it · `POST /gift-cards/use` C |
| Membership | `GET /me/memberships`, `POST /me/memberships/freeze`, `/unfreeze`, `/end`, `/keep` C, for oneself, a child or who one pays for · `GET /people/memberships` S people.view · `POST /memberships/freeze`, `/unfreeze`, `/end`, `/keep`, `/resume-billing`, `/waive` S passes.adjust · `GET /desk/owed` S, who sees sales · `POST /me/memberships/pay` C, who pays for it, goes on like a checkout, also for the bill of a private session · `POST /desk/bill/let-go` S passes.adjust |
| Desk | `GET /desk/roster`, `POST /desk/check-in`, `/undo-check-in`, `/no-show` S bookings.edit, or the instructor of that session · `GET /studios/desk-rules` S sales.create or passes.adjust · `POST /studios/desk-rules/set` S passes.adjust · `POST /desk/book`, `/cancel`, `/forgive`, `/use-pass` S bookings.edit · `GET /desk/find` (those a search finds, or one person, each with the passes they can use, their bookings of the next week and the forms they have to sign), `/people/bookings`, `/people/passes` S people.view · `GET /desk/products`, `POST /desk/sale/start`, `/pay`, `/drop`, `GET /desk/readers`, `POST /desk/reader/pay`, `/check`, `/stop`, `/desk/gift-card/use` S sales.create · `GET /desk/sales`, `/desk/sale`, `/people/orders`, `/people/credit` S sales.create, money.view or money.refund |
| Schedule edit | `GET /schedule/office`, `/series`, `/series/reach`, `/instructors/staff` S schedule.view · `POST /series/create`, `/series/change`, `/series/end` S schedule.edit · `POST /sessions/create`, `/change`, `/open`, `/cancel` S schedule.edit · `GET /courses/office` S schedule.view · `POST /courses/create`, `/change`, `/open`, `/cancel`, `/courses/sessions/create` S schedule.edit · `POST /instructors/set` S offer.edit · `GET /substitutes`, `POST /substitutes/ask`, `/stop` S schedule.edit, bookings.edit or the instructor of that class · `POST /substitutes/answer` S, who can give it, never an agent · `POST /substitutes/decide` S schedule.edit · `GET /studios/substitute-rules` S, `POST /studios/substitute-rules/set` S offer.edit in that studio · `GET /services/teachers` S, `POST /services/teachers/set` S offer.edit for the whole company |
| Clients | `GET /people?search&tag_id&staff&at_a_glance&after&limit`, `GET /people/one?person_id` S people.view · `POST /people/create`, `/change`, `/archive`, `/restore`, `/people/contacts/add`, `/remove`, `/make-main`, `/people/guardians/set`, `/remove`, `/people/tags/add`, `/remove` S people.edit. Changing how to reach someone who works here also needs roles.edit!, and so does naming oneself a guardian. How an owner is reached is changed only by an owner. Removing an email that signs someone in also needs passes.adjust · `GET /tags` S people.view · `POST /tags/create`, `/change`, `/archive` S people.edit · `GET /people/forms`, `/people/forms/one` S bookings.edit or own sessions · `POST /people/forms/on-paper` S bookings.edit · `GET /people/notes`, `POST /people/notes/write`, `/change`, `/remove` S any of the studio, each sees what is for their role · `GET /people/history` S people.view · `GET /people/compare`, `/people/doubles`, `POST /people/doubles/apart` S people.edit, `POST /people/join` S people.edit!, and passes.adjust when one of the two holds something of worth ([24](24-everyday-needs.md)) · `POST /people/contacts/let-in` S people.edit! and passes.adjust · `GET /people/erasure`, `/erasures` S company.edit, `POST /people/erase` S company.edit! · `POST /passes/give`, `/visits`, `/end-day`, `/freeze`, `/unfreeze`, `/end` S passes.adjust |
| Places | `GET /studios` P · `GET /places` S schedule.view, also what is not open · `POST /studios/create`, `/change`, `/open`, `/close` S company.edit! · `POST /locations/create`, `/change`, `/archive`, `/rooms/create`, `/change`, `/archive` S offer.edit in that studio |
| Services | `GET /services` P · `POST /services/create`, `/change`, `/archive` S offer.edit for the whole company, because a service belongs to no studio |
| Offer | `GET /appointments/options/office` S schedule.view · `POST /appointments/options/create`, `/change`, `/archive` S offer.edit · `GET /appointments/hours` S schedule.view · `POST /appointments/hours/set`, `/rules/set` S schedule.edit or own · `GET /products/office`, `POST /products/create`, `/change`, `/archive`, `/prices/set`, `/end` S offer.edit for the whole company · `GET /tax-rates` S offer.edit or money.edit · `POST /tax-rates/add`, `/end` S money.edit · `GET /forms/office`, `POST /forms/create`, `/change`, `/publish`, `/services/set`, `/archive` S offer.edit for the whole company · `GET /discounts`, `POST /discounts/create`, `/change` S offer.edit for the whole company |
| Money | `POST /money/refund`, `/money/credit`, `/money/dispute/settle`, `/money/unused/returned` S money.refund! · `GET /money/unused` S sales.create, money.view or money.refund · `GET /money/payouts`, `/money/statement`, `/money/month`, `/money/expenses`, `/money/journal` S money.view · `GET /money/cash` S sales.create, money.view or money.refund · `POST /money/cash/count` S sales.create · `POST /money/expenses/add`, `/money/expenses/remove`, `/money/close-month` S money.edit |
| Pay | `GET /pay`, `/pay/statement`, `/pay/terms` S pay.view · `GET /me/pay` own · `POST /pay/terms/agree`, `/pay/terms/end`, `/pay/extras/add`, `/pay/extras/remove`, `/pay/release`, `/pay/mark-paid` S pay.edit! · `POST /pay/hold` S pay.edit |
| Messages | threads and posts C, S messages.reply · templates S messages.campaign · `GET /me/consents`, `POST /me/consents/set` C · `GET /me/texts`, `POST /me/texts/set` C · `GET /people/consents?person_id=` S people.view · `POST /people/consents/set` S people.edit · `POST /marketing-emails/stop` P · `GET /marketing/campaigns`, `/campaigns/audience?campaign_id=`, `POST /marketing/campaigns/create`, `/change`, `/cancel`, `/test`, `POST /marketing/auto-emails/test` S marketing.edit · `POST /marketing/campaigns/schedule` S marketing.approve. `GET /public/emails/picture/<token>` P. Outside the API: `POST /u/<token>`, for the button of an email program |
| Video | `GET /videos` P or C · `GET /videos/watch?video_id=` P or C · `GET /videos/office`, `POST /videos/start`, `/check`, `/change`, `/usual`, `/bring-in`, `/remove` S offer.edit |
| Webinars and meetings | `GET /webinars`, `POST /webinars/sign-up` P · with a link from an email: `POST /live/enter`, `/host-is-here`, `/invite`, `/trouble`, `/cannot-come`, `/gift` · `GET /live/office`, `/live/guests?live_event_id=`, `POST /live/plan`, `/live/change`, `/live/stop` S schedule.edit |
| Marketing | `GET /marketing/calendar`, `/networks`, `/channels`, `/plans`, `/plans/result`, `/ideas`, `/posts` S marketing.edit · channels, plans, ideas: create, change, archive S marketing.edit · `POST /marketing/channels/set-posting-times` S marketing.edit · `POST /marketing/posts/create`, `/change`, `/ask-approval`, `/move`, `/cancel`, `/mark-posted` S marketing.edit · `POST /marketing/posts/approve`, `/send-back` S marketing.approve · `POST /me/arrivals/note` C · `GET /marketing/codes`, `/codes/results`, `POST /marketing/codes/set-plan` S marketing.edit · `GET /marketing/referrals` S marketing.edit, `POST /marketing/referrals/set-offer` S offer.edit · `GET /marketing/links`, `POST /marketing/links/create`, `/change` S marketing.edit · `GET /marketing/media`, `POST /marketing/media/change`, `/remove` S marketing.edit · `POST /marketing/media/file?title=` (the bytes of a picture), `GET /marketing/media/file?media_id=` S marketing.edit · the same with `/marketing/media/small?media_id=` for the small copy S marketing.edit · `GET /marketing/feeds`, `/feeds/posts?feed_id=`, `POST /marketing/feeds/create`, `/change`, `/hide`, `/remove` S marketing.edit · `POST /marketing/media/clips/start`, `/part?upload_id=&number=` (bytes), `/finish?upload_id=` S marketing.edit · recipes: list, create, change S marketing.edit · `POST /posts/import` (CSV) S marketing.edit · `GET /inbox`, `POST /comments/{id}/reply` S messages.reply |
| Tests | `GET /marketing/experiments`, `/marketing/experiments/foresee`, `POST /marketing/experiments/create`, `/change`, `/pause`, `/cancel` S marketing.edit · `/start`, `/decide` S marketing.approve · `GET /public/experiments/choose`, `POST /public/experiments/seen`, `/goal` P |
| Flags | `GET /flags`, `/flags/history`, `/flags/try`, `/flags/rules` for a website's own server, `/flags/segments`, `/flags/segments/named`, `/flags/plans`, `/flags/triggers`, `POST /flags/create`, `/change`, `/segments/save`, `/remove`, `/name`, `/plans/create`, `/plans/cancel` S marketing.edit · `POST /flags/plans/approve`, `/triggers/create`, `/triggers/remove` S marketing.approve · `POST /flags/set` S marketing.edit in the test environment, marketing.approve in the live one · `POST /flags/state` S marketing.approve · `GET /flags/evaluate` P. Outside the API: `POST /t/<secret>`, for a service that turns a flag on or off |
| Site | pages, menu, theme, redirects: list, change S site.edit · `POST /site/preview` S site.edit · `POST /site/publish`, `/site/go-back` S site.publish · `GET /sites` S company.edit · `POST /sites/create`, `/change` (origins, what is allowed there), `/remove` S company.edit! · `POST /sites/session/start`, `/finish`, `/renew`, `/end`, `GET …/who` P, from a listed origin only · `GET /sites/session/asked` P, `POST …/allow` C, for our own page · `POST /auth/sessions/end-on-site` C · `GET /public/sites/here` P · `GET /public/snapshot.json`, `/public/feeds/show`, `/public/feeds/picture` P |
| Enquiries | `POST /inquiries` P · list, assign, answer, close S messages.reply |
| Team | shifts, swaps, time entries, availability S team.edit or own · playbooks S tasks.edit |
| Agents | `GET /agents/asked`, `POST /agents/allow` C with a fresh sign-in · `GET /agents/grants`, `POST /agents/grants/end`, `/agents/grants/stop-all` C own, or all with company.edit · `POST /agents/keys/create`, `/agents/programs/add` S company.edit! · `GET /agents/programs`, `POST /agents/programs/remove` S company.edit · `GET /change-sets`, `/change-sets/one`, `POST /change-sets/propose`, `/apply`, `/refuse` C, each change by its own permission and sign-in · `GET /events?after=` S · webhook targets S company.edit! |
| Agent sign-in | `/.well-known/oauth-protected-resource`, `/.well-known/oauth-authorization-server`, `/oauth/authorize`, `/oauth/token`, `/oauth/revoke` |
| Sign-in for websites with a server (OpenID Connect) | `/oidc/.well-known/openid-configuration`, `/oidc/authorize`, `/oidc/token`, `/oidc/userinfo`, `/oidc/revoke`, `/oidc/keys`, `/oidc/sign-out` · for our own pages: `GET /sites/openid/asked`, `/sites/openid/sign-out` P, `POST /sites/openid/allow` C |
| MCP | `POST /mcp`, outside `/api/v1` |
| Reports | `GET /reports/attendance?from&until&studio_id`, `GET /reports/retention` S reports.view · `GET /reports/people?number` S reports.view and people.view: who is behind a number · `GET /reports/sales`, `GET /reports/orders?number&product_id` S reports.view and money.view: what was sold, and the orders behind a number · `GET /me/report-email`, `POST /me/report-email/set` S reports.view: the numbers by email |
| Hours | `GET /time-cards/one`, `POST /time-cards/lines/save`, `/lines/remove`, `/send` S own (tasks.edit), or for others team.view to see and team.edit to write · `GET /time-cards`, `/time-cards/pay-hours` S team.view · `POST /time-cards/approve`, `/give-back`, `/limits`, `/pay-period` S team.edit |
| Tasks | `GET /board`, `/tasks/one`, `/tasks/closed`, `POST /tasks/create`, `/change`, `/move`, `/postpone`, `/comment`, `/projects/create`, `/projects/change` S tasks.edit · `GET /board/week-plan` S own (tasks.edit), or team.view for others · `GET /me/board-emails`, `POST /me/board-emails/set`, `GET /me/calendar`, `POST /me/work-hours/set` S tasks.edit, one's own · finishing what needs a review S tasks.approve · `POST /board/set-up` S tasks.approve for the whole company |
| Team roles | `GET /team`, `GET /roles` S roles.edit · `POST /team/give-role` (a first role, and that of an owner, goes with the email that opens the account), `/team/take-role`, `/roles/create`, `/roles/change`, `/roles/archive` S roles.edit! |
| Client levels | `GET /client-levels` S people.view · `POST /client-levels/create`, `/rename`, `/order`, `/archive` S company.edit · `POST /client-levels/give`, `/end` S people.edit |
| Settings | company S company.edit! · `GET /connections`, `POST /connections/finish` S connections.edit · `POST /connections/start`, `/disconnect` S connections.edit!, or tasks.edit for one's own calendar · `GET /card-accounts`, `POST /card-accounts/connect`, `/disconnect` S connections.edit! · `GET /text-accounts`, `POST /text-accounts/check`, `/limit` S connections.edit; `/connect`, `/disconnect` S connections.edit! · `GET /card-readers`, `POST /card-readers/place`, `/remove` S connections.edit · `GET /variables` S connections.edit; `POST /variables/save`, `/remove`, `/deployments/forget`, `/test-key/make`, `/test-key/remove` S connections.edit!; `/variables/for-test` for a test deployment with its key (section 22) |
| Import | `GET /imports/one`, `/imports/rows` S company.edit · `POST /imports/start`, `/imports/files/start`, `/imports/files/part`, `/imports/files/set`, `/imports/names`, `/imports/run`, `/imports/cut-over`, `/imports/connect`, `/imports/disconnect` S company.edit! · `GET /people/past-visits` S people.view |
| Export | `GET /exports` S company.edit · `GET /exports/rows`, `/exports/tables`, `POST /exports/start` S company.edit! |
| Upkeep | `GET /upkeep/health`, `/upkeep/effects`, `/upkeep/jobs` S upkeep.view · `POST /upkeep/effects/{id}/settle` S upkeep.act! · `GET /upkeep/backups`, `/upkeep/backups/compare` S upkeep.act · `POST /upkeep/backups/make`, `/upkeep/backups/try` S upkeep.act! |
| Live updates | `GET /live-updates` (WebSocket) C, S · `POST /live-updates/ticket` C, with the phone apps |
| Webhooks in | `POST /hooks/{connection_id}` checked by signature, `HEAD` and `POST /hooks/old/{connection_id}` for the notices of a system that a studio leaves, checked in the same way, `POST /hooks/answers/{import_id}` for what that system told the studio's website, with a key of its own, and `POST /hooks/texts/{merchant_id}.{mark}` for answers to texts, known by the mark; both outside `/api/v1` |

## Roles

| Permission group | Owner | Admin | Manager | Front desk | Instructor | Bookkeeper | Marketer |
|---|---|---|---|---|---|---|---|
| Company, connections, roles, import, export, backups | all | all but owners | | | | | |
| Schedule and offer | all | all | studio | view | own classes | | view |
| Clients | all | all | studio | studio, no sensitive notes | people in own classes: name, notes for instructors | names on orders | name, email, tags |
| Bookings and check-in | all | all | studio | studio | own classes: who comes, check-in | | |
| Desk sales | all | all | studio | studio | | | |
| Refunds | all | all | studio | later: up to a set amount | | refunds | |
| Pass changes | all | all | studio | later: up to a set amount | | | |
| Money and reports | all | all | studio | | | all in scope | what plans and codes brought in, in scope |
| Pay | all | all | studio, view | | own statements | all in scope | |
| Messages and video | all | all | studio | reply | reply to own | | all in scope |
| Marketing, tests, site drafts | all | all | studio | | suggest a post | | all in scope |
| Approve posts, publish the site | all | all | studio | | | | if given |
| Shifts and time | all | all | studio | own | own | view | |
| Tasks and projects | all | all | studio | studio | studio | studio | studio |
| Finish tasks that need a review | all | all | studio | | | | |

The table lives in `core::access` as data. A change to it is a reviewed diff. What comes next, such as allowances, a studio owner's role and relationships, is in [section 27](27-access.md).

**Three kinds of people** (Ryan, 2026-12-25):

- **Administrators:** owner and admin, always for the whole company. Only an owner makes another owner, and the last owner stays.
- **Employees:** the other roles above, each for one studio or for all. When none fits, the company makes its own role: a name and the permissions it picks from the list (`custom_roles`). It can never hold what is only for owners and admins, such as roles, connections and exports. Nobody can give a permission they do not have. An employee can hold several roles, and their powers add up.
- **Clients:** everyone else. They need no role for their own affairs. A company can have **client levels**, such as "Member" and "Gold", in an order. A level comes from a membership (each product may name one), or is given by staff with an optional last day. When a client has several, the highest counts. A level can open booking earlier, unlock a price, a video collection or a class, and be used in segments. It never gives a staff permission. Levels given by staff come in M1, those that come from a membership in M3.

## For other software and agents

The API above is the product's own, and it is public from the first release. Keys, agent sign-in, scopes, webhooks, the SDK, the CLI and the MCP server are in [section 15](15-agents-api-mcp.md).
