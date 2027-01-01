# Risky steps of the databases

A release brings the database of each company to its own shape when the company is next opened. Meanwhile
everybody waits, and what a step throws away is gone. So the check `safe upgrades` looks at each step and at the
settings of each Worker that keeps data. Whatever it finds here has to be listed below with the reason why it
is right, or the commit is refused. The check compares both ways: `tools/gates/check-steps.ts`.

## What it finds, and the safe way

| It says | What can happen | The safe way |
| --- | --- | --- |
| drops, renames (a table, a column, or a rule that something is there only once) | The release before this one still uses it, so nobody can go back to that release. What was in it is gone | Two releases. The first no longer reads it. The second takes it away, and sets `READABLE_FROM` to that step |
| reads all of | The table grows with the years (`tools/upgrades/large.ts`), and everyone waits while it is read. SQLite does that for **each added column**, because our tables are strict | A table beside it with the same key, for what is new. For an index: the same, or measure it and say here how long it took |
| changes rows of, deletes rows of | The same, and the old values are gone | The new code writes the new shape and reads both. A job with a cursor brings over the rest, a few hundred rows at a time |
| may find two alike in | The step fails in a company that has two alike, and that company cannot be opened | Look first, in the release before, and settle what is found. Or make the index on a new table |
| comes out differently each time | A copy of the database that runs the same step is no longer the same | Only what the rows say. What depends on chance or the time is written by the code |
| fails, does something unknown | It can't run, or the check can't tell what it does | Write it in a way that it knows, or teach it: `tools/gates/steps.ts` |
| deletes all data of, renames, gives away, no longer makes, has other data behind, is no longer called | Cloudflare deletes the databases, or an empty Worker stands beside the one with the data | There is none. Never do it to a Worker that holds data |

Measured with 1.3 million bookings and 4 million events, 8 GB, on a machine with 4 cores (`npm run load:upgrade`):
a column added to `events` takes 18 seconds, one added to `bookings` 11 seconds, or 2 once the computer holds the
table in memory. An index on `bookings` takes half a second, one on `events` 1 second, and changing each
booking 1 second. All steps of an upgrade together get **10 seconds** in a database of that size. Cloudflare stops
an object after 30 seconds of work, unless its settings say otherwise. Then nothing has changed, and it begins again at the next request.

## Why these are right

One row for each, as the check says it: where, what and the reason. Until the first release no database held
anything that had to be kept.

