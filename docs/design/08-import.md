# 8. Moving from Mindbody and Arketa

The goal: a studio changes system over one evening. No client loses a class, a credit or a dollar, nobody is charged twice, and nobody gets a stray email.

## What each platform gives

| | Mindbody | Arketa |
|---|---|---|
| **API** | Public API v6. Needs our developer key and the studio's approval of our app, plus a staff sign-in. Lists of at most 200 rows | Partner API. The studio makes its own key under Settings → Integrations. Covers locations, rooms, classes, clients, purchases, referrals and reservations. No support and no test site, says Arketa |
| **Cost and limits** | Charged per call above a monthly allowance ($0.002 above 5,000, not read at the source **[check]**). Another source reports 1,000 calls a day **[check]** | 25 requests a second, by Arketa's FAQ |
| **Files** | Reports as spreadsheets. Also a paid full export: a ZIP of CSV files, reported at about $500 and offered until 30 days after cancelling **[check]** | Reports as CSV: clients, visits, subscriptions by state, credit balances, gift cards |
| **Not in the API, by reports** | Card numbers | Account credit and gift cards, by one community report **[check]** |
| **Saved cards** | Only through Mindbody's formal export, sent straight to the new payment company | Not documented. Depends on who controls the Stripe account behind it **[check]** |

So neither source alone is enough. **Every part can come from the API or from a file, and one run can mix them.** Which files hold which columns must be confirmed with real exports, so building this starts with samples from a studio that agrees to share, handled as private data and never saved in the repository.

A third reader takes our own CSV templates. It is the way in for every other platform.

## Reading Mindbody without files

An owner opens it at `/settings/import`: the studio's number there, and the sign-in of someone on the staff, best a person made only for this who may see everything and change nothing. It needs `MINDBODY_APP_KEY`, the key that Mindbody gives to a developer, and the owner must once allow that developer in Mindbody. The sign-in is tried before it is kept. It is sealed, never shown again, and forgotten when all of the business has changed over, when the import is taken back, or when someone disconnects.

**What it says goes the way of the files.** Each answer becomes rows of the same parts, so names, checks, report, steps and going back are the same, and files can be added for the rest.

| Read directly | Still from files |
|---|---|
| Clients with email, phone, birth date and consent; passes with uses left; classes of the next year with their bookings; private sessions; past visits; ten years of sales | Memberships and contracts, credit, gift cards, saved cards, places in line, the price and the value left of a pass |

- **The first time all is read.** The visits and passes of each client are asked for one client at a time, so 5,000 clients are more than 10,000 questions, which Mindbody may charge for. The page counts them.
- **After that, once a day by itself,** and when someone presses the button: all clients, classes, bookings and private sessions, the sales and visits of the last week, and the passes of only those clients who have a booking or bought something. A pass that staff change there without either is seen when someone reads everything again, which should be done right before the change over. One that was given back counts as over.
- **By itself it brings over only what goes on from before.** Until a person brought the first round over, it only reads. While something waits for a person, such as a file that was read and not brought over, it only reads too. New names wait for a person as well. When more than a fifth of what was still to come is gone, and more than 20 rows, nothing is changed until a person looks, because an old system that answers too little must not empty the studio.
- **An answer that we do not know stops it,** and is never read as an empty list. A system that is down is asked again later, from the same question on.
- **One question is one step.** The answer and the next question are kept together, so nothing is asked twice after a restart.
- **What it does not say, a file still says:** the price and the value left of a pass, the room of a class, and when a booking was made. When visits were used since, the value goes down with them. A value that we cannot read takes nothing away.
- **Who came is put right for a week.** A visit that nobody put down yet is kept as unknown after three days, and a later reading within the week changes it. After that only a reading of everything does.
- **When a booking was made or cancelled is not in the answers,** because we know no field for it. The notices below bring it, or a file. A booking whose time nobody told is not compared, and never gets a guessed one.
- **We only read.** The adapter has no way to change anything there, and a test holds the made-up Mindbody to that.

A row keeps the number it has in Mindbody. A file that has the same rows should name them with the same numbers, or past visits and sales can be there twice **[check]**. Bookings and classes to come are read whole each time, so a booking that only a file had is taken away by the next direct reading.

