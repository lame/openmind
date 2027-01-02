# 3. Data model

The full tables are in [schema.sql](schema.sql) (the instance) and [control-schema.sql](control-schema.sql) (the managed service only, for what is not built yet: it loads after `crates/cloud/migrations`). Both files load in SQLite with every foreign key resolving. This page explains what the SQL cannot.

## Map

| Area | Tables |
|---|---|
| Company and places | company, merchants, merchant_lines, studios, locations, rooms, tax_rates |
| People and access | people, person_photos, contact_points, person_words, guardianships, custom_roles, role_grants, client_levels, person_levels, auth_challenges, sign_in_blocks, passwords, passkeys, authenticators, recovery_codes, favorites, desk_computers, desk_pins, desk_turns, sign_in_providers, outside_identities, auth_sessions, devices |
| Client record | tags, person_tags, notes, forms, form_editions, form_answers, form_pages, files |
| Offer | services, service_tags, service_forms, series, course_runs, sessions, staff_profiles, session_staff, allocations, availability, substitution_requests, substitution_noes, service_teachers |
| Private sessions | appointment_options, appointment_rooms, appointment_staff, booking_orders, appointment_bills, booking_rules, fee_agreements, fees_due, fee_products, standing_appointments, appointment_requests, client_places |
| Bookings | bookings, own_check_ins, course_enrolments, room_rentals |
| Products and passes | products, prices, product_coverage, stock_moves, discounts, discount_uses, memberships, billing_periods, entitlements, entitlement_uses, entitlement_freezes |
| Money | orders, order_lines, payments, refunds, refund_parts, balance_lines, balance_reads, settled_disputes, payouts, payment_customers, payment_methods, card_readers, reader_payments, gift_cards, credit_moves |
| Books and pay | journal_entries, journal_lines, book_closings, book_checks, cash_counts, cash_banked, expenses, pay_agreements, pay_extras, pay_holds, pay_statements, pay_lines |
| Messages | consents, returned_mail, message_wishes, templates, campaigns, campaign_people, campaign_pictures, auto_emails, auto_email_offers, auto_email_pictures, auto_email_people, auto_email_promises, auto_email_answers, messages, threads, thread_posts |
| Video and live | videos, video_products, video_people, video_usual, live_events, live_guests, live_gifts |
| Connections | variables, test_deployments, test_key, connections, calendar_links, own_calendars, task_blocks, audience_links, audience_reads, folder_files, webhook_receipts |
| Marketing hub | channels, posting_times, marketing_plans, ideas, social_posts, social_measures, social_comments, social_replies, media_items, small_pictures, media_tags, social_feeds, social_feed_hidden, social_feed_items, short_links, plan_codes, link_codes, recipes, recipe_runs |
| Experiments | experiments, experiment_moving, experiment_versions, experiment_units, experiment_days |
| Flags | flags, flag_settings, flag_segments, flag_segment_keys, flag_two_people, flag_plans, flag_triggers |
| Sites | sites, hosted_sites, site_rebuilds, site_sessions, site_challenges, openid_codes, site_orders, box_orders, box_bills, box_payments, card_declines, try_out, site_pages, site_releases, site_redirects, inquiries |
| Agents and software | api_clients, api_grants, api_tokens, auth_codes, change_sets, webhook_targets |
| Staff administration | shifts, time_entries, playbooks |
| Board | board_settings, task_lanes, task_kinds, projects, tasks, task_log, board_emails, work_hours |
| Growth and tracking | visits_web, plan_arrivals, attributions, referral_offers, referral_codes, referrals, report_emails, older_browsers, browser_days |
| Import and export | imports, import_files, import_rows, import_names, split_passes, practice, practice_readings, old_notices, unheard_bookings, old_answers, old_answer_keys, past_visits, past_sales, exports |
| Engine room | started_forms, left_out_steps, effects, jobs, command_receipts, events, event_readers, erasures, erased_marks, erasure_errands, backups, restores, support_access, schema_steps, schema_readers |

## Choices worth knowing

**Everyone is a person.** A client who starts teaching gets a role, not a second record. An address may be shared by a family, but only one person signs in with it. A child has no sign-in; a guardian books for them.

**Merchant, studio, location.** The merchant is who gets the money. A single studio has one of each. A franchise has a merchant per franchisee, and roles limited to a studio.

**Facts are added, not edited.** Pass uses, stored value, journal entries and events are append-only. Balances are sums. A cached balance is not stored until a measurement shows it is needed.

**Who checked in by themselves** is in `own_check_ins`, one row for a booking. It counts only while its `at` equals `checked_in_at` of the booking. So nobody has to delete it: when staff undo the check-in, or do it again, the two differ. A restore carries it over where it carries the check-in.

