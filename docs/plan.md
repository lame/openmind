# Work plan

The epics, the finish line of v0.1, the order, and how to take up work. As of 2027-01-02.

- **Each open piece of work is one [issue](https://github.com/lame/openmind/issues),** and its state is only there: branch,
  next step, traps, when it is done. This file links to the issues and does not repeat them.
- **Whoever changes something keeps both true** in the same pull request. The rule is in [CLAUDE.md](../CLAUDE.md).
- What each part should do is in the [design](design/README.md). Its [build plan](design/12-build-plan.md) says what
  belongs to which milestone, and this file says how far it is. Who decided what is in [decisions.md](decisions.md).

**In short:** most of what a studio does each day is built and merged. Since 2027-01-01 it is **on trial in a real
Cloudflare account, with a made-up studio**. Nothing has run with real payments, a studio's real data or a whole day on real
phones. So "built" means here: it passes its tests, against stand-ins for most outside services.

## How to start

1. Read [ci-and-releases.md](ci-and-releases.md): drafts, one fresh review, batches, six checks.
2. Take an open issue from an epic below that is not marked
   [in progress](https://github.com/lame/openmind/issues?q=is%3Aopen+label%3A%22in+progress%22), and mark it. Read the design
   section that it names.
3. Branch from `main`, or from the branch that the issue names. Write the branch in the issue. Open a draft pull request
   early and push often, also what is not finished: nobody can go on with work that they can't see.
4. Take migration numbers from "Migration numbers" below.
5. When it is final, say so in the pull request, and name it in the issue. The next batch takes it.

## The finish line for v0.1

**Ryan agreed to it on 2026-12-30.** Moving it needs Ryan's yes.

v0.1 is the first release that **one real studio can install in its own Cloudflare account and run its daily work on.**
It is reached when every line below is answered with yes. "It is built" is not a yes: each line is about something that
was seen to work for real.

| # | Question | Today | Issue |
|---|---|---|---|
| 1 | Has someone who does not write code installed a signed release in a real Cloudflare account, with only [the guide](guide/host-it-yourself.md)? | No. Built. On trial in a real account since 2027-01-01, installed from the source with a key made for the trial. No signed release exists, and nobody who does not write code has tried it | [#131](https://github.com/lame/openmind/issues/131), [#130](https://github.com/lame/openmind/issues/130) |
| 2 | Was that instance upgraded once, and restored once from its own backup, with nothing lost? | Yes, in the trial, with releases signed by the trial's own key. A second installation there, with 624 made-up bookings and 2,209 paid orders, was upgraded over a step of the database, taken back, upgraded again and restored from its own backup, and the books were the same to the cent ([how](trial-at-cloudflare.md)) | [#132](https://github.com/lame/openmind/issues/132) |
| 3 | Did an owner, someone at the desk, an instructor and a client each sign in on their own phone, in Safari and in Chrome, with a code that came by email? | No. Built. In the trial a code came by email to the owner. The other three people are left, and both phones | [#109](https://github.com/lame/openmind/issues/109) |
| 4 | Was a whole day played through there: a class and a private session booked, a place given from the waitlist, a cancel, check-in, a waiver, a pass sold for cash, a class called off, and the emails about them? | No. Built | [#109](https://github.com/lame/openmind/issues/109) |
| 5 | Did a real Stripe account take a card, renew a membership, get a declined card and pay money back, and do the books match Stripe's balance to the cent? | No. Built | [#110](https://github.com/lame/openmind/issues/110) |
| 6 | Was the first studio's real data brought over in a rehearsal, with every balance right or explained, and did a second run change nothing? | No. Built | [#125](https://github.com/lame/openmind/issues/125) |
| 7 | Did that studio practise for a week beside its old system, with what its clients do reaching both, and every difference explained? | No. Built, also what brings it the bookings and cancels. Not tried with a real studio | [#126](https://github.com/lame/openmind/issues/126), [#170](https://github.com/lame/openmind/issues/170) |
| 8 | Does every member of staff need a second factor before they can use what their role allows? | No. Built: with one factor a member of staff is only a client, and the app leads them to a second. At a computer that the studio keeps ready at its desk, a PIN opens the work of the desk alone ([#284](https://github.com/lame/openmind/issues/284)). Not tried on a real phone | [#116](https://github.com/lame/openmind/issues/116) |
| 9 | Can the studio delete a client's data when the client asks, also after a restore? | No. Built, and tried only with made-up data | [#117](https://github.com/lame/openmind/issues/117) |
| 10 | Has someone who did not write it reviewed sign-in, money and access to data as a whole, with no serious finding open? | Yes, 2027-01-01. Both halves, with the second factor of [#116](https://github.com/lame/openmind/issues/116). What is small and remains is [#241](https://github.com/lame/openmind/issues/241) | [#118](https://github.com/lame/openmind/issues/118) |

The tests in `tests/worker/journeys` play line 4 and parts of line 5 (a card taken, money paid back) through the real Worker, in a studio where cards and mail are made up.
They find mistakes early, and they answer none of these lines.

The [progress board](../tools/board) counts the first words of "Today", so keep them exact: "Yes" is proven, "No. Built" is built
and not proven, and anything else is not built. Being built and being proven each give half of a line.

So nothing of these lines is still to build, and one thing is to make (a signed release). The rest is to try for real and to mend what that
shows. Beside the lines, this is still to build before v0.1: the rest of the copy of every change outside Cloudflare ([#219](https://github.com/lame/openmind/issues/219)), and
a calendar for the staff to work in ([#318](https://github.com/lame/openmind/issues/318)).
Clients can check themselves in with a tap at the desk ([#307](https://github.com/lame/openmind/issues/307)); a real tag with a real phone is still to try. The clearer interface is built: the menu, the front desk and the pages of clients ([#280](https://github.com/lame/openmind/issues/280)), long procedures in steps that are kept ([#281](https://github.com/lame/openmind/issues/281)),
a home page of one's own ([#282](https://github.com/lame/openmind/issues/282)), the review of its code ([#283](https://github.com/lame/openmind/issues/283)), and a computer at the front desk that stays signed in ([#284](https://github.com/lame/openmind/issues/284)). Every role was walked through in it ([#302](https://github.com/lame/openmind/issues/302)). The percentage does not count them. All of it is in the milestone [v0.1](https://github.com/lame/openmind/milestone/1).

**On the line, and why:**

| Item | Side | Reason |
|---|---|---|
| Permissions: steps 3, 4, 6, 7 and 10, the rest of 5 (invitations, who may help whom), and of 11 children, support and lasting identifiers | Later | Today's checks already decide every action, and step 2 compares them with the new rules. The [accepted design](design/27-access.md#order-of-work) wants these before the first studio, so this changes it. Ryan agreed |
| Second factor for all staff (part of step 5) | v0.1 | Someone who never added one can work with a code by email alone. Then their mailbox opens the list of clients |
| Deleting a client's data | v0.1 | A request can come on the first day, and there is no way around it by hand. Laws often give about a month to do it |
| Requests that reach both systems | v0.1 | Ryan wants the first studio to practise this way. The old system stays the real one, and Openmind only works out its own answer ([#170](https://github.com/lame/openmind/issues/170), [#128](https://github.com/lame/openmind/issues/128)) |
| Records in a PostgreSQL hosted elsewhere ([#193](https://github.com/lame/openmind/issues/193)) | Later | No studio needs it to open, and SQLite stays the standard. Ryan first chose it for v0.1 and moved it on 2026-12-31. Only the check of new SQL ([#199](https://github.com/lame/openmind/issues/199)) is in v0.1, because it gets harder with each feature |
| Backups of a large database ([#108](https://github.com/lame/openmind/issues/108), done), and no slow task that holds up bookings ([#214](https://github.com/lame/openmind/issues/214)) | v0.1 | The test of a busy day showed that a large studio can meet both. They are no lines of their own |
| Monitoring with alerts and dashboards ([#220](https://github.com/lame/openmind/issues/220)), and safe upgrades of a large database ([#221](https://github.com/lame/openmind/issues/221)) | v0.1 | Whoever runs an installation should learn of a fault before the studio does, and a release must be easy to take back. No lines of their own either |
| A copy of every change outside Cloudflare ([#219](https://github.com/lame/openmind/issues/219)) | v0.1 | Ryan wants no data ever lost, also when someone deletes the database. No booking waits for it. No line of its own |
| A copy for reports, apart from bookings ([#231](https://github.com/lame/openmind/issues/231)) | v0.1 | Ryan wants reports fully apart from the first day. Built. Its trial in a real account is part of [#131](https://github.com/lame/openmind/issues/131). No line of its own |
| A bill after an unpaid class ([#269](https://github.com/lame/openmind/issues/269)), changing a class in one step ([#270](https://github.com/lame/openmind/issues/270)), late cancels in sight ([#271](https://github.com/lame/openmind/issues/271)) | v0.1 | Built. Found while the day was rehearsed. Ryan: they have to be mended before the release. No lines of their own |
| A clearer interface ([#280](https://github.com/lame/openmind/issues/280) to [#284](https://github.com/lame/openmind/issues/284)) | v0.1, and before the first public release | Ryan finds the screens crowded, and decided that the release waits for the new layout. That it waits for [#283](https://github.com/lame/openmind/issues/283) and [#284](https://github.com/lame/openmind/issues/284) too is how we read it. No line of its own |
| Clients check themselves in with a tap at the desk ([#307](https://github.com/lame/openmind/issues/307)) | v0.1 | Ryan decided it. A studio turns it on. The first public release does not wait for it, as we read it. No line of its own |
| A calendar to work in: drag, day, week and month, and a panel beside it ([#318](https://github.com/lame/openmind/issues/318)) | v0.1, and before the first public release | Ryan cannot work in the calendar there is, and decided that the release waits for it. That it waits for the calendar of the staff and not for the page of the clients is how we read it. No line of its own |
| Check-ins without a connection ([#286](https://github.com/lame/openmind/issues/286)) | Later | Ryan decided it. Until then a check-in without a connection fails and says so |
| A studio's own website, with booking and payment in it | Later | Clients can book and pay on Openmind's own pages. What is built may be used. Also a change to the build plan |
| Card reader at the desk | Later | The desk can take a saved card, cash, or type the amount into the studio's own machine |
| Emails that send themselves, text messages | Later | Confirmations and reminders by email are enough to run a day. A studio that has such emails now can keep its present tool for them |
| Shifts, playbooks, guest passes, help pages, "we have moved" | Later | Hours can be written on the time card, and tasks made by hand. One studio can be shown around, and can write to its clients itself. **The [build plan](design/12-build-plan.md) has them before the first studio,** so this changes it too |
| Accountant's look at the files | Later | Needed before anyone does taxes from them, not to run a day. Also a change to the build plan |
| Changing over one line of business at a time | Later | v0.1 needs one change over that works. The first studio may still choose this way |
| Deploy button, moving between hosts, managed service, phone apps, video, posting to networks | Later | Nobody needs them to open the doors in the morning |

"Later" does not mean taken out. What is built stays in the release. Cards, texts, video, news and automatic emails do
nothing until someone enters a key or turns them on. The guide has to say which of them were never tried for real.

The first studio is chosen.

**Only Ryan can do.** The steps are in the issues, to be ticked there:

1. Before real client data goes in: an account at Cloudflare that is used for nothing else ([#125](https://github.com/lame/openmind/issues/125)). The trial with a made-up studio runs already ([#131](https://github.com/lame/openmind/issues/131)).
2. Open a Stripe sandbox and make a restricted key ([#110](https://github.com/lame/openmind/issues/110)).
3. The key that signs releases is made, and the new layout is in. The release waits for the calendar ([#318](https://github.com/lame/openmind/issues/318)). Left for Ryan: an account at npm, and on the day of the release [signing and publishing](ci-and-releases.md#the-first-release-in-order) ([#130](https://github.com/lame/openmind/issues/130)).
4. Have two phones and four email addresses at hand for the day that is played through ([#109](https://github.com/lame/openmind/issues/109)).
5. Get the yes of the first studio's owner to the rehearsal in writing, and the studio's export ([#125](https://github.com/lame/openmind/issues/125)). The owner and Ryan have agreed to it.
6. Before real client data goes in: an account at Amazon for the copy outside Cloudflare, and its set-up. Each step is in [#219](https://github.com/lame/openmind/issues/219) and in the [guide](guide/second-copy.md).

## The epics

| # | Epic | Goal | State | v0.1 or later | Issue |
|---|---|---|---|---|---|
| 0 | [Foundations](#0-foundations) | Safe ground to build on: the database, the checks, the API. | Built | **v0.1** | [#93](https://github.com/lame/openmind/issues/93) |
| 1 | [The studio's day](#1-the-studios-day) | Schedule, people, booking, private sessions and the front desk. | Built, not proven | **v0.1** | [#94](https://github.com/lame/openmind/issues/94) |
| 2 | [Money](#2-money) | Sell, charge, pay back, and keep books that are right. | Built, not proven | **v0.1, without the card reader** | [#95](https://github.com/lame/openmind/issues/95) |
| 3 | [Access](#3-access) | The right people, and their assistants, may do the right things. | In progress | **v0.1 in part** | [#96](https://github.com/lame/openmind/issues/96) |
| 4 | [Moving in](#4-moving-in) | Leave Mindbody or Arketa without losing anything. | Built, not proven | **v0.1** | [#97](https://github.com/lame/openmind/issues/97) |
| 5 | [Hosting it yourself](#5-hosting-it-yourself) | Install, upgrade and restore without writing code. | Built, not proven | **v0.1, without the deploy button** | [#98](https://github.com/lame/openmind/issues/98) |
| 6 | [Studios' own websites](#6-studios-own-websites) | Book and pay on the studio's own site, built by its agent. | Mostly built | Later | [#99](https://github.com/lame/openmind/issues/99) |
| 7 | [Team and back office](#7-team-and-back-office) | Tasks, hours, pay, reports, and files for the accountant. | Mostly built | Later. What is built comes along | [#100](https://github.com/lame/openmind/issues/100) |
| 8 | [Reaching clients](#8-reaching-clients) | Emails, texts, posts, offers and tests. | Half built | Later. Emails about bookings are in epic 1 | [#101](https://github.com/lame/openmind/issues/101) |
| 9 | [Assistants and connected apps](#9-assistants-and-connected-apps) | Agents, the command line, Google and Mailchimp. | Built, not proven | Later. What is built comes along | [#102](https://github.com/lame/openmind/issues/102) |
| 10 | [Video and live](#10-video-and-live) | Videos, webinars and online classes. | Partly built | Later | [#103](https://github.com/lame/openmind/issues/103) |
| 11 | [Managed service](#11-managed-service) | Run Openmind for other companies. | In progress | Later | [#104](https://github.com/lame/openmind/issues/104) |
| 12 | [Phone apps](#12-phone-apps) | iPhone and Android. | Not started | Later | [#105](https://github.com/lame/openmind/issues/105) |
| 13 | [After that](#13-after-that) | The front desk that answers, hosted sites, the general release, and what single studios ask for. | Not started | Later | [#106](https://github.com/lame/openmind/issues/106) |

## The order

Points 1, 3 and 6 were decided, and that PostgreSQL comes after v0.1. The rest of the order is a proposal.

1. Finish what is [in progress](https://github.com/lame/openmind/issues?q=is%3Aopen+label%3A%22in+progress%22).
2. Build what v0.1 lacks: the second factor for all staff ([#116](https://github.com/lame/openmind/issues/116), **built**) and deleting a client's data ([#117](https://github.com/lame/openmind/issues/117), **built**).
   Then backups of a large database ([#108](https://github.com/lame/openmind/issues/108), **built**), no slow task that holds up bookings ([#214](https://github.com/lame/openmind/issues/214), **built**), monitoring
   ([#220](https://github.com/lame/openmind/issues/220), **built**), and safe upgrades of a large database ([#221](https://github.com/lame/openmind/issues/221), **built**). The check of new SQL ([#199](https://github.com/lame/openmind/issues/199)) is done.
   Still to build: the rest of the copy outside Cloudflare ([#219](https://github.com/lame/openmind/issues/219)), and the calendar of the staff ([#318](https://github.com/lame/openmind/issues/318), parts 1 to 4, all that the release waits for, are built). Tap check-in ([#307](https://github.com/lame/openmind/issues/307)) is **built**. The clearer interface ([#280](https://github.com/lame/openmind/issues/280) to [#284](https://github.com/lame/openmind/issues/284)) is **built**.
   [#229](https://github.com/lame/openmind/issues/229), [#269](https://github.com/lame/openmind/issues/269), [#270](https://github.com/lame/openmind/issues/270) and [#271](https://github.com/lame/openmind/issues/271) are **built**.
3. Beside it, because it was already planned to follow at once: made-up cards on our own pages, open bills in the payment box, and the bot check.
   **Done** ([#177](https://github.com/lame/openmind/pull/177)).
4. Try v0.1 for real, in [this order](trial-at-cloudflare.md): install ([#131](https://github.com/lame/openmind/issues/131)), upgrade and restore ([#132](https://github.com/lame/openmind/issues/132), **done**), a whole day ([#109](https://github.com/lame/openmind/issues/109)), Stripe ([#110](https://github.com/lame/openmind/issues/110)).
   The trial in a real account runs ([its order](trial-at-cloudflare.md)). Stripe waits for an account.
5. The review of the whole ([#118](https://github.com/lame/openmind/issues/118)) is **done**. The first signed release ([#130](https://github.com/lame/openmind/issues/130)) waits for the calendar ([#318](https://github.com/lame/openmind/issues/318)). Then the rehearsal ([#125](https://github.com/lame/openmind/issues/125)) and
   the practice week ([#126](https://github.com/lame/openmind/issues/126)).
6. **v0.1.**
7. The other steps of the permissions, then the open parts of epics 7, 8 and 10 as the first studio needs them.
   A PostgreSQL hosted elsewhere ([#193](https://github.com/lame/openmind/issues/193)) comes here too, when a company needs it.
   The phone apps ([#162](https://github.com/lame/openmind/issues/162)) can start at any time beside this.

## What is done and what is open

### 0. Foundations

**Done:** Checks on each commit, the database and its migrations, one client for all outside calls, one list of
actions from which the API, the web types and the agent tools are made ([#2](https://github.com/lame/openmind/pull/2) to [#7](https://github.com/lame/openmind/pull/7), [#21](https://github.com/lame/openmind/pull/21)). Backups and live updates
([#25](https://github.com/lame/openmind/pull/25)), cryptography that withstands quantum computers ([#45](https://github.com/lame/openmind/pull/45), all of it gone through again, and old browsers of staff refused, in [#187](https://github.com/lame/openmind/issues/187)), the page for variables and secrets ([#59](https://github.com/lame/openmind/pull/59)), the look over
the web interface ([#74](https://github.com/lame/openmind/pull/74), [#77](https://github.com/lame/openmind/pull/77)). Tests that follow each role through its work
([#178](https://github.com/lame/openmind/issues/178)): `tests/worker/journeys`. Booking, paying, signing in and the work of
staff in the engines of Chrome, Safari and Firefox, with checks for accessibility ([#210](https://github.com/lame/openmind/issues/210), and staff as part of [#184](https://github.com/lame/openmind/issues/184)): `tests/browser`. A page
that shows the progress towards v0.1 ([#179](https://github.com/lame/openmind/issues/179)), with the work of the last day
([#196](https://github.com/lame/openmind/issues/196)). A smaller Worker, and what
its size limit is for ([#191](https://github.com/lame/openmind/issues/191)). Packages are compared with the
public lists of known vulnerabilities ([#206](https://github.com/lame/openmind/issues/206)). The tests of the commit
hooks no longer run all other tests inside them, which took most of an hour. A test of a large studio's busiest day
([#211](https://github.com/lame/openmind/issues/211)): [section 30](design/30-busiest-day.md).
Typed fields, and mistakes said while people type ([#195](https://github.com/lame/openmind/issues/195)). The few
fields without a type have their reason in [untyped-fields.md](untyped-fields.md). Long reports are read in short parts, timed
jobs pause, reports and the check of the books are answered by a copy of their own ([#231](https://github.com/lame/openmind/issues/231)), emails to groups are planned in steps, deleting a client looks first and in steps ([#229](https://github.com/lame/openmind/issues/229)), and each new SQL statement is refused if it reads all of a large table ([#214](https://github.com/lame/openmind/issues/214)), and one that fails does not stop the others
([#114](https://github.com/lame/openmind/issues/114)): [section 32](design/32-slow-work.md). Measurements, alerts and dashboards, and
the page that shows how an installation does ([#220](https://github.com/lame/openmind/issues/220), [33](design/33-monitoring.md)): tried on one computer, not at Cloudflare.
Its receiver can share a server with other work ([#248](https://github.com/lame/openmind/issues/248)).
Where nothing else watches an installation, it emails its owners what needs a person ([#227](https://github.com/lame/openmind/issues/227)), by name and with the page to open ([#279](https://github.com/lame/openmind/issues/279)).
The screens are arranged by what each role wants to do: a menu of few groups in one line, from which their pages fold down, the front desk on one page, and the page of a client in parts with what is needed at once on top ([#280](https://github.com/lame/openmind/issues/280)). Everyone who works
here has a home page of their own, with the actions and pages that they use most ([#282](https://github.com/lame/openmind/issues/282)). The settings and marketing open with a list of all their
parts in groups, on a phone too ([#255](https://github.com/lame/openmind/issues/255)), and with a search ([#306](https://github.com/lame/openmind/issues/306)). Someone who did not build
them walked through them as each role ([#302](https://github.com/lame/openmind/issues/302)). The code of the web interface is reviewed ([#283](https://github.com/lame/openmind/issues/283)).

**Open:**

- [#107](https://github.com/lame/openmind/issues/107) Small things left from the look over the web interface
- [#184](https://github.com/lame/openmind/issues/184) The journeys that are not tested yet: an outside site, a private-only business, a paused membership,
  a month planned by an assistant, moving in, and a workshop that is joined as a whole
- [#236](https://github.com/lame/openmind/issues/236) Actions that the check for slow work does not see yet
- [#248](https://github.com/lame/openmind/issues/248) The receiver of the monitoring beside other work: built, a whole day of it is left
- [#286](https://github.com/lame/openmind/issues/286) Check-ins without a connection are not kept, though the design says so. After v0.1; a proposal is in the issue
- [#287](https://github.com/lame/openmind/issues/287) Read again only what an action can have changed
- [#288](https://github.com/lame/openmind/issues/288) Small things written more than once in the web interface
- [#304](https://github.com/lame/openmind/issues/304) Small things left from the walk through the new screens
- [#317](https://github.com/lame/openmind/issues/317) A look of its own, in the studio's color. It comes after the calendar of the staff. Not decided whether it belongs to v0.1

**Design:** [1](design/01-architecture.md), [11](design/11-quality-gates.md), [32](design/32-slow-work.md)

### 1. The studio's day

**Done:** People, families, tags, places and services ([#11](https://github.com/lame/openmind/pull/11), [#14](https://github.com/lame/openmind/pull/14)), the schedule ([#17](https://github.com/lame/openmind/pull/17)), booking, waitlist and check-in
([#23](https://github.com/lame/openmind/pull/23)), private sessions, requests, standing times and home visits ([#26](https://github.com/lame/openmind/pull/26), [#29](https://github.com/lame/openmind/pull/29), [#31](https://github.com/lame/openmind/pull/31), [#33](https://github.com/lame/openmind/pull/33)), forms and waivers ([#34](https://github.com/lame/openmind/pull/34)),
courses ([#36](https://github.com/lame/openmind/pull/36)), emails about bookings and reminders ([#38](https://github.com/lame/openmind/pull/38)), screens ([#20](https://github.com/lame/openmind/pull/20), [#42](https://github.com/lame/openmind/pull/42)), substitutes ([#68](https://github.com/lame/openmind/pull/68)),
changing a booked class to another one ([#270](https://github.com/lame/openmind/issues/270)), and late cancels that stay in sight with what they cost ([#271](https://github.com/lame/openmind/issues/271)).
What came up when a day was played at phone size: links in emails ([#260](https://github.com/lame/openmind/issues/260)), prices where no cards are taken ([#261](https://github.com/lame/openmind/issues/261)), who hears of a class that is called off
([#262](https://github.com/lame/openmind/issues/262)), and five small things ([#263](https://github.com/lame/openmind/issues/263)),
and long procedures in steps that are kept ([#281](https://github.com/lame/openmind/issues/281)).
Photos of clients, so that the desk knows who is there ([#291](https://github.com/lame/openmind/issues/291)).
Forms signed on paper are scanned at the desk, and what was signed stays as long as the client and can be opened again ([#309](https://github.com/lame/openmind/issues/309)).
Clients check themselves in with a tap at the desk, where a studio turns it on ([#307](https://github.com/lame/openmind/issues/307)).

**For v0.1:**

- [#109](https://github.com/lame/openmind/issues/109) v0.1: play a whole day through on a real installation
- [#318](https://github.com/lame/openmind/issues/318) v0.1: a calendar to work in. Parts 1 to 4, for the staff, come before the first public release, and part 5, the page of the clients, after [#317](https://github.com/lame/openmind/issues/317). Part 1 is built: the grid, the views, the filters and the panel. Part 2 is built: on the server, a series moves to other days with its bookings, and says before how much that reaches, and a private session has its client's name. Part 3 is built: sessions are moved with the mouse, a finger, the keys or buttons, with a question where somebody is touched and a way back, and planned in an empty place. Part 4 is built: the free hours of a teacher in the same grid, for every week or one day, and hatching where a private session is outside of them

**Open, and not decided whether it belongs to v0.1:**

- [#320](https://github.com/lame/openmind/issues/320) A full export does not have the scans of signed forms yet

**Design:** [2](design/02-domain.md), [18](design/18-private-sessions.md)

### 2. Money

**Done:** The books ([#15](https://github.com/lame/openmind/pull/15)), products and prices ([#22](https://github.com/lame/openmind/pull/22)), passes and desk sales ([#27](https://github.com/lame/openmind/pull/27)), memberships ([#30](https://github.com/lame/openmind/pull/30), [#39](https://github.com/lame/openmind/pull/39)), cards with
the studio's own Stripe account ([#35](https://github.com/lame/openmind/pull/35)), screens ([#43](https://github.com/lame/openmind/pull/43)), Stripe's fees and payouts, cash ([#46](https://github.com/lame/openmind/pull/46)), discount codes ([#49](https://github.com/lame/openmind/pull/49)),
credit and gift cards ([#50](https://github.com/lame/openmind/pull/50)), receipts and the nightly count ([#54](https://github.com/lame/openmind/pull/54)), bills and deposits ([#56](https://github.com/lame/openmind/pull/56)), late fees, paying while
booking and the card reader ([#66](https://github.com/lame/openmind/pull/66)), one exact type for every amount, with checks that keep it ([#198](https://github.com/lame/openmind/pull/198)),
what staff and clients see and can still do while Stripe, emails or texts are down ([34](design/34-outages.md), [#233](https://github.com/lame/openmind/issues/233)),
a bill for who came to a class and never paid ([#269](https://github.com/lame/openmind/issues/269)),
a visit that went back is to be paid again, also when it was bought on the web ([#274](https://github.com/lame/openmind/issues/274)).

**For v0.1:**

- [#110](https://github.com/lame/openmind/issues/110) v0.1: prove cards and the books with a real Stripe account

**Later:**

- [#111](https://github.com/lame/openmind/issues/111) Try the card reader at the desk with a real reader
- [#112](https://github.com/lame/openmind/issues/112) Pay a membership from a bank account
- [#113](https://github.com/lame/openmind/issues/113) Franchise: hide buttons for passes that another owner sold
- [#241](https://github.com/lame/openmind/issues/241) Small points left from the review of money and access

**Design:** [2](design/02-domain.md), [5](design/05-integrations.md)

### 3. Access

**Done:** Sign-in by code, password, Google, Apple, passkey and authenticator ([#8](https://github.com/lame/openmind/pull/8), [#9](https://github.com/lame/openmind/pull/9), [#10](https://github.com/lame/openmind/pull/10)), roles ([#11](https://github.com/lame/openmind/pull/11)). Websites
sign people in with Openmind, and staff manage accounts ([#87](https://github.com/lame/openmind/pull/87)). The rules in Cedar beside the present check ([#90](https://github.com/lame/openmind/pull/90)). Every action says what it is about
and is compared with the rules ([#174](https://github.com/lame/openmind/pull/174)). What a role allows waits for a second factor ([#116](https://github.com/lame/openmind/issues/116)). A client can be erased, by an owner or by themself, also at connected services, and stays
erased after a restore and an import ([#117](https://github.com/lame/openmind/issues/117)).
A computer at the front desk that stays ready, where people come in with a name and a PIN ([#284](https://github.com/lame/openmind/issues/284)).
Sign-in, money and access reviewed as a whole, by someone who wrote none of it ([#118](https://github.com/lame/openmind/issues/118)).

**Later:**

- [#119](https://github.com/lame/openmind/issues/119) Permissions, step 3: lists show what the caller can reach
- [#120](https://github.com/lame/openmind/issues/120) Permissions, step 4: Cedar decides
- [#121](https://github.com/lame/openmind/issues/121) Permissions, rest of step 5: invitations, and who may help whom
- [#122](https://github.com/lame/openmind/issues/122) Permissions, step 6: limits and allowances
- [#123](https://github.com/lame/openmind/issues/123) Permissions, step 7: agents with owners and their own sign-ins
- [#124](https://github.com/lame/openmind/issues/124) Permissions, steps 8 to 11

**Design:** [27](design/27-access.md), [10](design/10-security-privacy.md)

### 4. Moving in

**Done:** The import with mapping, report and undo ([#62](https://github.com/lame/openmind/pull/62)), the full export and large imports ([#70](https://github.com/lame/openmind/pull/70)), changing over one
line of business at a time and practice beside the old system ([#72](https://github.com/lame/openmind/pull/72)), reading Mindbody directly, notes, joining two
records ([#80](https://github.com/lame/openmind/pull/80)). The old system's signed notices give the practice the time of each booking and cancel
([#128](https://github.com/lame/openmind/issues/128)), and a visit split off a membership stays a member's for fees and pay
([#127](https://github.com/lame/openmind/issues/127)). Both were tried only with made-up data. Each place with a
client's data is written down and what was missing is mended ([#181](https://github.com/lame/openmind/issues/181)); at a real Cloudflare account it is not proven.

**For v0.1:**

- [#125](https://github.com/lame/openmind/issues/125) v0.1: rehearse with a real studio's data. Every box of
  [the checklist](real-data-checklist.md) is ticked before the first real file goes in
- [#170](https://github.com/lame/openmind/issues/170) v0.1: compare what the old system and Openmind answer. The notices, the new reading
  soon after one and the address for a website's answers are built. Open: trying them with a real studio
- [#126](https://github.com/lame/openmind/issues/126) v0.1: practise for a week beside the old system

**Later:**

- [#129](https://github.com/lame/openmind/issues/129) More ways to read an old system

**Design:** [8](design/08-import.md)

### 5. Hosting it yourself

**Done:** The installer, upgrade, going back, doctor, backup, restore over live data with today’s money and access kept, and the guide ([#83](https://github.com/lame/openmind/pull/83)).
The small repository behind a deploy button, and the page that makes its secrets ([#173](https://github.com/lame/openmind/pull/173)).
The check that PostgreSQL understands new SQL too, and a budget of statements for ten common actions ([#199](https://github.com/lame/openmind/issues/199)).
Safe upgrades of the database: a way back is kept before the first step, risky steps are refused, and the time they take is
measured ([#221](https://github.com/lame/openmind/issues/221)). Going back to it waits for a real account (#131).
Backups of a database of any size, made while the studio works, and a list of every change that they are made with
([#108](https://github.com/lame/openmind/issues/108)). A restore
of two years of a large studio, 1.5 GB, in which only the names of the large tables change at the end
([#238](https://github.com/lame/openmind/issues/238)).
An upgrade, going back and a restore in a real account, with bookings and money in it ([#132](https://github.com/lame/openmind/issues/132)).

**For v0.1:**

- [#130](https://github.com/lame/openmind/issues/130) v0.1: make the first signed release
- [#131](https://github.com/lame/openmind/issues/131) v0.1: install Openmind in a real Cloudflare account
- [#219](https://github.com/lame/openmind/issues/219) v0.1: keep a copy of every change outside Cloudflare, to rebuild the database at any moment. Its first piece is
  built ([#108](https://github.com/lame/openmind/issues/108)), and so are sending the changes (#252) and reading them back: a rebuild to any moment, a proof each week, and the clearing. The set-up at the storage company is built too, with a [guide](guide/second-copy.md), and not yet tried there. Uploaded files go there as well, and come back by themselves. Left are a look from outside each month with the recovery sheet alone, and going back inside Cloudflare. To prove it takes an account at Cloudflare and one at the storage company

**Later:**

- [#193](https://github.com/lame/openmind/issues/193) Keep the records in a PostgreSQL hosted elsewhere. Designed; only its check of new SQL is built. Its pieces, in order: [#200](https://github.com/lame/openmind/issues/200), [#201](https://github.com/lame/openmind/issues/201), [#202](https://github.com/lame/openmind/issues/202), [#203](https://github.com/lame/openmind/issues/203), [#204](https://github.com/lame/openmind/issues/204), [#205](https://github.com/lame/openmind/issues/205)
- [#245](https://github.com/lame/openmind/issues/245) Small things left from the restore of large databases: a backup that runs out of time, and a late note about an erased client
- [#133](https://github.com/lame/openmind/issues/133) A button that installs Openmind at Cloudflare: built, not published. It waits for #130 and for public places
- [#256](https://github.com/lame/openmind/issues/256) Before that button is public: try whether the region survives a second deploy

**Design:** [9](design/09-hosting.md), [29](design/29-data-store.md), [31](design/31-ledger.md)

### 6. Studios' own websites

**Done:** Sign-in on websites ([#53](https://github.com/lame/openmind/pull/53)), the payment box ([#58](https://github.com/lame/openmind/pull/58)), saved cards, the SDK and the guide for agents ([#69](https://github.com/lame/openmind/pull/69)), news
to a site's server, the snapshot and the try-out studio ([#84](https://github.com/lame/openmind/pull/84)), made-up cards in the box and `openmind check-site`
([#91](https://github.com/lame/openmind/pull/91)), made-up cards on our own pages, open bills in the box, and a check for robots
after many declined cards ([#177](https://github.com/lame/openmind/pull/177)).

**Open:**

- [#137](https://github.com/lame/openmind/issues/137) Hold the trial: agents new to Openmind build a site
- [#138](https://github.com/lame/openmind/issues/138) Rest of the interface for websites

**Design:** [19](design/19-site-interface.md), [16](design/16-sites.md)

### 7. Team and back office

**Done:** The board, projects and time cards ([#52](https://github.com/lame/openmind/pull/52)), reports ([#67](https://github.com/lame/openmind/pull/67)), staff pay ([#76](https://github.com/lame/openmind/pull/76)), the report of a month, bills and
files for the accountant ([#79](https://github.com/lame/openmind/pull/79)), planning the week, board emails and times in one's own Google Calendar ([#86](https://github.com/lame/openmind/pull/86)).

**Open:**

- [#139](https://github.com/lame/openmind/issues/139) Shifts at the front desk, and swapping them
- [#140](https://github.com/lame/openmind/issues/140) Playbooks: sets of tasks, and tasks that repeat
- [#141](https://github.com/lame/openmind/issues/141) Have an accountant look at the files
- [#142](https://github.com/lame/openmind/issues/142) Help pages
- [#143](https://github.com/lame/openmind/issues/143) Let people who do these jobs try it
- [#144](https://github.com/lame/openmind/issues/144) Small things in pay and bills

**Design:** [20](design/20-board-and-time.md), [2](design/02-domain.md), [17](design/17-journeys.md)

### 8. Reaching clients

**Done:** Posts with plan, approval and reminder ([#13](https://github.com/lame/openmind/pull/13), [#16](https://github.com/lame/openmind/pull/16), [#18](https://github.com/lame/openmind/pull/18), [#19](https://github.com/lame/openmind/pull/19), [#24](https://github.com/lame/openmind/pull/24), [#28](https://github.com/lame/openmind/pull/28), [#37](https://github.com/lame/openmind/pull/37)), results and links ([#32](https://github.com/lame/openmind/pull/32)), the
feed ([#41](https://github.com/lame/openmind/pull/41)), emails to groups ([#48](https://github.com/lame/openmind/pull/48), [#65](https://github.com/lame/openmind/pull/65)), with pictures and a test to oneself first ([#172](https://github.com/lame/openmind/pull/172)), tags for media ([#51](https://github.com/lame/openmind/pull/51)), codes ([#55](https://github.com/lame/openmind/pull/55)), referrals ([#61](https://github.com/lame/openmind/pull/61)), emails that send
themselves and Amazon SES ([#81](https://github.com/lame/openmind/pull/81)), texts through the studio's Twilio ([#75](https://github.com/lame/openmind/pull/75)), A/B tests and flags ([#40](https://github.com/lame/openmind/pull/40), [#44](https://github.com/lame/openmind/pull/44), [#57](https://github.com/lame/openmind/pull/57), [#64](https://github.com/lame/openmind/pull/64),
[#73](https://github.com/lame/openmind/pull/73), [#82](https://github.com/lame/openmind/pull/82)).

**Open:**

- [#146](https://github.com/lame/openmind/issues/146) Try news, automatic emails and texts with real accounts
- [#147](https://github.com/lame/openmind/issues/147) The "we have moved" message
- [#148](https://github.com/lame/openmind/issues/148) Guest passes for workshops
- [#149](https://github.com/lame/openmind/issues/149) Publish posts, and answer in one inbox
- [#150](https://github.com/lame/openmind/issues/150) Leads, the question after a visit, who may be leaving, the weekly summary
- [#151](https://github.com/lame/openmind/issues/151) Texts of marketing, and quiet hours for emails to groups

**Design:** [14](design/14-marketing-hub.md), [21](design/21-flags.md), [24](design/24-everyday-needs.md)

### 9. Assistants and connected apps

**Done:** Sign-in and tools for agents, and proposals that a person approves ([#7](https://github.com/lame/openmind/pull/7), [#20](https://github.com/lame/openmind/pull/20)), the command line tool ([#71](https://github.com/lame/openmind/pull/71)),
Google Calendar, Google Drive and Mailchimp ([#60](https://github.com/lame/openmind/pull/60)).

**Open:**

- [#152](https://github.com/lame/openmind/issues/152) Put the command line tool and the SDK on npm
- [#153](https://github.com/lame/openmind/issues/153) Try Google and Mailchimp with real accounts
- [#154](https://github.com/lame/openmind/issues/154) More apps: QuickBooks, Zoom, Google Maps, Wellhub

**Design:** [15](design/15-agents-api-mcp.md), [23](design/23-connections.md), [25](design/25-command-line.md)

### 10. Video and live

**Done:** Videos with locked playback, webinars, online meetings and the live room ([#89](https://github.com/lame/openmind/pull/89)).

**Open:**

- [#155](https://github.com/lame/openmind/issues/155) Try videos and the live room for real
- [#156](https://github.com/lame/openmind/issues/156) Classes of the schedule that take place online
- [#157](https://github.com/lame/openmind/issues/157) Recordings, watch progress, and the rest of video

**Design:** [26](design/26-video-live.md)

### 11. Managed service

**Done:** The rules ([#83](https://github.com/lame/openmind/pull/83)). The front door, the control plane, the rollout, invoices, and sealed copies of root keys
([#88](https://github.com/lame/openmind/pull/88)). Moving a studio between its own hosting and ours, both ways ([#173](https://github.com/lame/openmind/pull/173)).

**Open:**

- [#175](https://github.com/lame/openmind/issues/175) Try a move between two real accounts
- [#159](https://github.com/lame/openmind/issues/159) Before the first company: make the offline key
- [#160](https://github.com/lame/openmind/issues/160) The relay: video, email and push for companies that we host
- [#253](https://github.com/lame/openmind/issues/253) Say in which region a new studio's database is made
- [#161](https://github.com/lame/openmind/issues/161) Rest of the managed service

**Design:** [9](design/09-hosting.md)

### 12. Phone apps

**Done:** Nothing yet. The web app works in a phone browser by design, but was never tried on a real phone.

**Open:**

- [#162](https://github.com/lame/openmind/issues/162) The app on iPhone and Android
- [#163](https://github.com/lame/openmind/issues/163) Push messages, and both stores
- [#164](https://github.com/lame/openmind/issues/164) What only an app can do well

**Design:** [7](design/07-frontend.md), [12, M9](design/12-build-plan.md)

### 13. After that

**Done:** Nothing yet.

**Open:**

- [#165](https://github.com/lame/openmind/issues/165) The front desk that answers
- [#166](https://github.com/lame/openmind/issues/166) Websites built in Openmind
- [#167](https://github.com/lame/openmind/issues/167) The general release
- [#168](https://github.com/lame/openmind/issues/168) What single studios may ask for

**Design:** [24](design/24-everyday-needs.md), [12, M11 to M13](design/12-build-plan.md)

## Waiting for something

Issues that can't go on yet are marked [waiting](https://github.com/lame/openmind/issues?q=is%3Aopen+label%3Awaiting) or
[needs a decision](https://github.com/lame/openmind/issues?q=is%3Aopen+label%3A%22needs+a+decision%22). What most of them wait for:

- **Accounts for Openmind** at Cloudflare (with a domain), Stripe, npm, and later Resend or Amazon SES, Twilio, Google,
  Apple, Mailchimp and Meta. Ryan chose on 2026-12-25 to go on without them for a time. v0.1 can't be reached without
  the first three.
- **A studio's real export,** with its owner's yes in writing.
- **What only Ryan can do,** listed with the finish line above.

## Not proven

[Section 13](design/13-open-points.md) lists each point, and what to do if it is wrong. The largest:

- At Cloudflare: a studio with years of bookings, queues, the speed of permission checks,
  and whether a long report in the copy holds up bookings. In the trial 1,000 made-up people booked through the desk, in a
  new studio, and a few clients who signed in and paid online ([#259](https://github.com/lame/openmind/issues/259)). Many who pay at the same moment are not tried.
- Every outside service: Stripe, email, Twilio, Mindbody, Arketa, Google, Apple, Mailchimp, Stream, Realtime.
- Screen readers, real phones, and Safari itself. The tests use the engines of Chrome, Safari and Firefox on a computer.
- Stripe's form inside our box on another site, with Apple Pay and Google Pay, and sites made with Wix.
- The files for the accountant.

Fixes that came after a fresh review often had no second reader. The pull requests say which.

## Migration numbers

A number is only the name of a file. The order is the list in `crates/store/src/migrations.rs`, and new ones go last.
Each piece of work takes a range, so that two never use the same number.

| Range | For | Used |
|---|---|---|
| 0001 to 0133 | What is merged | Leave the gaps |
| 0134, 0175 to 0179 | Payment box and try-out studio | 0175, 0176 |
| 0135 to 0139 | Hosting | 0135 |
| 0140 to 0149 | Video and live | 0140, 0141 |
| 0150 to 0154 | Websites that sign in with Openmind | 0150, 0151 |
| 0155 to 0159 | Board | 0155 to 0158 |
| 0160 to 0169 | Permissions | |
| 0170 to 0174 | Marketing emails | 0170 |
| 0180 to 0184 | Deleting a client's data | 0180 |
| 0185 to 0189 | What the old system and Openmind answer, side by side | 0185, 0186 |
| 0190 to 0194 | Old browsers and cryptography | 0190 |
| 0195 to 0199 | Second factor for all staff | 0195 |
| 0200 to 0204 | What stays of today after a restore | 0200 |
| 0205 to 0209 | Who gets in to a client's account, and guardians who work here | 0205 |
| 0210 to 0214 | Disputed payments | 0210 |
| 0215 to 0219 | Counting tries to sign in by network | 0215 |
| 0220 to 0229 | Records in a PostgreSQL hosted elsewhere | |
| 0230 | Safe upgrades of the database | 0230 |
| 0231 to 0234 | Backups of large databases, and a copy of every change | |
| 0235 to 0239 | Monitoring | None needed |
| 0240 | Slow tasks beside bookings. 0241 to 0244 are free again: the copy for reports has tables of its own | 0240 |
| 0245 to 0249 | Outages of Stripe, emails and texts | 0245 |
| 0250 to 0254 | Unpaid classes become bills ([#269](https://github.com/lame/openmind/issues/269)) | None needed |
| 0255 to 0259 | Changing a class, and late cancels ([#270](https://github.com/lame/openmind/issues/270), [#271](https://github.com/lame/openmind/issues/271)) | None needed |
| 0260 to 0264 | Where the pages are, for links in emails ([#260](https://github.com/lame/openmind/issues/260)) | 0260 |
| 0265 to 0268 | The clearer interface ([#280](https://github.com/lame/openmind/issues/280) to [#282](https://github.com/lame/openmind/issues/282)) | 0265, 0267 |
| 0269 | Photos of clients ([#291](https://github.com/lame/openmind/issues/291)) | 0269 |
| 0270 to 0274 | The computer at the front desk ([#284](https://github.com/lame/openmind/issues/284)) | 0270 |
| 0275 to 0279 | Forms signed on paper, scanned and kept ([#309](https://github.com/lame/openmind/issues/309)) | 0275 |
| 0280 to 0284 | Clients check themselves in with a tap ([#307](https://github.com/lame/openmind/issues/307)) | 0280 |
| **From 0285** | **The next work. Write your range here** | |

`READABLE_FROM` in the same file stays as it is: [when it is raised](ci-and-releases.md#the-signed-package).
