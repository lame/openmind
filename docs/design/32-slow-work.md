# 32. No slow task holds up a studio

One object does everything of a company, one thing after the other. So while a long report is counted, nobody can book. This section says how long one piece of work may hold the database, and moves reports and analysis to a copy of their own, apart from the database that takes bookings. Ryan asked for both on 2026-12-31 ([#214](https://github.com/lame/openmind/issues/214)).

> **Status:** the rule and its check are built, reports are read in short pieces, and timed jobs pause. Emails to groups and those that send themselves are planned in steps. Nothing that the check sees is too long for a large studio any more ([#229](https://github.com/lame/openmind/issues/229)). The copy for reports ([#231](https://github.com/lame/openmind/issues/231)) is built, and every report is asked of it. Everything was measured on one computer, and nothing was tried at Cloudflare. What is unproven is [listed below](#not-proven-yet).

## In short

1. **"Async" alone does not help.** Work that waits for a network already lets others in. A statement that reads a million rows does not, whatever is written around it. Such work has to be cut into short steps, or be done somewhere else.
2. **A rule for the live database:** nothing holds it longer than 200 ms at once. A check runs every action and every timed job on a made-up studio, and fails when one breaks it.
3. **Reports get a copy of their own:** a second Durable Object with the tables that reports need and the same SQL. Changes reach it through the same stream that the [copy off site](https://github.com/lame/openmind/issues/219) uses, so that there is one stream and not two.
4. **The copy never decides anything.** Places in a class, credit, passes, sign-in and closing a month are always read from the live database.
5. **Both are in v0.1.** Ryan decided on 2027-01-01 that the copy is not left for later. Before, the longest time that nobody was served because of a report was 0.26 seconds at a usual studio, 4.3 at a large one and 13.3 in a company of 20 studios. [What it is now](#what-it-is-now) is below.

## What held the database before

Each of the 559 actions and each timed job ran alone on a made-up studio, and the longest single transaction was timed. Plain SQLite, one computer with 4 cores, `main` at `c3e58452`. **The times in a real instance are longer.** In Cloudflare's own runtime on such a computer, the reports of a large studio took two to three times as long, with other made-up data.

| Work | A usual studio, 31,500 bookings | A large one, 294,000 bookings | Grows with |
|---|---|---|---|
| Nightly check of the books | 135 ms | 2.0 s | The whole history |
| Report: clients who stay | 110 ms | 1.6 s | The days asked for, and passes without an end |
| Income, costs and what is owed | 70 ms | 1.0 s | The whole journal |
| How many an automatic email would have reached | 45 ms | 0.6 s | Every client |
| Report: sales | 35 ms | 0.4 s | The days asked for |
| The people behind a number | 20 ms | 0.35 s | The days asked for |
| Report: attendance | 30 ms | 0.35 s | The days asked for |
| Expenses | 10 ms | 0.15 s | The whole journal |
| People who may be there twice | under 10 ms | 0.1 to 0.2 s | Every client |
| Ending old passes, each step | 160 ms | 170 ms | Nothing: a step of 200 is too large |
| All other work that ran | under 50 ms | under 120 ms | |

In Cloudflare's own runtime, with the data of the busiest-day test, the longest report took 264 ms at a usual studio with 32,480 bookings, 5.3 s at a large one and 14.3 s with 20 studios.

"Clients who stay" depends on the passes. Where no pass has a last day written down, which is so for passes that begin with the first visit and were never used, it reads all that were ever sold: 195 ms and up to 3.5 s.

The [busiest-day test](https://github.com/lame/openmind/issues/211) measured what this one cannot: a backup of the large studio held everyone up for 3 to 10 seconds (since then [0.2 seconds](30-busiest-day.md#backups-since-they-are-made-in-steps)), and a company with 20 studios waits 12 to 22 seconds for "clients who stay".

**Not every action did its work.** About 240 of the 559 answered. Most of the others asked about something that the made-up studio does not have, so they ended early, and nothing is known about them. The steps of an import, joining two records, news to groups, the files to take along and the trial of a backup were not measured either.

Two more things came out of reading the code. All timed jobs that were due ran one after the other without a pause, so several short ones added up to a long wait. And section 1 already promised steps under 200 ms, but nothing checked it.

## The rule for the live database

**No transaction on the live database takes longer than 200 ms, for a studio with 300,000 bookings.** People do not notice that wait, and it is what section 1 promised.

There are four ways to keep it, in this order:

1. **Read less.** An index, or only the rows that the question is about.
2. **Cut it into steps.** Each step is a transaction of its own that leaves everything right, writes down how far it came, and lets others in before the next. That is how imports work today. A step that is cut short is done again.
3. **Keep a sum,** where a list only grows. Nothing in the journal is ever changed, only added. So a sum up to a certain entry stays right, and only later entries have to be added.
4. **Ask the copy,** when the question is about many days or many people and nothing is decided by it.

Between two steps the object waits 10 ms, and then as long as the step took, at most half a second (`crates/api/src/breath.rs`). So bookings get about half of the time, or more. Between two jobs, the emails that wait are sent, so that a code to sign in with never waits for all of them. That takes ten seconds and one more round of three at most, so a service that answers slowly does not hold up the jobs. Texts, payments and everything else go out after the last job that is due.

### A question in pieces

A report is one question with one answer, so its steps cannot be kept like those of an import. It is asked in rounds (`crates/app/src/pieces.rs`):

1. The action runs as always, but reads its data in parts. Each says how large it is, in sessions with their bookings.
2. A round reads parts until about 800 sessions are reached, and adds each to a sum. The sum is kept in memory, and the round ends there.
3. Others get in. Then the same action runs again and goes on where it stopped. The round that reaches the end gives the answer.

The reports keep only the sum, not every part. When each round added up all parts again, a report for 20 studios took two minutes.

Days are cut by how many sessions each has, so a quiet year is one part and a busy one is many. First visits are cut smaller, because each looks at everything that client ever did. What is counted by person, such as passes that ended, is cut by person. Tests read a whole made-up year in one go and in the smallest parts, and both answers have to be the same.

Who asks, and what they may see, is settled when the report begins. If they are signed out within that minute, they still get this one answer.

**A change is never cut this way.** It runs once, in one transaction. An agent that asks for a report gets it in pieces too. A booking that is made while a report is read may be in one part and not in another, so the numbers are those of some seconds and not of one moment. If someone marks a client's first visit anew just then, that client can even be counted twice, until the report is opened again.

The one who asks waits longer: about twice to four times as long as the reading takes.

### What it is now

Measured with the [busiest-day test](30-busiest-day.md) in Cloudflare's own runtime, on the same computer as before: 600 people within a minute (50 at the usual studio), while someone reads each report about a whole year.

| | A usual studio, 32,500 bookings | A large one, 295,000 | 20 studios, 1.3 million |
|---|---|---|---|
| Longest wait because of a report, before | 0.26 s | 4.3 s | 13.3 s |
| **The same now** | under 0.1 s | 0.14 s | 0.16 s |
| Attendance, for who asks | 0.3 s, before 0.1 | 1.2 s, before 0.8 | 10 s, before 1.5 |
| Clients who stay | 1.1 s, before 0.3 | 10 s, before 5.3 | 56 s, before 14.3 |
| Sales | 0.4 s, before 0.1 | 1.6 s, before 1.4 | 11 s, before 4.6 |

- **For 20 studios a report takes too long now,** up to a minute, though nobody else waits for it. In that time it computes for 18 of the 30 seconds that Cloudflare allows one request. Such a company needs sums by day, which the copy is to keep.
- In the same minutes the large studio and the 20 studios stood still once for 5.8 and 7.4 seconds. That is the backup that gives up because the database is too large ([#108](https://github.com/lame/openmind/issues/108)), and no report.
- One more wait of 0.4 seconds, at the usual studio, was no report either. What it was is not known.

### Emails to groups

They turned out to be the slowest after the check of the books, and nobody had seen it, because no action and no job did the work in the test. Steps of SQLite for a large studio, of at most one million:

| Work | Before | Now |
|---|---|---|
| Putting a group in line for an email, or counting it: new clients | 14.8 million | 0.45 million at once |
| The same: who stayed away for 60 days | 14.0 million | 0.39 million |
| The same: everyone of one studio | 6.6 million | 0.24 million |
| Planning the emails that send themselves | 9.2 million | 0.60 million |
| How many such an email would reach | 9.9 million | 0.28 million |

An email to a group now begins with 80 people and looks at what they did, not at all visits there ever were. The emails that send themselves begin with the days that count, and then look at up to 100 people one by one. A group is counted in rounds, like a report. An email to a group first puts people in line, 80 every five seconds, and begins to go out when all are. For 4,300 clients that takes about four minutes. Who was the last is written down in the same transaction (`campaigns.line_after`), so nobody is left out or taken twice when it stops in between, and two who share an address still get one email. If it is cancelled meanwhile, it reaches nobody. Two rare things are different from before: when staff join two records in those minutes, that client can be passed over, and when an installation stands still for a whole day before all are in line, those who were not yet are in no number of the email.

### Deleting a client

Most of what belongs to a client stands under their id, with an index. But their name or address may also be in an answer that was kept, in a message that went out, or in a row that came from an old system. Every one of these has to be looked at, and there are more with each year. At a large studio that was about 80 million steps in one go, so several seconds in which nobody could book. The test showed less, because the made-up client of the larger studio had a pass left and was refused.

- **It looks first.** A command may say that it searches before it changes anything (`SEARCHES_FIRST`). Then it runs in rounds, like a report. A round reads 1,600 rows, keeps the keys of those that name the client, undoes what it did, and lets others go first.
- **Then it deletes, all in one transaction,** by those keys. So a client is either whole or gone, as before.
- **What came meanwhile is not missed.** Kept answers and messages are written once and never change. So the last round looks only at those of the ten minutes before the search and since. That has no limit of its own: about 10,000 messages in that time would fill the budget. If the client got another name or address, or an import went on, the search begins anew. If they booked or bought something, they are not deleted, as if it had been there from the start. And if whoever deletes was signed out or lost a role meanwhile, nothing is deleted.
- **After a restore** the clients who were deleted since the backup are deleted once more, while everyone waits for the restore anyway. That looks at everything in one go, once for each four words: a client mostly has four, which are their id, name, email and phone.

Tried once in Cloudflare's own runtime, on the same computer, with 295,000 bookings, 680,000 kept answers and 620,000 messages: deleting took 22 seconds. Someone who asked for something small every 50 milliseconds meanwhile waited 12 milliseconds in the middle and 89 at most. So whoever deletes a client at a large studio waits, and nobody else does.

### The check

A clock cannot be the judge: a busy build machine is slow, and inside a Worker the clock stands still while it computes. So the check counts the **steps of SQLite's own machine**, which are the same each time. Six different statements, each on both studios, took between 11,000 and 37,000 steps in a millisecond. So steps follow the time within a factor of about three, which is enough to tell 20 ms from 2 seconds. A budget of a million steps is at most about 90 ms here. The platform took two to three times as long, so a statement of the slowest kind may come a little above 200 ms there and still pass.

- A test (`crates/app/src/tests/holding.rs`) fills a small made-up studio, and the same one at double the size. It runs every action and every job on both. 260 of the 560 actions find something to do there. `holding/special.rs` adds what their examples don't reach: groups of clients, two records to join, a client to delete, each part of the files to take along, and the numbers by email. How many actions find something to do may only go up, and nothing is known yet about the others. A job that fails there fails the test.
- **Each count is carried on to 300,000 bookings,** along the line through the two sizes, and held against the budget. This finds work that grows with the history while it is still quick.
- What broke the rule stood in a list in the test, with how long it may take. The list is empty now ([#229](https://github.com/lame/openmind/issues/229)), and nothing may come back to it.
- **Each statement is looked at too,** also those that no test runs (`tools/gates/long-reads.ts`, a part of the check of new SQL before each commit). SQLite says how it would read, and nothing has to run. A statement that reads all of a table that grows with the years, or looks only for something that a large part of it has in common, is refused unless it is in the list `tools/gates/long-reads.txt`. It has 77 lines. Not each of them is slow: some run once a night, or on a table that is large only after many years. It can't tell how many rows a good index still gives, which is what the first check is for.
- **Two versions of SQLite can read the same statement in two ways.** One deleted old answers by an index in Node and by reading everything in the tests. So both checks are needed, and a statement should leave no choice.
- Work that computes instead of reading, such as packing a backup, is not seen by this. It gets a limit of its own for each step, in bytes.

In a real instance, each transaction should add up the rows it read and wrote, which Cloudflare reports. That comes with the monitoring of v0.1 ([#220](https://github.com/lame/openmind/issues/220)): one above the budget is shown with the name of its action, never with what was asked. That is also how we will learn that a company has outgrown its live reports.

### What changes for each

| Work | How it keeps the rule |
|---|---|
| Timed jobs | **Built.** One job, then a pause, then the next. Ending passes does fewer at once. One that fails does not stop the others ([#114](https://github.com/lame/openmind/issues/114)) |
| Nightly check of the books | **Built.** Counted in the copy, where one look at everything holds up nobody. While the copy does not answer, it is put off by ten minutes. An instance without a copy counts live |
| Clients who stay, sales, attendance, the people behind a number | **Built.** Answered by the copy. Without it, read in pieces from the live database |
| Income, costs and what is owed | **Built.** Read in pieces. Kept sums would make it quicker too |
| The report by email | **Built.** The same as on the page: from the copy, or else in pieces |
| Deleting answers to commands that are older than 30 days | **Built.** An index by time, and 800 at once |
| Emails to a group, and how many they reach | **Built.** In steps of 80 clients |
| The files that a studio takes along | **Built.** 200 rows a page, and bookings to come are found by their day |
| Deleting a client | **Built.** [Looks first, in steps](#deleting-a-client), and then deletes everything at once |
| The list of expenses | **Built.** Begins with the entries about expenses, not with all of those days |
| Automatic emails: how many, and planning them | **Built.** In steps of 80 to 100 clients. It stays live, because it needs addresses and consent |
| People who may be there twice | In steps. It stays live, because it compares addresses and birthdays |
| Backup | In pages, each a short read, with the changes made meanwhile added at the end ([#108](https://github.com/lame/openmind/issues/108)) |
| First fill of the copy, and of the copy off site | The same reader in pages as the backup. It is built once |
| A new release that changes a large table | Part of the work on safe upgrades |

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

With a PostgreSQL as the live database (after v0.1), long reads do not hold up bookings. There, reports can ask it directly, or a read replica of it, and need no copy.

### What is in it

Only the tables and columns that reports read: about 30 of 236 tables. By size they are more than half of the database, because bookings, passes and the journal are most of it. **Never** in it: sign-ins, sessions, keys, secrets, health answers, notes, the text of messages, addresses, birthdays. Names are in it, because a report can show who is behind a number.

**It has a schema of its own,** made from the live one: the same columns, but no foreign keys and no triggers. Some triggers refuse a row that is written twice, such as those that keep the journal from being changed. That is right in the live database, and would stop the copy. Only the live database checks; the copy repeats.

The list of tables and columns is in the code. A test runs each report on a copy and on the live database, and fails when the answers differ or something is missing. What is new stays out until somebody adds it.

### How it stays current

1. Each change of the live database writes the changed rows into a list, in the same transaction, with a number that only rises. A line at the end of each transaction carries the time and a random mark. This is the stream of [#219](https://github.com/lame/openmind/issues/219).
2. **The live object hands it on.** It reads the next lines, sends them to the copy, and the copy puts each row in place, whatever is there, and keeps how far it has come in the same transaction. So sending twice does no harm. The first design had the copy ask for them. Then it would have needed a way to reach the live object, and now it can reach nobody.
3. This happens when somebody opens a report, and every five minutes while there is something new, or else every hour (`TendReports`, a timed job of its own beside the others).
4. It only ever shows the state after a whole transaction, never half of one.
5. Each reader of the list keeps its own place. **When the copy is more than 100,000 lines behind, it is given up and begins again,** so it can never fill the live database or stop a booking.

**How old the numbers are.** When a report is opened, the copy first catches up, for at most two seconds. On a usual day that means the numbers are of this moment. Every answer carries the time up to which it counts (`counted_until`). The page shows it only when it is more than a minute ago: "Counted up to 14:05. Newer changes follow."

**When the copy can't answer,** because it is being filled, is away or broken, the report is read in pieces from the live database, as before. So a report takes longer then, and never fails because of the copy. The first design said that reports would be away.

### Who may see what

The live object decides, with the roles of this moment, and sends the copy the finished question: the studios, the days, what may be shown. The copy has no address of its own, knows no roles and can send nothing. If someone loses a role, the next question is refused, however old the copy is.

In the code, a question for the copy is a value of its own (`crates/app/src/reports/questions.rs`), with everything settled that needs the live database: who may see what, which studios, which time zone. What counts it gets a view that can only read numbers (`Numbers`). As with every report, this is settled when the question begins.

| Always from the live database | From the copy |
|---|---|
| Places left, waitlists, booking, checking in | Attendance, clients who stay, sales, instructors, the people behind a number |
| A client's passes, memberships, credit and orders | The same numbers by email |
| Anything at the desk or at checkout | The nightly check of the books |
| Income, costs and what is owed, in pieces. Closing a month, pay, refunds, files for the accountant | Later: income and costs over months, sums by day, video minutes, bookings by campaign |
| Who gets an email, at the moment it is sent | |
| Sign-in, roles, settings, anything that needs an address | |

The files for the accountant stay live because they have to agree with a closed month. They are made in steps.

### When something happens

| What | What the copy does |
|---|---|
| **A client's data is deleted** | The deletes come through the stream like any change, and the deletion asks for the copy to catch up at once. Until it has, the list of deleted clients says "the copy for reports" beside the other places that still have to do it. Older versions of the client's rows that still wait in the list go when the copy has read them, seconds later, and when the copy off site has them too if it is on. If the copy gives no answer for half an hour, it is no longer waited for, and the copy is filled anew later. The list does not say yet when older versions wait for the copy off site: that comes with piece 3 of the [ledger](31-ledger.md#order-of-building). Cloudflare can take each object back up to 30 days, the copy as well as the live one |
| **A backup is restored, or the database goes back in time** | The copy is filled anew. This is noticed by itself, because someone can take the database back at Cloudflare, outside the app, and then everything in it goes back, the numbers too. So each transaction has a random mark, and the live database looks for the mark that the copy came to. If it is not there, the copy begins again. The same holds if the copy itself was taken back. Until it is full, reports are read live |
| **A new release changes the database** | The stream has a mark at that place, and the copy is filled anew. If the tables of the copy itself change, it also notices that by a hash of them |
| **The copy is broken or away** | Reports are read live, in pieces. Booking, paying and the desk do not notice. No email and no job waits for it. After some failed runs the monitoring says so, as for every job. After half an hour nothing is kept for it any more |
| **It is filled for the first time** | In pages, with pauses, in the same way as later changes. In a trial with 21 tables, 2.5 million rows took 24 seconds without pauses, and no write of 2,000 rows took longer than 45 ms |
| **The company moves to another host** | The new place fills its own copy. The old one stays as the old database does, and goes with it when the old side is deleted |

It is never a backup, and is in none: it can always be made again from the live database. Each night the two compare all their rows, in ranges of 1,000 and at the same number, so that each range is a small read. If they differ, the job fails once, so that the monitoring sees it, and the copy is filled anew.

### Does it have a thread of its own

This decides if the separation works. Cloudflare's documentation says that several objects **of the same class** can share one thread, and then a long query in one holds up the others. It does not say so of two classes. It also says that for most accounts an object is usually alone, but it promises nothing.

On our own machine it can't be found out: there, all of a runtime shares one thread. A query of 1.7 seconds held up the live object for 1.6 seconds from the same class, from another class, and even from another Worker.

So:

- The copy gets a **class of its own**, as the trial of a backup has.
- **It is to be tried in a real account** ([#131](https://github.com/lame/openmind/issues/131) opens one). A long query there, and the time of short ones here, for some hours. It was built before that, because with the reports in pieces as the way out nothing is lost if the answer is no. That is good evidence and no guarantee, so the monitoring goes on measuring it.
- If they share a thread, the copy moves into a **Worker of its own**, from the same release. Then the installer uploads two. As the copy can be filled again, this can also be changed later.
- The copy keeps to short steps where it can (catching up, filling, and the reports themselves, which are read in pieces there too), so that little is lost even on a shared thread.

### What it costs

Each changed row is written once more to the list, and a second time in the copy, and the copy needs more than half of the room again. The list is paid for anyway by the copy off site. A first trial there found about 0.1 ms more for a change, in a test build outside Cloudflare. It is measured again in the busiest-day test, and has to stay within the [speed targets](07-frontend.md#speed-targets).

## Both are in v0.1

The first proposal was to build the copy right after v0.1, because reports in pieces are enough for one studio. On 2027-01-01 Ryan decided to have it in v0.1, so that reports are apart from the first day. What it costs: numbers that can be some minutes old (they say so), a second place to delete from (the list of deleted clients says when it is done), and one more thing that has to be tried in a real account.

## What the copy changes, measured

The same test as [above](#what-it-is-now), on the same computer, with each report answered by the copy.

| | A large studio, 295,000 bookings | 20 studios, 1.3 million |
|---|---|---|
| Filling the copy for the first time, with a backup beside it | 64 s | 309 s |
| Longest wait because of a report | 0.12 s | 0.15 s |
| Attendance, for who asks | 2.0 s | 6.9 s |
| Clients who stay | 9.9 s | 37 s |
| Sales | 1.6 s | 8.3 s |

- **Reports are hardly quicker yet, on purpose.** For 20 studios they take about two thirds of the time. All objects share one thread on this computer. When the copy read four times as much at once, "clients who stay" took 4.9 seconds, but everybody else waited up to 0.9 seconds. So the copy keeps to short pieces and pauses like the live database until a real account shows that it has a thread of its own. Then one number is changed (`crates/api/src/reports_copy.rs`).
- The test also found two faults that no other test had: one change with more than 500 rows was read again and again, and filling the copy waited for a backup.

## Not proven yet

- Everything at Cloudflare itself: how long each thing takes there, above all the thread of its own, and how fast the copy fills there.
- How much the list of changes slows a booking.
- That SQLite's steps follow the time as well in Cloudflare's runtime as they do here.
- The work that the survey did not reach, listed above.
- A company with 20 studios. There even the copy needs 37 seconds for "clients who stay" as it is written now. Nobody waits behind it, but the person who asked does. So it needs sums by day, which the copy can keep for itself.

## Order of work

1. The check with its list, the jobs with pauses, the reports in pieces, and the copy with its reports. This is built.
2. Deleting a client ([#229](https://github.com/lame/openmind/issues/229)). This is built too. What is left are the actions that find nothing to do in the made-up studio ([#236](https://github.com/lame/openmind/issues/236)).
3. The trial in a real account ([#131](https://github.com/lame/openmind/issues/131)).
4. Sums by day for a company with many studios, if the measurements ask for them.
