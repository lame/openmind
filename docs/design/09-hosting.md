# 9. Self-hosted and managed

The same signed release runs in both. A test suite runs against both set-ups before every release.

## What a release is

`openmind-<version>.tar.gz`: the compiled Worker with its migrations inside, the web app, a manifest and a signature (ML-DSA-87, section 10). Nobody who installs it needs Rust.

- **The manifest** says the version, the schema version, the oldest version that may go straight to this one, whether it is a security release, what is new, the Worker's settings, the two secrets, and each file with its size and SHA-256.
- **The signature** covers the exact bytes of the manifest, so also every file. It is checked before anything in the manifest is read, and nothing is written to disk before all files are checked. An archive with a file too many, a link or an unsafe path is refused.
- **Building and signing are two steps.** CI has no key, because anyone may open a pull request. Whoever makes a release builds it, compares the SHA-256 of the manifest if someone else built it too, and signs it on a computer that has the key. The steps are in [ci-and-releases.md](../ci-and-releases.md).
- `deploy/src/trusted-keys.ts` lists the keys the installer trusts. It is empty until there is a real one.

## Self-hosted

**Needs:** a Cloudflare account on the Workers Paid plan (from $5 a month) with R2 turned on, and a Stripe account to take cards. A domain in Cloudflare is needed only for Cloudflare Email or an own address.

**Way 1, in the browser:** a "Deploy to Cloudflare" button on a small public repository that holds the current release and its settings. Cloudflare copies it to the person's GitHub or GitLab account, creates the bucket and object, asks for the settings and deploys. This way needs a public repository. The product's source can be separate from it. Two of the settings are secrets: `ROOT_SECRET` and `SETUP_CODE`. The guide page makes both in the person's browser, with a button to copy them and a recovery sheet to save. An instance without a strong enough value for each answers only with "finish the set-up". Everything else, such as the address of its emails, is set later in the app ([22](22-variables.md)).

**Built:** `deploy/src/repository.ts` writes the small repository from a signed release, including its workflow, README and settings. `deploy/src/repository/workflow.ts` holds the workflow that runs `openmind-host propose` once a day. `deploy/src/commands/propose.ts` writes a newer release into a copy and makes the pull request text. `deploy/page/keys.html` makes both secrets in the person's browser, with copy buttons and a recovery sheet to save or print. `tools/release/button.ts` turns a release into the repository and that page, ready to publish. A copied repository keeps the person's name, account, routes, bucket, own variables and observability settings when it takes a new release. The release key in the copy, or one of the installer's trusted keys, must have signed the release. A proposal with a security release says so in its title. The workflow takes the newest `openmind-host` from npm, which may write to the copy, so whoever could publish that package could propose anything. A fixed version would leave each copy with the checks of the day it was made. We accept it, because nothing goes live before a person merges. When the package is published, npm has to be set so that nobody can publish it with a password alone.

**Still to publish:** the public repository that holds a release, the keys page beside it, a release package that the button can fetch, and a real signing key in `deploy/src/trusted-keys.ts`. Until then there is no public button or page. On GitLab no workflow runs, so the person runs `openmind-host propose --folder .` to take a new release.

**Way 2, in a terminal:**

```
npx openmind-host create      signs in through Wrangler, creates what is needed, deploys, prints the address
npx openmind-host doctor      checks settings, connections, limits, backup age, release age
npx openmind-host upgrade     checks the signature, takes a backup, deploys, checks health, or goes back
npx openmind-host go-back     puts the release before back
npx openmind-host backup      makes a backup now
npx openmind-host restore     lists the backups, shows what one would bring back, or restores it
npx openmind-host held        shows what a restore holds, or lets it go
npx openmind-host rebuild     makes a backup of any moment from the copy with another company
npx openmind-host ledger-on   turns on that copy with another company, or tries its rules again
npx openmind-host ledger-anew begins that copy again with a new full copy
```

The installer is TypeScript in `deploy/`, and strict like the rest. It keeps no secrets on disk and is safe to run again: each step first looks at what exists.

**Going back** uses Cloudflare's own rollback to the version before. That version has the secrets of its own time, so the installer changes no secret for its visits ([section 6](06-api.md)). Cloudflare cannot go back over a change of the Durable Object's class, or to a version whose bucket is gone. The installer says before an upgrade when there is no way back. A backup is the way then.