| Where | What | Why it is right |
| --- | --- | --- |
| `crates/cloud/migrations/0003_moves.sql` | drops `operations` | Before the first release |
| `crates/cloud/migrations/0003_moves.sql` | drops `operations (instance_id) WHERE state IN ('running','needs_person')` | Before the first release. A waiting one counts too now |
| `crates/store/migrations/0019_sold_products.sql` | reads all of `entitlements` | Before the first release |
| `crates/store/migrations/0019_sold_products.sql` | reads all of `order_lines` | Before the first release |
| `crates/store/migrations/0020_waiting_and_earned.sql` | reads all of `bookings` | Before the first release |
| `crates/store/migrations/0023_payments.sql` | reads all of `orders` | Before the first release |
| `crates/store/migrations/0023_payments.sql` | reads all of `order_lines` | Before the first release |
| `crates/store/migrations/0025_memberships.sql` | reads all of `orders` | Before the first release |
| `crates/store/migrations/0026_standing_times.sql` | drops `standing_appointments` | Before the first release. Nothing ever wrote to the first draft of it |
| `crates/store/migrations/0026_standing_times.sql` | reads all of `sessions` | Before the first release |
| `crates/store/migrations/0026_standing_times.sql` | drops `standing_appointments.state` | Before the first release. Nothing ever wrote to the first draft of it |
| `crates/store/migrations/0027_plan_arrivals.sql` | reads all of `bookings` | Before the first release |
| `crates/store/migrations/0030_sent_back.sql` | reads all of `payments` | Before the first release |
| `crates/store/migrations/0031_saved_cards.sql` | may find two alike in `payment_methods` | Before the first release |
| `crates/store/migrations/0035_courses.sql` | drops `course_runs` | Before the first release. Nothing ever wrote to the first draft of it |
| `crates/store/migrations/0035_courses.sql` | reads all of `sessions` | Before the first release |
| `crates/store/migrations/0035_courses.sql` | drops `course_runs.product_id` | Before the first release. Nothing ever wrote to the first draft of it |
| `crates/store/migrations/0047_codes_in_plans.sql` | reads all of `discount_uses` | Before the first release |
| `crates/store/migrations/0070_linked_apps.sql` | drops `auth_challenges` | Before the first release. Its rows live for minutes, and whoever was signing in starts again |
| `crates/store/migrations/0070_linked_apps.sql` | drops `connections` | Before the first release |
| `crates/store/migrations/0082_import_speed.sql` | reads all of `import_rows` | Before the first release |
| `crates/store/migrations/0082_import_speed.sql` | changes rows of `imports` | Before the first release |
| `crates/store/migrations/0082_import_speed.sql` | reads all of `past_visits` | Before the first release |
| `crates/store/migrations/0082_import_speed.sql` | reads all of `past_sales` | Before the first release |
| `crates/store/migrations/0085_joining.sql` | reads all of `people` | Before the first release |
| `crates/store/migrations/0086_direct.sql` | may find two alike in `connections` | Before the first release |
| `crates/store/migrations/0090_referrals.sql` | renames `credit_moves` | Before the first release |
| `crates/store/migrations/0091_reports.sql` | reads all of `memberships` | Before the first release |
| `crates/store/migrations/0091_reports.sql` | reads all of `past_visits` | Before the first release |
| `crates/store/migrations/0092_report_sales.sql` | reads all of `orders` | Before the first release |
| `crates/store/migrations/0096_texts.sql` | may find two alike in `connections` | Before the first release |
| `crates/store/migrations/0110_lines.sql` | reads all of `import_rows` | Before the first release |
| `crates/store/migrations/0151_accounts.sql` | renames `auth_challenges` | Before the first release |
| `crates/store/migrations/0155_postponed_tasks.sql` | changes rows of `tasks` | Before the first release |
| `crates/store/migrations/0156_time_to_the_minute.sql` | reads all of `time_lines` | Before the first release |
| `crates/store/migrations/0156_time_to_the_minute.sql` | drops `time_lines` | Before the first release. One like it must not go out again: the table pointed to itself without an index, so 10,000 rows took 6 seconds and 100,000 would take 10 minutes |
| `crates/store/migrations/0158_own_calendars.sql` | may find two alike in `connections` | Before the first release |
| `crates/store/migrations/0205_who_opens.sql` | reads all of `contact_points` | Before the first release |
| `crates/store/migrations/0205_who_opens.sql` | changes rows of `payment_customers` | Before the first release |
| `crates/store/migrations/0205_who_opens.sql` | reads all of `form_answers` | Before the first release |
| `crates/store/migrations/0230_replaced_lines.sql` | reads all of `time_lines` | Takes 38 milliseconds with 100,000 lines. Without it, a restore of as many would take minutes |
| `crates/store/migrations/0240_short_reads.sql` | reads all of `booking_orders` | All of 0240 takes 28 milliseconds in the tenth of the largest database, so about 0.3 seconds in all of it. Without it each payment of a booking read all of them |
| `crates/store/migrations/0240_short_reads.sql` | reads all of `command_receipts` | All of 0240 takes 28 milliseconds in the tenth of the largest database, so about 0.3 seconds in all of it. Without it the old ones are found only by reading all |
| `crates/store/migrations/0240_short_reads.sql` | reads all of `auto_email_people` | All of 0240 takes 28 milliseconds in the tenth of the largest database, so about 0.3 seconds in all of it. Without it each of these emails read all that were ever sent |
