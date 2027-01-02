# 17. Journeys

One product, not a set of tools. Each person sees one home, in their words, with the next thing to do. And every thing has one page where all its parts meet.

## How it holds together

**The studio's circle:**

```
 plan ─► promote ─► book and pay ─► teach ─► follow up ─► settle ─► learn ─┐
  ▲                                                                         │
  └─────────────────────────────────────────────────────────────────────────┘
```

**One page for each thing.** A class page has its bookings, waitlist, instructor and pay, room, posts and emails about it, its page on the site, its recording, and its result. A person's page has visits, passes, payments, messages, forms, tags and where they came from. Nothing is entered twice, and each part links to the others.

**Every page answers three questions:** what is this, how is it doing, what can I do now. The actions shown are those the person may do.

**One search and command box** (`⌘K`, or pull down on a phone): people, classes, orders, pages, posts, and actions such as "cancel tonight's 6 pm".

**One inbox:** client messages, social comments, enquiries, substitute requests, approvals from colleagues and agents. Each has an owner and a state.

**One calendar** with layers: classes, shifts, rentals, posts, emails, tasks.

**Main menu:** a few groups, Home · Desk · Schedule · Clients · Money · Team · Marketing · Settings, in one line, and the pages of each fold down from its name. There is no second row of navigation. A role sees only the groups in which it has something. What is about the person (bookings, prices, account) is behind a button with their name. On a phone and a small tablet the first four groups are under the page, in reach of the thumb, and the others behind "More". A client keeps a short menu without groups.

**Where each role begins:** whoever works at the desk or teaches begins at the day, and whoever leads the studio at Home: what waits for them, then what comes next today.

**Favorites:** the home page of everyone who works here begins with the actions and pages that they use most. Each role starts with six, and each person changes them.

## Owner

| Moment | What happens |
|---|---|
| First hour | A guided set-up, or the prompt "Set up my studio" in an assistant: studio, hours, rooms, first classes, prices, Stripe, look. Everything can be skipped and is remembered. A list shows what is left before going live (`/settings/start`, one part at a time: [7](07-frontend.md), _Long procedures_) |
| Moving in | The import path of section 8, as a page with a clear next step each day |
| Each morning | Today: how full the day is, what needs an answer, approvals, anything broken. Three things to do, not thirty numbers |
| Each month | Plan the next month: copy the schedule, see which classes to change and why, plan the posts, review it as one change set |
| Month end | A checklist: payouts match, instructor statements released, month closed, one-page result |
| A new location or franchisee | Copy a studio's set-up, its own merchant, its own roles |

**A business with only private sessions** never sees an empty timetable: its home page is the day in order, its site starts with "Book a time", and its set-up asks for hours and options instead of classes (section 18).

## Manager and front desk

- Opens to today's classes on a tablet. Tap to check in, or clients do it themselves: they hold their phone to a tag at the desk or scan a code there (`/here`, built on the web).
- Whoever has booked is checked in with a few letters of their name and Enter. A walk-in with a pass takes two taps, someone new who buys a pass six, and the page stays the same. The waiver goes to their phone, and the desk can note one signed on paper.
- A missing form never stops a booking or a check-in. Staff decide, because they stand in front of the person.
- A flag shows what matters before it is a problem: pass ran out, waiver missing, first visit, birthday, card failed.
- Shifts, open shifts, swaps and time entries. Tasks for the day from the board (section 20), some made by playbooks: "New instructor", "Workshop in 2 weeks", "Month end".
- At the end of the shift: cash count, what is left to do, a note for the next person.

## Instructor

- Phone first. My next class: who is coming, who is new, notes meant for instructors, music and room.
- Check in, start the live class or the recording, add a note, done.
- "I cannot teach": ask for a substitute. Those who can teach it and are free get a push. The first yes is confirmed by the manager or by policy. Clients are told, and pay follows the person who taught.
- My pay: each class with its amount and how it was worked out, before the statement is final. A question goes to the inbox with the line attached.
- My page on the site, my calendar, my availability. A suggested post for a class, to share with one tap.

## Marketer

- One calendar, one composer, one inbox, one results page (section 14).
- Starts from a real thing: "promote this workshop" makes posts, an email, a page and a link, all with the same campaign tag.
- Sees bookings and money beside views. Tests an idea, keeps the winner.
- A freelancer can have the marketer role for one studio. They never see payments or health notes.

## Client

| Moment | What happens |
|---|---|
| Finds the studio | A post, a search or a friend leads to the studio's own site. The schedule is there, quick, in their language |
| First booking | Picks a class. Email and a code, name, pay with a card or Apple Pay or Google Pay, all without leaving the studio's site. No password. The offer for new clients is applied by itself. The waiver comes after paying, not before. **Goal: under 60 seconds** |
| Before class | Confirmation with calendar, map and what to bring. A reminder at a time they choose |
| At the studio | Scans or is greeted by name |
| After | Thanks, the next class that fits, and once a question on how it was |
| Regular | "Your usual Tuesday": one tap. Clear passes: how many left, until when. Pause or end a membership without calling |
| Family | A parent books for children and pays once |
| Away from the studio | Videos and live classes in the same place, with the same pass if it covers them |
| Leaves | Can download and delete everything. No tricks |

**Kindness rules,** because many clients are pregnant, have a newborn or have lost a pregnancy: no guess about anyone's stage of life; a client can pause all "we miss you" messages with one tap and no reason; staff can set "do not send marketing" with a reason only managers see.

## Checking that it is cohesive

Each journey above is written as a browser test with made-up people, and run before each release: *Owner opens a studio*, *Desk runs a day*, *Instructor finds a substitute*, *Marketer fills a workshop*, *New client books on an outside site*, *One person runs a private-only business*, *Client moves and pauses*, *Agent plans a month and a person approves*, *Studio moves in from Mindbody*. Before the pilot, five real people who do these jobs try them, and what confuses them is fixed first.

**Built so far:** `tests/worker/journeys` walks these ways through the API of the real Worker, without a browser: an owner hires, the desk runs a day, an instructor finds a substitute, a client books, pays, moves a private hour and books for a child, a manager calls a class off and gives money back, a bookkeeper pays someone, a marketer brings a client to a workshop of one evening, and an assistant proposes and a person agrees. Each is also refused what its role may not do. `tests/worker/ways-to-pay.test.ts` pays in a studio of its own with cash, a check, credit, a gift card, discount codes, a card for a deposit, a membership, a free first visit, and at the desk once they are there. With early and late cancels and refunds it reads in the books that each step moved just that much. Saved cards and the card reader are not in it, nor what comes only a day after the class, such as the bill for a fee. `tests/browser` plays clients and staff in real browsers: someone new books a class and pays for it, a client buys visits, books and cancels, an owner signs in with a second step, and someone new at the desk adds one. The desk's day, an instructor's substitute, a manager who calls a class off and pays back, and a marketer whose post and email a manager approves are there too. Not there yet ([#184](https://github.com/lame/openmind/issues/184)): the journey on an outside site, that of a private-only business, pausing a membership, planning a whole month with an assistant, and moving in from Mindbody.
