# 23. Connecting other apps

A studio connects the apps it already uses on one page, `/settings/connections`: press "Connect", say yes at the app, and it works. This section says which apps, what the page does, where secrets live, and what has to be registered once before one press is enough. What each adapter does at its provider stays in [section 5](05-integrations.md).

## Which apps

An app gets a place on the page only when connecting it does something at once. Each says in one sentence what that is.

| App | What pressing "Connect" gives | Order |
|---|---|---|
| Google Calendar | The classes everyone may see, in a calendar of their own, kept right by itself | 1 |
| Google Calendar of one person | Times for their tasks, around what they have. On the page of the board, not on this one ([section 20](20-board-and-time.md)) | There |
| Mailchimp | The people who agreed to news, in one audience; who leaves there has left here too | 2 |
| Google Drive | A folder with the money report of each month that is over | 3 |
| QuickBooks Online | Each closed month as one journal entry, for the accountant | 4 |
| Zoom | A meeting for each online class, for studios that stay with Zoom | 5, when classes of the schedule can take place online (M10). A webinar can lead to a Zoom address today, typed in by hand |
| Google Maps, "Book now" | People book a class from the studio's place on Maps | After the website interface (M6), if Google takes us: see below |
| Wellhub | Members of Wellhub book and check in, and each visit is reported | After Google Maps, if Wellhub takes us: see below |
| Stripe | Cards. It has a form of its own under Payments, and the page leads there | There already |
| Instagram, Facebook and other networks | Posting for the marketing hub ([section 14](14-marketing-hub.md)). They use the sign-in of this section | With their adapters |

Why these: each stands in for work that a studio otherwise does twice, by hand. The list comes from what studio systems offer and from the tools beside them; no figures on how many studios use each were found, so the first studios decide what comes next. Asked for less, or in need of nothing here: Slack and Outlook (the calendar link of each instructor works in Outlook already), Zapier (our API, webhooks and MCP do the same), Canva (files go into the library). ClassPass gives its interface only to partners it chooses **[check]**.

## One press

1. The person presses "Connect" at an app. The command takes several apps of one provider at once, so a later page can connect Google Calendar and Drive in one visit.
2. `StartConnection` answers with the provider's address. The person says yes there.
3. They come back to `/connections/return` with a code. `FinishConnection` changes it for keys before the transaction, reads whose account it is, and writes one row for each app that was allowed.
4. Its first work starts in the same minute. Nothing else has to be chosen; what can be chosen has a default.

- **Who.** `connections.edit` for the whole company, with a second factor in the last 10 minutes for the start. The end needs the same sign-in and the secret that this browser kept, so nobody can be made to connect somebody else's account, and a slow visit to Google is not punished.
- **An app of one person** (`is_personal`) is connected, seen and disconnected by that person alone, with the right to work on tasks and without a second factor: it is their account, and it opens nothing of the studio's. It goes to a provider in a visit of its own, never with an app of the company. When they may work on tasks in no studio any more, it is disconnected by itself.
- **PKCE** where the provider knows it, `state` always. The code is sent once.
- **Fewer rights than asked for.** Google lets people untick single rights. Only apps whose rights were all given are connected. If none was, nothing is, and the page says what to tick.
- **An agent never does this.** It can see what is connected and whether it works.
- **The same account again** renews the row that is there, also when it was disconnected or another account was connected in between. **Another account** is refused until the first is disconnected, so two calendars never fill from one studio.

**When it breaks,** the row becomes `needs_sign_in` and the page shows one button, "Connect again". That happens when the person took the right back, changed their password, or the provider ended it. If the calendar itself was deleted there, someone meant it, so the connection is `paused` until a person connects again. The app then makes a new one. While a provider is only down, we try again by ourselves, and the page says when it last worked. What needs no person goes from the page as soon as nothing is left to do. A key that ends before its time is renewed once before anyone is asked.

**A key instead.** Where a provider lets people make a key (`takes_key`), they can paste it, with the same second factor. It is tried before anything is saved.

**Disconnecting** stops all work, except a turn that is under way, which can still write for some seconds. Then it takes the right back at the provider, unless another connection uses the same account, because Google ends all of them together. The keys stay in their row until that is done, or for 48 hours if the provider is down, and in no other place. Who connects the same account again meanwhile keeps the new right. What was written there stays there: it is the studio's. A right that turns out to be of no use, because a box was not ticked or another account is connected, is given back at once.

## Where secrets live

Two kinds, in two places, so neither is ever shown as the other:

| | What | Where |
|---|---|---|
| Of the instance | The id and secret of the app that is registered with a provider, such as `GOOGLE_APP_ID` and `GOOGLE_APP_SECRET` | Variables and secrets (section 22), apart for live and test |
| Of a studio's account | The keys that a provider gave after "yes" | `connections.credentials_sealed`, sealed with the root key for that row alone. No screen, answer, log or export has them |

The page says that an app has to be registered with Google once, and how. It leads to where both are entered, under Variables and secrets. A test deployment has its own database, so it starts with no connection and can't write in the calendar of the live one. If someone connects a real account there by hand, it does write in it, so the page warns. A copy of a live database has another root key: its connections don't open, and count as `needs_sign_in`.

## What must be registered once

One press needs an app that is known at the provider. Without it, a provider shows no page to say yes on. This is per provider, not per studio.

| Provider | Who registers | What stands in the way | Self-hosted |
|---|---|---|---|
| Google | Us for the managed service; one Google Cloud project | `drive.file` counts as harmless. `calendar.app.created` is probably *sensitive*, which wants Google's review of the app, a home page and a privacy page **[check]**. Until then people see a warning page, and 100 people at most can connect **[check]** | The studio registers its own, about ten minutes with the guide on the page. With a Google Workspace and the kind "internal", no review and no warning **[check]**. In "testing", Google ends the connection after 7 days, so the guide says to publish it |
| Mailchimp | Us, in any Mailchimp account | Nothing known. It is a form | The same form, or **no registration at all: paste an API key** |
| Intuit (QuickBooks) | Us | Questions about security before real companies can connect, and since 2026 an address for connecting again **[check]** | Each its own, with the same questions. So most will send the file to the accountant instead |
| Zoom | Us | Review before other accounts can connect **[check]** | The studio's own account needs none |
| Meta and the other networks | Us | App review, the slowest of all (section 5) | Own app, or the broker |

**The broker** (section 5) could spare self-hosted studios this work. It is not built, because Google wants one app to be one product at addresses that its owner controls, and nobody confirmed that it allows an app to serve instances that others run **[check]**. The door is open: a row says with `via` whose app gave the keys.

## One interface for every app

Every app looks the same from outside. What differs stays behind that front, in files of its own. So a new app is an addition and never a change to the others.

| Layer | Knows | Holds |
|---|---|---|
| Page, commands, sign-in, keys, retries, disconnecting | **No app by name** | `app::linked`, once for all |
| `ConnectedApp`, the front: `standing`, `take_over`, `make_place`, `catch_up`, `last_words`, `forget` | That there are apps | `app::linked::apps` |
| One app | Itself alone | A file under `app/src/linked/apps`, its tables, its port |
| One provider | Its own addresses and answers | A module in `crates/adapters` with a client of its own |

**To add an app:** a line in `core::linked::LinkedApp` (name, provider, rights), a door in `ports::linked::OutsideApps`, its file behind `ConnectedApp`, its adapter with a stand-in, and its words. The compiler asks for most of it. A test asks for the line in the list of all apps, and the trial for the rest. No command, job, effect or part of the page is written again.

**To add a provider** as well: its addresses and rights in `AppProvider`, an `AppSignIn`, a client of its own, where its registered app is read (`registration` in `app::linked`, and the variables of section 22), and how to register it, in words.

**Each on its own.**
- One row, one lane and one turn for each connection. Turns of different apps run at the same time, and beside all other work, so a provider that is slow, down or refuses holds up nothing but itself: no other app, and no code to sign in with.
- A turn begins nothing new after 15 seconds, and what it began ends within its lease.
- What goes wrong is written at that connection. A fault of our own in one app is caught there (`our_fault`), and the round goes on with the next.
- No app may name another. A test reads the files and says so.
- A word in a row that this program does not know, from a newer one, hides neither that app nor the others.

**Versions.** A connection keeps the number of the version it was made with (`connections.app_version`), and is served by the code of that version until a person connects again.
- An app that needs other rights, or writes in another way, gets a new version beside the old one: a new number with its rights, and a second implementation. Connections made earlier go on as they were. The page offers "Connect again" and says that the app can do more now. The new version then takes over what the old one kept (`take_over`).
- What was written down of a version never changes, because it is what people agreed to. A test holds the list.
- A version that the running program does not know, such as after going back to an older release, is left untouched.
- An old version is taken out once no connection has it.

**The same trial for all.** One test takes every version of every app through connecting, resting when nothing changed, a provider that is down, a right that was taken back, connecting again, and disconnecting. An app that does not pass it is not merged.

What the parts do:

- `core::linked`: the apps, their versions and providers, addresses and rights, and which rights are enough.
- `ports::linked`: `AppSignIn` (change a code, renew, take back), one for each provider, and one port for each need: `Calendar`, `OwnTimes`, `Audience`, `Folder`, later `Ledger`. `OutsideApps` is the one way to all of them.
- The job `CompareApps` asks each app every five minutes whether it is behind (`standing`), which only reads our own database. For one that is, the effect `CatchUpApp` takes a turn in the lane of its connection, so one connection never does two things at once.
- **Keys** are renewed a little before they end, in that lane, and saved before they are used. A provider that gives a new refresh key each time is therefore never asked with an old one.

### Google Maps and Wellhub: others sell our places

These two are another kind of connection. An app above receives what we send. Here an outside company shows our classes and **takes places in them**, and it calls us. Both begin with a yes from that company to us as a booking system, not with a studio pressing a button. Nothing of this is built. Google's and Wellhub's own pages could not be opened while this was written, so every line is from search results and is a **[check]**.

| | What it needs | What stands in the way |
|---|---|---|
| A booking link on the studio's Google Business Profile | Nothing from us but an address: the studio pastes its booking page there | Nothing. It works today, but it opens our page, so it is not booking inside Maps |
| Booking inside Google Maps (Actions Center, "end-to-end") | Google takes us as a partner: an interest form, a contract of ours with each studio, a test phase of about 12 to 16 weeks, a list of studios, classes and free places, and answers to Google's calls within its time limit | **Whether Google still takes new partners for fitness.** Its overview names fitness; other pages of the same guide list only links ("Redirect") and offers, or only health care. Services sold by membership may be left out |
| Booking on our page from Google ("Redirect") | The same form, about 4 to 8 weeks | Little more than the plain link gives |
| Wellhub | Wellhub takes us as a booking system: a request form, then its guide and a key it issues. After that each studio that is its partner asks for the connection at Wellhub, for each location | Its terms for booking systems are not public |

Rules for both, whatever the company:

- **A share of each class.** The studio says how many places of a class each of them may sell, none by default. They count against the same places as everyone else's, in the same transaction, so no place is sold twice. A place not taken there goes back to all at a time the studio sets.
- **The place is ours to give.** A call from outside goes through the same booking rules as our own page, with the name of the company on the booking.
- **A person from there is not a client who agreed to news.** They get what belongs to the booking and nothing else.
- **What must be signed** (a waiver) can't be asked inside Google. The studio chooses whether such a class is offered there at all; who comes signs at the desk or by the link in the confirmation.
- **Money.** Through Wellhub, the check-in is what makes Wellhub pay the studio, so a check-in here is reported there once and never guessed. It goes in the books as income from Wellhub, not as a sale to the client.
- **In the code:** an app of this kind gets its own port (`Marketplace`: publish places, answer a booking, report a visit) beside `ConnectedApp`, with the same row, versions, page and trial. The calls come in where the webhooks do.

First comes the plain link, with a guide on the page. Asking Google and Wellhub is a decision of the owner of this project, because it is a contract.

### Mailchimp

- **Which list.** The account's first audience. Mailchimp gives every account one, and most plans no more **[check]**. The right covers the whole account, because Mailchimp knows no single rights.
- **Who goes there.** People of a company that is live who said yes to news, with name and language. The port asks for the proof (`Agreed`), so there is no way to add someone without it. Nothing else of a client goes there.
- **A no goes both ways.** Who says no here is unsubscribed there, also if they came to the list in another way and we never sent them. Who unsubscribes there has said no here: everyone who reads emails at that address, and everyone we sent there for it who has another address by now. The newest answer of an address counts, and an older yes does not come back when the person who said no leaves the studio.
- **It is their own no.** Staff can't turn it round, also where they noted a yes without knowing of it. Only a later yes by the person's own hands counts more.
- **A yes goes one way.** Who is only on the list there is left as they are and is not written down here: we have no proof.
- **Nobody comes back unasked.** For someone new to us we ask first how they stand there. Who left keeps that state, unless they said yes again here after it. If they left with their own hand, Mailchimp takes them back only through its own form **[check]**; the page then says so. Who was put away there (archived) before we knew them is brought back, because that is no word of theirs **[check]**. Whom the studio puts away later stays away.
- An address that is no longer anyone's here is archived there, which is not a no.
- **How it hears of a no.** It reads who left, page by page, once an hour and always before it sends anything. The pages overlap, the oldest change first, so nobody is passed over while people move about in the list. A webhook would be faster, but needs an address that the internet reaches, and a missed call would be a no that nobody knows of.
- **Right before each write** it looks again at that one person, because someone may have answered since the turn began. What it is about to send is written down first, so a lost answer is not taken for a sign-up there.
- **Before a key is forgotten** it reads once more who left, and another account gets nobody until that is done. If the key no longer works, the last ones who left can't be read; the page says to connect again first.
- One person whom Mailchimp does not take or let go is left alone for six hours, and holds up nobody else.
- A client's address is never in the address of a request. Mailchimp's own name for a member stands there, a hash.
- What was sent is in `audience_links`, by address and only for people of the company; how far the list was read in `audience_reads`.
- **By key.** A pasted API key opens the same account as a visit, with the same id, so one can renew the other. Our requests go only to a data center that looks like one (`us19`), whatever a key or an answer says.
- Mailchimp has no way to give a right back from outside. The page says where the person ends it.
- Still to come: tags.

