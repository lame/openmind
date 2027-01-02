# 7. Front end

One TypeScript app for browser, iPhone and Android. React 19, Vite, TanStack Router and Query, and Capacitor 9 for the phone shells. Capacitor was chosen over Tauri 2 because it has an official push plugin and a longer record on phones. Nothing outside `platform/` knows which one it is.

## Layout

```
web/
  src/
    api/        Generated types, one typed client, query keys. No other file calls fetch.
    platform/   What differs by device, as interfaces. browser.ts, capacitor.ts, fake.ts
    domain/     Small pure helpers: money, days, sorting. No React.
    ui/         Our components and design tokens. No data fetching.
    parts/      What several features share: forms, failures, who is signed in
    features/   booking, shop, me, desk, schedule, clients, money, pay, inbox, videos, webinars, online, marketing, site, team, agents, imports, settings
    app/        Routes, shells, providers, start-up
    i18n/       Messages by language, typed keys
    live/       The room of a webinar or a meeting, a page of its own (section 26)
    elements/   The feed for a studio's own website. Taken out in M6 (section 16)
```
```
packages/
  sdk/          For websites: typed calls, sign-in, payment box, steps of booking. Without a look
  edge/         A/B choice for sites with a server
```

Booking is not built twice. Its steps and states are a part of the SDK without a screen (`packages/sdk/src/flow`), so a studio's own site gets them and draws them itself. The React app has its own until it moves onto them (section 19, step 7). A card is always filled in on a page of the instance: `/pay/`, or the payment box that a site shows in a frame (section 16).

A card is filled in under `/pay/`, in a form that Stripe shows inside our page, so no card number comes near our code. Only those pages may load anything from Stripe (`web/public/_headers`). The payment box, `/pay/box`, is a small page of its own (`web/pay-box.html`, `web/src/box`), which the Worker sends with the list of the websites that may show it. The rules of a page count from when it is loaded, so every link to them loads the page anew. Before the form, the page says when the card is kept and what it will be used for (`keeps_card`). What became of the payment is always asked from the server, never believed from the page.

