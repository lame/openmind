# 18. Private sessions

Some businesses have no timetable at all: they only take private bookings. Others mix both. Openmind treats private sessions as an equal, not as a class with one seat.

**One setting, `studios.style`,** decides what people see first: `classes`, `private` or `both`. It hides nothing for good, and can be changed on any day. With `private`, there is no empty schedule anywhere: the website, the app, the owner's home page and the first set-up all start from "Book a time".

## How it fits

A private session, once booked, is an ordinary row in `sessions` with one or more bookings. So passes, payment, reminders, check-in, live video, instructor pay, reports, calendar and the books work without a second version of anything. What is new is everything **before** that row exists: what is offered, by whom, when they are free, and how it is agreed.

**A private session is private.** Sessions with an `appointment_option_id` are left out of the public schedule, the public session page, the site snapshot and live updates to other clients; asking for one by id answers "not found" to everybody except its own people and its staff. The home address appears only on the session's page for its staff and that client. It is left out of messages, calendar events and links, logs, exports by default and agent answers, which say "at the client's place". A test asks every public route and every outgoing effect for a marked session.

## What a studio can offer

- **Options:** each private service has options, such as 60 or 90 minutes, alone, as a pair, or a small group the client brings. Each has its own price. An instructor can have their own price.
- **Place:** at the studio, online, at the client's home, or somewhere else. A home visit adds travel time before and after in the instructor's calendar. The address is sealed. The client sees it, and so do the instructor of that session and the desk, until a day after its end. No program and no agent can ask for it. A client keeps up to ten places and can delete each for good, unless something is booked there. Staff say how long the way takes; until they do, a new place has the longest way that is known for that client. A new travel time counts for what is booked from then on. The answer names the days on which a standing time there no longer fits, and it is refused while a time there is offered. An instructor sees the places of their own clients, by name only, and the desk those of all. An option is held at the studio, online or at the client's place. "Somewhere else" is built later.
- **How it is agreed:** booked at once, asked for first, or only by staff. An instructor can want a request from new clients and let known ones book at once.
- **How it is paid:** at booking, with a deposit, after the session, or by invoice with a pay-by day. Packs and memberships cover private sessions like classes, for one option or for the whole service ("10 sessions of 60 minutes"). A pass for "any class" does not pay for them: its coverage must name the service, a tag of it, or the option.
- **More than one person:** the price and the pass uses are for the session, not for each person. The client who books is the payer. Guests can be added by name with their own waiver link, up to the option's limit.
- **Standing times:** "every Tuesday at 10", for as long as it lasts. One can be moved or skipped without touching the others.

## Free times

```rust
/// Pure. The same function fills the calendar the client sees and checks the booking when it is made.
pub fn free_times(facts: &FreeTimeFacts, days: DayRange, now: Timestamp) -> Vec<FreeTime>;

pub struct FreeTimeFacts {
    pub minutes: u32,
    pub around: Around,                   // set-up before and after
    pub way: Way,                         // at once, ask first, staff only
    pub staff: Vec<StaffTimes>,           // opening hours, booking rules, what they are taken by, whether they know the client
    pub rooms: RoomNeed,                  // none, or one of these
    pub zone: Zone,
}
/// One for each start, with whoever would take it.
pub struct FreeTime { pub slot: Slot, pub staff: Id<Person>, pub room: Option<Id<Room>>, pub way: Way }
```

- Standing times and class series are made ahead only to a certain day. Beyond it, their rules are worked out and taken off too, so nobody books a time in autumn that belongs to someone's every-Tuesday.
- Free = opening hours − `allocations` − times those rules will need − busy times of the instructor's own calendar − notice, gap and daily limit.
- For a client, an outside calendar's busy time removes the time. For staff it is only a warning.
- With anyone, the session goes to someone who can be booked at once, then to who the client had before, then to who gives the fewest private sessions that day.
- An instructor whom the company does not show is never named to clients. They can still get a session that anyone may give.
- Staff can book any time at which the person and a room are not taken, and that no series will need, also outside opening hours, without notice and over the daily limit.
- Changing the clocks follows the rule of section 2: a time that does not exist is not offered.