**Agreements are copied.** An order line keeps the price it used. A membership keeps the terms agreed that day. Changing a product never changes what someone already bought.

**JSON columns** hold whole typed values that are read and written together, each with a version number inside: `{"v": 2, ...}`. A value without a number has the first shape. The Rust type has an upgrade function from every older version. Nothing filters or sorts by what is inside one. If a report needs a value, it becomes a column.

**Checks the database makes.** Enums, "exactly one of these two", one live booking per person and session, one period per membership, one journal entry per source. The rules check first and give a good reason. The database is the second lock.

**Checks the code must make**, inside the transaction, with a test each: capacity, no overlap in `allocations`, entries that sum to zero, uses left never below zero, credit never below zero, refunds never above the payment. Triggers repeat the money ones.

`INSERT OR REPLACE` is not used anywhere in the store; a test searches the statements for it.

## Reading and writing

- Repositories are in `store`, one module per area. They return `core` types, never rows.
- SQL is `&'static str`, with bound values only. No query text is built from input. Filters choose between fixed statements or fixed fragments.
- A statement binds at most 100 values (a platform limit), so lists are passed as one JSON array and read with `json_each`.
- A statement joins at most five selects with `UNION`, also a platform limit. More obstacles or counts go into one row with a column for each. The database of the fast tests has the same limits, so a statement that Cloudflare would refuse fails there too.
- Lists use a cursor, `(sort value, id)`, and return at most 100 rows.
- A test runs the actions and timed jobs on a small studio and on one of double the size, counts SQLite's steps, and fails when something would hold a large studio up for long ([section 32](32-slow-work.md#the-check)).

## Changing the schema

Migrations are numbered SQL files with a hash, run once each inside a transaction when the object wakes with a newer release. Beside `schema_steps`, the runner keeps `schema_readers` with the oldest step count a release must know to read this database. It lets an older release open a newer database when the steps it knows are unchanged and that count is not above its own; raise it only when a step takes away or changes something older code reads, a release after the last code that read it.

Besides that:

1. **Two-step changes.** Release N adds and writes both shapes; release N+1 removes the old one. So a release can always be rolled back by one.
2. **A way back is kept first.** Before the first step of a release runs on a database that holds something, the object asks Cloudflare for its bookmark of this moment and writes it to the bucket, as `upgrades/<steps before>-<steps after>.json`: the bookmark, the time, the release that is about to run, the steps before and after, and the newest event. It is not kept in the database, because that goes back in time with it. If it can't be written within 20 seconds, no step runs: everyone who waited hears that Openmind is unavailable, the next request tries again, and the installer puts the release before back at the first such answer. A new database needs none. The upkeep door, `upgrade` and `doctor` show the one from before the last steps that ran. A move to another instance leaves them behind, because only the same database understands them. What one can do with it is in [section 9](09-hosting.md#backups).
3. A change that must read or rewrite a large table is a job with a cursor, or a table beside it, not a migration. That includes **adding a column**: SQLite reads the whole of a strict table for it, whatever the column is. `tools/upgrades/large.ts` lists the large tables with the rows that the largest company may have.
4. Every step is tested in a database whose tables all have rows, so it is as if a company came from each older version (`tools/upgrades/walk.test.ts`). The test counts what each step throws away. The shape after the last one is compared with `schema.sql`.
5. All steps of a release run in one transaction. If one fails, the database is exactly as before, and nobody can use the new release: it answers that it is unavailable until another one is installed. The installer and the managed service put the release before back by themselves when the new one says that it can't open the database, or does not answer within five minutes. Whoever installed with the button goes back by hand, in the Cloudflare dashboard.
6. **What could lose data, hold everyone up or make an upgrade fail is refused** in the commit hooks, unless [risky-steps.md](../risky-steps.md) says why it is right. That covers the steps, and the settings of each Worker that keeps data: deleting or renaming the class of the object deletes the database or leaves it behind. That list also has the safe ways.
7. A step that went out with a release never changes, because each database keeps its hash and refuses another. `released.txt` beside the steps holds those, and no package is made before it is complete.
8. A step is SQL alone, and comes out the same each time: no chance, no clock. So a copy of the database elsewhere can run it too.

**How long it may take.** While the steps run, everyone waits. All of an upgrade together get 10 seconds in the largest database, counted for someone who skipped releases and gets many at once. Cloudflare stops an object after 30 seconds of work, unless its settings say otherwise; then nothing has changed, and the next request begins again. `npm run load:upgrade` measures it. On 2026-12-31, with 130,000 bookings (806 MB), all 98 steps took 6.8 seconds, 6.1 of them in the one that made `time_lines` anew. That table pointed to itself without an index, so each row that was taken away read all of it. It has one now, and a test refuses the next table like it. With 1.3 million bookings (8 GB) one new column on `events` takes 18 seconds. These are times of SQLite on a machine with 4 cores, not of Cloudflare.