Arketa cannot be read directly yet, because its field names are not known here.

## Hearing of a booking at once

Mindbody can send a signed notice for each booking and cancel, wherever it was made. It is what lets our rules practise on everything that clients do there (*Practice before the change*, below).

**Setting it up.** With Mindbody connected, `/settings/import` shows an address, `/hooks/old/{connection_id}`. The owner makes a subscription there for `classRosterBooking.created`, `classRosterBooking.cancelled` and `classRosterBookingStatus.updated`, and pastes the signature key. We do not make the subscription ourselves, because we write nothing there. The key is sealed with the sign-in and never shown again. It stays when someone types the sign-in again for the same studio, and goes with another studio number, with "Stop listening" and with "Disconnect".

**A notice is a hint, never a change.** What is here changes only with a reading. Of a notice we keep its number, what happened, when, the numbers of the class, the client and the booking there, whether a cancel was late, and the places if it says them. Names, emails and phone numbers in it are not kept.

| A notice | What becomes of it |
|---|---|
| Not signed with the key, or changed on the way | Refused, before anything in it is read |
| Of another studio, or of another kind | Answered as taken, so that it is not sent again, and not kept |
| The same one again | Counts once |
| One whose fields we do not know | Counted, with the names of its fields and no value |

**How it reaches a row.** A booking that a direct reading finds takes the time of its newest notice, by the number of the booking, or else by class and client. A cancel takes its time from the notice too. Notices can come twice and in any order, so only the times in them count. What a file says wins.

- `classRosterBooking.cancelled` never says whether it was late. The notice of the new status does. If neither came, nothing is asked **[check]**, and the place that was given up is not counted for others who booked before it.
- The page says when the last one came, how many bookings and cancels were compared, and how many went differently here. New bookings of which no notice came so far are counted, and so are notices that we could not read. When none came for two days while a reading found new bookings, it warns.
- **Five minutes after a notice, that class is read again,** together with others of which notices came meanwhile. So what clients do there is here and compared soon, and not only the next day. At most 25 classes are read together, and at most 300 questions a day are asked for this, because Mindbody may charge for them. What does not fit waits for its turn or for the daily reading, which goes on as before.
- The classes of a reading that stopped are all read again by the next one, and nobody has to do anything for it.
- No such reading begins while something waits for a person, and it changes nothing of other classes, passes or clients.
- They are deleted with the files of the import, and when it is taken back.

## Hearing what the website was told

While both systems run, the studio's own website still asks the old one. Its server can pass on what the old system answered, and we compare that with what we would have said at that moment. So the week beside the old system tries the answers that clients see, and not only the bookings.

**Setting it up.** "Make a key" on `/settings/import` shows an address, `/hooks/answers/{import_id}`, and a key, once. The website's server sends `POST` with the key in `Openmind-Answer-Key`. The key is a secret of that server and never belongs in a page. It is good for this and nothing else. A new one replaces it at once.

```json
{"at": "2027-01-06T17:00:00Z", "said": {"type": "places", "classes": [{"class_id": "812", "left": 4}]}}
{"at": "2027-01-06T17:00:00Z", "said": {"type": "client", "client_id": "100", "classes_until": "2027-04-06T04:00:00Z", "passes_since": "2025-01-06", "classes": ["812"], "passes": [{"pass_id": "55", "left": 6}]}}
```

- `at` is when the old system answered. An answer more than 10 minutes old, or more than a minute ahead, is taken and not compared.
- `left` of a class is the places left in the room. We know no separate limit for booking online, so the website sends the number without it.
- `classes_until` and `passes_since` say how far ahead and back the website asked: bookings of classes that start before that moment, and passes bought or started since that day. We look no further on our side.
- `classes` of a client are the ones they are booked in and that are still to come. `left` of a pass is `null` when it has no limit. The numbers are the old system's own.
- A body has at most 64 KiB, 200 classes and 100 passes. Anything else in it, such as a name, is refused, so that nobody sends one by mistake.

**What we say back is only whether it was taken,** never what we would have answered: 200 with nothing in it, 400 for another shape, 403 for a wrong key. The website sends it after it answered its visitor, waits for nothing and does not try again. If Openmind is down, nobody there notices.