**Booking** is one transaction: work out the free times again, write the session, the booking and the allocations. Two clients who tap the same time get one yes and one "just taken, these are close". Tapping twice books once. When its client cancels, the session is cancelled too and the time is free again. A hold for payment works as for classes, and when it ends, the session is cancelled and the time is free again. If money still arrives after that, the session is booked when the time is still free. Otherwise the payment is refunded by itself. Built later: showing the client the closest free times then.

**A standing time** is made four weeks ahead. For each session, the pass use or the charge happens when the cancel limit passes, not when the session is made, so a pack is not emptied in advance. The client agrees to that when the standing time starts. If no pass is left and no card may be charged, the session stays, both sides are told, and it shows as "to be paid". If a new session would meet something else, it is not made, and a task offers other times. The usual room is taken first, and another when it is not free. Whoever starts one hears on which days of the next four months it cannot be. From then on neither clients nor classes get the time, also on the days that are not made yet. Its day, time or instructor is not edited: it ends after a last day, and a new one begins. An option or a client with a standing time that goes on is not archived. A class series that was there before keeps its time, so those days are among the ones it cannot be. A new or changed series is refused if it would ever meet a standing time, however late. If the option changes its rooms, the usual room is chosen again, in the same studio. Ending one also cancels a later session that a colleague was to give. Built later: the task that offers other times, and telling both sides that nothing pays; until then a day that is not made is in the event log.

**A deposit** is its own order, for the amount that the option says, or for the price if that is less. `booking_orders` ties it to the booking. It is owed from the booking on, and an email asks for it. Like a bill, it gives a pass that the booking uses, so what was paid is deferred revenue until the session.

- **The rest** is a second order, made when the client is checked in, or when the visit is settled if nobody marked them as missing. The desk can take it at once. The email waits until the day after. It is income at once, because the session took place. If the check-in is undone, it is no longer owed.
- **A deposit that nobody paid** becomes one bill for the whole price once they came.
- **Cancelled in time, or by the studio:** the deposit goes back by itself, to the card, or as credit if it was paid in another way.
- **Cancelled late, or missed:** the option says whether the deposit is kept. That decides, and not the studio's rule for passes. There is no rest then. When the desk lets it pass, the deposit goes back after all.
- **A pass can still pay.** Then the deposit goes back. Whoever booked with a pass owes none, and a standing time asks for none: each of its sessions is billed after it.
- **Staff book without it.** The client then owes it and gets an email. A client who books alone pays it first, as below.

**Paid at booking, all of it or a deposit.** Whoever has no pass for it gets the time for ten minutes, and `POST /checkout/start` with the `booking_id` and no lines makes the order for what is due. It is an order for this one booking: its pass is made when it is paid, and the booking uses it at once.

- **Not paid in ten minutes:** the session is cancelled and the time is free again. One person keeps at most three times and places at once.
- **Money that comes later** books the same time, with the same instructor, if it is still free and can be booked at once. Otherwise, and if the client gave the time up or the studio cancelled it, the money goes back by itself and nothing is sold.
- **Another pass can pay for the time that is kept,** also one bought for it, by naming its lines. The order for what is due is then given up. If such a pass is paid late, it books the time by the same rule, and stays the client's if the time is gone. With a pass that came in another way, booking again books it.
- **The client took the same time once more, and then the first payment arrives:** it pays for the time they hold now, and the second order is given up.
- **Late money buys only what a client could book today:** not an option that was archived or is for staff only, and nothing in a studio that is closed or paused.
- **What was paid for one session moves with it,** all of it like a deposit. Whoever cancelled late, books the same time again and pays gets the first payment back.
- **All of it was paid, and the client cancels in time:** they keep the visit if they could book the same session with it. If its pass covers no such session, the money goes back.
- **Nobody is kept waiting for nothing:** where no cards are taken, or the option has no price, a client without a pass is refused as before.
- **A time that the studio offered** is agreed when the client says yes. If they then do not pay in time, they ask again.

**After the session** and **invoice** make a bill, which is an order with a pay-by day. It is made when the visit is settled, a day after the session, if the price is above zero and no pass can pay. A pass that came after the booking is used first, so nobody who has one gets a bill. "After" is to be paid on that same day, an invoice up to 90 days later, as the option says.

