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

An owner opens it at `/settings/import`: the studio's number there, and the sign-in of someone on the staff, best a person made only for this who may see everything and change nothing. It needs `MINDBODY_APP_KEY`, the key that Mindbody gives to a developer, and the owner must once allow that developer in Mindbody. The sign-in is tried before it is kept. It is sealed, never shown again, and forgotten at the change over, when the import is taken back, or when someone disconnects.

**What it says goes the way of the files.** Each answer becomes rows of the same parts, so names, checks, report, steps and going back are the same, and files can be added for the rest.

| Read directly | Still from files |
|---|---|
| Clients with email, phone, birth date and consent; passes with uses left; classes of the next year with their bookings; private sessions; past visits; ten years of sales | Memberships and contracts, credit, gift cards, saved cards, places in line, the price and the value left of a pass |

- **The first time all is read.** The visits and passes of each client are asked for one client at a time, so 5,000 clients are more than 10,000 questions, which Mindbody may charge for. The page counts them.
- **After that, once a day by itself,** and when someone presses the button: all clients, classes, bookings and private sessions, the sales and visits of the last week, and the passes of only those clients who have a booking or bought something. A pass that staff change there without either is seen when someone reads everything again, which should be done right before the change over.
- **By itself it brings over only what goes on from before.** Until a person brought the first round over, it only reads. New names wait for a person too. When more than a fifth of a part is gone, and more than 20 rows, nothing is changed until a person looks, because an old system that answers too little must not empty the studio.
- **An answer that we do not know stops it,** and is never read as an empty list. A system that is down is asked again later, from the same question on.
- **One question is one step.** The answer and the next question are kept together, so nothing is asked twice after a restart.
- **We only read.** The adapter has no way to change anything there, and a test holds the made-up Mindbody to that.

A row keeps the number it has in Mindbody. A file that has the same rows should name them with the same numbers, or past visits and sales can be there twice **[check]**. Bookings and classes to come are read whole each time, so a booking that only a file had is taken away by the next direct reading.

Not built: hearing of a booking at once, through Mindbody's webhooks. Arketa cannot be read directly yet, because its field names are not known here.

## The path of a record

```
 files ──► read ──► import_rows ──► check ──► a person looks ──► apply ──► compare ──► cut over
           a layout   one shape      a verdict    at names and      small      both       in one
           says which for every      for each     problems          steps      sides      transaction
           column     source         row
```

**One shape.** A row is a `Record`: values by `Field`, such as `person_id`, `visits_left` or `next_bill_on`, each already in our own form (days as `2027-01-05`, amounts in cents, phone numbers with their country). It belongs to an `ImportPart`: people, credit, gift cards, passes, memberships, classes, bookings, private sessions, past visits, past sales, saved cards. Everything after this point knows nothing about Mindbody or Arketa.

**A layout** says what a file is about, which column holds which field, and how the file writes days and amounts. We suggest one from the headers and the first rows. A person confirms it, because no two reports name their columns alike and reports change. The names of our own templates are always understood.

**A value that we could not read is a `Trouble`** on that row, with its field: missing, unreadable, unknown, in conflict, repeated, changed here too, not supported, assumed, or owed. It is never a guess and never a blank. An extra that cannot be read, such as a birth date, is left out and shown. What touches money, days or passes stops the row.

**A verdict** says what becomes of a row: it is made, linked, changed, the same, gone, left out, over, or a problem.

`import_rows` holds the translated record. The files stay in the private bucket and are deleted 60 days after cut-over, and what the rows say with them, but not before a person let the first bills go out. A round without a file about something leaves the rows about it as they were.

## Two kinds of data

**What is true now** becomes real Openmind rows: people, passes with uses left, memberships with their next billing day, credit, gift cards, future classes and bookings. Money owed to clients enters the books as one opening entry for the whole move (`opening_balance`: debit opening_equity, credit deferred revenue, client credit and gift cards), taken from the same sums that the nightly count of the books compares. So the books are right from their first night.