- **It changes nothing here.** It gives no place, sends nothing and moves no money.
- **It compares only what a reading could know.** A class or client of which a notice came after the last reading counts as not compared. So does everything while a reading or an import runs or stopped, and while rows wait to be brought over, and a class of which a booking could not come over. A quick reading brings no passes, so those of a client with a notice are compared again after the daily one. A difference in them stays listed until then. The notices don't cover private sessions, so one booked since the daily reading shows as a difference in its pass.
- Classes, clients and passes that we don't have are counted, and are no difference.
- A notice that comes later than the answer takes the answer back, because it may explain it. Without notices, a booking made since the last daily reading shows as a difference, and the page says so.
- Visits that Mindbody counts without naming a client are in its number of places and not in ours **[check]**.
- A class or pass whose line of business has changed over is left out, because the old system does not lead there any more.
- For each class and client only the newest answer is kept, with both sides and since when they differ. The page lists the differences, except of classes that have begun.
- **They do not hold up the change over.** A difference shows where to look; what must be equal by then is in *The report*.
- Answers and key are deleted with the files of the import, and when it is taken back.

## The path of a record

```
 files ──► read ──► import_rows ──► check ──► a person looks ──► apply ──► compare ──► cut over
           a layout   one shape      a verdict    at names and      small      both       in one
           says which for every      for each     problems          steps      sides      transaction
           column     source         row
```

**One shape.** A row is a `Record`: values by `Field`, such as `person_id`, `visits_left` or `next_bill_on`, each already in our own form (days as `2027-01-05`, amounts in cents, phone numbers with their country). It belongs to an `ImportPart`: people, credit, gift cards, passes, memberships, classes, bookings, private sessions, past visits, past sales, saved cards. Everything after this point knows nothing about Mindbody or Arketa.

**A layout** says what a file is about, which column holds which field, and how the file writes days and amounts. We suggest one from the headers and the first rows. A person confirms it, because no two reports name their columns alike and reports change. The names of our own templates are always understood.

**A value that we could not read is a `Trouble`** on that row, with its field: missing, unreadable, unknown, in conflict, repeated, changed here too, not supported, assumed, owed, or of a line of business that runs here by now. It is never a guess and never a blank. An extra that cannot be read, such as a birth date, is left out and shown. What touches money, days or passes stops the row.

**A verdict** says what becomes of a row: it is made, linked, changed, the same, gone, left out, over, or a problem.

`import_rows` holds the translated record. The files stay in the private bucket, each part sealed with a key of the instance, and are deleted 60 days after cut-over, and what the rows say with them, but not before a person let the first bills go out. A round without a file about something leaves the rows about it as they were.

## Two kinds of data

**What is true now** becomes real Openmind rows: people, passes with uses left, memberships with their next billing day, credit, gift cards, future classes and bookings. Money owed to clients enters the books as one opening entry for the whole move (`opening_balance`: debit opening_equity, credit deferred revenue, client credit and gift cards), taken from the same sums that the nightly count of the books compares. So the books are right from their first night.

**What happened before** becomes `past_visits` and `past_sales`. Staff see it on the client's page, and reports can include it, clearly marked. It never enters the journal. Rebuilding years of old accounts from exports would give books that look exact and are not.

First-visit, last-visit and visit counts look at both, so "new client" offers are not given to people with ten years of history.

## Matching

- The number of the old system is the first test: a record seen before is updated, never doubled. A file without numbers gets a name made of what does not change about the row, so the same row read again is found again. Two equal rows are one, but for passes and past sales, where someone can have two of the same. More than 200 of them are a mistake for a person to look at. A gift card is called by a mark of its code, made with our own key, because the code is money.
- A new person is linked to an existing one only on a verified same email **and** a matching name. Same email with another name is usually a family, so it becomes a second person who shares the address. The one with the most recent visit gets the sign-in: each is added a moment after the one before, in that order. Staff can change it. A past visit that names only the shared address goes to nobody.
- Someone who may be the same but has another email is never joined automatically.
- Old staff names map to people, old pricing options to products, and old class types to services in `import_names`. We suggest matches by name. A person decides each one.
- A Mindbody pricing option with no match can be turned into a product that is not on sale, so an old pass keeps working exactly as sold.

## Rounds

