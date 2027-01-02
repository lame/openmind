# 31. A ledger of every change, kept elsewhere

Ryan asked for this on 2026-12-31 ([#219](https://github.com/lame/openmind/issues/219)): no data may ever be lost, also when somebody deletes the database by mistake or on purpose, and a copy each night is not enough. So each change is also written to a ledger with another company, within seconds, and the database can be rebuilt from it as it was at any moment of about the last three months.

> **Status:** pieces 1 to 4 of the [order of building](#order-of-building) are built: every change goes into `_ledger`, and from there to another company if the installation is given an account there ([how](#the-settings)). A database is rebuilt from there as it was at any moment, each week that is done and compared, and what a proven copy replaced is marked. It was tried in Cloudflare's own runtime, against a stand-in of ours and against a [local copy of Amazon](#the-bucket) that others wrote, and **not yet against a real storage company.** Until the rules were [tried there](#the-bucket), nobody should rely on it. The rest is a design, read three times by an agent that did not write it. What is unproven is below.

## In short

1. **A change and its entry are saved in one transaction.** There is never one without the other.
2. **Entries leave at once,** sealed, for storage at another company. Usually they should be there within about a second. Nobody who books waits for it.
3. **Openmind can add to the ledger, and cannot delete from it.** Neither can whoever breaks in to Openmind or its Cloudflare account.
4. **Old entries go by themselves** 90 days after a newer, proven copy has replaced them. So the data of a deleted client goes too. The storage company does that by a fixed rule, and no program holds a key that deletes.
5. **Each week the database is rebuilt from the ledger alone and compared.** A ledger that was never read back is only a hope.

## What it is for

| What can happen | What brings the data back when all of this is built |
|---|---|
| Staff change or cancel something by mistake | The app, for most things. Otherwise a rebuild beside the live database, to look up what was there |
| A fault in our code, or an upgrade, spoils rows | Back to the moment before |
| Somebody changes or drops tables by hand | Back to the moment before |
| The database is deleted | A new installation, filled from the ledger to its last entry |
| Someone gets into the Cloudflare account, and deletes the database and its backups | The same |
| The Cloudflare account is closed or locked | The same, in another account |
| Someone gets into the account with the ledger | The database is not touched. A new ledger begins |
| The root key is lost together with Cloudflare | **Nothing.** So it is kept in two places outside Cloudflare, and that is tested (below) |

An outage of Cloudflare is not on the list: then everything waits, and nothing is lost (Ryan, 2026-12-31). What no design prevents: a person with both accounts can destroy both. So **the two accounts have different owners' sign-ins, different second factors, and no key of one lies in the other,** but for the one that can add.

**What can still be lost,** so that nobody believes more than is true:

- What was saved in the last moments before the database was destroyed, and had not left yet. Usually that is about a second. While the other company cannot be reached it is more, and someone is told after five minutes.
- After a restore, until the first full copy of the new generation is there. So that copy is made at once, and the old generation is kept until it is proven.
- Older states than about three months. What the data is today is never lost by that, only how it was.
- Everything, if a thief stays in the Cloudflare account for more than 90 days, writes a false ledger the whole time, and nobody compares it with the truth. So a person does, each month (below).

## How a change is caught

```
  one transaction
  ┌───────────────────────────────┐     after the commit
  │ the change  →  trigger  →     │  ┌─ sender ──► storage at another company
  │ bookings,      _ledger        ├──┤
  │ passes ...                    │  └─ reports ─► copy for reports (#214)
  └───────────────────────────────┘
```

**Each table has three triggers,** for rows that are added, changed and removed. They write a line in `_ledger`, but only while somebody reads it, so without a reader a change costs nothing more: a rising number, the table, the key of the row if it went or its key changed, and the whole new row as JSON, with its `rowid` where the table has one, because some lists are read in that order. The write path adds a last line with the time of the live clock and a random mark, which is the end of the change. The newest end line always stays, so no number is given twice. A reader outside the database keeps the number and mark of the last one it read. If the database now has an older number, or another mark under the same one, it went back in time, and the reader begins anew. A reader takes only whole changes, so nobody ever sees half of one.

**Why triggers.** They also catch what goes past our code, such as a change by hand in Cloudflare's own editor. Such a change has no end line of ours. The next change or upgrade closes it before its own first line, or else the alarm does within an hour, with an end line that says "by hand". Dropping a table or a trigger makes no line, so the list of tables and triggers is compared each hour too, by a clock of its own, and after each start, and before the steps of a release run. If one is missing, all come back, every reader is signed off in the same transaction, and a new generation begins with a full copy, because changes were missed meanwhile. And nobody can forget them: they are made from the database's own list of tables, as the last act of `migrate`, and a test fails for a table without them. Telling the owner that someone changed something by hand is not built yet.

| Other way | Why not |
|---|---|
| Keep each statement with its values, and run them again | Gives the same result only while nothing but the statements decides. With PostgreSQL, where changes run side by side, it does not. And what is done by hand is missed |
| Keep the commands ("book place 4") | The rules change with each release, so an old command gives another result |
| SQLite's own change sets | Cloudflare does not say that it offers them, and PostgreSQL has none |
| A message queue beside the database | Cannot be saved in the same transaction, so one can happen without the other ([section 1](01-architecture.md)). The table is the queue |

**Only the new row is kept, not the old one.** The old one is in the entry before, or in the full copy.

**Readers sign up,** each with its own place. A line goes when all who signed up have read it, and with no reader only the newest end line stays. There are three kinds:

| Reader | If it falls behind |
|---|---|
| **The sender** | Its lines are never dropped while it is on. A large studio makes about 2 MB a day, so they can wait for months. After five minutes the health page says so, and the warning that the database fills up comes long before they are a danger. If its settings are taken away, its lines go, and the health page says for 30 days that it was on and is off. If they only can't be right, its lines stay, and the health page says so too |
| **The copy for reports** that [#214](https://github.com/lame/openmind/issues/214) designs | It is dropped after 100,000 lines and begins anew. It names the tables it does not want: no secrets, sign-in data or texts of messages |
| **A full copy that is being read** | It takes the changes along before each page, so only a few lines ever wait for it. After a restore or an upgrade in between it stops, and begins anew |

**With PostgreSQL** ([section 29](29-data-store.md)) the same triggers work. Only the numbers are given after the commit, as for events there, because changes end in another order than they began.

### Where a write begins and ends

Commands and jobs change data in one place, `SqlStore::change` in `crates/store/src/repos.rs`. A restore and the migrations open their own transaction today, so the end line goes into one small function around `transact` that all of them use. Everyone who wants to take part in it does so at a fixed point:

| # | What happens | Who may hook in |
|---|---|---|
| 1 | The object takes the request, and finds who asks. Nothing is written | Measurements: the start. Slow work is cut up **here,** into several changes, never inside one |
| 2 | The transaction begins | Nobody |
| 3 | The work: receipt, rule, rows, events, effects. Triggers write the lines | Only commands and jobs, through `Repos` |
| 4 | If there are lines, the end line, as the very last statement | Only the ledger |
| 5 | Commit | Nobody |
| 6 | After the commit: answer, live screens, alarm, wake the sender | Measurements get how long it took, how many lines, and the number of the last one. Readers of the lines are woken. **What happens here may fail or be lost,** so it writes nothing that must not be |

- **One change is one transaction and one end line.** Nobody opens a second transaction for the same change, and nobody waits for the network between 2 and 5.
- **A reader keeps its place in a table that begins with `_`.** Those have no triggers, or reading would itself make lines.
- **Migrations** go: recovery point outside the database, then in one transaction take the triggers off, run the steps, write a line for each with its name and hash, and make the triggers again. Without a new step nothing is touched: the triggers are made only when the stored hash of their text differs. Rows that a step rewrites make no lines: **a reader that comes to such a line runs the same step itself.** So steps hold nothing but SQL whose result depends only on the data, which is true today and gets a check. A reader that does not know the step stops there and asks for a newer release. The reports' copy does not have all tables, so it may begin anew instead.
- **`INSERT OR REPLACE`** may only meet a row with the same primary key, as all eight of today do. Otherwise SQLite removes another row without a line. A check refuses new ones that could.
- **A restore** exchanges all tables in one transaction, in which the large ones only change names ([section 9](09-hosting.md#restore)). Before that it signs every reader off, so it writes no lines, and each of them has to begin again with a full copy. Then a new generation begins.

### What the trial showed

On 2026-12-31 the triggers were added to the database that the tests of `app` use. Each test then rebuilt its database from its first state and the ledger alone, and every table was compared, row by row.

| | |
|---|---|
| Tests of `app`, all with the triggers on | 1,970, all pass |
| Databases rebuilt and compared | 4,093, all the same as the live one |
| Lines in their ledgers | 526,433, from 233 tables |
| Lines for a change that books something | 8 for half of them, 36 or fewer for 95 of 100, which are 1.7 and 7.6 kB before packing |
| Longer for it | About 0.1 ms on average for each change (from about 0.7 to 0.8 ms), in a slow test build |

**It found one trap:** the result of a JSON function keeps a mark inside a trigger, and is then written as JSON instead of text. Six tests failed until each text column was made plain first (`NEW.x || ''`). Cloudflare also takes at most 32 values in a function, so a wide row is written in groups of 30.

The trial was with made-up data and small databases, and not in Cloudflare's runtime. Its code is thrown away. A rebuild from the start of each test does not cover upgrades or restores in the middle of a line: there the trial began anew.

## How it is sent

- **At once.** After each request and each piece of timed work the sender looks for lines. It takes all whole changes that wait, packs and seals them, and writes one file. While that file is on its way, new changes gather for the next. So a quiet studio sends one file for each change, and a rush sends a few each second. A very large change goes in several files of 2,000 lines; whoever reads them stops at the last end line.
- **Only what was really saved leaves.** Cloudflare holds back what an object sends until its writes are safe.
- **In order, without holes.** A file is named after its generation and its place in it, counted from 0 (`gen_…/changes/000000000042`), and holds the hash of the file before. A missing one shows by its number alone. The sealed file is saved in the database (`_ledger_packed`) **before** it is sent. So a second try, also after a restart or an upgrade, sends the very same bytes, and finding them there already is a yes.
- **A name is written only once.** We ask for it with each file (`If-None-Match: *`), and the storage's own policy is to refuse whoever does not ask (piece 4).
- **A sign of life each hour,** also when nothing changed: a file without lines, in the same row of numbers.
- **If the other company does not answer,** the sender waits longer each time, from a second up to a minute, and bookings go on. The lines stay in the database until they are there. After five minutes the health page, `doctor` and the alerts say so. The email to the owners goes when it has lasted an hour, as for everything else that needs them ([section 33](33-monitoring.md#without-a-monitoring)), because a short outage needs nobody.

**A generation** is one unbroken line of changes, with a random name. A new one begins

- when the sender is turned on,
- after a restore, which signs the sender off,
- when a table or a trigger was missing,
- when the database went back in time. The sender notices that by itself: after each start it first settles the file that was on its way, and then, before it sends anything new, looks whether the storage has a later file than it knows of. And if the name of its next file is taken by other bytes, another future of this database wrote it.

**Full copies** make a rebuild short. One goes to the ledger when a generation begins, and then once a week. It is the newest good backup from our own bucket, part by part as it is sealed there, with its manifest last (`gen_…/full/bak_…/`). So the studio's tables are read once for both. Its manifest names the line up to which it took the changes in. **Only a backup that began after the generation did is used:** an older one can lack what nobody saw, and one that came along in a move counted the lines of another database. If there is none, a backup is asked for at once, and again each hour. One run sends for three minutes at most, and the next goes on where it stopped. An upgrade needs none, because its steps are in the line. The backup in our own bucket stays, each night.

**Until the first full copy of a generation is there, usually a few minutes, a rebuild needs the generation before, or our own bucket.** If it takes more than two hours, the health page says so, and that nothing could be brought back from this ledger alone.

### The settings

Five names of the Worker, which only whoever can change the Worker sets. They are not among the [variables](22-variables.md) in the app, on purpose: who takes over an owner's sign-in could turn the ledger off there, or send it to an address of their own.

| Name | What |
|---|---|
| `LEDGER_BUCKET` | The name of the bucket |
| `LEDGER_REGION` | Such as `us-east-1` |
| `LEDGER_KEY_ID`, `LEDGER_KEY` | The key. It may add a file with its lock and lengthen that (`s3:PutObject`, `s3:PutObjectRetention`), read (`s3:GetObject`, `s3:GetObjectVersion`), list the bucket (`s3:ListBucket`, `s3:ListBucketVersions`), read its rule for what is marked (`s3:GetLifecycleConfiguration`) and mark a file as replaced (`s3:DeleteObject`), and nothing else. Never `s3:DeleteObjectVersion`: only that one removes something |
| `LEDGER_ENDPOINT` | Only for another company than Amazon that takes the same requests, such as `https://s3.example.com` |

Without the first four nothing is sent. If some are missing or can't be right, nothing is sent either, and `doctor` and the health page say so. They do not go along in a move to another installation: the page of the move names them. A try-out and a deployment for tests never send anything. The lock works only in a bucket that was made for it, so the installer sets them, and then has each rule of the bucket tried.

### The bucket

[`deploy/storage/amazon.yaml`](../../deploy/storage/amazon.yaml) describes all that is needed at Amazon. A person uploads it there once ([guide](../guide/second-copy.md)). So nobody presses together twenty settings by hand, and we never get a key that could change them.

| Rule | How |
|---|---|
| Nothing is deleted or changed for 90 days | The lock of each file (`COMPLIANCE`) |
| Each name is written once | The policy of the bucket refuses whoever does not ask for it |
| No file without a lock, and none for longer than 91 days | The policy. Else a thief with our key could fill the bucket for a hundred years |
| What is marked goes after 90 days, and then its mark | A rule of the bucket. Nothing that is not marked is touched |
| The key removes nothing for good | It has no right to |
| Somebody is told when no file arrived for four hours, or more than one full copy is marked within a day | Amazon writes to an address of its own. We are not asked, so it also works when everything of ours is gone |
| The bucket stays when the rest is deleted there | `DeletionPolicy: Retain` |

**`openmind-host ledger-on` turns it on.** It compares the root secret from the recovery sheet with that of the instance, gives the Worker the settings, and then has it try each rule with small files under `tries/`. Most are right when Amazon refuses. Without options it only tries the rules again. An answer that does not tell is shown as such, and never as a yes.

**Another bucket begins a new line** with a full copy of its own, because it has nothing of what the one before got. The database remembers the address of the bucket that it sends to (`_ledger_place`), and the sender compares it with the settings before it sends anything. So it makes no difference whether `ledger-on` or a person changed them, or where that was cut short. A new key for the same bucket changes nothing else.

**A thief with our key** can mark files, and what is marked goes after 90 days. The warning from Amazon counts only the last file of each full copy. So the weekly proof also looks whether everything that is still needed is unmarked. If not, it fails, and a person runs `ledger-anew` and makes a new key.

**An older line is marked only if it is surely ours.** Its files have to open with our root key, and nothing came for a month. And this database wrote it, or the company in its newest full copy is the same as here. So if someone sets up a new one after a loss, with the same root key, the old copy stays until it is brought back. Whoever never wants it back empties the bucket at Amazon, once the locks are over.

**In the tests** the template goes, as it is, to [MiniStack](https://github.com/ministackorg/ministack), a program that answers like Amazon on one's own computer (`npm run setup:amazon`, then `tests/worker/ledger-at-amazon.test.ts`). Openmind then sends, makes a full copy, tries the rules, and a new, empty installation gets everything back. It was chosen because it is free, needs no account, takes templates, and follows the rules of users and buckets; LocalStack needs an account since 2026, and MinIO is no longer looked after and takes no templates. It can't show four things, which only Amazon can: the rule against locks over 91 days, which it does not know; that files go after 90 days; the two warnings; and how fast all of it is.

**A new installation sends nothing before it is set up.** When everything is gone, a new one gets the same bucket first and is filled from there. If it sent its own empty state before, that would be the newest copy, and the rebuild would take it.

**How a full copy is made while the studio works.** This is also what [#108](https://github.com/lame/openmind/issues/108) needs for large backups, so **it is built once, for both, and first.**

1. Sign up as a reader.
2. Read all tables in pages, each in a transaction of its own, with a pause after each. **Before each page come all changes since the one before** (if they are too many for one step, the page waits for the next), and then they leave `_ledger`. Each part is sealed and stored as soon as it is full, so neither memory nor the time limits the size.
3. Sum up each table, 2,000 rows at a time, each in a transaction of its own: how many rows there are, where the last one is kept, and one number from the length of every text, some letters of the short ones, and every number in them. That is a line of the copy too, and says what those rows hold after all lines before it. So whoever reads the copy notices a value that is cut, missing or in another column, and nearly always one from before a change. It is no hash: two values of the same length with the same ends can look alike.
4. In one last transaction: the rest of the changes. That is the moment that the copy shows.
5. Write the manifest, with a hash of all lines about each table.

A page and the changes are written in the order in which they were read. So whoever reads a copy from the start to the end, and does what each line says, always has the newest state of each row. Until the last line, rows may point to others that are not there yet. So whoever opens a copy (a restore, the weekly trial) gathers it in **plain tables beside the real ones** (`_staged_…`), with the same columns, a key and no other rules, in short transactions. Where the copy says what some rows hold, the same rows are summed up there too. If anything differs, nothing is used. Only then it fills the real tables in one transaction, where every rule is checked. How large a database that can be, and what comes after, is in [section 9](09-hosting.md#restore). `tools/open-backup` writes out the lines, one after the other.

The form of the copy has the number 2. The one before had none, and is refused: no release was ever made with it, so no studio has such a backup.

**Files** that people upload (pictures, clips, files of an import) go there too, each part sealed, as `files/<company>/<file>/<number>`. The part of the name after the company is the one in our own bucket. They belong to no generation, because a file never changes. Each hour the list in the database, the one of our bucket and the one over there are compared:

| The database wants it | Our bucket | The other company | What happens |
|---|---|---|---|
| Yes | There | Missing | It is sent, so a file leaves within about an hour |
| Yes | Missing | There, or only marked as replaced | It comes back into our bucket, from the oldest writing that opens. So nobody has to do anything after a rebuild |
| Yes | Missing | Missing | It is lost. The log names it, and after three days the health page, the alerts and the email to the owners say so. Not for a file of an import that was read, because all that was in it is in the database |
| No: it was removed, or was about a client who was deleted | | There | It is marked as replaced, and goes for good 90 days later. Not while a failed proof waits for a person, and not within 30 days after another generation wrote there, which may be a rehearsal of a rebuild |

Only files in the folder of our own company are ever marked. One run brings files for a minute, and the next one goes on after the last of them, so one that can't be brought holds up no other. Every 45 days all of them get another 90 days of lock. Then each name with more than one writing is opened as well: if somebody marked the good one and wrote something else over it, that is marked too, the good one is sent again, and the log and the health page say so. One that is in our own bucket but was damaged there is not noticed; whoever deletes it there gets the good one back. The old events that [section 3](03-data-model.md) is to move out of the database into our bucket will go the same way. Videos are not copied, because they are large: a studio keeps its originals.

## Does a booking wait for it?

**No.** This is the choice with the largest effect on people, so here is the other side:

| | Sent at once, nobody waits (chosen) | Each booking waits for the copy |
|---|---|---|
| A booking takes | As long as today | About 0.1 to 0.2 seconds more. Amazon names that for small files; we did not measure it |
| If the other company is down | Bookings go on. The lines wait | **Nobody can book,** or it stops waiting, and then the promise is gone |
| Lost if the database is destroyed this second | What was saved in the last second or so | Nothing that was confirmed |

Before a booking is confirmed, Cloudflare already has it on a majority of several machines. So the gap matters only if somebody destroys the database in the very second after. Card payments are also known at Stripe.

## Who may do what

| Who | Add | Read | Mark as replaced | Lock for longer | Delete, unlock, change the rules |
|---|---|---|---|---|---|
| Openmind | Yes | Yes | Yes | To at most 90 days ahead | **No** |
| The storage company's fixed rule | | | | | Only what was replaced 90 days ago |
| The owner of the storage account | Yes | Sealed | Yes | Yes | Only what has no lock any more. Closing the whole account deletes all |
| Whoever breaks in to Cloudflare | As Openmind | As Openmind | As Openmind | As Openmind | **No** |

- **The lock.** Every file is locked for 90 days when it is written, in the mode that nobody can undo, the owner of the account included ("compliance"). What is needed for longer than 45 days gets another 90. So the newest good copy of the present generation always has one, also when new copies fail for months.
- **Marking is not deleting.** In a bucket that keeps versions, a request to delete without a version only puts a mark on the name. What is marked stays there and can be read for 90 more days. So a thief can at most start a clock, and everyone has 90 days to notice.
- **One bucket is for one installation.** If two write there all the same, neither marks what the other wrote: only a generation that opens with the own root key and was silent for 30 days counts as over. Nor does either mark an uploaded file, until the other was silent for 30 days. And a rebuild passes over those of another root key, and says so.
- **False entries can be passed over.** A thief can add entries that say "all was deleted". Then we rebuild to the moment before. A rebuild looks at every version of a name. Where more than one fits the chain, it takes the oldest by the storage company's own clock, and shows that there were more.
- **A person looks from outside, each month.** Whoever has the whole app in hand also has its weekly proof in hand, and could show a false one. So the owner is asked once a month to open the newest copy on their own computer, without Cloudflare, and to compare a few numbers with what they know: clients, bookings of the week, sales of the month. In the managed service we do that.
- **Something outside watches.** A thief inside Openmind could also turn its warnings off. So the storage account itself writes to the owner when no sign of life came for some hours, or when more was marked or replaced than one week's worth. In the managed service the control plane watches as well.

**Sealing:** as for backups ([section 10](10-security-privacy.md)), with a 256-bit key made from the root key for the ledger alone, a random nonce of 24 bytes for each file, and the name of the file sealed in, so none can pass for another. The storage company sees only names, sizes and times. The connection is to be post-quantum too (`X25519MLKEM768`): Amazon S3 says it takes that.

**The root key is now the one thing that must not be lost.** So `ledger-on` turns it on only when a person has typed the root secret from the recovery sheet, and it is the right one. It is compared on that computer and sent nowhere. A look from outside each month, which opens the files with the sheet alone, is **not built**. When the root key is changed, the old one is kept on the sheet until the last file under it is gone.

**Which company:** the code speaks the S3 interface, behind a port `Ledger`, and needs locks that nobody can undo, keys that cannot delete, a policy that a name is written only once, and a rule that removes what was replaced. We begin with Amazon S3, which has them all and the post-quantum connection. Backblaze B2 has such locks and rules as well; whether its connection is post-quantum we do not know.

## Deleting a client from a ledger that nobody can edit

Ryan's idea of 2026-12-31: clear the ledger at a fixed interval. That is how it works, with one addition: nobody holds the key for it.

1. A client is deleted as in [section 3](03-data-model.md#forgetting-a-person). The ledger gets that as ordinary lines: rows that went, and rows without a name. Older lines leave `_ledger` when they have been sent and the copy for reports has read them. While sending stands still they wait there, and the list of deleted clients says so. The page for deleting a client says what the other company keeps, and for how long.
2. The next weekly full copy no longer has them.
3. When that copy is proven (below), Openmind marks the older copy and the changes before the new one as replaced.
4. **90 days later the storage company's own rule deletes them for good.** So a deleted client is usually gone from everywhere after 14 to 15 weeks, and until then is only in sealed files that nobody looks into. After a restore, or when a new generation begins for another reason, the old one is marked only after it was silent for 30 days, so it takes about five weeks longer. If proofs fail it takes longer too, and the health page says so.

**Nothing goes before something newer was proven.** If full copies stop for any reason, nothing is marked, and the last good state stays for as long as it takes. A rule by age alone would one day delete the only copy of a studio that stood still.

**If the database is rebuilt in between,** deleted clients must not come back. The list of who was deleted, and the sealed notes of it, are applied as the last step, as in a restore. The notes go to the ledger too, because those in our bucket could be gone with it. The list is taken from the whole ledger, also after the chosen moment. The notes lie there in a folder of their own (`erasures/<person>/<when>`), and a rebuild brings back to our bucket those that it lacks. It takes only notes that open with our own root key. One that does not open comes from somebody else, and in our bucket it would delete a living client. **A note leaves within about an hour.** So if the database and our bucket are lost together, the list in the ledger, which leaves within seconds, still names who was deleted, but whoever was deleted in the last hour has to be looked up in it and deleted again by hand. How many clients were deleted after the moment is shown before anyone restores: a thief could have "deleted" everybody that way.

**Why not one key for each client, destroyed when they ask?** It sounds faster, and is not. The keys need a copy outside as well, or losing the database would lose every client. Whoever can destroy a key at once can destroy all of them at once, and that is the loss we want to rule out. So keys would need the same 90 days before they go for good. And a client is not only in rows of their own: a note, a task or a message can name them. For rows it would cost much and gain nothing. For uploaded files it may be worth it one day.

**Why 90 days?** It is the time to notice something. 35 days would delete clients sooner, and leave a month to find out about a fault or a thief. Laws on privacy generally accept that backups run out by a fixed plan, when the person is told and nobody uses them; a lawyer has to confirm it before the first outside customer. The first backup of each month, which our own bucket keeps for a year today, should then go after 90 days too. So we can give a client one answer.

## Rebuilding

`openmind-host rebuild --at "2027-03-04 14:05"`, or without `--at` for the newest state. A time without a zone is that of the computer where the command runs.

1. **Find the last full copy before that moment, and the files after it.** Each file is looked up with all its writings, so what was marked as replaced counts too, for as long as it is there. Where a name was written more than once, the oldest that fits the chain counts, and it is shown that there were more. If a full copy is damaged, the one before it is taken with more changes after it.
2. **Put it together in an empty database:** the one for trials (`TrialDatabase`), which can send nothing. It is an object of its own, so nobody who books waits for it. One rebuild, trial or restore runs at a time. It gathers the full copy in plain tables, runs the changes up to the last whole one before the moment, and then builds the real tables, where every rule is checked. Where the lines tell of steps of a release, the same steps run at the same place. A step that this release does not know stops it, and asks for a newer release.
3. **It becomes an ordinary backup** in our own bucket, whose time is the end of the last change in it. So everything that a restore knows holds for it too: the preview in numbers, the trial, what stays from today, and what is held so that nothing is sent or charged twice ([section 9](09-hosting.md#restore)). The command shows the preview and names the command that restores it. Nothing of today changes before that. Such a backup does not count as the backup of a day. The first nightly backup after it is a day old removes it, also if it was never finished.

**A missing file, a wrong hash or a seal that does not open** stops it, and the answer names the file and the time up to which everything is good. That time can be asked for instead. A fault after the moment that was asked for does no harm.

**If the ledger began anew shortly before the moment,** and the new generation had no full copy yet, the end of the one before is used, and the answer says from when on changes are missing.

**When everything is gone,** `openmind-host create --near <region> --root-secret <file>` makes a new installation, also in another account, and the rebuild fills it. That needs the recovery sheet, the sign-in for the storage account, and a signed release.

**To look up what was lost** without going back: `tools/open-backup` writes out what is in such a backup, on one's own computer. A screen for it is not built.

**How long it takes:** one computer put 75,000 rows a second into a table with two indexes. A week of changes of a large studio is far fewer. The full copy takes the time of a restore. Each hour without a change still has one small file, and six files are read at once. Not measured at Amazon.

**The quicker way for a fresh mistake:** Cloudflare can set the database back in place to any moment of the last 30 days. A command for it uses the same two first questions and the same care afterwards: what stays from today and what is held, and **clients who were deleted since are deleted again.** It is the first choice as long as the database exists.

## How we know that it works

- **Each week, by itself:** the full copy from the week before plus the changes since must give exactly the new full copy, table by table: the same rows, with a hash over all that is in them. It runs in the empty database for trials, from files read back from the other company. If one row differs or a file is missing, nothing is marked as replaced, and the health page, `doctor`, the alerts and the email to the owners say so. They also do if no proof came to an end for 15 days, or if for three days what was replaced could not be marked, a note of a deleted client could not be sent, or an uploaded file is missing in one of the two places. This finds triggers that someone took away. It is tried again each day, because a newer copy may be there.
- **When a person has found out why,** `openmind-host ledger-anew --yes` begins a new generation with a full copy. The old one stays until the new one has passed a proof and the old one was silent for 30 days, and then for 90 days more. Its locks are not made longer meanwhile, so if the new one never passes a proof, the old one is there but no longer locked. The health page says after 15 days that no proof came to an end.
- **In the tests:** every test of `app` ends with such a rebuild, as in the trial. And in Cloudflare's runtime: the object ends between the commit and the sending; an answer is lost; the same file twice; a database that went back in time; the other company down for an hour; a deleted client; a restore.
- **Before the first studio relies on it, and then once a year, by hand:** delete a practice installation with its bucket, and bring it back in another account with only the sheet and the ledger.

## Order of building

| # | Piece | Needs |
|---|---|---|
| 1 | `_ledger`, triggers, end lines; the full copy in pages, together with #108 | The eighth and ninth batch |
| 2 | **Built:** port `Ledger`, sealing, sender, signs of life, weekly full copy, health page, alerts and `doctor` | 1 |
| 3 | **Built:** rebuild, weekly proof, marking as replaced, longer locks for what is still needed, deleted clients | 2, #117 |
| 4 | **Built, not yet tried at Amazon:** set-up of the storage account with its rules (also one that clears marks with nothing left behind them) and warnings, recovery sheet, guide | 2, an account at the storage company |
| 5 | Back to a moment inside Cloudflare | The Cloudflare account ([#131](https://github.com/lame/openmind/issues/131)) |
| 6 | **Built:** uploaded files | 2 |

Migrations 0231 to 0234, of which pieces 1 and 2 use none: the tables of the ledger are made in code, because they have to be there before any migration runs. Ryan decided on 2027-01-01 that it is built before v0.1, that what was replaced goes after 90 days, and that no booking waits for it.

## Not proven yet

| Point | If it is wrong |
|---|---|
| Under a second from commit to the other company | The number is corrected. Nobody waits for it |
| A lock with a limit, a key that only adds and marks, one writing for each name, and the rule for replaced files, all together at Amazon | One bucket for each, or another company. To be tried with a small script as soon as there is an account: `ledger-on` does it |
| Our requests to Amazon. They are written from what its own library `botocore` knows, and signed the same as it does. Not known: whether a name that was marked as deleted can be written again. The sender and the rebuild reckon with it | The adapter is corrected |
| The connection from a Worker to Amazon is post-quantum | The content is sealed with a 256-bit key anyway |
| A row near 2 MB, which is longer as JSON | See below |
| Going back in time at Cloudflare | The rebuild does the same, more slowly |
| The weekly proof of a very large studio within the 15 minutes of a timed task. It reads every file of two weeks, more than the 10,000 requests that Cloudflare allows without asking, so the Worker asks for a million | It is cut short after 8 minutes, tried again after an hour, then after twice as long each time up to a day, and after 15 days the health page says so. Then it has to go in pieces. Nothing is marked meanwhile, so nothing is lost |
| A full copy of 5 GB and more within the 15 minutes of a timed task | It has to go on in the next one where this one stopped. That is not built ([section 13](13-open-points.md)) |

**Long rows:** the line of a row has only the beginning of each text, as much as surely fits when every character grows sixfold in JSON: 250,000 characters shared by all its texts. What is longer goes into a line of its own for each text, with its place in `part`, and there it is no JSON and does not grow. Readers put the two together. Tested with quotes, control characters and emoji near 2 MB.

**Marks for piece 1,** in Cloudflare's runtime on one computer, with the made-up large studio of the [busiest day](30-busiest-day.md) and 600 people who book within a minute. Measured on 2027-01-01:

| Measured | Passes when | Found |
|---|---|---|
| A whole booking request, with triggers and without | At most 5 ms more for half of them, 10 ms for 95 of 100 | 1 ms more for half of them, from 6 to 7. For 95 of 100: 21 and 33 ms in two runs without, 23 and 26 ms with |
| Rows written for a booking, with the lines and their removal | At most three times as many | Follows from the form, not measured: a changed row is one line, written once and removed once, and most rows also have entries in indexes |
| The object starts | At most 50 ms later than without triggers | 20 ms, from 68 to 88 |
| The longest that anyone waits while a full copy is read | 1 second | 0.16 seconds |
| `_ledger` at its largest, during a full copy in a rush and during a large import | 1 GB | The copy takes the lines before each page, so only those of the last moment wait. For the sender: the lines of 75,000 bookings with all that belongs to them are 320 MB, 4.3 kB for each. So a day of a large studio is about 2 MB |

If one fails, tables that hold nothing to keep lose their triggers first.

*Read on 2026-12-31:* Cloudflare on [going back in time](https://developers.cloudflare.com/durable-objects/api/sqlite-storage-api/#pitr-point-in-time-recovery-api), [holding back what is sent](https://developers.cloudflare.com/durable-objects/best-practices/rules-of-durable-objects/), [limits](https://developers.cloudflare.com/durable-objects/platform/limits/) and [the majority of machines](https://developers.cloudflare.com/changelog/post/2026-11-19-durable-objects-runtime-update-reliability/). *Read only in search results, because the pages could not be opened from here:* Amazon on [locks](https://docs.aws.amazon.com/AmazonS3/latest/userguide/object-lock.html), [the right to delete](https://docs.aws.amazon.com/AmazonS3/latest/API/API_DeleteObject.html), [speed](https://docs.aws.amazon.com/AmazonS3/latest/userguide/optimizing-performance.html) and [post-quantum connections](https://aws.amazon.com/about-aws/whats-new/2025/11/s3-post-quantum-tls-key-exchange-endpoints), Backblaze on [locks](https://www.backblaze.com/docs/cloud-storage-object-lock).