### Google Drive

- One folder, made by us, named after the company. The right we ask for (`drive.file`) opens only files that this app made, so nothing else in the account can be read.
- In it: for each merchant and each of the last 12 months that are over, one table with what came in, what it cost, the result, and what the merchant has and owes at the end of the month. A month without any entry has none; one whose entries add up to nothing has a table that says so. The reports of all merchants are in the one folder, and the page says so. Merchants with the same name get files with the same name.
- **Only sums.** Never a client, or what one of them paid. Lists of clients that a studio exports are left out on purpose: in a shared folder they are open to everyone who can open it, and nobody deletes them there when a client asks us to forget them.
- **A plain CSV file, not a Google spreadsheet.** Google makes an id beforehand for a file, so adding it twice gives one **[check]**. Turned into a spreadsheet, the numbers would be read by the language of the account. Google Sheets and Excel open it; an Excel that writes decimals with a comma may want it imported to see its columns **[check]**.
- **When.** A month appears once it is over by the clock of the merchant. While the books of that month are open it is looked at once a day, and written again if a number changed; the table says that it can still change. Once the month is closed it is written a last time and then left alone, also if that happens more than 12 months later. In between, an older month that is still open keeps the numbers it had.
- A person can move, rename or share what is there, also to a shared drive **[check]**. A single file they delete is not made again. If the folder is deleted or in the bin, the connection stops until a person connects again; then a new folder begins.
- A table that Google does not take is left alone for six hours, and holds up no other. A no that is about the whole account, such as no space left, holds up all of them, and the page says that something was not taken.
- Unlike the calendar it also works before the studio is live, because nobody but the studio sees it.
- What was sent is in `folder_files`: the file's id and a hash of the table.
- Still to come: what each instructor is owed, once pay statements exist (M7).

### Google Calendar

- One calendar, made by us, named after the company. The right we ask for opens only calendars that this app made, so nothing private can be read.
- In it: open classes of the next 60 days that the public schedule shows, with name, instructor if the studio shows them, room and address. **Never a private session, a client's name or how many come.**
- **Only of studios that are live** (section 2). Before that the old system shows people the schedule; the calendar is there and empty. While a merchant is paused, its classes stay in the calendar as they are.
- A class that Google does not take is left alone for six hours, or until it changes, so it holds up no other. The page says that something was not taken.
- It is behind when what is wanted differs from what was sent (`calendar_links`, a hash for each event). So a cancelled class goes from the calendar, and one that was moved by hand there is not fought over until it changes here.
- An event's id is made from the connection and the session. Sending it twice gives the same event.
- Making the calendar can't be repeated safely, and this right does not let us list calendars. If that one answer is lost, an empty second calendar can stay behind. The person can delete it.
- What is over stays, as history.
### Own calendar

- One calendar in the account of each person, made by us. The rights open only calendars that this app made, and say when the main calendar is busy, never with what (`calendar.freebusy`). What a time is called there is the title of the task.
- **It is looked at again every 15 minutes,** because what the person has there changes without us. In between, only a change here (tasks, classes, hours) brings a turn. This is the only app that asks its provider when nothing changed here.
- Each time is a row (`task_blocks`): ours, theirs once they moved it, gone once they deleted it, or leaving while we take it out, so that a lost answer does not look like a wish of theirs. A row is known for 60 days after it is over.
- An id of an event is made from the connection, the task and the time, 40 letters long. One in this form that has no row is ours and lost, such as after a restore, and goes. Any other is the person's own, and work goes around it. An id that is known is never given again, because that would undo a move.
- After a restore, the first look forgets the coming times that are missing there and plans them anew. What a person moved after the copy was made is planned anew too.
- An answer that names no calendar, or only a part of the events, counts as a fault. Otherwise all would seem free, or all would seem deleted.
- A time that Google does not take counts as deleted, so it is not sent again and again.
- After disconnecting, the calendar stays with what is in it. The person can delete it there.