## How long things are kept

| Data | Default | Who can change it |
|---|---|---|
| Bookings, orders, journal | As long as the company exists | Law decides; not a setting |
| Message text | 180 days, then only that it was sent | Company |
| Web visits | 400 days | Company |
| Which plan brought a client in | 400 days | Fixed |
| Forms that were signed, with their answers and the scans of paper | Until the client is erased. Ryan decided that on 2027-01-01 | Nobody |
| Guests of webinars and meetings, and when they were in the room | 90 days, then only counts. Cloudflare's own record of a past session keeps the first name and the times ([section 26](26-video-live.md)) | Fixed |
| Events | 400 days in the database, then R2 archive for 7 years | Company |
| Command receipts | 30 days, because an answer can name a person | Fixed |
| Import rows (raw outside records) | 60 days after cut-over | Company, shorter |
| Visitors in a test | 30 days after the test ends, then only daily counts | Fixed |
| Social comments | 400 days | Company |
| The note of a class that needed a substitute | Until someone has it, or nobody is looked for any more | Fixed |
| Backups | 30 daily, 12 monthly | Company |

## Forgetting a person

An owner or admin of the company erases a client with `POST /people/erase`, and a client erases themself with `POST /me/erase`. Both need a strong sign-in and the full name of the record typed again. No agent and no program can do it, or propose it. It cannot be undone.

**What has to be settled first.** `GET /people/erasure` says it, and `erase` refuses until it is done: a role or work for the studio, now or before; a membership, as member or payer; a booking, a wait, a course, a standing time or a request that is still open; an order or fee to pay; a payment, refund or card under way; a pass with visits left, or credit; someone they look after who has no other guardian; and an import that is in the middle of its work. Nobody loses money or a place by a slip this way, and the books need no entry for it.

