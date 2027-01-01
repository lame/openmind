# 31. No slow task holds up a studio

One object does everything of a company, one thing after the other. So while a long report is counted, nobody can book. This section says how long one piece of work may hold the database, and moves reports and analysis to a copy of their own, apart from the database that takes bookings. Ryan asked for both on 2026-12-31 ([#214](https://github.com/lame/openmind/issues/214)).

> **Status:** a design, with measurements on one computer. Nothing of it is built, and nothing here was tried at Cloudflare. What is unproven is [listed below](#not-proven-yet).

## In short

1. **"Async" alone does not help.** Work that waits for a network already lets others in. A statement that reads a million rows does not, whatever is written around it. Such work has to be cut into short steps, or be done somewhere else.
2. **A rule for the live database:** nothing holds it longer than 200 ms at once. A check runs every action and every timed job on a made-up studio, and fails when one breaks it.
3. **Reports get a copy of their own:** a second Durable Object with the same tables and the same SQL. Live changes reach it through the same stream that the [copy off site](https://github.com/lame/openmind/issues/219) uses, so that there is one stream and not two.
4. **The copy never decides anything.** Places in a class, credit, passes, sign-in and closing a month are always read from the live database.
5. **For a usual studio this is about the future.** With 31,500 bookings in a year, no action took longer than 200 ms here. With ten times as many, seven actions and one job did.

## What holds the database today

Each of the 559 actions and each timed job ran alone on a made-up studio, and the longest single transaction was timed. Plain SQLite, one computer with 4 cores, `main` at `c3e58452`. In Cloudflare's own runtime on the same kind of machine the longest report took up to twice as long.

| Work | A usual studio, 31,500 bookings | A large one, 294,000 bookings | Grows with |
|---|---|---|---|
| Report: clients who stay | 195 ms | 3.5 s | Every pass ever sold |
| Nightly check of the books | 130 ms | 2.4 s, once 4.7 s | The whole history |
| Income, costs and what is owed | 68 ms | 1.9 s | The whole journal |
| How many an automatic email would have reached | 42 ms | 0.9 s | Every client |
| Report: sales | 32 ms | 0.4 s | The days asked for |
| The people behind a number | 21 ms | 0.3 s | The days asked for |
| Report: attendance | 27 ms | 0.3 s | The days asked for |
| People who may be there twice | under 5 ms | 0.2 s | Every client |
| Ending old passes, each step | 160 ms | 170 ms | Nothing: a step of 200 is too large |
| Expenses | 8 ms | 0.2 s | The whole journal |
| All other work that ran | under 45 ms | under 120 ms | |

The [busiest-day test](https://github.com/lame/openmind/issues/211) measured what this one cannot: a backup of the large studio holds everyone up for 3 to 10 seconds, and a company with 20 studios waits 12 to 22 seconds for "clients who stay".

**Not every action did its work.** 238 of the 559 answered. Most of the others asked about something that the made-up studio does not have, so they ended early, and nothing is known about them. The steps of an import, joining two records, news to groups, the files for the accountant and the trial of a backup are not measured either. The check below has to give each of them something to do.

Two more things came out of reading the code. All timed jobs that are due run one after the other without a pause, so several short ones add up to a long wait. And section 1 already promises steps under 200 ms, but nothing checks it.

## The rule for the live database

**No transaction on the live database takes longer than 200 ms, for a studio with 300,000 bookings.** People do not notice that wait, and it is what section 1 promised.

There are four ways to keep it, in this order:

1. **Read less.** An index, or only the rows that the question is about. "Clients who stay" need not look at passes that ended years ago.
2. **Cut it into steps.** Each step is a transaction of its own that leaves everything right, writes down how far it came, and lets others in before the next. That is how imports work today. A step that is cut short is done again.
3. **Keep a sum,** where a list only grows. What a merchant has and owes at the end of a closed month never changes, so only later days have to be added.
4. **Ask the copy,** when the question is about many days or many people and nothing is decided by it.

Between two steps the object waits 10 ms, and after a longer one as long as it took. So bookings get at least half of the time.

### The check

A clock cannot be the judge: a busy build machine is slow, and inside a Worker the clock stands still while it computes. So the check counts the **steps of SQLite's own machine**, which are the same each time. Six different statements, each on both studios, took between 11,000 and 37,000 steps in a millisecond. So steps follow the time within a factor of about three, which is enough to tell 20 ms from 2 seconds. A budget of a million steps is at most about 90 ms here, and leaves room for a slower machine.

- A test fills a small made-up studio, and the same one at double the size. It runs every action and every job on both. An action without something to do in there fails the test, so none can hide.
- **It fails when a transaction needs more than its budget, or when the count nearly doubles with the size** and is not tiny. The second one finds work that grows with the history while it is still quick.
- What breaks the rule today is in a list with the number of an issue for each. The list may only get shorter, as with the [check of new SQL](https://github.com/lame/openmind/issues/199).
- Work that computes instead of reading, such as packing a backup, is not seen by this. It gets a limit of its own for each step, in bytes.

In a real instance, each transaction adds up the rows it read and wrote, which Cloudflare reports. One above the budget is counted with the name of its action, never with what was asked. The monitoring of v0.1 shows these and can warn. That is also how we learn that a company has outgrown its live reports.

### What changes for each

| Work | How it keeps the rule |
|---|---|
| Timed jobs | One job, then a pause, then the next. Ending passes does fewer at once. One that fails does not stop the others ([#114](https://github.com/lame/openmind/issues/114)) |
| Nightly check of the books | One account in each step: its sum in the journal and its sum in the tables belong together, and no others. Later it runs on the copy |
| Income, costs and what is owed | A sum for each closed month, and the open days live. Later the copy |
| Automatic emails: how many | In steps of 1,000 clients. Later the copy |
| People who may be there twice | In steps, or from the copy. Joining them is always live |
| Backup | In pages, each a short read, with the changes made meanwhile added at the end ([#108](https://github.com/lame/openmind/issues/108)) |
| First fill of the copy, and of the copy off site | The same reader in pages as the backup. It is built once |
| A new release that changes a large table | In steps too. It is part of the work on safe upgrades |

## Reports and analysis, apart

### Where the copy lives

| | A second Durable Object | Files in R2, read by Cloudflare's analytics SQL | A database elsewhere |
|---|---|---|---|
| Who sets it up | Nobody. It comes with the release | The company: a catalog, a pipeline and a token | The company |
| The reports we have | The same SQL, the same tests | Written again in another dialect | Written again in part ([29](29-data-store.md)) |
| How old the numbers are | Seconds | Minutes | Seconds |
| A client who is deleted | One `DELETE` | The query language is read-only, so files have to be rewritten | One `DELETE` |
| Room | 10 GB | No limit that matters | No limit that matters |
| Holds up bookings | No, if it has a thread of its own ([see below](#does-it-have-a-thread-of-its-own)) | No | No |

**The second object is the choice.** It is the only one that a studio hosting itself gets without doing anything, and the reports stay as they are. Files in R2 are right for many companies read together, or for billions of rows, and we have neither. The stream can feed such files later without a change to the live database.

With a PostgreSQL as the live database (after v0.1), long reads do not hold up bookings. There, reports can ask it directly, or a read replica of it. The code above the port does not see the difference.

### What is in it

Only the tables that reports read, and those which they point to: about 44 of 236, and by size about two thirds of the database. **Never** in it: sign-ins, sessions, keys, secrets, health answers, notes, the text of messages, addresses. A column that points to a table which is left out stays empty. The list is in the code, and a test fails when a report reads something else. A new table stays out until somebody adds it.

### How it stays current

1. Each change of the live database writes the changed rows into a list, in the same transaction, with a number that only rises. This is the stream of [#219](https://github.com/lame/openmind/issues/219).
2. **The copy asks for it.** "Everything after number n, at most so many rows." It does so when somebody opens a report, and every few minutes while there is something new. It writes the rows and the new n in one transaction, so asking twice does no harm.
3. It only ever shows the state after a whole transaction, never half of one.
4. Each reader keeps its own place. **When the copy falls too far behind, it is dropped and begins again,** so it can never fill the live database or stop a booking.

**How old the numbers are.** When a report is opened, the copy first catches up, for at most two seconds. On a usual day that means the numbers are of this moment. Every answer carries the time up to which it counts. The page shows it only when it is more than a minute ago: "Counted up to 14:05. Newer changes follow." The API always gives it.

### Who may see what

The live object decides, with the roles of this moment, and sends the copy the finished question: the studios, the days, what may be shown. The copy has no address of its own, knows no roles and can send nothing. If someone loses a role, the next question is refused, however old the copy is.

Each query says in the code where it is answered. Changes can not be sent to the copy at all: its type has no way to write.

| Always from the live database | From the copy |
|---|---|
| Places left, waitlists, booking, checking in | Attendance, clients who stay, sales, instructors, the people behind a number |
| A client's passes, memberships, credit and orders | The same numbers by email |
| Anything at the desk or at checkout | Income and costs over months |
| Closing a month, pay, refunds, files for the accountant | How many a group or an automatic email would reach |
| Who gets an email, at the moment it is sent | The nightly check of the books, and doubles |
| Sign-in, roles, settings | Later: sums by day, video minutes, bookings by campaign |

The files for the accountant stay live because they have to agree with a closed month. They are made in steps.

### When something happens

| What | What the copy does |
|---|---|
| **A client's data is deleted** | The deletes come through the stream like any change. The live database asks the copy to catch up at once, and the deletion counts as finished only when the copy has passed that number. If the copy can't be reached for a day, it is wiped and filled again |
| **A backup is restored, or the database goes back in time** | A new generation begins. The copy sees another name for it, wipes itself and fills again. Until then it gives no answer, rather than one from before |
| **A new release changes tables** | The stream has a mark at that place. The copy stops there, takes the same step, and goes on. If that fails, it wipes itself and fills again |
| **The copy is broken or away** | Reports say that they are not available for the moment. Booking, paying and the desk do not notice |
| **It is filled for the first time** | In pages, with pauses. The page says how far it is. Here, 2.5 million rows took 24 seconds without pauses, and no write took longer than 45 ms |
| **The company moves to another host** | The copy stays behind and is wiped. The new place fills its own |

It is never a backup, and is in none: it can always be made again from the live database. Each night the copy and the live database compare the number of rows and a sum for some of the tables, a few at a time. If they differ, the copy is filled again and the monitoring says so.

### Does it have a thread of its own

This decides if the separation works. Cloudflare's documentation says that several objects **of the same class** can share one thread, and then a long query in one holds up the others. It does not say so of two classes, and promises nothing.

On our own machine it can't be found out: there, all of a runtime shares one thread. A query of 1.7 seconds held up the live object for 1.6 seconds from the same class, from another class, and even from another Worker.

So:

- The copy gets a **class of its own**, as the trial of a backup has.
- **It is tried in a real account before anything is built on it** ([#131](https://github.com/lame/openmind/issues/131) opens one). That trial takes an hour: a long query there, and the time of short ones here.
- If they share a thread, the copy moves into a **Worker of its own**, from the same release. Then the installer uploads two. As the copy can be filled again, this can also be changed later.
- The copy keeps to short steps where it can (catching up, filling), so that little is lost even on a shared thread.

### What it costs

Each changed row is written once more to the list, and a second time in the copy, and the copy needs about two thirds of the room again. The list is paid for anyway by the copy off site. How much longer a booking takes with it is measured there, and has to stay within the [speed targets](07-frontend.md#speed-targets).

## What of it belongs in v0.1

**The rule does, the copy does not.** The proposal:

| | v0.1 | Right after |
|---|---|---|
| The rule, its check, and the list of what breaks it | Yes | |
| Jobs with pauses, smaller steps, the books checked in parts | Yes | |
| "Clients who stay" reads only the passes it needs | Yes | |
| The stream, with room for a second reader | Yes, for the copy off site | |
| The trial of two objects in a real account | Yes, with the first installation | |
| The copy, and reports from it | | Yes, first thing |
| The nightly check, statements and reach from the copy | | Yes |

The reason: v0.1 is one studio, and for a usual one each report is under the limit already, before any of this. The copy brings new ways to be wrong, such as old numbers and a second place to delete from, and whether it helps at all can't be known before the trial. The monitoring tells us when a studio comes near the limit.

## Not proven yet

- Everything at Cloudflare itself: above all the thread of its own, and how fast the copy fills there.
- How much the list of changes slows a booking.
- That SQLite's steps follow the time as well in Cloudflare's runtime as they do here.
- The work that the survey did not reach, listed above.
- A company with 20 studios. There even the copy needs 12 to 22 seconds for "clients who stay" as it is written now. Nobody waits behind it, but the person who asked does. So it needs sums by day, which the copy can keep for itself.

## Order of work

1. The check with its list, and the jobs with pauses.
2. The long ones on the list, one after the other, beginning with "clients who stay" and the books.
3. Backup in pages ([#108](https://github.com/lame/openmind/issues/108)) and the stream ([#219](https://github.com/lame/openmind/issues/219)), which share their reader.
4. The trial in a real account.
5. The copy: fill, catch up, compare, wipe. Then the reports, each tested by asking both and getting the same answer.
6. Deleting a client, restoring and upgrading, each tested with the copy behind.
