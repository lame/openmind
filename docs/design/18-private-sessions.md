# 18. Private sessions

Some businesses have no timetable at all: they only take private bookings. Others mix both. Openmind treats private sessions as an equal, not as a class with one seat.

**One setting, `studios.style`,** decides what people see first: `classes`, `private` or `both`. It hides nothing for good, and can be changed on any day. With `private`, there is no empty schedule anywhere: the website, the app, the owner's home page and the first set-up all start from "Book a time".

## How it fits

A private session, once booked, is an ordinary row in `sessions` with one or more bookings. So passes, payment, reminders, check-in, live video, instructor pay, reports, calendar and the books work without a second version of anything. What is new is everything **before** that row exists: what is offered, by whom, when they are free, and how it is agreed.

## What a studio can offer

- **Options:** each private service has options, such as 60 or 90 minutes, alone, as a pair, or a small group the client brings. Each has its own price. An instructor can have their own price.
- **Place:** at the studio, online, at the client's home, or somewhere else. A home visit adds travel time before and after in the instructor's calendar. The address is sealed and is shown only to the staff of that session.
- **How it is agreed:** booked at once, asked for first, or only by staff. An instructor can want a request from new clients and let known ones book at once.
- **How it is paid:** at booking, with a deposit, after the session, or by invoice with a pay-by day. Packs and memberships cover private sessions like classes ("10 private sessions").
- **Standing times:** "every Tuesday at 10", for as long as it lasts. One can be moved or skipped without touching the others.

## Free times

```rust
/// Pure. The same function fills the calendar the client sees and checks the booking when it is made.
pub fn free_times(facts: &FreeTimeFacts, ask: &TimeAsk, now: Timestamp) -> Vec<FreeTime>;

pub struct FreeTimeFacts {
    pub option: OptionFacts,              // minutes, set-up before and after, place, people
    pub staff: Vec<StaffTimes>,           // opening hours, booking rules, what they are taken by
    pub rooms: Vec<RoomTimes>,            // empty when no room is needed
    pub zone: Zone,
}
pub struct TimeAsk { pub days: DayRange, pub with: WithWhom, pub travel_minutes: u16 }
pub enum WithWhom { Anyone, Only(Id<Person>), LastTime }
pub struct FreeTime { pub starts_at: Timestamp, pub staff: Id<Person>, pub room: Option<Id<Room>> }
```

- Free = opening hours − `allocations` − busy times of the instructor's own calendar − notice, gap and daily limit.
- For a client, an outside calendar's busy time removes the time. For staff it is only a warning.
- `Anyone` shares sessions out evenly among those who are free, and prefers the person the client had before.
- Changing the clocks follows the rule of section 2: a time that does not exist is not offered.

**Booking** is one transaction: work out the free times again, write the session, the booking and the allocations. Two clients who tap the same time get one yes and one "just taken, these are close". A hold for payment works as for classes, and when it ends, the session is cancelled and the time is free again.

**A deposit** is its own order, and the rest is a second order, so each is paid and refunded by the normal rules. Until the session, both are deferred revenue. **After the session** and **invoice** make the order when the session is finished. A saved card is charged only if the client agreed to that when booking. An unpaid invoice gets reminders, and policy says whether more can be booked.

## Moving and cancelling

A client moves a session to another free time by themselves, up to the studio's limit. This keeps the payment and the pass use. After the limit, they ask, or the late-cancel rule applies. When the instructor cancels, the client gets the closest free times in the same message.

## Requests

A request holds nothing until the studio answers. The answer offers one time, which is held for a day. The client's yes makes the booking. Requests are in the one inbox. An assistant can suggest an answer, and a person sends it.

## Working alone

Many of these businesses are one person. When there is one member of staff, the app has no team pages, no shifts and no "who teaches". The home page is the day in order: next client, address or video link, last note, what is still to be paid. After each session: note, next time, done.

**Following a client over time:** each session can have a note, a goal and files, linked in a line on the client's page. Notes can be sensitive (section 10).

## On a website, by agents, at import

- `<openmind-times option="...">` shows free times in the page, and `<openmind-book>` takes an option as well as a class. "Request a time" is a form.
- Routes: `GET /appointments/options` and `/appointments/times` P · `POST /appointments`, `/appointments/requests`, `/bookings/{id}/move` C · `POST /appointments/requests/{id}/answer`, `/standing`, `/standing/{id}/change-from`, `/standing/{id}/end` S schedule.edit or own.
- Agent tools: `free_times`, `book_for` and `answer_request`. "Find Ana an hour next week, mornings, at her usual place" is one request.
- Import reads appointments, staff hours and private packs from Mindbody and Arketa where they give them **[check]**. For others there is a CSV.

## Tests

Two clients and one time; a room free but the instructor not; travel between two homes; a standing time over the clock change and over a holiday; moving in the last minute before the limit; an outside calendar that cannot be read (its last known busy times count, and staff are told); a full day for a business with no classes at all.
