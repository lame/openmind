# 23. Connecting other apps

A studio connects the apps it already uses on one page, `/settings/connections`: press "Connect", say yes at the app, and it works. This section says which apps, what the page does, where secrets live, and what has to be registered once before one press is enough. What each adapter does at its provider stays in [section 5](05-integrations.md).

## Which apps

An app gets a place on the page only when connecting it does something at once. Each says in one sentence what that is.

| App | What pressing "Connect" gives | Order |
|---|---|---|
| Google Calendar | The classes everyone may see, in a calendar of their own, kept right by itself | 1 |
| Mailchimp | The people who agreed to news, in one audience; who leaves there has left here too | 2 |
| Google Drive | A folder with the month's money report and lists that the studio exports | 3 |
| QuickBooks Online | Each closed month as one journal entry, for the accountant | 4 |
| Zoom | A meeting for each online class, for studios that stay with Zoom | 5, when live classes are built (M10) |
| Stripe | Cards. It has a form of its own under Payments, and the page leads there | There already |
| Instagram, Facebook and other networks | Posting for the marketing hub ([section 14](14-marketing-hub.md)). They use the sign-in of this section | With their adapters |

Why these: each stands in for work that a studio otherwise does twice, by hand. The list comes from what studio systems offer and from the tools beside them; no figures on how many studios use each were found, so the first studios decide what comes next. Asked for less, or in need of nothing here: Slack and Outlook (the calendar link of each instructor works in Outlook already), Zapier (our API, webhooks and MCP do the same), Canva (files go into the library). ClassPass gives its interface only to partners it chooses **[check]**.

## One press

1. The person ticks what they want of one provider and presses "Connect". Google Calendar and Drive share one visit to Google.
2. `StartConnection` answers with the provider's address. The person says yes there.
3. They come back to `/connections/return` with a code. `FinishConnection` changes it for keys before the transaction, reads whose account it is, and writes one row for each app that was allowed.
4. Its first work starts in the same minute. Nothing else has to be chosen; what can be chosen has a default.

- **Who.** `connections.edit` for the whole company, with a second factor in the last 10 minutes for the start. The end needs the same sign-in and the secret that this browser kept, so nobody can be made to connect somebody else's account, and a slow visit to Google is not punished.
- **PKCE** where the provider knows it, `state` always. The code is sent once.
- **Fewer rights than asked for.** Google lets people untick single rights. Only apps whose rights were all given are connected. If none was, nothing is, and the page says what to tick.
- **An agent never does this.** It can see what is connected and whether it works.
- **The same account again** renews the row that is there. **Another account** is refused until the first is disconnected, so two calendars never fill from one studio.

**When it breaks,** the row becomes `needs_sign_in` and the page shows one button, "Connect again". That happens when the person took the right back, changed their password, or the provider ended it. If the calendar itself was deleted there, someone meant it, so the connection is `paused` until a person connects again. The app then makes a new one. While a provider is only down, we try again by ourselves and the page says since when.

**Disconnecting** forgets the keys here at once, and takes the right back at the provider unless another connection uses the same account, because Google ends all of them together. What was written there stays there: it is the studio's.

## Where secrets live

Two kinds, in two places, so neither is ever shown as the other:

| | What | Where |
|---|---|---|
| Of the instance | The id and secret of the app that is registered with a provider, such as `GOOGLE_APP_ID` and `GOOGLE_APP_SECRET` | Variables and secrets (section 22), apart for live and test |
| Of a studio's account | The keys that a provider gave after "yes" | `connections.credentials_sealed`, sealed with the root key for that row alone. No screen, answer, log or export has them |

The page says that an app has to be registered with Google once, and how. It leads to the entry in the variables once section 22 is built; until then both are given like the other secrets of the installation (`crates/api/wrangler.jsonc`). A test deployment has its own database, so it starts with no connection and can't write in the calendar of the live one. A copy of a live database has another root key: its connections don't open, and count as `needs_sign_in`.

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
| `ConnectedApp`, the front: `is_behind`, `make_place`, `catch_up`, `forget` | That there are apps | `app::linked::apps` |
| One app | Itself alone | A file under `app/src/linked/apps`, its tables, its port |
| One provider | Its own addresses and answers | A module in `crates/adapters` with a client of its own |

**To add an app:** a line in `core::linked::LinkedApp` (name, provider, rights), a door in `ports::linked::OutsideApps`, its file behind `ConnectedApp`, its adapter with a stand-in, and its words. The compiler asks for each that is missing. No command, job, effect or part of the page is written again.

**Each on its own.**
- One row, one lane and one turn for each connection. A provider that is slow, down or refuses holds up nothing but itself.
- What goes wrong is written at that connection. A fault of our own in one app is caught there (`our_fault`), and the round goes on with the next.
- No app may name another. A test reads the files and says so.

**Versions.** A connection keeps the number of the version it was made with (`connections.app_version`), and is served by the code of that version until a person connects again.
- An app that needs other rights, or writes in another way, gets a new version beside the old one: a new number with its rights, and a second implementation. Connections made earlier go on as they were. The page offers "Connect again" and says that the app can do more now.
- What was written down of a version never changes, because it is what people agreed to. A test holds the list.
- A version that the running program does not know, such as after going back to an older release, is left untouched.
- An old version is taken out once no connection has it.

**The same trial for all.** One test takes every version of every app through connecting, resting when nothing changed, a provider that is down, a right that was taken back, connecting again, and disconnecting. An app that does not pass it is not merged.

What the parts do:

- `core::linked`: the apps, their versions and providers, addresses and rights, and which rights are enough.
- `ports::linked`: `AppSignIn` (change a code, renew, take back), one for each provider, and one port for each need: `Calendar`, later `Audience`, `Folder`, `Ledger`. `OutsideApps` is the one way to all of them.
- The job `CompareApps` asks each app every five minutes whether it is behind, which only reads our own database. For one that is, the effect `CatchUpApp` takes a turn in the lane of its connection, so one connection never does two things at once.
- **Keys** are renewed a little before they end, in that lane, and saved before they are used. A provider that gives a new refresh key each time is therefore never asked with an old one.

### Google Calendar

- One calendar, made by us, named after the company. The right we ask for opens only calendars that this app made, so nothing private can be read.
- In it: open classes of the next 60 days that the public schedule shows, with name, instructor if the studio shows them, room and address. **Never a private session, a client's name or how many come.**
- It is behind when what is wanted differs from what was sent (`calendar_links`, a hash for each event). So a cancelled class goes from the calendar, and one that was moved by hand there is not fought over until it changes here.
- An event's id is made from the connection and the session. Sending it twice gives the same event.
- Making the calendar can't be repeated safely, and this right does not let us list calendars. If that one answer is lost, an empty second calendar can stay behind. The person can delete it.
- What is over stays, as history.
- Still to come: an instructor's own calendar, and reading when they are busy.