**What happened before** becomes `past_visits` and `past_sales`. Staff see it on the client's page, and reports can include it, clearly marked. It never enters the journal. Rebuilding years of old accounts from exports would give books that look exact and are not.

First-visit, last-visit and visit counts look at both, so "new client" offers are not given to people with ten years of history.

## Matching

- The number of the old system is the first test: a record seen before is updated, never doubled. A file without numbers gets a name made of what does not change about the row, so the same row read again is found again. Two equal rows are one, but for passes and past sales, where someone can have two of the same. More than 200 of them are a mistake for a person to look at. A gift card is called by a hash of its code, because the code is money.
- A new person is linked to an existing one only on a verified same email **and** a matching name. Same email with another name is usually a family, so it becomes a second person who shares the address. The one with the most recent visit gets the sign-in: each is added a moment after the one before, in that order. Staff can change it. A past visit that names only the shared address goes to nobody.
- Someone who may be the same but has another email is never joined automatically.
- Old staff names map to people, old pricing options to products, and old class types to services in `import_names`. We suggest matches by name. A person decides each one.
- A Mindbody pricing option with no match can be turned into a product that is not on sale, so an old pass keeps working exactly as sold.

## Rounds

A merchant has one import, from before it takes bookings until it is live. It goes in rounds, and each step runs in the background, a small piece at a time:

| Step | What it does | What it must never do |
|---|---|---|
| **Read** | Reads the new files, translates, checks each row, and gives the report. Writes only import tables | Touch real rows |
| **Bring over** | Makes real rows in small steps. The merchant becomes `shadow` | Charge, message, expire, mark no-shows or post to the books. `shadow` makes each of these impossible (section 2, *Live or not live*) |
| **The next round** | Reads newer files, as often as wanted. In `shadow` the old system is right: balances and new bookings replace ours, and what is no longer there is taken away | Overwrite what staff changed here; such a row says so and ours stays |
| **Change over** | In one transaction: the merchant becomes `live`, and the opening entry is posted | Start while something differs that nobody signed for |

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

A step is saved together with what comes after it, so one that was cut short is done again and never twice. If a step never works, the page says so and the button to go back still does.

Until cut-over, one button removes what the import made, with its files, and puts the merchant back to `setup`. What staff made stays. A class that staff put a client in stays too. Someone who was brought over but is needed meanwhile, such as for a form they signed, is archived. Tags, and details added to a client who was here before, stay too. Nothing in the books or outside has to be undone, because nothing happened there. After cut-over there is no automatic undo: real bookings and payments exist. The old system should stay open for 30 days, read only, and the full Mindbody export should be asked for before its access ends. The checklist has both.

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
- **Pictures and videos**, each as its own file.

It asks for the second step of the sign-in again, stays open for a day and only for the one who asked, and is written in the log. Every owner sees on the page who took everything along and when. An email that tells them is not built yet. Nothing is prepared on the server: the page asks for 500 rows at a time and makes a new file after 50,000.

Two numbers of the old system can be one person. The page of an import leads to the pairs that look alike, and staff join them there ([section 24](24-everyday-needs.md)). The next reading then finds the one that stayed for both numbers. Taking the import back leaves everyone whom staff joined, without what the import brought, because a part of them may never have come from it.

Not in the lists, and so not taken in again: roles of staff, prices, rules and forms, saved cards, series of classes (only their single dates), notes, and what a client owes. Of what is in them, this gets lost or changes:

- A class that is in the studio and on the web at once has one number of places, which is both together.
- Which studio of the merchant a class is in. An import brings everything to one studio.
- Who pays, when someone pays the membership of another client. The other becomes the payer, and has to save a card.
- What was paid back. A sale is there with what was paid at first.
- A client who was put away is an ordinary client again. The same is so when an import finds someone here who was put away, because what they have there would be hidden with them.
- A pass that begins with its first use has its days once it was used. One that nobody used yet comes without an end, and the report names it so that a person can set one.
- The day on which a pass was sold, when it came to us with an import itself.

It is also how a company moves between self-hosted and managed. A platform people can leave is easier to choose.