A merchant has one import, from before it takes bookings until all of it has changed over. It goes in rounds, and each step runs in the background, a small piece at a time:

| Step | What it does | What it must never do |
|---|---|---|
| **Read** | Reads the new files, translates, checks each row, and gives the report. Writes only import tables | Touch real rows |
| **Bring over** | Makes real rows in small steps. The merchant becomes `shadow` | Charge, message, expire, mark no-shows or post to the books. `shadow` makes each of these impossible (section 2, *Live or not live*) |
| **The next round** | Reads newer files, as often as wanted. In `shadow` the old system is right: balances and new bookings replace ours, and what is no longer there is taken away | Overwrite what staff changed here; such a row says so and ours stays |
| **Change over** | In one transaction: the merchant becomes `live`, with all lines of its business or only some (below), and the opening entry is posted | Start while something differs that nobody signed for |

**Change over in parts.** The person chooses which lines of business move now: workshops, private sessions, classes, or none of them yet (section 2, *One line of business at a time*). The others go on following, and rounds go on as before, for them only:

- What an import made for a line that moved is ours from that moment (`import_rows.ours_since`). No later round changes it, takes it away or compares it.
- Something new of such a line in a later file is a problem on that row, `runs_here`: someone booked in the old system where nobody looks any more. A person puts it right.
- Each time, the opening entry holds what the lines that moved add to the count of the books. All of them together are the same as one entry for the whole move, and a test holds it to that.
- A booking that moved keeps what paid for it, also when that pass follows until later (section 2). So its place in the old system stays booked there: the old system goes on taking the visit from its own pass, and here it is taken off a pass that follows for as long as the old system has yet to do it. A late cancel in the old system of a place that a pass of ours paid for gives the visit back; staff take it off again if the studio wants that.
- If the pass moved first, what a place in the old system took from it stays taken, also when the class is over and the files do not name it any more. A place that is cancelled there gives the visit back, and a new one takes from the pass that was brought over.
- A step that keeps failing can be given up. What is here stays, and fresh files can be read. If a reading was given up, its files count as not read, and nothing changes over before they are read and looked at.
- The day on which the old system stops charging is asked for only when classes are among them, because memberships come with the classes. The first bills wait from then on.
- With the first part the button to take all of it back is gone. The import is over, and its files are deleted 60 days later, once the last line has moved.

**Practice before the change.** While a line follows, our rules answer the same questions as the old system did, and both answers are kept side by side (`practice`). So a studio sees what would have gone differently here before anything depends on it. It begins with the second reading, because the first only says how things stand. A booking that was made before the last reading of bookings is not asked about. For a direct reading, that is the moment at which it began. A day is left, because a file can be older than the moment it came, so a booking that waited for a person can still be asked about.

| What happened there | What our rules are asked | What a difference is |
|---|---|---|
| Someone booked, and a file or a notice says when | Would the client have got a place at that moment, by our booking window, places, waitlist and passes? | Another outcome, or another pass. If the old system does not say what paid, only the outcome counts |
| Someone cancelled, and a file or a notice says when | In time, or late? | The other of the two |
| A membership was billed | When is the next bill, and how much is it? | Another day or amount |

- A booking is answered in a transaction that is always rolled back (`aside`), after what came later was taken out again, and places that were given up later count as taken. So the answer is the one of that moment, and nothing is kept but the two answers. Nobody is told anything, no money moves, and nothing is ever sent to the old system.
- A person can say about each difference why it is fine. The note and their name stay.
- A difference that nobody explained, in a line that is to change over, asks for the note of the change-over.
- A bill is asked about when its day came, and not for a member on a break. Our day is the one of our billing days that is nearest to theirs.
- When the studio calls a class off, its clients did not cancel, so nothing is asked. For a class that is over by the next reading, this is known only if the file still has the class, as called off.
- Not practised: who moves up from the waitlist, free times of private sessions, a booking that came and went between two readings, and how many visits are left on a pass. The last one is compared by the report.
- The answers go when the import is taken back, and with its files.

**What a newer file does to the older.** A row that is not there any more, a class that is called off and the bookings of that class are taken away. The report counts them on their own, and the button says so before it does it. A column that is missing says nothing, so a list of clients without phone numbers takes no number away; an empty cell does. A row that has a problem now leaves what came over before as it was, and so does a private session whose new time is taken.