**What goes,** all in one transaction, for the record and for every record that was joined into it: contact points, search words, notes, forms and answers, everything about signing in, levels, tags, consents and wishes, family ties, places, requests, guests of webinars and videos, texts, emails that wait or went out, answers of the practice and notices of the old system, import rows with the import files they came in, saved cards, answers to requests that name them, and more. The list is `ERASES` in `crates/store/src/repos/erasing.rs`. What only names them in a text is looked for before, in steps (`erasing/traces.rs`, [section 32](32-slow-work.md#deleting-a-client)). **A test fails for each new column that points to a person until somebody decided about it,** and for each column whose name says that it can hold a name, an address or JSON.

**What stays, with no name.** The row in `people` stays with the name "Erased client", in the language of the company, with the state `erased` and without birth date, pronouns or studio. Orders, payments, refunds, passes, visits, bookings and the journal stay and point to it, because the law asks a business to keep its books. So the books add up as before. Reasons, notes and numbers of the old system on them are cleared.

**What only a person can clear.** Someone may have typed the name into a task, a note about another client, a line about pay or an expense. The screen lists these, and staff change them by hand. It does not find a name in other free text, such as a public note of a class. In logs and proposals that go by themselves, their whole name counts also inside a longer word: a remark about someone else may go, but none about them stays. An address that someone else has too is left alone, also at Mailchimp.

**What other companies hold.** Each thing becomes a row in `erasure_errands`: the customer at Stripe with their cards, the member at Mailchimp (deleted for good there, not archived), each text at Twilio, and each file in the bucket. `EraseOutside` works them off and deletes the row. What fails is tried again each day, and a service that is down does not hold up the others. A text or a member that was on its way while they were erased becomes such a row too. An errand at a service that was disconnected is dropped, because we cannot reach it any more. The studio's own servers hear `person.erased` with the id. Google gets no client from us: neither calendars nor sums in Drive name one.

**After a restore.** An old backup still has the person. So:

- `erasures` says who was erased. For each of them the bucket also gets a sealed note, `erasures/<person_id>`, because a lost database can say nothing. The job `NoteErased` writes it at once, and tries again after a fault. The list in the settings says for whom it is not there yet.
- A restore carries over `erasures`, reads the notes, and as its very last step erases each of them again in the same transaction. What the old copy still has open for them is closed first, because it was settled before they were erased: memberships end, bookings are cancelled, a membership they paid for somebody else waits for a card. A pass or credit that the copy still has stays on the record without a name, and a person decides about it. A bill they never paid is let go of, and is no income. One entry in the books makes up for it, as for what else a restore carries over. If the notes cannot be read, nothing is restored.
- Cloudflare can set the database back by itself, without our code. So each night, before the backup, the notes are compared with the table, and whoever is missing is erased again in the same way, with its entry in the books.
- Whatever is carried over by a restore must come before that last step. What it clears first, such as the addresses of today's people, it must leave alone for who was erased: the last step finds what the copy has under their addresses.

**An import does not bring them back.** `erased_marks` keeps keyed hashes of their number in the old system of that merchant, and of each address together with the given name. They cannot be read back. A row or notice with such a mark is passed over without trouble. Rows that an import had read before go when the client is erased, and each night again. Someone who comes back is added as a new client, and is then found by the import as anyone else. A row that is linked to someone who is here is left alone.

**Backups made earlier keep the details until they expire:** 30 days, and the first of a month a year. The screen says so. Stored answers to requests go after 30 days, for everybody.

**Taking one's data along.** The account page puts what `/me/*` answers into one file, in the browser. It has the last visits and the last 50 orders; the rest staff put together from the client's page or the full export.

## Reports

Reports are counted from the bookings, passes, memberships and orders each time someone asks. No sums are kept, so a correction shows at once, and nothing has to be rebuilt.

This was measured in SQLite on a machine with 4 cores. For a studio with 63,000 bookings in two years, a year of attendance takes 19 ms, a year of new clients 43 ms and the passes that ended 0.2 seconds, also with 2 million visits brought over from the system used before. For 20 studios with 1.3 million bookings and 117,000 passes together, it is 0.5, 1 and 3.5 seconds. What was sold and what visits were worth take 0.4 and 1.3 seconds there, with 292,000 orders in the year. These are the times of the whole reading. It is done in short pieces with pauses, so bookings go on meanwhile, and the answer takes about twice as long ([section 32](32-slow-work.md)). A company of that size needs sums by day to get it quicker. They can be kept without changing what the reports answer. PostgreSQL, the other choice for such a company, does not count faster ([section 29](29-data-store.md)). A report covers at most a year. Section 32 also plans a copy for reports.

When a pass was over is counted too, because the last day of some passes only follows from their first visit. For that, this one statement reads from `terms_json` how long a pass lasts. If that value gets a new shape, the statement changes with it.

What each number means:

- **A visit** is a booking marked as attended. In a studio that marks nobody, whoever booked counts as there a day after the session. Until then the booking counts as not marked. Days that are still to come are left out, and the answer says which days it is about.
- **Only sessions that are over count.** Classes that were called off are counted on their own. Private sessions have no share of places used. When a client cancels one late, it is called off, and still counts as a late cancel.
- **A new client** had the first visit ever, at any studio of the company or in the system used before, in these days. They **came back** if they had a visit on a later day, at most 30 days after. Those who still have time to are left out of the share.
- **A member who joined** was none the day before, in the studios that are looked at. One who **left** has none the day after.
- **A pass ended for good** if no other pass or membership of the client lasted longer. Single visits do not count as passes. It counts for the studio of its last visit. One that was never used counts for the studio that sold it, brought it over, or is the client's own. It is not held against earlier days, because those clients had longer to buy another.
- **Held against:** the same days as many months earlier if the first day is the first of a month, so a month is held against the month before. Otherwise as many days right before.
- **Imported visits** decide who is new and who came back. They are in no number about sessions, because the old class is not here. One whose outcome the old system did not say counts as a visit. The page says how many there were.

- **Sold** is what was paid for in these days, after discounts, without tax and tips. An order counts on the day all of it was paid. A gift card is not a sale yet: it counts on its own, and what is bought with it counts as sold. Sales brought over from the system used before are left out, because the journal does not have them either.
- **Paid back** counts on the day of the refund, also for an older sale. It is not taken off what was sold, and holds no tax, tips or gift cards.
- **What visits were worth** is each visit's share of the pass or price that paid for it, on the day of the session. What was paid after a deposit is in it, a fee is not. That is how it is told by service and by instructor. A membership or a pass without a limit is not paid by the visit, so its visits are worth nothing here. A late cancel that used up a visit is in it.
- **Studios with different currencies** are never added up. The page then asks for one studio, and the email says so instead of a sum.

`report_emails` holds who wants the numbers by email, how often and for which studio. The email comes from 7:00 on, one person a minute, in the studio's time zone, two mornings after the last day: by then a visit that nobody marked counts as one. So a week comes on Tuesday and a month on the 2nd. What the person may see is looked up again when it is sent, and no client is named. It is for staff, so it also comes before a studio is open and while it is paused. It does not count the passes that ended, which takes the longest.

Each number has one sentence of explanation on the page. A made-up year is counted a second time by a test, with nothing but lists, and both must agree.

Later: earned revenue by month, pass value outstanding, video minutes, message opens and bookings by campaign.