The live room, `/live`, is a small page of its own too (`web/live.html`, `web/src/live`). It is the only one that may use the microphone. The camera is also for the app itself, for [the photo of a client](10-security-privacy.md#personal-and-health-data) and for scanning a form signed on paper. The meeting itself is Cloudflare's kit, which `web/live-kit.ts` puts under a path with its version, and which loads only when someone goes in ([section 26](26-video-live.md)).

`features` may use everything above it, but never another feature. `parts` may use all but `features`. `ui` and `domain` use nothing, and `api` only `domain`, for the type of an amount. `dependency-cruiser` checks this in the hooks.

## Seams

```ts
/** Everything that differs between a browser and a phone. */
export interface Platform {
  readonly kind: 'browser' | 'ios' | 'android';
  readonly session: SessionStore;
  readonly push: PushDevice;
  readonly links: DeepLinks;
  readonly files: FilePicker;
  readonly share: (item: ShareItem) => Promise<ShareResult>;
  readonly openOutside: (url: HttpsUrl) => Promise<void>;
}

export interface SessionStore {
  /** The browser returns 'cookie': the token is never visible to scripts. */
  auth(): Promise<{ type: 'cookie' } | { type: 'bearer'; token: SessionToken }>;
  save(token: SessionToken): Promise<void>;
  clear(): Promise<void>;
}

export interface PushDevice {
  state(): Promise<'on' | 'off' | 'refused' | 'unsupported'>;
  turnOn(): Promise<{ type: 'on'; handle: PushHandle } | { type: 'refused' } | { type: 'unsupported' }>;
}

/** The answer to every call. Nothing throws for an expected failure. */
export type Outcome<T> =
  | { type: 'ok'; value: T } // with the first cached read, also its version tag
  | { type: 'problem'; problem: Problem }
  | { type: 'offline' };

export interface Api {
  read<P extends ReadPath>(path: P, input: ReadInput<P>): Promise<Outcome<ReadAnswer<P>>>;
  act<P extends ActPath>(path: P, input: ActInput<P>, key: IdempotencyKey): Promise<Outcome<ActAnswer<P>>>;
}
```

- `ReadPath`, `ReadInput` and the rest are worked out from the generated OpenAPI types, so a wrong path or field does not compile.
- Ids are branded types (`Brand<string, 'SessionId'>`), as on the server.
- `offline` also covers an answer that is not ours, such as the sign-in page of a café's Wi-Fi.
- `useAct` also asks for a fresh or strong sign-in when an action needs one, and then sends the action again. No screen does that itself.
- `useAct` makes the idempotency key once for each time a person presses a button and keeps it across retries, so a double tap is one booking.
- Answers are trusted for shape: they come from the same contract. An unknown union variant goes to a fallback that says "update the app", never to a crash.

## State

Server data lives in TanStack Query only. Filters and open tabs live in the address. Form state is local. There is no global store. A live-update message only marks queries as old. Booking shows its result after the server answers, never before: a seat is not ours to promise.

After each action everything on the screen is read again, and its button is busy until the page shows the result. It does not wait for what stands around the page: such a part, like a count in the menu, reads with `useAside`.

## Where one can go

`parts/destinations.ts` lists every page that someone goes to by itself: its key, group, address, name and who may see it. The menu, the lists of the settings and of marketing, and what belongs to the staff are made from it. So a new page takes its route in `app/routes.tsx`, its texts, one entry in the list, and a line in `tests/browser/screens.ts`. A page that has rules of its own in `web/public/_headers` is marked `isAnew`; a test holds both against each other.

**The settings and marketing** each open with a list of all their parts (`parts/hub.tsx`), in a few groups (`bucket`), and each part says in one line what it is for (`i18n/texts/parts.ts`). Each group is a box. Where the window is narrow (`parts/narrow.ts`), a group is closed and names what is in it, and opens in place. An address such as `/settings#data` opens one, and the way back from a part uses it. The browser's way back shows the group that was opened last, or what was searched (`?find=`), because both are in the address. Whoever sees more than six parts can search them by name, by what they are for and by words that are not shown (`also` in `parts.ts`), and by their group where nothing else fits. Other pages that fit and that this person may open stand under "Elsewhere", such as the team for "staff". A part has its own name as its title and a link back to the list. From one part to another leads the menu. What is about clients or the team stands with them and not in the settings, and nothing stands in two places.

`menuFor` makes the menu of the staff from the same list: a page stands in its group, and a page with `under` only on the page above it. Before a new page gets a place of its own there, ask whether it belongs under another one: a group with more than about six pages is a list nobody reads. `startOf` says where each role begins, after signing in and behind the name of the studio. The menu of the staff is `app/staff-bar.tsx`, that of clients is in `app/shell.tsx`.

**The menu takes one line, and no page has a second row of navigation.** Wide screens have the least room in their height, so a page of the staff begins right under the menu, with a short title, and uses the width.

- The name of a group leads to its first page at once. Its pages fold down from it (`FoldDown` in `ui/fold-down.tsx`): for a mouse that rests on it (one that only goes past opens nothing), and for a finger and the keyboard by the arrow beside it. They are links in the order of the keyboard, not the choices of a menu, and Escape closes them.
- Under the settings and marketing stand the groups of their first page, and each opens its parts in place (`Fold`). Both come from the same list, so a new part is in both.
- `app/menu-room.ts` measures how many groups fit into the line. The others go behind "More". On a small screen the first four are under the page, and "More" has the pages of every group.
- On a desk computer "Lock or switch" stands at the end of the same line. Who is there, until when everything is open, and "Open everything" are in the list under the person's name.
- The pages of the desk, between which one goes back and forth, stand in the line of the title (`parts/desk-tabs.tsx`, `head` of `Page`), so that each is one press away. What can be done with a whole section stands in the line of its title (`beside` of `Section`).

## The front desk is one page

`/today` has one line to find a person, the day's classes, and beside them what is open: a class, or a person. Nobody leaves it to check in, add someone new, book, sell one thing or take payment. What stands there is in the address (`studio`, `day`, `session`, `person`).

- `parts/find-at-desk.tsx` finds people while one types, from one read of `GET /desk/find`. Enter checks someone in only when one person alone is found, with one class alone that is on or begins within three hours. Otherwise it goes to the first who was found.
- `parts/person-now.tsx` shows one person with what can be done for them. `parts/book-at-desk.tsx` books with one press, and `parts/quick-sale.tsx` sells one thing: what, then how they pay. Discounts, tips and gift cards stay on `/sell`.
- `ui/panes.tsx` puts a list and what is open beside each other, or shows one of them where there is no room for both.
- No key alone is a shortcut, because that gets in the way of who speaks to the computer (WCAG 2.1.4). The line has the keyboard when the page opens, and gets it back after a check-in.
- `parts/scan-paper.tsx` scans a paper that a client signed (camera or files, several pages, one upload; a page is a whole picture of at most 2,000 pixels), `parts/filled-form.tsx` shows a signed form again to staff and to the client, and pictures not sent yet are drawn on a canvas because the rules of the page allow no `blob:` address.

**An action can be opened by its address.** `?do=add` opens the form that the page is for, such as a new task on the board. `useAsked('add')` of `parts/asked.ts` says so, and `OpenForm` takes it. Closing the form takes it out of the address. In the list such an entry has the kind `action`, and `under` names its page.

**Clients check themselves in at `/here?studio=…`** (`features/here`). **This address must never change,** neither the path nor the name of the value: it is on printed codes, and on tags that were locked and cannot be written again. It reads again every 30 seconds while someone waits for the time to come or can check in now. `/settings/check-in` turns it on for a studio, prints the code, and says how to write a tag.

**Favorites.** Everyone who works here has some of that list on the home page (`parts/favorites.tsx`), and can add, remove and order them. The server keeps only the keys, for each person and not for the computer. It does not know what they mean, so a key never changes. Whoever chose nothing sees the start of their role (`parts/own-favorites.ts`), which may get better with each release. What someone may not use now is not shown and not lost: it is there again once they may.

## The calendar of the staff

`/calendar` is a grid with the hours, and beside it a panel with the session that was pressed. It is made in five parts ([#318](https://github.com/lame/openmind/issues/318)). Four are built, all that is for the staff: the grid, the views, the filters and the panel; what the server needs for dragging; moving, putting back and planning in the grid; and the free hours of a teacher.

- **The address says all that is shown:** `view` (`day`, `week`, `month` or `list`), `day`, `studio`, `by` (`teacher`, `room` or `one`, for the columns of a day), `teacher` (several, with commas), `room` and `session`. Without `view` it is the week, and on a phone the day. `features/calendar/place.ts` reads it, and `shown-days.ts` says which days that means. A week on a phone is three days.
- **What only needs numbers is in `domain`,** with tests: who stands beside whom (`side-by-side.ts`), the hours and the height of a session (`day-grid.ts`), where the arrow keys lead (`arrows.ts`), who has which color (`teacher-color.ts`), where a held session goes (`moving.ts`), what is in its way (`clashes.ts`), which days a series moves to (`series-shift.ts`) and when a teacher is free (`open-hours.ts`). What stands in which column is in `features/calendar/columns.ts`. No session gets lost there: one without a teacher, or with one who left, has a column of its own.
- **Only the grid scrolls,** not the page: `fills` of `Page`. An hour is as high as fits, between 46 and 64 pixels. A session stays on the day it begins, and a day always has 24 hours, also when the clock changes.
- **The tools take one line** from 1,024 pixels on, and two on a phone. Where the filters do not fit, they are behind "Filter".
- **The grid is one stop for Tab,** and the arrows go from session to session. The list is the view in which each session is a stop of its own, and the best one for a screen reader.
- **The colors of teachers** are eight tokens (`--teacher-1` to `--teacher-8`). They are only a stripe and a light ground, and the name always stands beside them. Who gets which follows from the order of `person_id`, so it stays when someone is renamed.
- **The panel** (`ui/side-panel.tsx`) is not modal. On a phone it comes from below, and the menu there is away meanwhile. Escape closes it and gives the focus back to the session. Before something typed in it gives way to another session or other days, it asks. It does not ask when somebody leaves the calendar altogether, as no page does. Another view or a filter keeps the panel and what was typed. Day, time, minutes, teacher and room are changed right there, by the same form and command as before, and after saving it stays open.
- **A private session** shows its client where the server gives the name, and "Private" otherwise. It is spoken as both.
- **Who comes** is in the panel for those who may see it at the desk too. Check-in and "Book someone" are one code for both (`parts/roster.tsx`). Paying, notes and the rest stay on the page of the desk.
- **Moving:** a session is lifted with the mouse after 4 pixels, with a finger after 350 ms, with Space, or with "Move" in its panel, and all four lead through `use-moving.ts`. `use-pointer.ts` only turns mouse and finger into steps. What is held lives in a small store (`held.ts`), so that only the copy, the bar with the buttons and the live region are drawn anew, not the grid. What was lifted keeps its version, so a change from elsewhere makes the server refuse the drop. "Undo" sends the version after the move, for a private session too, so it never takes back what someone else did since.
- **The listener for `touchmove` is not passive,** and stops the scrolling only once a finger has rested. Before that a swipe scrolls as always.
- **Before a move** `move-question.tsx` asks if somebody is booked or waiting, if it repeats, or if it is a private session. The numbers of a whole series come from `series/reach`, not from what is on the screen. Until the answer of the server the session stands in the new place.
- **After it** `undo-line.tsx` offers "Undo", for 60 seconds while emails wait and 12 seconds otherwise, and longer while the pointer or the focus is on it. `send-move.ts` makes both, the change and what undoes it.
- **Planning** is in the panel too (`plan-panel.tsx`), from the button, from a press or a pull in an empty place, and from "Copy". The place is marked in the grid while one types, and what is in its way is said in the form as well.
- **Free hours** (`hours-office.tsx`): `hours` in the address, with the id of a teacher, shows the week of their free hours for private sessions instead of the calendar. Who may is in `parts/whose-hours.ts`, for this and for the form on the desk. They are moved by the same code as sessions: `mover.ts` knows only that something can be lifted and where it stands, and `use-moving.ts` and `use-hours.ts` each say what it is, what is in its way and what is sent. `grid-frame.tsx` is the grid without what stands in it. On a phone the way there is in the picker of the view, as a button more would need a third line.
- **The lines of the hours** are changed only in `domain/free-hours.ts`. The server keeps a usual week, and single days as differences from it. A block in the grid is what is open on that day, joined, and it is "only" that day where the usual week has no such block. Each change is made from all lines that were read last and sends all of them. A change for every week touches only the time the block had and the time it gets: all other time of the usual week stays, and so does what was taken out of the day that is shown, for example a day off. That time is hatched and says "Not free", and the line after the change says when new weekly hours do not count on that day. With an old version nothing is written: the hours are read anew, and what was typed stays. "Undo" sends the earlier lines, but only while nobody else has changed them.
- **Hatching** (`not-free.tsx`) shows when the teacher of a private session that is planned or held is not free. It forbids nothing, and the form, the bar and the question say the same in words.
- "2 left", "3 waiting" and "Draft" are one small component each (`parts/marks.tsx`), because the new look ([#317](https://github.com/lame/openmind/issues/317)) replaces what is inside.

`ui/week.tsx` is the week of the public page and of marketing.

## Three areas, one app

| Area | For | Notes |
|---|---|---|
| Public and client | Schedule, shop, my bookings, videos, messages | Loads first; staff code is a separate chunk |
| Desk | Today's classes, check-in, walk-ins, quick sale | Large targets for a tablet, works with a keyboard, reads stay visible offline with their time |
| Office | Schedule, clients, marketing, site, money, team, settings | The menu and home for each role are in section 17 |

**Offline:** the last schedule, tickets and roster can be read. Check-ins made offline are kept, sent later with their time, and shown as "not sent yet". Sales and bookings need a connection.

## On the phones

- **One Openmind app in each store.** The first screen asks for the studio: scan a code, tap a link, or type the studio code. The app then takes that studio's name, colour and logo. A person can add several studios.
- **The app's screens are inside the app,** not loaded from the instance. This is safer in review, starts fast, and is why the version rules in section 6 exist.
- **Studio codes** are looked up at our directory. A self-hosted instance can register there for free, after proving its domain with a DNS record, or be reached by its address without us. The app shows the studio's domain before it is added, and we can remove a false one at once.
- **Links** in emails go to the instance's website, at the address where an owner last worked ([decisions](../decisions.md#messages-and-marketing)). "Open in the app" uses `go.<our domain>/<studio code>/...`, because a store app can only claim links of domains named inside it, and it cannot name every self-hosted domain.
- **Sign-in on phones is an emailed code.** Passkeys need the same domain claim, so on phones they work only for studios on our domain. In browsers they work everywhere.
- **Digital sales** follow `sale_route` (section 2). An in-app purchase in a shared app would pay the app's owner, us, not the studio. That is a second reason to sell digital items on the web.
- **Branded apps** later: the same project built with a company's name and keys, and published from the company's own developer account, as Apple asks for template apps.

## A studio's own website, and search engines

How a site uses the API, data for static and dynamic sites, and hosted sites are in [section 16](16-sites.md).

Public pages (schedule, class, course, instructor, video) get their title, description and schema.org data from the Rust edge, placed in the HTML before it is sent, so search engines and link previews see them.

## Look, language, access

- Tokens for colour, space and type, light and dark. A company sets a brand colour and logo; the app keeps a colour that reads at 4.5 to 1 on our paper, and otherwise takes the nearest shade that does.
- English and Spanish from the start. A missing text fails the type check. Dates and money use `Intl` with the studio's zone, and say the zone when it differs from the device's.
- WCAG 2.2 AA is the target. Automatic checks run on every page test, and each milestone has a pass by keyboard and by screen reader.

What every screen gets from the shared parts, so none has to do it itself:

- **`Page`** names the window after the page and the company, and takes the focus when another page comes. A page with tabs also passes `part`, the open one. A page that is part of another passes `of` and `back`, the link above the title. A page about one thing, such as a plan, calls `usePageTitle` once it knows the name. A `Section` with the same title as its page shows no second heading.
- **A link that stands alone** goes into `Onward`. On a touch screen it is then 44 pixels high, like buttons, fields and the links of a list. A link in the middle of a sentence stays as it is.
- **`Dialog`** gives the focus back when it closes. Escape asks first when something was typed. Cancel does not ask.
- **`Form` and `ActForm`** go to the first wrong field, and take its mark off once it is changed. The fields that `needs` or `wholes` name get a star and `required`. A field that only the server asks for takes `required` itself. Where one of several fields is enough, pass `isEither`. They also say what is wrong while someone types: see _Fields and what fits in them_.
- **`Links`,** and `Tabs` made from it, fold into one button where they would fill too many lines: more than two for the menu, more than three for tabs. It measures that, so no width is written down anywhere. A page with many tabs passes `open`, which the button then says.
- **A field for a password** has a button that shows what was typed.
- **When what has the focus leaves the screen,** `app/focus.ts` moves it to what was around it. A step that starts with a field may still go there itself, as sign-in does.

## Fields and what fits in them

What fits in a field is written down once, as its type in the request (`crates/contract`):

| Type | For |
|---|---|
| `Line<1, 80>`, `Lines<0, 2000>` | Words: at least and at most so many letters, on one line or several |
| `Typed<Email>` | What has a form of its own: an email address, a phone number, a day, a time zone, a color and so on. The forms are in `crates/core/src/looks.rs` |
| `Within<u32, 1, 60>` | A whole number from one to another |
| `Cents` | An amount of money, with the field for amounts |

- **The server** reads any text or number into them and keeps what was sent, so that it can answer with all wrong fields at once, by their names. `run.rs` asks for that before an action runs. An action gets only what fits. Rules between fields, and those that need the database, stay with the action and come after that.
- **The web app** gets the same limits: they are in the API description, and `npm run gen` makes `web/src/domain/rules/generated.ts` from it. That file is loaded once a form is there. A limit is only told in numbers where a person types the unit that is sent: 25 hours are "more than fits here", not "more than 1,440". `ActForm` holds what it would send against it by itself. A plain `Form` takes `check={useRules(path, read)}`.
- **One list of cases** is tried on both sides. The server's answers are in `web/src/testing/typed-cases`, and a test holds the browser's against them.

When something is said (`parts/live-check.ts`):

- Too long: with the letter that is too much.
- Anything else: when someone leaves a field that they changed. Half an email address is no mistake while it is being typed.
- It goes away with the letter that mends it.
- A field that nobody touched is left alone until the form is sent. Then all that is wrong is marked, nothing is sent, and the first wrong field gets the focus.
- Nothing appears while a mouse button or a finger is down, or the button under it could move away.
- What the server says stays until that field is changed.

A mistake is tied to its field for screen readers, and one quiet live region reads a new one aloud, with the name of the field. What is typed is never changed or taken away.

What does not do this yet, or does not need to, is in [docs/untyped-fields.md](../untyped-fields.md) with the reason. A commit is refused for anything else (gate 13).

## Long procedures, step by step

What takes long comes in steps of a few fields. Each step is saved when it is done, so that someone can stop and go on
later, also on another device. There are four ways, by what the server has already:

| Way | When | How |
|---|---|---|
| `StartForm` (`parts/started.tsx`) | Something new that only makes sense as a whole, such as a product | The server keeps what was typed with each step (`/api/v1/started`). Only the last step does anything |
| `AnyStep` (`parts/steps.tsx`) | A change to something that is there | Every step can be opened, and each has Save. Nothing else has to be kept |
| A list of parts | Each part is an action of its own, as when a studio is set up | `/settings/start` opens one part at a time. What is done is read from the studio, not noted a second time |
| `StepList` with a part under it | The server knows how far it is, as with an import | The page opens at the part that is next |

**What is kept** belongs to the one who typed it. Nobody else sees it, not even the owner, and agents have no way to
it. There is one for each procedure, or for each studio or flag where `about` says which. It goes away when the last
step is done, when someone starts anew or throws it away, and after 60 days without a change. When a client is deleted,
every one goes that has their id, an address of theirs or their whole name in it. A first name alone is not found.
Passwords and files are never kept. It is not in the export, because nothing came of it yet.

**To split a form,** put its fields into `<Step at={0}>` and so on, pass `steps` to `ActForm`, and add its name to
`Procedure` in `crates/core/src/started.rs`. The shared form does the rest:

- Next looks only at the fields of its own step. Back never does, and loses nothing.
- All steps stay on the page, hidden, so a mistake that the server finds later opens the step it is in.
- The fields fill themselves with what was kept, by their names. Where one answer decides what else is asked, read it
  with `useKept` or `useKeptChoice`, and put what depends on it into `KeptOnlyIf`.
- The keyboard goes to the title of the new step.
- Without a connection one can go on. It says that this is not kept yet, and the next step tries again.
- What was sent into a lost connection is sent again with its own key, before anything newer. So a lost answer is never
  taken for another device.
- Did it go on on another device meanwhile, it says so and overwrites nothing.
- The key of the last step says which form it finishes, and in which version (`finish:product:3::` and something
  random). The server ends the form and makes what it was for in one change. So neither another try, nor a second window,
  nor a page that is loaded again makes it twice.
- What was typed in another language than the reader's is shown too.

`StartedList` shows what someone began, with links that open it again. `NotLiveYet` says how much of the set-up is done.
Both show nothing when there is nothing to say.

**What is long, and what was done about it** (2027-01-01, every form that asks for much at once, or that is several actions in a
row):

| Procedure | Steps |
|---|---|
| Set up a studio | Up to 13 parts at `/settings/start`. Each can be left out, except the last |
| The first page of a new instance | Three steps in the browser. They are not kept on the server: nobody can sign in yet, so there is nobody to keep them for |
| Bring over a studio from another system | Files, names, what comes over, changing over. The server kept all of it before |
| Something new to sell; a kind of private session; a course; a webinar; an A/B test | Three steps each, kept |
| Change one of these (but a course); the booking rules | The same steps, in any order |

These stay whole:

| Procedure | Why |
|---|---|
| Plan a class or a series | Nearly all fields are filled in already from the service and the place in the calendar, and it is done many times a week. Steps would only slow it down |
| A meeting | Only its title and time have to be looked at |
| What someone is paid | It never asks for more than seven at once, and a rate without its rule would mislead |
| Write an email or a post | It is one text. The post and the email are kept as drafts already, which others can see and approve |
| A form or waiver for clients | Each question is a small part, and the draft is an edition of its own before it is published |
| A flag's rules | The page is a list, and each change is made from it by itself |
| Sell at the desk | It has to be quick, and the person waits. A sale that was begun is kept as an open order |
| Sign in, and add a second factor | Each step is an answer of the server already. They end after some minutes on purpose |

## Speed targets

First schedule view 1.8 s or less, JavaScript for a client page 170 KB or less compressed, and a press answered on screen within 100 ms. The API target is a 95th percentile of 150 ms for reads and 250 ms for a booking, measured at the edge near the instance.

What keeps the first load light:

- **Texts are loaded in one language, and those of the staff apart.** `i18n/client.ts` has what everyone reads, and `i18n/staff.ts` what only the staff do. A new page puts its texts in one of them. `useMessages()` stays the same: it waits where a text is not there yet. `web/one-language.ts` leaves the other language out when the app is built.
- **A file that does not come is asked for once.** `ui/not-loaded.tsx` says so in both languages and offers to try again, which starts the page anew. That is also what someone sees whose page is from before a release.
- **What few need comes when they need it,** such as the menu of the staff, the lock of a desk computer and sending a video. The dialog to book comes right after the week, so it is there at the first press.
- **What each page asks for first is asked for with the program** (`web/index.html`), and the week of the start page before its screen is there (`app/read-early.ts`).
- **`tools/gates/page-weight.test.ts`** builds the app and fails when the first load of the app, of the payment box or of the live page is over 150 KB with Brotli.

Result of 2026-12-26 in Chromium with the processor four times slower, 1.6 Mbps and 150 ms of delay: the week is there after 1.7 s (2.5 s before), and 187 KB are loaded in place of 286 KB. A real phone was not tried.

`npm run load -- 600` tries the API's part of it: 200 requests a second for ten minutes, 85% of them reads, on a made-up studio with 100,000 people (223 MB). A backup and its trial restore run in the middle of it. Result of 2026-12-26, in milliseconds:

| | 50% | 95% | 99% | Longest |
|---|---|---|---|---|
| All reads | 3 | 14 | 681 | 4,460 |
| All writes | 2 | 15 | 802 | 4,598 |
| While the backup reads | 1,267 | 4,067 | 4,391 | 4,598 |
| While a restore is tried | 11 | 178 | 494 | 809 |
| All other time | 3 | 5 | 16 | 117 |

The backup made meanwhile came out equal when it was restored. **This was the release build in Cloudflare's own runtime, but on one computer, not at Cloudflare.** There the way over the network comes on top, and the processor is another. So it is run again on the first real instance. What happens when booking opens and hundreds come at once is in [section 30](30-busiest-day.md).