What an import made stays marked as made. A second round over the same files changes nothing, and a test holds it to that.

**Nobody gets a message by accident.** Before the switch, `shadow` blocks it. After the switch, `due_messages` looks only at things that happened after `live_from_at`: an imported booking gets its reminder, but no confirmation, welcome or "we miss you" is sent for the past. The studio sends the "we have moved" message itself.

**Imported bookings know what paid for them.** For each pass, the new entitlement gets `uses_granted` = uses left plus the future bookings it already paid for, and one use row for each of those bookings. So a later cancel gives the use back to the right pass. Whether the old system had already taken those uses off is a fact of each source, `FutureUses::AlreadyTaken` or `NotYet`, suggested by the source and confirmed by a person, until real samples prove it **[check]**. Visits are given back only to a pass that the import made, or to the paid month of a membership that it made: a pass that staff made here, or a month to come, had nothing taken off. If the source does not say which pass paid, our own choice rule picks one, and the report lists the row as `assumed`. A visit that no pass pays for is listed too, because nobody can tell from a file whether it was paid in another way. A private session of that kind gets a bill afterwards, if its option is paid that way (section 18), so staff look at the list before the change.

**The books open at the switch,** not at Apply. So catch-up can change balances freely without correcting entries. Before the switch there are none.

**Nobody is charged twice.** At cut-over:

1. The studio turns off autopay in the old system and confirms it here, with the first day on which nobody is charged there. That is today, or tomorrow when it charged this morning. We cannot see or do this for them. Without that date, nobody with members changes over.
2. Every membership comes over on hold, so nothing is charged by itself.
3. The first Openmind period starts at the old next billing day. A day that has passed already is a problem on that row, for a person to look at.
4. On the first billing morning, the owner lets the bills go out. Until then all wait. After that it runs by itself.

A member on a break comes over on that break, with the days they have paid for already. If no paid day is left, the first bill is on the day the break ends, and that day becomes the billing day. A member who has not paid comes over as past due, without paid days, and is never charged by itself. A member who ended with days left but without a last day is a problem for a person to look at.

**Money a client owes** does not come over. The row says `owed`, and the report shows the difference.

**Cards**

| Way | When |
|---|---|
| The old processor sends the cards to the studio's own Stripe account, under Stripe's import process. Stripe gives a file that maps old ids to new ones, which is read like any other file | Mindbody, and any other processor |
| The customers already are in a Stripe account the studio controls: connect that account and add a list with the customer id of each client | Possibly Arketa **[check]** |
| After the move, each member without a card gets an email with the page where they save one | Always possible, and the fallback |

Card transfers take the other companies' time (Stripe says up to 10 business days after it gets good data), so the checklist starts them first. Card numbers never pass through Openmind.

The file names a client, by number or email, and their customer id at Stripe (`cus_...`). A client of ours is then known at Stripe as that customer, and Stripe is asked which cards they have. The card that was saved last is the one that memberships are charged to. For that, the studio's Stripe account must be connected first, and the file must be here before the move. Going back forgets these customers and cards here. At Stripe they stay.

The page counts the people who pay a membership and have no card, also when someone was moved whom Stripe has no card of. While the first bills wait, a person can have all of them asked by email, at most once a day. Nobody is asked before the move, because clients hear nothing from Openmind until then.

**Consent.** A clear yes in the old system is copied with the evidence `import`. Missing or unclear becomes `unknown`, which means no marketing. A no stays a no.

**Signed waivers** come as "signed on this date", with the document when there is one. Without either, the client signs again at the next booking.

## The report

It counts the rows of each part by verdict, lists every row that someone should look at with its reasons, and compares both sides:

- people
- credit and gift cards, to the cent
- visits left on passes
- memberships, and the sum of their next bills
- bookings to come

A difference must be zero, or the one who changes over says in a note why it may stay. The note, their name and the report are kept.

Not in it yet: the value of passes by product, and each full class compared by name.

## Going back

A step is saved together with what comes after it, so one that was cut short is done again and never twice. If a step never works, the page says so and the button to go back still does. Once a part of the business runs here, that button gives up only the step.

