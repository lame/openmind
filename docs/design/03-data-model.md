# 3. Data model

The full tables are in [schema.sql](schema.sql) (the instance) and [control-schema.sql](control-schema.sql) (the managed service only). Both files load in SQLite with every foreign key resolving. This page explains what the SQL cannot.

## Map

| Area | Tables |
|---|---|
| Company and places | company, merchants, studios, locations, rooms, tax_rates |
| People and access | people, contact_points, person_words, guardianships, custom_roles, role_grants, client_levels, person_levels, auth_challenges, passwords, passkeys, authenticators, recovery_codes, sign_in_providers, outside_identities, auth_sessions, devices |
| Client record | tags, person_tags, notes, forms, form_editions, form_answers, files |
| Offer | services, service_tags, service_forms, series, course_runs, sessions, staff_profiles, session_staff, allocations, availability, substitution_requests, substitution_noes, service_teachers |
| Private sessions | appointment_options, appointment_rooms, appointment_staff, booking_orders, appointment_bills, booking_rules, standing_appointments, appointment_requests, client_places |
| Bookings | bookings, course_enrolments, room_rentals |
| Products and passes | products, prices, product_coverage, stock_moves, discounts, discount_uses, memberships, billing_periods, entitlements, entitlement_uses, entitlement_freezes |
| Money | orders, order_lines, payments, refunds, refund_parts, balance_lines, balance_reads, payouts, payment_customers, payment_methods, gift_cards, credit_moves |
| Books and pay | journal_entries, journal_lines, book_closings, book_checks, cash_counts, cash_banked, expenses, pay_agreements, pay_statements, pay_lines |
| Messages | consents, suppressions, message_wishes, templates, campaigns, campaign_people, messages, threads, thread_posts |
| Video and live | videos, collections, collection_videos, video_progress, live_rooms, live_visits |
| Connections | variables, test_deployments, test_key, connections, calendar_links, audience_links, audience_reads, folder_files, webhook_receipts |
| Marketing hub | channels, posting_times, marketing_plans, ideas, social_posts, social_measures, social_comments, social_replies, media_items, small_pictures, media_tags, social_feeds, social_feed_hidden, social_feed_items, short_links, plan_codes, link_codes, recipes, recipe_runs |
| Experiments | experiments, experiment_moving, experiment_versions, experiment_units, experiment_days |
| Flags | flags, flag_settings, flag_segments, flag_segment_keys, flag_two_people, flag_plans, flag_triggers |
| Sites | sites, hosted_sites, site_rebuilds, site_sessions, site_challenges, site_orders, box_orders, box_payments, card_declines, try_out, site_pages, site_releases, site_redirects, inquiries |
| Agents and software | api_clients, api_grants, api_tokens, auth_codes, change_sets, webhook_targets |
| Staff administration | shifts, time_entries, playbooks |
| Board | board_settings, task_lanes, task_kinds, projects, tasks, task_log |
| Growth and tracking | visits_web, plan_arrivals, attributions, referral_offers, referral_codes, referrals, daily_measures |
| Import | imports, import_files, import_rows, import_names, past_visits, past_sales |
| Engine room | effects, jobs, command_receipts, events, event_readers, erasures, backups, support_access, schema_steps, schema_readers |

## Choices worth knowing

**Everyone is a person.** A client who starts teaching gets a role, not a second record. An address may be shared by a family, but only one person signs in with it. A child has no sign-in; a guardian books for them.

**Merchant, studio, location.** The merchant is who gets the money. A single studio has one of each. A franchise has a merchant per franchisee, and roles limited to a studio.

**Facts are added, not edited.** Pass uses, stored value, journal entries and events are append-only. Balances are sums. A cached balance is not stored until a measurement shows it is needed.

**Agreements are copied.** An order line keeps the price it used. A membership keeps the terms agreed that day. Changing a product never changes what someone already bought.

**JSON columns** hold whole typed values that are read and written together, each with a version number inside: `{"v": 2, ...}`. A value without a number has the first shape. The Rust type has an upgrade function from every older version. Nothing filters or sorts by what is inside one. If a report needs a value, it becomes a column.

**Checks the database makes.** Enums, "exactly one of these two", one live booking per person and session, one period per membership, one journal entry per source. The rules check first and give a good reason. The database is the second lock.