- The bill gives a pass with the session's visits, and the booking uses it at once. So the income, the tax, the instructor's pay and the count of the books follow the same rules as everything else, and what is open is in `receivable`.
- The price is that of the moment of booking, with the instructor's own if there is one. If it had no price then, that of the day of the bill counts. The desk can take the client's credit for it.
- Whoever pays for a child gets the bill. The person who came gets it otherwise.
- A session that nobody came to, or that was cancelled late, is billed if the studio's rules keep the visit. After a late cancel the first email waits a day, so the desk can let it pass before anybody hears of it.
- An email goes out with the bill, then one and eight days after its last day, until it is paid. The client pays by card on their own page, or at the desk.
- Staff who may change passes can let go of a bill: nobody has to pay it, and it is no income. The same happens by itself when the visit is given back, because the desk forgave it or the session was cancelled. A pass can also pay for it afterwards; then the bill goes away.

Built later: charging a saved card by itself, once the client can agree to that when booking, and a rule for whether someone who owes can book more.

## Moving and cancelling

A client moves a session to another free time by themselves, up to the studio's limit. This keeps the payment and the pass use. The new day must be within the pass's dates, and a dearer instructor or option asks for the difference as a small extra order; a cheaper one gives credit. After the limit, they ask, or the late-cancel rule applies. When the instructor cancels, the client gets the closest free times in the same message. A move from the calendar names the version it was read in, so a change by someone else meanwhile is refused, not undone; without it, the move goes through as before.

## Requests

A client asks for up to five times, or says in a sentence when it would suit. A request holds nothing until the studio answers, and there is one for each option at a time: asking again replaces it. The answer offers one time, at which the instructor and a room are free, or says that there is none. An offer is held in `allocations` for a day, or until the session would begin. The offer keeps the length the option had, and the client's yes names the version it was read in, so nobody says yes to a time they did not see. The yes books it like any other session, so it needs a pass or a payment too. A new answer replaces the last one, also after the offer ran out. That a request or an offer is over is worked out from `expires_at`, so nothing has to run at that moment, and what was held is free from then on.

Whoever works the desk answers all requests. An instructor sees those for them, and those for anyone who gives that session. While a time is offered, the request is for whoever it is offered with. An instructor answers what they see, and can offer only their own times. Only the desk says no to a request for anyone, because another instructor may have a time.

Later: requests are in the one inbox. An assistant can suggest an answer, and a person sends it.

## Working alone

Many of these businesses are one person. When there is one member of staff, the app has no team pages, no shifts and no "who teaches". The home page is the day in order: next client, address or video link, last note, what is still to be paid. After each session: note, next time, done.

**Following a client over time:** each session can have a note, a goal and files, linked in a line on the client's page. Notes can be sensitive (section 10).

## On a website, by agents, at import

- `<openmind-times option="...">` shows free times in the page, and `<openmind-book>` takes an option as well as a class. "Request a time" is a form.
- Routes: `GET /appointments/options` and `/appointments/times` P · `POST /appointments/book`, `/move` C · `POST /appointments/book-for-client`, `/move-for-client` S bookings.edit or own · `GET /appointments/options/office` S schedule.view · `POST /appointments/options/create`, `/change`, `/archive` S offer.edit · `GET /appointments/hours` S schedule.view · `POST /appointments/hours/set`, `/rules/set` S schedule.edit or own · `POST /appointments/requests/create`, `/accept`, `/withdraw` and `GET /me/requests` C · `GET /appointments/requests` and `POST /appointments/requests/answer` S bookings.edit or own · `GET /appointments/standing`, `POST /appointments/standing/start`, `/end` S bookings.edit or own · `GET /me/standing-times` C · `GET /me/places`, `POST /me/places/add`, `/remove` C · `GET /people/places`, `POST /people/places/travel` S bookings.edit or own · `POST /people/places/add`, `/remove` S bookings.edit · `GET /appointments/address` S bookings.edit or own.
- Agent tools: `list_free_times`, `book_appointment_for_client` and, with requests, `answer_request`. "Find Ana an hour next week, mornings, at her usual place" is one request.
- Import reads appointments, staff hours and private packs from Mindbody and Arketa where they give them **[check]**. For others there is a CSV.

## Tests

Two clients and one time; a room free but the instructor not; travel between two homes; a standing time over the clock change and over a holiday; moving in the last minute before the limit; an outside calendar that cannot be read (its last known busy times count, and staff are told); a full day for a business with no classes at all.