**What an exit from a broken state looks like:** `create` installs the same release again when the instance does not answer. `upgrade` and `go-back` also run when the database was refused, and then need the word `--without-backup`. `doctor` says which of them to run.

**First visit:** `/set-up` asks for the `SETUP_CODE` (the installer makes and prints one), then for the owner's email, company, studio, time zone and currency. Five wrong codes lock the page until a new code is set. It closes for good after use.

**Upgrades:** the settings page says when a release is out, and what is new. With way 1, a small workflow in their repository opens a pull request for each release. The company decides when. Security releases are marked. A release supports direct upgrades from the 12 months before it.

**What self-hosters may use from us, all optional:** push relay, Google and Meta sign-in broker, studio code directory. Nothing else calls home. There is no telemetry unless they turn it on.

## Managed (Openmind Cloud)

**Built, and not yet run on Cloudflare.** The front door and the control plane work in Cloudflare's own runtime on one machine, against a made-up Cloudflare (`tests/worker/managed.test.ts`). Setting them up and the operators' calls are in [managed-service.md](../managed-service.md). What is still to be written is listed at the end of this part.

Four Workers, in our account:

| Worker | Job | State |
|---|---|---|
| **Front door** (`crates/front`) | Looks up the host name, applies the door, and passes the request to that company's Worker. Holds no studio data | Built |
| **Control plane** (`crates/control`) | Customers, releases, operations, health, use, invoices. Its own database | Built, without a payment provider |
| **Relay** | Push, broker, directory, email delivery news | Not yet |
| **Payment relay** | The only holder of our Stripe platform key (section 5). No public address except Stripe's events | Not yet |

Each company is one Worker with its own Durable Object, bucket and secrets. All of them are in one **Workers for Platforms** namespace from the first one on, so there is one way to do everything and no limit of 500 Workers to move away from later.

What this gives: a company's Worker can reach only what is bound to it. A bug in one query cannot show another company's clients, because they are not in that database.

What we accept: gradual rollout by share of traffic is not offered inside a namespace, so we roll out by rings of companies instead. `caches.default` and `request.cf` are off there. A company's Worker trusts only the `CF-Connecting-IP` header for where a visitor comes from.

**The control plane's database** is a SQLite database in one Durable Object, not D1. The reason is the one of section 1: a rule is read, decided in Rust and written in one transaction. It also uses the same `Database` port, and its alarm runs the work that is due. Its tables are the migrations in `crates/cloud/migrations`. [control-schema.sql](control-schema.sql) holds only the tables for what is not built yet.