Until the first cut-over, one button removes what the import made, with its files, and puts the merchant back to `setup`. What staff made stays. A class that staff put a client in stays too. Someone who was brought over but is needed meanwhile, such as for a form they signed, is archived. Tags, and details added to a client who was here before, stay too. Nothing in the books or outside has to be undone, because nothing happened there. After cut-over there is no automatic undo: real bookings and payments exist. The old system should stay open for 30 days, read only, and the full Mindbody export should be asked for before its access ends. The checklist has both.

## Size and pace

A step reads up to 256 KiB of a file, or looks at or brings over up to a few hundred rows, about 50 ms of work. Then it waits as long as that took, and longer the busier the studio is, so the studio stays quick. No step looks at all rows but the last of each piece of work, which counts them: the others find their next ones by an index. The pages of the export are read in the order of their key, and a test looks at the plan of each query. If one row cannot be saved, the step goes through its rows one by one, and that one becomes a problem. Files are sent in parts of 1 MiB and read from R2 in ranges.

`npm run load:import -- 100000 2000000` brings 100,000 made-up clients and 2 million past visits over, while the other studios of the company get 100 requests a second, a tenth of them bookings. Result of 2026-12-26 on one machine that also sent the requests, in milliseconds:

| | 50% | 95% | 99% | Longest |
|---|---|---|---|---|
| All reads | 6 | 44 | 81 | 2,003 |
| All writes | 7 | 45 | 86 | 2,144 |
| Booking a place | 8 | 47 | 86 | 2,114 |
| Without an import | 4 | 6 | 12 | 135 |

Reading took 9 minutes and bringing over 7. The database grew from 225 MB to 1,050 MB. The longest answers come from two moments, at the end of each of the two pieces of work, when all rows are counted once. On Cloudflare this was not tried yet.

## Leaving Openmind

Whoever may edit the company takes everything along at `/settings/export`, at any time, for free, in both hosting modes:

- **Lists**, one CSV file for each thing an import reads, with our own names for the columns. The reader named `openmind` takes them back in. A test does so and compares every list. What was brought here before goes along too.
- **Every table**, one JSON object in each line with the name of the table and the row. It has what no list holds: settings, rules, forms, messages, the books. No reader takes it in; it is there so that nothing is lost. Passwords, keys, sessions and all else that only opens doors stay out, and so does every new column whose name ends like a secret. Answers to forms and sensitive notes come only in a second file that is asked for by name.
- **Pictures and videos**, each as its own file. Scans of forms signed on paper are not among them yet, only which ones there are ([#320](https://github.com/lame/openmind/issues/320)). Each can be opened and saved on the page of its client.

It asks for the second step of the sign-in again, stays open for a day and only for the one who asked, and is written in the log. Every owner sees on the page who took everything along and when. An email that tells them is not built yet. Nothing is prepared on the server: the page asks for 500 rows at a time and makes a new file after 50,000.

Two numbers of the old system can be one person. The page of an import leads to the pairs that look alike, and staff join them there ([section 24](24-everyday-needs.md)). The next reading then finds the one that stayed for both numbers. Taking the import back leaves everyone whom staff joined, without what the import brought, because a part of them may never have come from it.

Not in the lists, and so not taken in again: roles of staff, prices, rules and forms, saved cards, series of classes (only their single dates), notes, and what a client owes. Of what is in them, this gets lost or changes:

- A class that is in the studio and on the web at once has one number of places, which is both together.
- Which studio of the merchant a class is in. An import brings everything to one studio.
- Who pays, when someone pays the membership of another client. The other becomes the payer, and has to save a card.
- What was paid back. A sale is there with what was paid at first.
- A client who was put away is an ordinary client again. The same is so when an import finds someone here who was put away, because what they have there would be hidden with them.
- What stands still because its money went back: a pass, a gift card, or that part of someone's credit ([section 2](02-domain.md#when-a-bank-takes-a-payment-back)). It is in the tables. Such a pass comes along without visits while a booking to come holds one of them.
- A pass that begins with its first use has its days once it was used. One that nobody used yet comes without an end, and the report names it so that a person can set one.
- The day on which a pass was sold, when it came to us with an import itself.

It is also how a company moves between self-hosted and managed. A platform people can leave is easier to choose.