**Checks the code must make**, inside the transaction, with a test each: capacity, no overlap in `allocations`, entries that sum to zero, uses left never below zero, credit never below zero, refunds never above the payment. Triggers repeat the money ones.

`INSERT OR REPLACE` is not used anywhere in the store; a test searches the statements for it.

## Reading and writing

- Repositories are in `store`, one module per area. They return `core` types, never rows.
- SQL is `&'static str`, with bound values only. No query text is built from input. Filters choose between fixed statements or fixed fragments.
- A statement binds at most 100 values (a platform limit), so lists are passed as one JSON array and read with `json_each`.
- Lists use a cursor, `(sort value, id)`, and return at most 100 rows.
- A test runs `EXPLAIN QUERY PLAN` on every statement in the store and fails on a full scan of a table marked as large.

## Changing the schema

Migrations are numbered SQL files with a hash, run once each inside a transaction when the object wakes with a newer release. Beside `schema_steps`, the runner keeps `schema_readers` with the oldest step count a release must know to read this database. It lets an older release open a newer database when the steps it knows are unchanged and that count is not above its own; raise it only when a step takes away or changes something older code reads, a release after the last code that read it.

Besides that:

1. **Two-step changes.** Release N adds and writes both shapes; release N+1 removes the old one. So a release can always be rolled back by one.
2. A backup bookmark is taken before the first migration of a release.
3. A change that must rewrite many rows is a job with a cursor, not a migration.
4. Every migration is tested from every older version, with a filled database, and compared with `schema.sql`.
5. All steps of a release run in one transaction. If one fails, the database is exactly as before. Because of rule 1, the new code can read the old shape, so the instance answers reads, refuses changes with `upgrade_failed`, and tells its owner. The managed service goes back to the old release by itself; `upgrade` does the same for self-hosters.

## How long things are kept

| Data | Default | Who can change it |
|---|---|---|
| Bookings, orders, journal | As long as the company exists | Law decides; not a setting |
| Message text | 180 days, then only that it was sent | Company |
| Web visits | 400 days | Company |
| Which plan brought a client in | 400 days | Fixed |
| Health answers in forms | 730 days after the last visit, or after signing if they never came. That a form was signed stays | Later: company, shorter or longer |
| Live room visits | 90 days, then only counts | Company |
| Events | 400 days in the database, then R2 archive for 7 years | Company |
| Command receipts | 7 days | Fixed |
| Import rows (raw outside records) | 60 days after cut-over | Company, shorter |
| Visitors in a test | 30 days after the test ends, then only daily counts | Fixed |
| Social comments | 400 days | Company |
| The note of a class that needed a substitute | Until someone has it, or nobody is looked for any more | Fixed |
| Backups | 30 daily, 12 monthly | Company |

## Forgetting a person

`EraseSubject` runs as a job with steps, each safe to repeat:

1. Refuse if there is an open membership, unpaid order or future booking. The screen shows what to settle.
2. Remove contact points, search words, notes, forms, answers, messages, threads, devices, passwords, passkeys, authenticators, recovery codes, outside identities, levels, sessions, grants, video progress, arrivals from plans, files about them, consents, places, appointment requests, inquiries, and import rows with the raw import files. Titles, notes and comments of tasks can name anyone: the screen lists those with the person's name in them, also old titles in the log, and staff clear them by hand. Clear their name from gift card recipients, and cut the link to them in web visits and referrals.
3. Overwrite the name with "Erased client", clear birth date and pronouns, and set the state to `erased`. Orders and journal entries stay, pointing to a person with no details, because the law asks a business to keep its books.
4. Queue effects to remove them at each connected service that holds a copy.
5. Store a keyed hash in `erasures` and `suppressions`. After any restore, the job runs again for every hash, so an old backup cannot bring the person back.

Backups made earlier keep the details until they expire. The screen tells the person that date.

## Analytics

`daily_measures` holds one number for each studio, day, measure and dimension. A reader follows `events`, marks the days they touch, and rebuilds those days from the source tables. Any day can be rebuilt, so a bug in a measure is fixed by a rebuild.

First measures: bookings, attendance, fill rate, late cancels, no-shows, new clients, returning clients, first-visit conversion within 30 days, active members, members lost, sales by product, earned revenue, refunds, revenue by instructor and service, pass value outstanding, video minutes, message opens and bookings by campaign. Each has a one-sentence definition in the code, and the screen shows it.
