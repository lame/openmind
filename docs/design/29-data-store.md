# 29. Where the records are kept: SQLite or PostgreSQL

An installation keeps its records in SQLite, inside its Durable Object. This section designs a second place for them: a PostgreSQL database that the company runs or rents anywhere. Ryan asked for it on 2026-12-31 ([#193](https://github.com/lame/openmind/issues/193)), out of doubt that SQLite is fast enough in the long run. So it begins with what was measured.

> **Status:** a design, with trials on one computer. Only its first piece is built, [the check of new SQL](#the-check-of-new-sql) with the budget and the one name, and nothing here was tried at Cloudflare. What is unproven is [listed below](#not-proven-yet).

## In short

1. **It is possible without rewriting the rules.** The rules stay as they are, and nearly all of the commands and queries. A new version of one port (`Database`) and a second version of the SQL are needed, and new ways to back up, restore, upgrade and move.
2. **SQLite is not slow. Booking gets slower with PostgreSQL,** because each statement crosses a network. One booking: about 50 to 140 ms where the database is near, over a second where it is far. When 50 people want the same class at the same moment, the last of them waits 2 to 6 seconds.
3. **What SQLite does run out of is room and patience.** An object holds 10 GB, and while a long report or a backup reads, everybody else waits. PostgreSQL solves both.
4. **SQLite stays the standard.** PostgreSQL is a choice for a company that is very large, that must keep its data in a certain place, or that wants to read it with its own tools.
5. **One thing gets harder with every feature: the SQL.** Each new statement written only for SQLite is one more to write twice. A [small check](#what-gets-harder-with-each-feature) stops that, and is the first piece to build. Ryan chose on 2026-12-31 that the rest is built after v0.1.

## What was measured

On 2026-12-31, on one computer with 4 cores, with the code of `main` (`acc0d499`), PostgreSQL 16 and Cloudflare's own runtime `workerd` on the same machine. Distance was made up by holding each packet back.

**A booking is a conversation.** The transaction that books a client who has a pass is 42 statements: 35 that read and 7 that write. In SQLite each takes microseconds. Over a network each waits for its answer before the next:

| Way to the database and back | One at a time: half / 95 of 100 take less than | A second | 16 at once: half / 95 of 100 take less than | A second |
|---|---|---|---|---|
| 0 ms, same machine | 3 / 4 ms | 345 | 22 / 25 ms | 707 |
| 0.5 ms, same building | 28 / 30 ms | 36 | 35 / 36 ms | 460 |
| 1 ms, same city | 50 / 53 ms | 20 | 56 / 58 ms | 286 |
| 3 ms, same region | 142 / 143 ms | 7 | 142 / 144 ms | 117 |
| 25 ms, elsewhere | 1,116 / 1,117 ms | 1 | 1,116 / 1,118 ms | 16 |

These were transactions of the same number of statements on a small made-up schema, at the strictest setting. **A whole request needs more:** who is asking, and after the booking the messages, the timed work and the live screens. By reading the code that is about 65 journeys instead of 44, and with what this design adds (the fence, the numbers of events) about 80. It was not measured, and by the table comes to about 90 ms at 1 ms, 170 ms at 2 ms and 255 ms at 3 ms. The [target](07-frontend.md#speed-targets) is 250 ms for 95 of 100. Cloudflare says that a statement takes 1 to 3 ms from a Worker placed near the database, and 20 to 30 ms from far away. So 1 ms is comfortable, 2 ms is the most we would accept, 3 ms misses the target as things are, and far is out of the question.

**A rush for one class is the worst case.** 50 people press at the same moment, for a class with 20 places:

| Way there and back | How | Result | Half have their answer in | The last |
|---|---|---|---|---|
| 1 ms | All at once, each tried up to 5 times | **5 booked, 45 gave up, 15 places left empty** | | |
| 1 ms | One after the other for this class | 20 booked, 30 told "full" | 1.3 s | 2.3 s |
| 3 ms | One after the other for this class | 20 booked, 30 told "full" | 3.5 s | 6.4 s |

SQLite also takes them one after the other, but at a few milliseconds each. So a queue for each class is needed, and fewer statements in a booking matter more than anything else here.

**SQLite does not slow down with size, but it makes others wait.** The count of places taken in a class, which every booking needs:

| Bookings stored | Size | Count in one class, SQLite | A year of attendance, SQLite | The same, PostgreSQL |
|---|---|---|---|---|
| 1.3 million | 0.5 GB | 0.01 ms | 0.5 s | 1.5 s |
| 6.5 million | 2.4 GB | 0.01 ms | 2.4 to 2.6 s | 5.3 to 5.7 s |

The report is even slower in PostgreSQL, as it is written today. The difference is who waits. In the object, every booking waits until the report is done. In PostgreSQL, nobody does. (Only the tables that the report reads were filled, so a real database of that many bookings is larger: 7.3 GB with everything that Openmind keeps of 1.3 million, by [section 30](30-busiest-day.md).)

**How far SQLite goes.** 1.3 million bookings are about 20 studios over two years ([section 3](03-data-model.md#reports)). Our load test ran 200 requests a second with 100,000 people. In a [rush](30-busiest-day.md), up to 1,000 people who come within a minute are served quickly, and only 40% of the time goes to SQLite. Most companies never come near a limit. The first one that a large company meets is the backup, which is refused above 64 MB packed ([#108](https://github.com/lame/openmind/issues/108)), then the wait behind reports, then the 10 GB.

## When a company should choose PostgreSQL

| Reason | Better answer |
|---|---|
| "It will be faster" | It will not, for a booking. Stay |
| Reports or backups make bookings wait | First the backup in pages (#108) and sums by day (section 3). They help everyone, and cost far less than a second database. PostgreSQL if that is not enough |
| The database passes 60% of 10 GB, where `doctor` warns | PostgreSQL |
| More than 200 requests a second for longer than a moment | Measure first. PostgreSQL helps only if they are reads, or changes that do not touch the same rows |
| The data must lie in a certain country, or with a certain provider | PostgreSQL. But the program still runs at Cloudflare, and the bucket is there too |
| The company wants to read its data with its own tools | PostgreSQL, with a user that can only read |

## The shape

```
  Browser, apps, sites, agents
             |
     instance Worker
             |
     CompanyStore, one Durable Object
     the door for every change · alarm · live screens · made-up cards
             |
        port `Database`
        /             \
  SQLite in           PostgreSQL elsewhere, near the object
  the object          through Hyperdrive, and a tunnel where it is private
```

**The object stays in both.** It holds the alarm, the live screens and everything else that Cloudflare gives us. With PostgreSQL its own SQLite keeps only a few lines: which kind of database this is, the last known step of its tables, and where a move stands. All changes still go through this one object, so live screens hear of each. **But the object is no longer what keeps a class from being oversold. The database is.** While the object waits for the network, it lets the next request in, and for a moment two copies of an object can exist.

**One company, one database.** The rule of [section 1](01-architecture.md) stays: no column for a tenant. A PostgreSQL server may hold several companies only as separate databases with separate users.

**The choice is a setting of the installation,** made when it is set up, and changed later only by a [move](#changing-from-one-to-the-other). It is never a switch in the app.

## How synchronous rules wait for a network

`Database::transact` takes ordinary Rust that reads, decides and writes, and cannot wait ([section 4](04-interfaces.md)). All 148,000 lines of `app` with their tests rest on that. Three ways were weighed:

| Way | For | Against |
|---|---|---|
| **A. Let the Worker's engine pause the whole call** (JavaScript Promise Integration, JSPI) | No rule changes. `wasm-bindgen`, which we already use, supports it. It worked in our trial | `wasm-bindgen` calls its part of it experimental. Each statement crosses the network |
| **B. A small server beside the database** that runs the same Rust with an ordinary PostgreSQL driver, and the Worker in front | No rule changes. The shortest way to the database. Needs nothing experimental | One more thing to run, watch and upgrade. Self-hosting is no longer only a Cloudflare account |
| **C. Make every rule and repository `async`** | Usual in Rust | Nearly every function of `app` changes, for all installations. And the compiler no longer proves that nothing outside is called in a transaction |

**Chosen: A, with B kept ready.** Both put a new `Database` below the same `store`, so what is built for one serves the other. C is out. A must first pass a trial at Cloudflare, with these marks:

- 1,000 rounds of 50 people for one place, and never two winners. 100 rounds of 50 people for 20 places, and always 20 sold.
- 95 of 100 whole booking requests under 250 ms, with 16 at once for different classes.
- Nothing broken when the object ends in the middle of a transaction.

If it fails, B is built. B is also the better way for a company with rushes for its classes, because its way to the database is the shortest.

*What our trial of A showed:* a closure of the same shape as today's ran unchanged against a real PostgreSQL. 50 people wanted one place at the same moment, four times over: each time exactly one got it. (That trial allowed up to 60 tries. Few needed a second.) As a control, the same with PostgreSQL's usual setting sold the place up to three times. So the trial can fail, and the strict setting is what holds. It ran in a plain Worker, not in a Durable Object, and with a small schema.

## The same promises over a network

Two words first. PostgreSQL runs many transactions side by side. **`SERIALIZABLE`** is its strictest setting: the result is as if they had run one after the other, and where that is impossible it ends one of them, which has to run again. **`REPEATABLE READ`** shows a transaction one fixed moment, whatever others do meanwhile.

| Promise | In SQLite | In PostgreSQL |
|---|---|---|
| No class is oversold | One request at a time | Every change is `SERIALIZABLE`. That alone keeps the promise, also with two copies of the object |
| All places can be sold in a rush | One request at a time | The object lets changes for the same class wait for each other **before** they begin. This is for speed only, not for safety. A command, or a job that moves a waitlist, names the class it is about, because the port sees only a closure. What names nothing goes without a queue |
| What is read belongs together | Nothing else runs | `look` is `REPEATABLE READ`, and undone as today |
| Nothing is done twice | A receipt for each command, a row for each effect | The same rows. An effect is claimed in a `SERIALIZABLE` change, so only one copy of the object has it |
| Only the right database is written | There is only one | **The fence,** below |
| A commit is known | It returns, or it did not happen | **The answer to `COMMIT` can get lost.** The change notes its number (`pg_current_xact_id`, read together with the fence), and after a lost answer asks `pg_xact_status` what became of it. If that cannot be learned, the request fails, and its receipt settles it when it is repeated |
| Timed work is never forgotten | The alarm is set after the commit, and each request checks it | An alarm within a minute is set **before every change.** Only when no other change is running may it be moved to a later time |
| Live screens hear of each change | After the commit | After the commit, once the event has its number, below |

**The fence.** One row in the database, apart from the other tables, says "open" or "closed" and has a number that grows with each restore or move. Every change and every `look` reads that row as its very first statement and holds it (`FOR SHARE`) until its end, and compares it with what the object knows. A `look` needs it too, because its fixed moment covers rows, not which table a name stands for. The long read of a backup ends before an exchange begins, or is stopped. Whoever closes the database or exchanges its tables changes the row, so it waits for the changes that are running, and those that come later are refused. The object then starts anew. *Tried:* with 29 writers at work, an exchange of all tables split no change and stopped all 29. Without it the reviewer of this design saw one change land half in the old tables and half in the new.

**Numbers of events.** The website's server, live screens and proposals of an agent ask for "all events after number N". In PostgreSQL number 5 can be committed after number 6 and would be missed by whoever has read 6. So an event is saved without a number, and gets it right after the commit, from a step that only one can do at a time: a lock, in a transaction with PostgreSQL's usual setting, not a `SERIALIZABLE` one. Who reads by number sees only numbered ones. If the object ends in between, the next change or the alarm does it. *Tried:* 1,000 events from 40 writers with two at the numbering, and the reader missed none. The nightly backup may see events that have no number yet. It leaves them out of the table and carries them apart, because SQLite would give them numbers of its own and the comparison would fail. A move numbers all of them after closing and before its last copy. A preview, which counts events inside a change that is undone, must count its own without numbers.

**Running again.** `transact` runs its work once today. With PostgreSQL it may run it up to five times, with a short random wait, and then the caller hears "please try again". So the work must leave nothing behind outside the database when it is undone. The type changes from `FnOnce` to `FnMut`. The store's own trait has that already, but promises to call it once, and that promise goes.

*Tried:* every change in the tests of `app` ran twice, the first time undone. Of 1,874 tests 1,855 still passed. 17 of the 19 others are about connected apps, and `revise` in `crates/app/src/linked/catch_up.rs` explains them: it updates the row in memory before it knows that the change stays. The other two only count how often they were called. So the rules are nearly ready, as far as tests reach.

**Who decides that it runs again:** the PostgreSQL version of `Database`, not its caller. Today `app` turns some faults of the database into "undo" or goes on after them, which would hide it. So for `40001` (could not be put in an order), `40P01` (two waited for each other) and a lost connection the version keeps the fault itself, and runs the work again whatever it answered. A refusal by a constraint that the work caught on purpose belongs to the work. Only when `23505` (this key exists) comes out of the work uncaught does it run again, once, because another change may have just written it; the second time it is a real refusal. And it reads the answer to `COMMIT`: after a fault PostgreSQL answers with the word `ROLLBACK` and **no error,** which must never be taken for a yes.

**Other places that need care,** found by reading the code:

- **A question and then a change.** Today nothing can come between a `look` and the `transact` that follows it. With PostgreSQL something can. Each place that decides in the first and writes in the second must decide in the change. They have to be gone through one by one.
- **Going on after a refusal.** A few places go on after a constraint said no. In PostgreSQL a refusal spoils the whole transaction, unless a mark to return to (a savepoint) was set before. Those places get one, and so does `aside`.
- **What the object remembers in memory** between two statements may have changed when the second answers, and a borrowed value held over a wait would end the request.
- **Starting.** The object brings its tables up to date while it is being made, and cannot wait then. With PostgreSQL that happens before the first request is let in.

## The SQL

**Two sets of migrations, one set of numbers.** Every step has a file for each kind. A test builds both and compares tables, columns, types, keys and indexes. `events` is the one difference it allows, because its number comes later (above). For the steps that exist by then, the PostgreSQL side gets one file that makes the tables as they are at that time.

**One text for a statement where it can be, two where it cannot.** A statement is written once in the part of SQL that both understand. The PostgreSQL side only numbers its placeholders. Where they differ, the repository names both texts next to each other. No layer translates SQL while running.

Tried with the code of `acc0d499`, all 232 tables, 185 indexes and the one view could be made after mechanical changes (foreign keys were left out of the trial). 12 triggers have to be written again. Of 1,596 different statements that our tests send:

| | Statements | Share |
|---|---|---|
| PostgreSQL accepts them with only the placeholders changed | 1,271 | 80% |
| Also with simple changes and four small helper functions | 99 more | 86% together |
| To be written by hand | 226 | 14% |

**Accepted does not mean the same answer.** These differ without any error, so both kinds must run the same tests:

| | SQLite | PostgreSQL | What we do |
|---|---|---|---|
| Empty values when sorting | First | Last | `NULLS FIRST` or `NULLS LAST` is always written |
| Order of text | By byte | By the language of the database | The database is made with `C`, and set-up checks it |
| `LIKE` | Ignores case, for plain letters | Does not | `lower()` on both sides |
| Sum of whole numbers | Whole number | `numeric` | Cast back, so that money stays a whole number of cents |
| A whole number that grows too large | `sum()` refuses. `+` and `*` go on as a decimal number | Always refuses | The better answer is PostgreSQL's. Tested, because of money |
| Yes or no | 1 or 0 | Its own type | Columns stay whole numbers |
| Text with the character number 0 | Kept | Refused | Refused at our door for both. A move looks for it first |
| Very long text in an index, over about 2,700 bytes | Kept | Refused | Limits on the length of what is indexed, checked by a test |
| Keys to other tables, checked only at the end of a restore | A setting of the moment | Only if the key was made so | All are made `DEFERRABLE` |

**Tests.** The [contract tests](11-quality-gates.md) of the store and the tests of `app` run on both kinds. Today 1,874 tests of `app` take about 4 minutes. So this adds about that much, or more, to a batch, on a PostgreSQL that is started in the check itself and needs no secret. We propose that on a developer's computer the commit hook runs them only when a PostgreSQL is there, and says so when it is not, while the check for a pull request always does. That is an exception to "the hooks run everything", so [it is Ryan's to decide](11-quality-gates.md). The race for the last place, a rush for 20 places, an exchange of the tables with a change under way, events that commit out of order, the lost answer to `COMMIT`, and a lost connection get tests of their own in Cloudflare's runtime.

## Reaching it

- **Hyperdrive** keeps connections open and hands one to each transaction. Its cache of answers is turned **off**: we need the present state. A statement may take 60 seconds, and long work is already cut into steps.
- **A private database** has no address on the internet. Cloudflare's tunnel (`cloudflared`) runs beside it and calls out, so no port is opened. This is the way we advise.
- **Near.** The object is made with a hint for the region of the database. A hint is not a promise, and an object does not move later. So set-up measures the way to the database and back, and the doctor page shows it. **Above 2 ms set-up refuses,** unless a person says that slow bookings are fine. An installation that already exists has its object where it is. So its database is chosen near that, or it moves to a new object, in the way of [section 28](28-moving.md).
- **When it cannot be reached,** the installation answers "not available right now". It never goes on with old data, and never keeps bookings aside to add later. A PostgreSQL that is down takes the studio down, so the company needs one that is watched and has a stand-in.
- **Fewer statements help most,** and harm nobody with SQLite. The aim is 20 for a booking and 30 for the whole request, which halves every number above. What need not be done before the answer is done after it.
- **Managed service:** a Hyperdrive setting holds one user, and an installation needs two (below). An account may have 100, so that is 50 companies. More must be asked for. So PostgreSQL comes for self-hosting first, and for companies that we host only once that is settled.

## Who can read it, and encryption

The table in [section 10](10-security-privacy.md#where-client-data-lies) gets one more place. **Whoever runs the PostgreSQL server can read everything that we do not seal:** names, emails, phone numbers, bookings, notes. So can whoever holds its backups. What is sealed today (credentials, home addresses, answers to forms, codes) stays sealed with the same key, which the database never sees. Guides and set-up say this before the choice is made.

- **On the way, everything must withstand quantum computers,** as everywhere here. Cloudflare's tunnel does: its connection uses X25519MLKEM768, and with `--pq` accepts nothing less. For a direct connection from Hyperdrive we found no such statement. **So the tunnel is the only way we offer** until that is shown. If the tunnel's program and the database are on different machines, the piece between them needs PostgreSQL 18, which can be told to accept only X25519MLKEM768, or a provider that does the same. That the tunnel's end inside Hyperdrive behaves this way is to be tried.
- **The password of the database** is kept by Hyperdrive, not by us. The installer asks for it without showing it and does not store it.
- **Three users:** one that owns the tables and is used only for migrations, trials and restores, through a Hyperdrive setting of its own, one for daily work that can neither make nor drop tables, and one that only reads, for the company's own tools. That last one is made only when asked for.
- **Nobody else writes.** A change made by hand would pass by the rules, the history and the live screens. The guide says so. We cannot prevent it.

## Backup, restore and upgrade

**The backup has the same form for both kinds:** lines of JSON, packed, sealed with the root key, in the bucket each night. Our values are only whole numbers, text and nothing, so they come out the same. This one choice gives us most of the rest: `tools/open-backup` opens both, **and a backup of one kind can be restored into the other.**

| | SQLite today | PostgreSQL |
|---|---|---|
| Making it | Reads everything in one go. All wait | Reads one moment in pages (`REPEATABLE READ`). Nobody waits, and it goes to the bucket as it is read, so the limit of 64 MB falls away. This is the one place where a transaction stays open over an outside call. It only reads, and has a way of its own beside `Database`, so the rule stays true for changes |
| Weekly trial | In an empty Durable Object | In an empty second set of tables (a "schema") in the same database, without rights for anyone else, deleted afterwards |
| Restore | In one transaction in the object | Into a new schema first, compared by number of rows and hash. Then, behind the fence, the two schemas change names in one short transaction. The old one is kept until a person lets it go |
| Back to any minute of the last days | Cloudflare, 30 days | Only if the provider of the database offers it. Set-up asks, and the doctor page says when it is not so |
| What stays from today, and what is held | [Section 9](09-hosting.md#restore) | The same rules, read once more behind the fence. Counters are set by hand, because PostgreSQL's do not follow numbers that are written directly. Otherwise a number of an event would be given out twice |
| Erasing a person | [Section 10](10-security-privacy.md) | The same. What the provider keeps in its own backups goes by its rules |

**Upgrade.** Steps run in a transaction with a lock, so two copies of the object cannot both do them. A step that must hold a large table for long is cut up. Going back works as today, because changes of tables take two releases. Backup first, as today.

**Doctor** gets lines for: reachable, time there and back, version, sort order `C`, step of the tables, room used, oldest running transaction, changes that had to run again, last good backup.

## Changing from one to the other

A move changes only where the records are, not the address, the bucket or the root key. It uses the backup's form and the steps of [section 28](28-moving.md) that stop, copy, compare and start:

1. **Rehearse,** as often as wanted: copy a backup into the new database and compare. The studio works on.
2. **For good:** the old database is closed, before the last copy: in SQLite by a line in the same storage, in PostgreSQL by the fence. The last copy is made, and each table is compared by its number of rows and its hash. The new one is still closed.
3. **Switch,** in this order: a line in the object names the database that counts, with the next number of the fence; a note in the bucket says the same; the new one is opened with that number. A crash in between leaves both closed, and the object finishes from its line. A second copy of the object that still knows the old state is refused by the old one, which is closed, and by the new one, whose number it does not have.
4. **The old one stays** 30 days, closed, then a person lets it go. Going back after the switch is a move the other way.

**Cloudflare's own recovery of an earlier moment** would bring back an object that believes in its SQLite, with all its old records. The note in the bucket is not touched by that recovery, and the object reads it at each start. A line with a higher number than the note is a switch that was not finished, and the object finishes it. A line with a lower number was brought back from the past: the object lets nobody in and says so, until a person decides.

**A restore** raises the number too. So the object first writes down the number that it is about to set. If it ends in the middle, it accepts the old or that new number at its next start, whichever the database has.

The same way leads back to SQLite, if the records fit.

## What gets harder with each feature

**Yes, one thing does.** On 2026-12-31 there are about 1,600 statements, and every feature adds more. Each that only SQLite understands has to be found and written again later. The number of statements in a booking grows the same way, and with it the wait. Three small habits stop both, and cost nothing to an installation with SQLite:

1. **A check that new SQL is understood by both.** It sends each statement and each new migration to a PostgreSQL that is started for the check. What fails today is on a list that may only get shorter. New statements in the `INSERT OR …`, `rowid`, `strftime`, `INDEXED BY` and `json_each` ways get a second text at once, or another wording.
2. **A budget of statements** for ten of the commonest actions, in a test. Booking has 42 today and may not get more.
3. **One name for the database in `api`.** Nearly 70 lines there name the Durable Object's kind directly. They get one common name.

**This is built** ([#199](https://github.com/lame/openmind/issues/199)). A budget keeps SQLite fast too.

### The check of new SQL

`tools/gates/check-sql.ts` runs before each commit that changes Rust or SQL, and in the check `lint`. It takes about 4 seconds. Its PostgreSQL is [PGlite](https://pglite.dev), version 16 built for WebAssembly: it comes with `npm install`, runs inside the check and keeps nothing. So no computer needs a PostgreSQL for it. Version 16 is the one we measured with, and a newer one understands what it does.

- **Statements** come from the compiler, with all macros written out, so one that no test runs is checked too. PostgreSQL reads each and looks up its tables, columns and types, and runs none.
- **Steps** make the tables first. Three things are changed by the check, because each has only another name there: `INTEGER` becomes `BIGINT`, `AUTOINCREMENT` an identity, and `STRICT` and `WITHOUT ROWID` go.
- **What is refused:** whatever PostgreSQL refuses, and three things that it takes and then gets wrong: `json_each`, which reads no list there, and a cast or a value of only 32 bits.
- **Two ways out.** Write it so that both understand it. Or give two texts: for a statement `two_texts!(sqlite: "…", postgres: "…")`, for a step a file `0220_name.postgres.sql` beside `0220_name.sql`. Both texts of a statement use `?`, and stand there in full or as a `concat!`. Their highest placeholder has to be the same.
- **The list** `tools/gates/only-sqlite.txt` has the 421 statements and steps that were refused when the check began, or came from work that was older than it. That is more than the 226 statements of the table above, because the check adds no helper functions, makes no simple changes, counts the steps and refuses `json_each`. It is the list of work for [#201](https://github.com/lame/openmind/issues/201). Whoever changes or copies one of them writes it for both. After taking some out, `node tools/gates/check-sql.ts --write` writes the list anew, and `MOST` in that file goes down with it. The same check also looks for statements that read all of a large table ([32](32-slow-work.md#the-check)).

It does not say that the answer is the same. Only the tests on both kinds do (piece 3). The managed service's own database, in `crates/cloud`, stays SQLite and is not checked. Nor is the SQL of the port itself (`crates/ports/src/database.rs`: the list of tables, and reading and filling one for a backup), which each kind has in its own version ([#203](https://github.com/lame/openmind/issues/203)), nor code that is only compiled for WebAssembly. The store has none of that.

**The budget** is in `crates/app/src/tests/budget.rs`, for an action without who is asking and what follows it:

| Action | Statements | Action | Statements |
|---|---|---|---|
| See the schedule | 6 | Book for a client, at the desk | 38 |
| See the ways to book | 20 | See who comes | 9 |
| Book | 42 | Check in | 15 |
| See my bookings | 8 | List clients | 1 |
| Cancel | 36 | Take the money for a sale | 44 |

**The one name** is `Records`, in `crates/api/src/records.rs`.

## What it costs to have two

- Every change of the tables is written twice, forever, and so is about every seventh statement.
- Tests of the store and of `app` run twice.
- Two ways to back up, restore, upgrade and look after an installation, each of which must be practised.
- Support: "my database is slow" becomes a question that we get.

**We keep both kinds.** Only PostgreSQL would make each small studio rent and look after a database, and end hosting oneself with only a Cloudflare account. Only SQLite would leave the largest without a way on.

## Order of work

Piece 1 comes before v0.1, and pieces 2 to 7 after it. Piece 8 comes with the [managed service](../plan.md#11-managed-service), which is later.

| | Piece | Waits for | Size | Issue |
|---|---|---|---|---|
| 1 | The check, the budget and the one name. Built | | Small | [#199](https://github.com/lame/openmind/issues/199) |
| 2 | A trial at Cloudflare: JSPI in a Durable Object, Hyperdrive, the tunnel, times, encryption on the way. Decides A or B | A Cloudflare account ([#131](https://github.com/lame/openmind/issues/131)) | Small | [#200](https://github.com/lame/openmind/issues/200) |
| 3 | `store` on both kinds: tables, triggers, the 226 statements, tests on both | 1 | Large | [#201](https://github.com/lame/openmind/issues/201) |
| 4 | The database over the network: the fence, the queue for each class, running again, the lost commit, numbers of events, the alarm, questions before changes, starting | 2, 3 | Large | [#202](https://github.com/lame/openmind/issues/202) |
| 5 | Backup, trial, restore and upgrade | 4 | Medium | [#203](https://github.com/lame/openmind/issues/203) |
| 6 | Installer, doctor, guide | 5 | Medium | [#204](https://github.com/lame/openmind/issues/204) |
| 7 | Changing from one to the other | 5 | Medium | [#205](https://github.com/lame/openmind/issues/205) |
| 8 | Companies that we host | 6, and more Hyperdrive settings | Small | |

For everyone, whichever kind they use: the backup in pages (#108), and sums by day once a company needs them.

## Not proven yet

| Point | If it is wrong | When |
|---|---|---|
| JSPI inside a Durable Object, at Cloudflare, with many requests at once | Way B | Piece 2 |
| Times through Hyperdrive and a tunnel. The tunnel adds a way of its own, which we did not measure | A tunnel only for those who need it, once direct connections withstand quantum computers; or B | Piece 2 |
| Encryption between Hyperdrive and the tunnel | PostgreSQL is not offered until it is so | Piece 2 |
| That the table of silent differences is complete. Apart from the report above, no statement was checked for the same answer | The tests on both kinds show more | Piece 3 |
| How often changes for different classes have to run again because of each other, with our real tables | More of them wait for each other, in the end one change at a time for the whole company: 7 to 36 bookings a second | Piece 4 |
| The time of a whole booking request. Only its transaction was measured, the rest was counted in the code | Fewer statements first, or B | Piece 2 |
| Keys between tables on PostgreSQL. They were left out of the trial | Tables are made in another order | Piece 3 |

*Read on 2026-12-31 in Cloudflare's documentation:* [limits of Durable Objects](https://developers.cloudflare.com/durable-objects/platform/limits/), [of Hyperdrive](https://developers.cloudflare.com/hyperdrive/platform/limits/), [how Hyperdrive pools](https://developers.cloudflare.com/hyperdrive/concepts/how-hyperdrive-works/), [private databases](https://developers.cloudflare.com/hyperdrive/configuration/connect-to-private-database-vpc/), [placement](https://developers.cloudflare.com/workers/configuration/placement/), [where objects lie](https://developers.cloudflare.com/durable-objects/reference/data-location/), [the tunnel's encryption](https://developers.cloudflare.com/tunnel/configuration/).
