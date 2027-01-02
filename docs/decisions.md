# Decisions

What was decided, by whom, and why. The rules themselves are in the [design](design/README.md); this file says which of
them Ryan chose, and which were chosen while building and **may still be changed**. The twelve decisions that shape
everything are in the [design's README](design/README.md#twelve-decisions-that-shape-the-rest).

A pull request that decides something adds a line here. A choice that Ryan confirms or turns down moves to the first part.

## Decided by Ryan

| When | What | Why, or where |
|---|---|---|
| 2026-12-25 | Rust in the back, one front end for web, iPhone and Android, Cloudflare below it | The goal of the project |
| 2026-12-25 | One installation for one studio or franchise. Hosting it oneself is easy and free; or we run it, for pay | [1](design/01-architecture.md), [9](design/09-hosting.md) |
| 2026-12-25 | Nobody else may offer it as a hosted service | [License](../LICENSE). The license itself was proposed by Claude |
| 2026-12-25 | Sign-in with password, OAuth, authenticator app and passkey. Roles for clients with levels, staff and administrators | [10](design/10-security-privacy.md) |
| 2026-12-25 | Businesses with only private sessions are served as well as those with classes | [18](design/18-private-sessions.md) |
| 2026-12-25 | Build without outside accounts for a time | [plan.md](plan.md) |
| 2026-12-25 | Strict types, at most 10 branches in a function, and commit hooks that enforce it | [11](design/11-quality-gates.md) |
| 2026-12-26 | All cryptography withstands quantum computers. Asked for again on 2026-12-31: the installer and the command line tool refuse a Node whose connections cannot (before 22.20 or 24.5) | [10](design/10-security-privacy.md) |
| 2026-12-26 | No widgets for websites. The studio's own agent builds the page on our API, and choosing and paying stay on the studio's site | Widgets of other systems were too rigid. [19](design/19-site-interface.md) |
| 2026-12-26 | A saved card may be used on a studio's site, after a fresh code by email each time | [19](design/19-site-interface.md) |
| 2026-12-26 | The A/B tests can do what LaunchDarkly can | [21](design/21-flags.md), with what is left out and why |
| 2026-12-26 | Connections to other apps have one common interface, are apart from each other, and have versions | [23](design/23-connections.md) |
| 2026-12-26 | Text messages are an option, through the studio's own Twilio. The front desk that answers uses the studio's own OpenRouter key | [24](design/24-everyday-needs.md) |
| 2026-12-26 | A card reader is part of the staff's own screens | [5](design/05-integrations.md) |
| 2026-12-26 | Managers may approve their own time cards | [20](design/20-board-and-time.md) |
| 2026-12-26 | A strong command line tool, for hosted and self-hosted installations | [25](design/25-command-line.md) |
| 2026-12-26 | Work is merged in large batches, and the checks run once for each | They cost minutes. [ci-and-releases.md](ci-and-releases.md) |
| 2026-12-30 | Checks run at Ubicloud only, never on GitHub's machines | [ci-and-releases.md](ci-and-releases.md) |
| 2026-12-30 | Cedar, inside Openmind, decides who may do what | [27](design/27-access.md) |
| 2026-12-30 | Agents have sign-ins of their own, belong to a person, and can be limited and ended | [27](design/27-access.md) |
| 2026-12-30 | We keep a sealed copy of the root key of each company that we host, for an offline key | [#88](https://github.com/lame/openmind/pull/88) |
| 2026-12-30 | Plans and the state of the work live in the repository and its issues | So that anyone can go on with it |
| 2026-12-30 | The finish line of v0.1. Most permission steps, shifts, playbooks, guest passes, help pages, "we have moved" and the trial on websites come after it | [plan.md](plan.md#the-finish-line-for-v01) |
| 2026-12-30 | At the first studio, requests reach both its old system and Openmind | To compare the answers before anything is switched over. [#170](https://github.com/lame/openmind/issues/170) |
| 2026-12-31 | A rehearsal with a real studio's data is fine once the data stores are secured | [real-data-checklist.md](real-data-checklist.md), [#181](https://github.com/lame/openmind/issues/181) |
| 2026-12-31 | The key that signs releases is kept in 1Password, and only its owner makes it | [ci-and-releases.md](ci-and-releases.md#the-key) |
| 2026-12-31 | Staff with a browser whose connection a quantum computer could open later are refused. Clients are warned and can go on. The share of such browsers is counted, so that clients can be refused later: a setting, not a change of the code | [10](design/10-security-privacy.md#old-browsers) |
| 2026-12-31 | The design allows for a choice of data store, with a PostgreSQL hosted elsewhere as one | Doubt that SQLite is fast enough in the long run. [29](design/29-data-store.md), [#193](https://github.com/lame/openmind/issues/193) |
| 2026-12-31 | PostgreSQL support is built after v0.1. Only the check of new SQL comes before | Replaces a choice from earlier that day to build all of it first, with a line of its own in the finish line. Instead, backups of large databases and long reports are mended first. [plan.md](plan.md#the-finish-line-for-v01) |
| 2026-12-31 | We plan nothing against an outage of Cloudflare itself | Most of the internet is down with it |
| 2026-12-31 | Monitoring with OpenTelemetry, alerts and dashboards is part of v0.1, and no slow task may hold up a studio | [#220](https://github.com/lame/openmind/issues/220), [#214](https://github.com/lame/openmind/issues/214) |
| 2026-12-31 | No slow task holds up a studio, and reports and analysis are kept apart from the database that takes bookings | A long report made everybody wait. Reports are read in short pieces now. [32](design/32-slow-work.md), [#214](https://github.com/lame/openmind/issues/214) |
| 2027-01-01 | A copy of every change is kept outside Cloudflare, and built before v0.1. What was replaced goes from it after 90 days. No booking waits for it | No data may ever be lost. About the last second can be missing if someone destroys the database. [31](design/31-ledger.md), [#219](https://github.com/lame/openmind/issues/219) |
| 2027-01-01 | The copy for reports is built before v0.1 | Reports are fully apart from the first day. Built. Its trial in a real account is still to come. [32](design/32-slow-work.md), [#231](https://github.com/lame/openmind/issues/231) |
| 2027-01-01 | Three faults found in the rehearsal are mended before the first release: an unpaid class is forgotten, a class can't be changed in one step, a late cancel is not seen | [#269](https://github.com/lame/openmind/issues/269), [#270](https://github.com/lame/openmind/issues/270), [#271](https://github.com/lame/openmind/issues/271) |
| 2027-01-01 | The interface is arranged around what each role wants to do, with details one level down, a home page of one's own, long procedures in kept steps, and a front desk that is quick and stays signed in. The first public release waits for the new layout | The screens are crowded, and people have to find what they need at once. [#280](https://github.com/lame/openmind/issues/280) to [#284](https://github.com/lame/openmind/issues/284) |
| 2027-01-01 | Check-ins without a connection come after v0.1 | The desk sees that a check-in did not go through and repeats it. The first release does not wait for it. [#286](https://github.com/lame/openmind/issues/286) |
| 2027-01-01 | Clients can check themselves in with a tap at the desk, in v0.1 | [2](design/02-domain.md#clients-who-check-themselves-in), [#307](https://github.com/lame/openmind/issues/307) |
| 2027-01-01 | What a client signed is kept until the client is deleted: forms, their answers, and scans of paper | No signed document may disappear by itself. This ends the rule that answers go two years after the last visit |
| 2027-01-01 | The staff get a calendar that they can work in, and the first public release waits for it | The one there is can be read, but not worked in. Ideas come from Cal.diy, no code. [#318](https://github.com/lame/openmind/issues/318) |
| 2027-01-01 | Openmind gets a look of its own, which takes the color of the studio | Each studio sets a color already. [#317](https://github.com/lame/openmind/issues/317) |

## Chosen while building, open to change

Made by Claude. Ryan was told of them and has not confirmed them one by one. Most are settings or single rules, and cheap
to change **before** the first studio.

### Booking

- The first in line gets a free place at once. When it is too late to cancel for free, they are asked first.
- Usual rules: free cancelling until 12 hours before, a late cancel or a no-show takes the visit, booking opens 60 days ahead.
- Going live can't be undone.
- A pass for "any class" does not pay for a private session.
- An offered private time is kept for a day.
- Whoever changes a booked class gives the old one up by the rule of a cancel: free in time, and after that at the price of a late cancel. The new
  class is paid in the same way as the old one, so a change never asks for money for the new class. Clients stay within one studio.
  In an A/B test the new class counts as a class that they booked.
- What was cancelled late stays in the lists of the client and of staff with what it cost. Before it is done, the page says exactly what it will cost.
- A form that is missing never stops a booking. What was signed is kept until the client is deleted.
- A form signed on paper is scanned at the desk. Whoever has no time for that goes on, and the form shows that its scan is missing. Of
  a form with a health question the scan is for the same few people as the answers, because nobody can take a line out of a picture.
  So the desk that scans it can't open it again. The desk adds pages, and only a manager removes them, or takes back that the form was signed.
- A course is joined as a whole. Cancelling one pays nothing back by itself.
- Reminders go 24 hours before, and each person can change it.
- For one company, 1,000 people who come within a minute must be served quickly. More may wait ([30](design/30-busiest-day.md)).
- Instructors that the studio does not show by name are never named to clients.
- A search for a substitute is for classes, workshops and courses, never for a private session.
- The tag and the code for clients who check themselves in hold a fixed address, not a code that changes. A changing one needs a screen at the
  desk that is always on, and a tag or a sheet of paper cannot change. So someone could check in from home; the desk sees who did it by themselves.
- They can do it from 30 minutes before the start to 15 minutes after it. Most people come in that time, and a short time leaves little room
  for doing it from elsewhere. Who comes later talks to the desk.
- That it was their own check-in stands in a table of its own, not in a column of the bookings. Adding a column reads the whole of a large table
  during an upgrade ([3](design/03-data-model.md#changing-the-schema)), and few bookings need it.

### Money

- A declined card is tried again 1, 3, 5 and 7 days after the first try. After 7 unpaid days the passes of a membership pause.
- Later periods of a membership cost the price of the day of joining, not the price for new clients.
- A period that was wholly missed is never charged by itself.
- Unused value of a pass is income two days after its last day. An accountant may want this as a setting.
- A studio's currency has to have hundredths. The yen, the Korean won, the Kuwaiti dinar and others like them are refused at the set-up until amounts are written and read in their own unit everywhere.
- Only restricted Stripe keys are taken. One Stripe account for each merchant.
- The desk takes at most 20% off a sale by hand, until the studio sets another limit. More takes a manager.
- Credit never becomes money again. For a check or money paid elsewhere, only an owner or an admin hands out cash. Nobody but an owner or an admin pays back or gives credit to themselves or to those they book for.
- What a disputed payment paid for stands still until the bank gives the money back or staff settle it. Bookings that were made, and the membership itself, stay for a person to decide.
- A gift card becomes credit once and whole. It can't be bought with a saved card, credit or another gift card on a website.
- A bill for a private session comes a day after it. A saved card is not charged for it by itself.
- A deposit goes back by itself; the kind of session says whether a late cancel or a no-show keeps it.
- A fee for a late cancel or a no-show is charged to a saved card only after a yes, is at most 500.00, and by default is only for passes without a limit.
- A sale at the card reader asks for no tip and keeps no card.
- Saved cards only, no bank accounts at first.

### Clients, imports and data

- Two records are joined by people, never by themselves, and it can't be undone.
- A photo of a client helps a person at the desk to know who is there, and that person checks them in. Openmind recognizes no face and
  computes nothing from one: that would need a written yes from each client in many places, and would be wrong at the worst moment.
- Staff who may see clients see the photos, and an instructor those of whom they teach, until a day after the class. Programs, assistants
  and websites get none. The client, or whoever may book for them, can add, change and remove it, also one that the studio took.
- A photo that is replaced or removed is deleted at once. Two records that are joined keep the one of the record that stays. A backup that
  is put back can show a removed one again ([what is open](design/13-open-points.md)).
- The desk can also change the photo of a colleague, as it can change their name. An archived client keeps theirs, because archiving is
  undone with one press; staff can remove it, and it goes when the client is erased.
- The camera opens in our own pages, because a desk has no time to look for a file. One press takes the photo and keeps it. The
  microphone stays closed there.
- The rehearsal gets an installation of its own, in a Cloudflare account used only for Openmind, without email or payments. It is
  deleted afterwards as a whole. So it need not wait for #116, #117 and #118; the week of practice does.
- The files of an import are sealed with a key of the instance. Pictures and clips are not, because they are made to be shown.
- An import links a client to one that we know only when the email is the same and the name matches.
- Imported memberships come on hold, and a person lets the first bills go out. What clients owe does not come over.
- The old system's notices are hints: only a reading changes anything here. Nobody guesses when a booking was made or whether a
  cancel was late: what nobody said is not compared.
- A studio's website passes on what the old system answered, after it answered its visitor. We compare it, tell it nothing, and
  never hold up the change over for it.
- Openmind writes nothing at the old system, so an owner makes the subscription for the notices there and pastes its key here.
- If more than a fifth of something is gone at the next reading of an old system, a person has to look first. We only read there.
- A new client has 30 days to come back, in the reports. Visits with a membership are worth 0 in what an instructor brought in.
- A bookkeeper sees numbers, not the names of clients behind visits.
- A saved card never goes along when two records are joined, and is saved again instead. It is a small burden for the client, and nobody pays with the card of someone else. An address that staff add later opens an account that keeps a card or answers to forms only once it is proven, or once a manager lets the client in with it. Whoever tries it before is sent to the studio, and gets no second account.
- Joining records that hold something worth money takes a manager. The front desk joins the others alone.
- Where a company has several merchants, notes and answers to forms are for the staff of those whose client someone is. A second owner is not refused: a booking is enough. Roles for the whole company see all.
- Only owners and administrators name themselves a guardian. A link made while the guardian works here ends with their last role; one from before stays.
- A first role, and that of an owner, goes with the email that opens the account, typed by whoever gives the role. All else that opened the account ends, also for a client who becomes staff and has to set a password or a passkey again. That is a small burden on one day, and it is then clear which one address opens the account. Other later roles need no email.
- Only an owner changes how an owner is reached, joins a record into theirs or lets them in.
- From one network an address gets 5 emailed codes and 10 wrong passwords an hour, from all networks together 20 and 50.
- A Google address that Google does not run itself begins no account and opens none. The person takes the emailed code.
- Programs that act for a person stop with the first second factor, when staff sign the person out, and when staff take the second factor away.
  Signing out the other devices oneself leaves them running.
- Changing to another authenticator app signs out everything else. Programs go on.
- When a colleague's second factor is taken away, only a code to one email is left to sign in with, and whoever takes it away types that email as the colleague tells it. The account itself may list one that somebody else added. A client keeps the other ways. While a payment of theirs is open, an email that does not open the account yet is refused, because their cards have to be forgotten with it. Keeping them out first ends what is open, and the page says so.
- Whoever works here adds or removes no address, and links no other service, before they have a second factor.
- The list of clients leaves out whoever works here. They have a list of their own beside it, "Team". A search or a tag finds everyone.
- The last visit in that list is the last class that is over and that they had a place in, also if nobody checked them in.
- The page of a client has parts, and the address says which is open: Visits, Purchases, Notes, About and Account. What is rarely
  done and hard to undo (keep out, join, archive, delete) is together under Account.
- On top of that page stands what is asked first: what they owe, what they come with, missing forms and what they have booked.
  They owe what there is a bill for. A visit that only waits to be paid gets its bill a day later, and may have been paid elsewhere.

### Signing in

- Whoever holds a role is only a client until the sign-in has shown two factors. It holds for everyone who works here, not only
  for those who handle money.
- Programs count a person's roles only while that person has a second factor, and the first one ends every program let in before.
  Only a sign-in with both factors lets a program in for someone who works here.
- The email with the studio's numbers goes only to someone who has a second factor. Reminders and news of a flag go to all
  staff, because they open nothing.
- The last second factor of someone who works here can't be removed, only replaced.
- After the set-up, the owner has a day to add the first second factor. Without email there is no other way back in.
- Joining numbers ([#121](https://github.com/lame/openmind/issues/121)) come later, as a second check when someone new adds the first
  factor. The person is also told by email.
- A computer at the front desk stays ready: a manager approves it once, and each person comes in with their name and a PIN.
  A PIN opens the work of the desk at that studio and nothing else. For more, the second factor opens everything for 10 minutes.
- It locks after 15 minutes without a touch. The studio chooses from 5 to 60.

### Team

- One board for each studio. A task that needs a look is finished only by an owner, admin or manager.
- No clock to start and stop. Hours above a person's limit need a reason and are never refused.
- A pay statement never changes after its release. What changes later comes on the next one.
- Pay for a class goes to whoever leads it. A share is taken of what visits used from passes, not of what was sold.
- No overtime rules and no tax forms. The files go to a payroll service.
- Managers can write bills down.
- Favorites belong to the person and not to the computer, and there is room for 24. Until someone chooses, they see six that fit their
  role. With several roles, each of them gives some.

### Messages and marketing

- News and offers go through another service than codes and confirmations, so a complaint about an offer never stops a code.
- Someone who markets writes, a manager approves. New words end an approval, a new time does not.
- Automatic emails are off until a person turns them on. Those after a first visit and before a pass ends go to everyone who has not said no; the others need a yes.
- An assistant can't say that the people in a picture agreed.
- The email always goes; a text is an extra. A limit of 1,000 parts a month to begin with.
- Links in emails about bookings, bills and roles lead to the address where an owner or admin last did something in Openmind, which the
  database keeps (`own_address`). So it follows by itself when the domain changes, after a restore at another address, and after a
  move. Until an owner has done something, an email has no link. A setting would be one more thing to fill in, and would be wrong after
  each change until somebody remembers it. Codes to sign in stay without a link, so that nobody learns to press one there.
- Whoever calls a class off reads before the button how many people get an email. It counts who has a place, not who has an email address
  here, and says so. The reason stays with the staff, because it may be about someone's health.
- A link counts for 30 days. The plan of a code beats the last link.
- Bringing a friend counts only for people who are new, and brings credit a day after the friend's first visit.
- Prices are never tested.

### Long procedures

- What is long comes in steps of a few fields, and each is kept ([7](design/07-frontend.md), _Long procedures_). What is done often and quickly, such as a class or a sale, stays on one page.
- An unfinished form is seen only by the one who began it, and is deleted 60 days after the last change.
- Nothing is made before the last step: there is no half product or half course for others to stumble over.
- In the set-up, a part counts as done because it is there, never because someone ticked it. Any part but the last can be left out.
- What is left to set up is shown until clients can book, and not after that.

### Websites, agents and connections

- Our own box around Stripe's form, and not Stripe's form in the site. Waivers are signed on our own page.
- Payments from a website are confirmed only by our server.
- A bill in the payment box closes after half an hour or five cards and stays owed. It can be opened again, and only the newest box is good.
- The payment box asks for a sign that a person is there only after five declined cards of one person in a day, or ten on one network in an hour: half of what stops them. If Cloudflare can't be asked then, no card is tried. The two keys are optional. We do not send Cloudflare the visitor's address, though its browser part sees it.
- A program that signs people in with Openmind must accept `HS256`.
- A website's server that says no for a day gets no more news until someone looks. Messages to it carry ids only.
- A try-out studio refuses every real Stripe key, test keys too.
- Joining two records changes the id that a website knows the person by, until step 11 of section 27.
- Flags have two environments, `live` and `test`. Turning a live flag off needs no approval. An agent sets `test` alone and proposes for `live`.
- The list of variables is closed in the code. Tests never fall back to a live value.
- Only public classes go into a connected calendar, never private sessions or names. No list of clients goes to Google Drive.
- The command line tool goes through `/mcp`, with the same rights and approvals as any agent.
- No `Cross-Origin-Opener-Policy`: Openmind signs people in for other programs, and their windows would break.

### Video, and hosting

- Nothing is recorded. Guests come in with microphone and camera off. Their names are deleted after 90 days.
- A new video is for nobody until staff choose, also after a restore.
- Erasing a client needs an owner or admin, a strong sign-in and the typed name, and first everything open has to be settled. Never an agent. The books stay and point to a record without a name.
- Who was erased is written into the bucket too, as an id with keyed hashes, and stays there for good. Otherwise a restore of an old backup, or an import, could bring them back.
- A signed waiver is erased with the client. A studio that must keep it prints it first, and the screen says so.
- After a restore, messages, timed work and doubtful memberships wait until a person says so.
- A restore keeps today's refunds, used gift cards, credit, ended passes and paid wages, with their entries in the books, and today's addresses, guardians, archived people and websites. Bookings that were only cancelled come back, because that is often why someone restores.
- A restore builds the large tables beside the live ones while the studio works, and then only names change. The other ways were a studio that is closed while tables are replaced one by one, and a new object that takes the place of the old one. Both need a way back of their own if they stop in the middle, and this one does not.
- After a restore, a backup from in between waits until the newest one from before that restore has come back, because only that one knows what was paid back.
- What was replaced in the copy of every change outside Cloudflare is deleted by the storage company's own rule, and nobody holds a key that deletes ([31](design/31-ledger.md)).
- A backup is read in pages while the studio works, with the changes from our own ledger between them. The form of a backup is a new one, and the old one is not read any more, because no release ever made it.
- No step of a release runs before a way back to before it is in the bucket. There is no exception, also not with `--without-backup`:
  that word is about a backup, which a broken database can't give, and a bookmark takes no time.
- When the steps of a release fail, nothing is answered until the release before is back. An earlier plan was to answer reads from the
  old shape. It would have meant that each release can read two shapes everywhere, for a case that the installer ends within minutes.
- A new column on a table that grows with the years is a table beside it, because SQLite reads the whole table to add one.
- The settings of the copy at another company are given to the Worker only, and not in the app. Whoever takes over an owner's sign-in can then neither turn it off nor send it elsewhere ([31](design/31-ledger.md#the-settings)).
- A state that is rebuilt from the copy at another company becomes an ordinary backup first, and a person restores it with the same command and the same care as any other. There is no second way to replace the data ([31](design/31-ledger.md#rebuilding)).
- What a new full copy replaced there is marked only after the weekly comparison has found it equal, table by table. While a comparison fails, nothing goes, and a person decides when a new line begins.
- The bucket of that copy comes from one template, which a person uploads at the other company. We never get a key there that could change its rules. The installer then tries each rule, and turns the copy on only with the root secret from the recovery sheet ([31](design/31-ledger.md#the-bucket)).
- The tests also run against MiniStack, a local copy of Amazon that others wrote, with fixed versions and hashes. It is never part of a release ([31](design/31-ledger.md#the-bucket)).
- Uploaded files go to that other company too, and the database alone says which there have to be. So what our bucket lacks comes back by itself, also after everything was rebuilt ([31](design/31-ledger.md)). Videos do not go: a studio keeps its originals.
- A new installation sends nothing there before it is set up, so its empty state can't stand in front of the one that is to come back.
- Its weekly full copy is a nightly backup that is copied there as it is sealed, so the tables are read once for both.
- SQLite stays the standard, and PostgreSQL becomes a second choice: both are kept.
- With PostgreSQL the rules stay as they are, and the Worker's engine pauses while the database answers. If that fails its trial at
  Cloudflare, a small server beside the database runs the same rules.
- PostgreSQL is reached through Cloudflare's tunnel only, until a direct connection is shown to withstand quantum computers.
- The managed service: read-only after 21 days without payment, closed after 60, and exports always open.
- A studio moves with its root key, on a ticket that only an owner makes. The new instance works only after the old one gave over, and the old one works again after that only if a person says that the new one is lost for good.
- After two faults in a row of Stripe, emails or texts, people are told, and that service is left alone for ten seconds to a minute.
  One fault can be chance, and a minute is short enough for someone who waits for a code.
- Who waits is told what works meanwhile, and never to try again what was begun: it is finished by itself.
- Anyone may read which of the three is down, because whoever waits for a code is not signed in yet.

### Tools

- The staff have a menu of at most eight groups, in one line, and the pages of a group fold down from its name. A second row with the pages of the open group took height from every page, which wide screens have least of, so it is gone. A role begins where its work is: the desk at the day, whoever leads at Home. We did not fold everything behind one button: what is used all day has to be one tap away.
- Every page that someone goes to by itself stands once in `web/src/parts/destinations.ts`. Its key is kept for favorites, so it never changes. After an action, a button waits for what the page shows, not for the menu around it.
- Fields have types of our own (`crates/contract/src/typed.rs`), not those of a crate such as `garde` or `validator`. Those check a
  value after it was read, and stop at the first field that can't be read. Ours say all wrong fields at once, give the limits to
  the browser through the API description, and add no crate to the Worker.
- A mistake in one field is said before one between two fields, so a form can come back twice.
- Packages are compared with the public lists of vulnerabilities in a check that `main` does not require, because a list can
  change overnight. `cargo audit` and not `cargo deny`: it reads only the lock file, so it needs no Rust and takes seconds.
- TypeScript 6.0, because `typescript-eslint` does not take 7 yet. `cargo test`, `secretlint`.
- The limit for the size of the Worker is ours, 4,800 kB compressed (4,200 and then 4,500 until 2027-01-01). It makes a jump in size a decision; the start does not get slower
  up to there. `docs/design/13-open-points.md`, (h), has the figures.
- New SQL is checked with PGlite, a PostgreSQL that `npm install` brings, so no computer needs one of its own for it. To see SQL that
  macros put together, that check asks the pinned compiler for something that is not in stable Rust yet. Nothing that we ship is built that way.
- A small MCP server of our own, because the crate `rmcp` needs Tokio.
- The standard for accessibility is the guide of `modern-web-guidance` (Ryan, 2026-12-31). Where it names no level, WCAG 2.2 AA.
- Monitoring is in v0.1, with alerts and dashboards. Ryan asked for it on 2026-12-31. Nothing is planned for the case that Cloudflare itself is down.
- We write OpenTelemetry ourselves, and leave Cloudflare's own traces off: those hold whole addresses, with what someone searched for.
- Measurements are sent once, after the answer, and are lost if that fails. A booking never waits for them.
- Words of a fault leave the installation only if they are our own. Of what another program wrote, only the place is sent.
- An installation that no monitoring watches emails its owners what needs a person: after an hour, each trouble once, and never more than
  one email a day, also for the end. Where a monitoring is connected it stays silent, so that nobody is told twice.
- The programs that receive the measurements are pinned, and renewed by hand with a run under load, because their limits fit only what was tried. Tempo stays at 2.10 for now.
- The receiver of the measurements may take 2 GB of memory in all, with a limit for each program, and runs with Docker and with Podman. So it can
  share a server with other work.
- The alert about the weekly check of packages asks GitHub from outside, so that no workflow may write anything.
- The progress towards v0.1 is counted over the lines of its finish line: half of a line when it is built, half when it is proven.
  Closed issues are not counted in it, because many small ones would hide that nothing was tried for real.
- A bank that gives the money for a cancelled private session back makes it go to the client by itself, as at the cancel, but only if
  nothing of that sale was paid back before. Money that was refunded in Stripe's own pages counts on the sale. Only a gift card stands
  still by itself, once all of its payment went back there. The lists to take along have only what is good.
- While the copy for reports can't answer, a report is read from the live database in short pieces, so it is slower and never
  missing. The copy is compared with the live database every night, all of it, and made anew when one row differs
- An email to a group puts its people in line in steps of 80, some seconds apart, so at a large studio it begins to go out some
  minutes after its time. Otherwise nobody could book for seconds.
- SQL that reads all of a large table is refused before it is committed, by what SQLite says it would do. What was there before is in
  a list that only gets shorter.
- Deleting a client at a large studio first looks for their name in all that was kept, in short steps, and then deletes everything at
  once. So it takes some seconds for who deletes, and nobody else waits. If something of theirs changes meanwhile, it begins anew
- The installer takes an address that leads somewhere already only with `--take-address`. Wrangler itself replaces the record, or
  the domain of another Worker, without a question when it does not run in a terminal of its own. The same when nobody can say whether
  it is free. A repair puts Openmind back at the address it had, and does not ask.
- Whoever installs Openmind says in which region the database is made (`--near`, the variable `NEAR`), and the installer makes nothing
  without it. Otherwise Cloudflare makes it near whoever asks first, and never moves it. In our first real installation that was
  somebody on another continent, two minutes before us, and every answer had to cross an ocean. A region that is not understood stops the
  Worker before it makes anything.
- A load test of an installation that somebody pays for ends at once after 60,000 requests or 30 minutes, whichever comes first, unless a
  person allows more.
- Someone who came to a class and never paid gets a bill a day later, for the cheapest single visit that is sold for that class, because
  that is the least they would have paid at the desk. The email is on by default, as for a private session, and each studio can turn it
  off. A class for which no single visit is sold makes no bill: a share of a pack or a membership would be a price that nobody was told.
- The page of sales opens on today. What is not paid, and everything else by its month, are one step away. A day is told with what was
  paid on it, tax and tips included, and what went back on it stands beside that and is not taken off. Credit and gift cards count as
  paid, so this is no count of new money: that is in the reports.
- In the search for a sale, fewer than 7 digits are the number of a sale, and more are a phone number. An area code alone would
  otherwise bring up everyone who lives there.
- A sale that someone began at the desk and left is listed for the half hour that its prices hold, and then it is gone,
  because nobody owes it. Only while a card payment is on its way does it stay, for a month at most.
- At the front desk, a press on a way to pay takes the whole amount at once. A sale that was noted wrongly is paid back from its page.
- A booking at the desk uses a pass that fits, and without one they pay there. Nobody is asked first, so whoever has a pass that fits cannot keep it and pay for this class instead.

### Screens

- The calendar of the staff opens on the week, and on a phone on the day. What it shows is in the address, so a colleague can be sent a link to it.
- A class that is over is pale, and its fields are behind "Change this one". It can still be put right, such as who taught it, but not by accident.
- A short class is drawn at least 44 pixels high where a finger presses, also when that is longer than it lasts. What would be under it then stands beside it.
- A day by teacher has a column for everyone who teaches there, also for who is free that day, because that is what one looks for.
- A private session in the calendar shows its client to whoever may see who comes to it: the desk, and the instructor who leads it. To everyone else it says "Private", and the server does not send the name. An agent also needs the right to read about people ([#318](https://github.com/lame/openmind/issues/318)).
- A series can move to other days of the week with `shift_days`, and then nobody loses a booking. Such a move cancels nothing: where a booked time would find no day in the new series, such as after a last day that did not move along, or every second week across a Sunday, the server refuses it and names the field. Without `shift_days`, a day that is left out is cancelled, as before ([#318](https://github.com/lame/openmind/issues/318)).
- A session that was moved can be put back for as long as its emails wait. Then nobody gets one. Calling off cannot be undone on the server, so it asks first and has no "Undo" ([#318](https://github.com/lame/openmind/issues/318)).
- The line after a move says how many emails go out only for one session. Of a series it says just that they go out, because whoever booked it several times gets one email. Whoever only waits gets none.
- A session that is held is not put where its teacher or room is taken. The screen says so from what it has read, and the server has the last word.
- A whole series moves by at most six days, from tomorrow on, and not from a session that was changed by itself. One that was moved alone and put back counts as changed.
- A session that is held leaves a pale one with a dashed edge in its old place. It is pale by its colors and not see-through, so that its words can still be read.
- A press in an empty place plans once, and the button "Plan a class" every week as before. The usual teacher and room are filled in only if they are free then.
- Free hours that are pulled in the calendar change every week where they count every week, without a question, because nobody is booked by them and "Undo" puts them back. For one day only, one chooses so in the panel. What is booked stays in every case ([#318](https://github.com/lame/openmind/issues/318)).
- A change of free hours for every week leaves a day off, and other time taken out of one day, as it is, and the calendar says so. Opening that day is a change of its own. The form on the desk has the same meaning ([#318](https://github.com/lame/openmind/issues/318)).
- "Only January 5" changes that day alone. It is kept as a difference from the usual week, as the server does, so a later change of the usual week is seen on that day too, where the day says nothing else.
- A press in the free hours opens the panel and writes nothing until one saves, as for a class. New hours begin with two hours every week.
- Putting a private session outside of its teacher's hours is allowed. The time is hatched and said in words, as the studio may have agreed it with them.
- On a computer of the front desk, whoever comes in after someone else begins at their own page. Only the same person goes on where they were.
- The price list says what each price can be used for only where a few words are the whole truth. Of one that is for a tag, for one studio
  of several or for a service and something else, it says nothing. From a class that needs a pass it shows only what fits it, with a link to all.
- The settings and marketing open with a list of their parts in groups. Before, 20 and 11 links stood in a row or behind a button, and on a
  phone nobody found them.
- On a phone only the groups are there at first, each with the names of what is in it, because a list of 21 parts was too long to read. More
  than one can be open. If opening one closed another above it, what a finger just touched would jump away.
- The search of the settings also knows words that are not on the page, such as "Stripe" or "SMS". It looks at pages, not at each field.
- The team and its roles are at `/team`, tags and levels at `/clients/tags`. They are about people, not about how the system is set up.
  The old addresses lead nowhere, because nothing was released with them.
- Discount codes are made under "What is sold". Marketing shows only what they brought in.
- Posts that wait for somebody stand above the week, because they need something and the week does not.