**The front door** reads one entry from KV for each host name: which Worker, and whether its door is open, read-only or closed. It keeps the entry for 60 seconds, so a change takes up to a minute or so. It never asks the control plane, so studios stay open while that is down. Read-only stops what the staff would change. Reading, signing in (also on the studio's websites), exports and what clients do themselves still work, and so do the rooms of what was already planned. Behind a closed door only signing in, exports and the way out of emails are left. Webhooks and our upkeep pass every door (`crates/cloud/src/door.rs`).

**An operation** (create, upgrade, roll back, suspend, resume, delete) is a list of named steps saved in `operations`. After a crash it goes on from its step. What the control plane asks of the hosting platform is the trait `Host` in `crates/cloud/src/run.rs`, and every call of it can be repeated safely. An upgrade begins with a backup, and a release that does not come up within five minutes, up or down, is replaced by the one before by itself. A clear no from the platform, or an instance with data that says it has no root secret, waits for a person: a second root secret would close all that the first one sealed.

**A release** comes to the control plane as the same signed package that self-hosters get. Its ML-DSA-87 signature is checked each time it is opened, not only when it is stored. Going back to a release that does not know the newest Durable Object migration sends no migrations, because Cloudflare refuses a tag it has passed.

**The upkeep door** of an instance (backups before an upgrade, health with counts) opens only for a caller who can write in its bucket. The control plane puts a one-time object there, asks through the namespace, and deletes it. So no instance holds a key of ours, and no key opens two instances.

**Every ten minutes** the control plane repairs the directory from its database, looks at the health of instances that were not looked at for 15 minutes, moves the rollout on, and once a day reads the use and applies late payment. One step that fails does not stop the others.

**Shared services.** Stream, Email and RealtimeKit belong to our account. An instance does not get account-wide keys: it calls the relay through a service binding, and the relay checks which instance is asking and that the video, room or sending domain is its own. So `VideoHost`, `LiveRooms` and `MessageSender` each have a second small adapter, `ViaRelay`, that passes the same contract tests.

**Rollout:** our own test company, then ring 1 (companies that opted in), ring 2, ring 3. The next ring starts after a day with healthy numbers; a security release does not wait. One ill company, or one failed upgrade, in this ring or an earlier one stops the rollout until an operator carries it on, with or without that company, or ends it. A company is ill after two bad looks in a row. One that an operator rolled back is left alone. Going back means deploying the release before, which works because schema changes take two releases.

**Custom domains:** Cloudflare for SaaS. The company adds one DNS record. Until that is built, each company has `{name}.{our domain}`.

**Not paying:** reminders, then read-only after 21 days, then suspended after 60, with export open the whole time. Deletion only after 90 more days and three notices, and only by a person. Whoever pays is let in again within ten minutes or so of an operator writing it down. A door that an operator closed is never opened by a payment. Clients' bookings are never held hostage.

**Our access:** operators see health and counts, not client data. To look inside, the owner makes a `support_access` row in their own instance, with an end time. The operator's request is signed by the control plane (ML-DSA-87) and names that row. The instance checks the signature, the row and the end time. The control plane cannot make the row. Everything done under it is logged on the company's own audit page.

**Still to be written:** the relay and `ViaRelay`, the payment relay, support access, own domains, a payment provider for our own invoices, emails to companies (set-up code, reminders), and pages for operators, who use a signed-in command line until then.

**Who keeps each company's `ROOT_SECRET`.** Cloudflare never gives a secret back, so if a company's Worker were lost, its backups could not be opened. It was decided on 2026-12-31 that the control plane keeps a sealed copy that only an offline key opens. It makes the root key, seals it, saves the copy, and only then gives the key to the Worker. An instance says the name of the key it has, and a company counts as made only when there is a copy of that very key. Each look at its health checks this again. The private half of the offline key is on no server ([how to make, store and test it](../offline-key.md)), so nobody who gets into the control plane's database can open a backup with what is there. A copy is deleted together with the company. Not built yet: a new root key for a company, and new copies when the offline key is lost.

## A database elsewhere

A company can one day keep its records in a PostgreSQL that it rents or runs, instead of in the Durable Object. What that changes for installing, upgrades, backups and restores is in [section 29](29-data-store.md). Not built.

## Moving between them

A studio can move between self-hosted and managed with all it has, both ways with the same code ([section 28](28-moving.md)). The old instance stops, the new one copies the rest, and the old address forwards until it is deleted. The root key goes along, sealed for the move, so nothing that was signed or sealed before is lost.

## Use and price

Self-hosting is free. What the managed service charges is decided outside this repository. What the code needs:

- **Everything that costs us money has a meter** (`usage_days`), counted per studio. A type of use without a meter and a unit cost cannot be turned on in the managed service. Video is the largest: it is counted by minutes stored and watched. Milestone 1 measures a simulated month.
- **Prices and unit costs are dated data,** in the control database, never constants in code. Still to be written: each month a job compares the sum of all meters with the providers' real bills, and a difference opens a task before invoices go out.
- **Amounts round up** to the next cent.
- **Large use is paid as it happens** (still to be written, with the payment provider). When a studio's open use passes a limit, or the limit its owner set, it is charged then, not at the end of the month. If that charge fails, new video, live and bulk mail pause. Booking never does.
- A try-out studio (section 15) has no video. Its mail and payments are made up, no connection can be added, and it ends after 14 days without use. Its kind is fixed when it is made.
- **What counts as a month:** an account is billed for a month in which one of its instances lived. An invoice is drafted only when the use of every day was read. A rate cannot change for a month that already has an invoice.

The owner is to see the use and the expected invoice on one page, every day.

## Backups

- **Point-in-time recovery** from Cloudflare covers the last 30 days, for mistakes noticed quickly. Openmind keeps the bookmark of the moment before each upgrade that changes the database ([section 3](03-data-model.md#changing-the-schema)). With it, `cf durable-objects export` reads the database as it was then, and changes nothing. Bringing the live database itself back to a bookmark needs code in the object, which is not written. It would also undo everything since, and the release of that time has to be in place first, because the steps are undone too. Reading worked in a real account on 2027-01-01, from about 100 seconds after the upgrade on ([the trial](../trial-at-cloudflare.md)). **Bringing the live one back was not tried.**
- **Our own backup** goes to R2 nightly, encrypted, and can be opened without Cloudflare's help.

*How it is made:* the object reads the tables in pages, with a pause after each for everyone else, and takes along what was changed since the page before ([section 31](31-ledger.md#how-it-is-sent)). So the studio goes on working meanwhile, and the copy still shows one single moment. It packs and seals the rows as it reads them, in parts of 1 MB, and writes each to R2 at once. So its size has no limit of ours, only the time that Cloudflare gives one task: 15 minutes, and 5 minutes of computing, which `limits.cpu_ms` in `wrangler.jsonc` asks for. The settings page shows the size.

*The form:* a gzip file of lines of JSON, cut into parts. Each part is sealed with a key made from `ROOT_SECRET`, for its backup and its place in it, so a part that is changed, swapped or missing is noticed. `tools/open-backup` opens a downloaded one on any computer. **Without `ROOT_SECRET` no backup opens,** so the recovery sheet of the installer matters.

Cloudflare also has an export of an object's database, new this month. Its page says it is meant for debugging and not for backups, can miss the latest writes, and cannot be loaded back. So we do not use it for this.

Then the copy is read back from R2: every part must open, and hold exactly the lines that were written. Only then is the manifest written, read back too, and the copy called a backup. Each week one is restored in an empty database: a Durable Object of a class of its own (`TrialDatabase`), which can send nothing and is wiped afterwards. There the foreign keys are checked, and every table must have as many rows, and the same sums of what is in them, as in the studio ([section 31](31-ledger.md#how-it-is-sent)). One trial or restore runs at a time, and a second restore is refused and says why. An answer of the bucket is waited for two minutes at most, so a silent one cannot keep the next out. A person can ask for both on the settings page.

The copy for reports (`ReportsCopy`, [section 32](32-slow-work.md)) is in no backup. After a restore it is filled anew.

An instance without a bucket makes no backups, and the settings page says that the last try failed. It also can't take a release that changes the database, because the way back is kept there: until it has a bucket, or the release before is back, it answers nothing.

## Restore

`npx openmind-host restore` lists the backups, shows what one would bring back, and with `--yes` puts it in the place of the data. It goes through the upkeep door, not through the app, because it must also work when the database was refused.

1. **A backup of today first,** not older than 15 minutes at the start. In a large studio the trial and the building then take minutes too. What is written between that backup and the exchange is in no backup, so restore when the studio is closed. With a [ledger](31-ledger.md#rebuilding) a state from before the restore can be rebuilt to its last change, so there nothing falls into this gap. A person can say that it goes on without one, which is the only way when the database cannot be read.
2. **A trial** in the empty database. If the number of rows of any table, or the sums of what is in them, come out different, nothing happens.
3. **Building beside** (`crates/store/src/exchange.rs`): the rows are gathered beside the live tables. Then every table with 2,000 rows or more, in the backup or today, is made whole beside the live one, with its indexes and rules, and so is every table that it points to. All of this goes in small steps with a pause after each, so the studio works meanwhile. The database needs room for both.
4. **The exchange:** one transaction in which only names change for the large tables. The small ones are filled, what stays from today is carried over, and the migrations since then run. If anything fails, or the object stops, all is as it was. How long everyone waits depends little on how many bookings there are. It does grow with the number of clients, because how each one signs in and their addresses are written back; with each merchant's books, which are added up before and after; with what was sent in the last 90 days; and with what the newer migrations do when the backup is of an older release. Cloudflare stops an object whose storage works for too long in one go, about 30 seconds in our trial. Two years of a made-up large studio, 295,000 bookings of 30,000 clients in 1.5 GB, came back whole in 131 to 140 seconds on one computer, and this step took 9 to 15 of them. At Cloudflare itself it was not tried yet ([#132](https://github.com/lame/openmind/issues/132)).
5. **Clearing away:** the tables from before, and what a stopped restore left, go a little at a time afterwards, with pauses, which took half a minute there, and always before an upgrade or the next restore begins. The indexes that statements ask for by name get their true names first. Until then, for a few seconds, what asks for an index by its name fails: importing, joining two records, and erasing. The next restore waits until all is cleared. So do timed jobs, texts and payments; only emails go out between the steps, because everyone has to sign in again.
6. **The object ends** a moment after its answer, so that nothing in memory still knows the data from before.

*What stays from today,* if today's data can be read and is of the same company: the list of backups, everyone's no to an email or text, the addresses whose mail came back, which messages went out, which automatic emails were turned off, which connections were ended, which months of a membership were paid, how each person signs in, who has left the team, and the money and access in the two lists below. A no counts more than an old yes, and a key of a stolen phone stays away. A month that was paid since is written down as paid with an amount of 0, because its money is known only at the card provider. Events go on with numbers that were never given out, because a server that is told of them passes over a number that it knows.

- **Money that went out or was used** (`crates/store/src/replace/today/money.rs`): refunds, also those on their way to a card; gift cards that were used, ended or paid back; everyone's credit; passes that were ended; visits that took place on a pass; rewards for a friend; places in a course or class that were paid back; and wages that were released or paid. Each comes with its entries in the books, so the two still agree. What is about something newer than the backup is left out, but for credit: what was spent stays spent, unless it came from an import after the backup, which gives it again when it runs again. An order whose payment was still on its way in the backup, and was paid back in part since, has no pass. Where only one half of something came over, such as credit that was spent on an order that is gone, one entry of the restore in each merchant's books makes up for it as income. What was wrong in the books of the backup before stays wrong, so that the nightly count shows it. A booking that was cancelled without money going back is open again, because undoing a cancellation by mistake is one reason to restore.
- **Access** (`crates/store/src/replace/today/access.rs`): the addresses and numbers of each person, so an address opens the account that it opens today; who may act for whom; who is archived; which saved cards were removed, and which one pays for memberships (a card that was saved since is known again once Stripe is asked); what the studio's own roles can do; and what each website may do and from which addresses, or that it was removed.

*The wrong backup, and then the right one:* a restore forgets what is newer than its backup, also that it was paid back. So a backup from between that one and the moment of the restore is refused until the newest one from before that moment has come back (`restores`). `--without-backup` goes on anyway.

Who was erased stays erased: `erasures` stays, and the last step of a restore erases them in the copy again. The bucket says it too, in `erasures/`, so this holds also when today's data is lost ([section 3](03-data-model.md#forgetting-a-person)).

*What is held,* so that nothing is sent or charged twice:

| What | How |
|---|---|
| Emails, texts and questions to other services that were due by now | `needs_person`, until `openmind-host held --then send` or `--then drop`. What is due later goes out as usual, but for campaigns. `drop` drops only messages and calls campaigns off. What asks a provider about a payment or refund, or tidies up, can be done twice, so it always goes on |
| Timed work, except backups and the watch that [writes to the owners](33-monitoring.md#without-a-monitoring) | Stands still until the same word, whatever else would wake it. New emails, such as a code to sign in, go out |
| Memberships with a bill due by tomorrow or tried again, and those that changed or ended since. All of them, if today is not known | On hold. A person looks at each and goes on, and periods that are over are not charged. The one that runs now is, unless today says that it was paid |
| The yes to be charged a fee by itself, for visits that are over | Gone. The fee is only a bill then |
| Everyone who is signed in, and every connected assistant | Signed out, because their access may have been taken back since |

What nobody can bring back is said afterwards: payments since the backup are known only at the card provider, what was bought since has to be given again (also passes of months that were paid, and the credit of a client who is newer than the backup), and files that were deleted since are missing.

**After the Cloudflare account or the object is lost:** `openmind-host create --near <region> --root-secret <file>` makes a new instance over the old bucket with the root secret from the recovery sheet, and `restore` fills it. `create` makes no new root secret beside backups that it cannot open.
