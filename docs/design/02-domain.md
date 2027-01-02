# 2. Domain: types, states and rules

All of this is in `crates/core`, except where a line says otherwise. Every rule takes the present time and the time zone as inputs.

## Basic types

```rust
/// Made only by `Id::parse` and by the IdSource port. `Id<Person>` and `Id<Session>` cannot be mixed up.
pub struct Id<K: Kind>(String, PhantomData<K>);   // "per_" and 26 letters that sort by time
pub trait Kind { const PREFIX: &'static str; }      // "per", "ses", "bkg", ...

pub struct Cents(i64);            // private field; checked add, subtract, negate; bounded to ±2^53 - 1
pub struct Currency([u8; 3]);     // has_cents(): a studio can only have one that is counted in hundredths
pub struct Money { pub amount: Cents, pub currency: Currency }
pub struct Bps(u16);              // 0..=10_000; Cents::share(Bps, Rounding::HalfUp)
pub struct Zone(TimeZone);        // parsed IANA name
pub struct LocalSlot { pub day: Date, pub time: Time, pub zone: Zone } // .instant() -> Result<Timestamp, ClockChange>
pub struct Email(String);         // normalised; Debug prints "Email(..)"
pub struct Phone(String);         // E.164; same Debug rule
pub struct Secret(Zeroizing<String>); // no Serialize, no Display
pub struct NonEmpty<T>(Vec<T>);
pub struct Locale(LanguageTag);
pub struct LocalizedText(BTreeMap<Locale, String>);  // always has the company's default locale
```

Rules for types, all enforced by the hooks in section 11:

- A value that can be wrong is parsed once at the edge into a type that cannot be.
- No `bool` parameters in public functions, no `String` where a type exists, no `serde_json::Value` outside `adapters` and `import`.
- An enum match has no wildcard arm, so adding a state makes the compiler list every place to decide.

## How every rule looks

```rust
/// A rule reads a picture of the facts and says what should happen. It changes nothing itself.
pub fn decide_booking(facts: &BookingFacts, ask: &BookingAsk, now: Timestamp)
    -> Result<BookingPlan, BookingRefusal>;

pub struct BookingFacts {
    pub session: SessionFacts,            // state, start, end, places by attendance mode, what a pass must cover
    pub taken: Places,                    // by others: booked, attended, live holds and offers
    pub waiting: u32,
    pub person: Standing,                 // forms and an age limit join with the forms
    pub clash: Option<Id<Session>>,
    pub policy: BookingPolicy,            // opens and closes how long before the start, waitlist, costs
    pub passes: Vec<PassFacts>,           // with coverage and uses left
    pub current: Option<BookingState>,    // a live booking of the same person for the session
}
pub enum BookingPlan {
    Confirm { pay: PayWith },
    HoldForPayment { until: Timestamp },
    JoinWaitlist,
    Already(BookingState),
}
pub enum PayWith { Pass(PassUse), AtDesk }
pub enum BookingRefusal {
    NotOpenYet { opens_at: Timestamp }, Closed, SessionCancelled, Full { can_wait: CanWait },
    NotHeldThatWay, NoUsablePass(Vec<Unusable>), Clash { with: Id<Session> }, PersonNotActive,
}
```

`app` loads the facts, calls the rule, and saves the plan, all in one transaction. The same rule answers the read-only question "can I book this, and with what?", so a screen and the write can never disagree.

## State machines

Each is an enum with one function, `next(state, event) -> Result<State, NotAllowed>`. A table test covers every state and event pair.

**Booking**

| From | Event | To |
|---|---|---|
| none | confirm / hold / join waitlist | booked / held / waitlisted |
| held | payment succeeded | booked |
| held | hold ran out, or payment given up | cancelled |
| waitlisted | a seat opens, policy is "book them" | booked |
| waitlisted | a seat opens, policy is "ask them" | offered |
| waitlisted | their turn comes, but they can no longer book | cancelled |
| offered | accepted | booked |
| offered | offer ran out or was declined | cancelled |
| booked | cancelled in time | cancelled |
| booked | cancelled late | late_cancelled |
| booked, no_show | checked in | attended |
| booked | a day after the class, not checked in, policy marks it | no_show |
| late_cancelled, no_show | staff let it pass | cancelled, and the use is returned |
| attended | check-in undone within 24 h | booked |
| any live state | the studio cancels the class | cancelled, and the use is returned |

**Order**: open → awaiting_payment → paid → part_refunded → refunded; open or awaiting_payment → void. When a refund does not arrive, part_refunded and refunded → paid, or refunded → part_refunded.
**Payment**: starting → needs_client → processing → succeeded or failed; starting → uncertain → any state the provider shows; starting, needs_client → cancelling → cancelled or failed, or succeeded or processing if the person paid first.
**Refund**: starting → processing → succeeded or failed; starting → uncertain → any state the provider shows; succeeded → failed, because a bank can send money back later.
**Pass**: active ⇄ paused; active ⇄ expired, by its last day; any of them → void.
**Membership**: pending → active ⇄ frozen; active ⇄ past_due; active or frozen → ending → ended; ending → active when the member stays after all; pending or past_due → ended, since nothing is paid ahead.
**Pay statement**: draft ⇄ held; draft → released → sent → paid; draft → dismissed.
**Session**: draft → open → finished; draft or open → cancelled.
**Task**: any state to any other, but to done only as [section 20](20-board-and-time.md) says. **Week of a time card**: open ⇄ sent → approved; approved → open.
**Merchant**: setup → shadow → live ⇄ paused; setup → live; shadow → setup (undo of an import).
**Effect**: section 4.

## Rules

### Live or not live

A merchant in `setup` or `shadow` is quiet: the old system still runs the studio. This is one rule with one proof:

```rust
/// Made only from a merchant row whose state is `live`. Functions that reach people or money ask for it.
pub struct LiveMerchant { id: Id<Merchant>, zone: Zone }
```

Needing a `&LiveMerchant`: booking by a client, holds, waitlist moves, charging a card, every message to a client, every calendar or social write. Sign-in codes and messages to staff are the only mail before that. So a job cannot forget the check: it would not compile. The effect runner checks again when it runs, by `effects.merchant_id`.

Every journal entry needs a `&KeepsBooks`, which a merchant that is `live` or `paused` has. An entry moves no money, so a pause must not lose one: visits are settled and billed during it, staff can let a visit pass during it, and another owner's studio still earns the visits of its passes.

In `shadow`, staff can sign in, look around, correct set-up and practise in the preview. Sessions move to `finished` by time, but bookings stay `booked` until the next catch-up brings the real outcome from the old system. Clients see "opens on ...".

**A try-out studio** (section 19) is the one instance whose `live` merchant reaches nobody. Not the merchant's state but the kind of instance keeps it apart: it is made with made-up adapters behind every port, for good.

`paused` is set by an owner, or by a restore: clients can read but not book or buy, and nothing is charged or sent until a person turns it on again. What became due in the pause is listed first, and the person chooses. The settling of visits has to wait in a pause too: the command that pauses must come with that.

A franchise can go live one merchant at a time.

**One line of business at a time.** A studio that comes from another system need not move all on one evening. Three lines (`Business`) change over on their own:

| Line | What belongs to it |
|---|---|
| Workshops | Workshops and courses, with the passes and products that are only for them |
| Private sessions | Private sessions and rentals of a room, with the passes that are only for them |
| Classes | Classes, and what pays for more than one line: other passes, memberships, gift cards and credit |

Until a line has changed over, it *follows*: in a merchant that is live, the rules above treat it as in `shadow`. Nobody books, pays or hears anything of it here, and staff do not change it. Emails to groups of clients, and things from the shelf, hang on no line. They come with the first line, or before all of them. Emails that send themselves are different: they ask who stayed away and whose pass ends, and only both systems together know that. So they, and what they offer, wait until no line follows any more.

- `Lines::state_of` is the one place that says how a line stands. `MerchantRow::live(line)` and `keeps_books(line)` give the two proofs above for one line, so whoever wants a proof has to say for which. `None` stands for what hangs on no line.
- A pass that an import made belongs to the old system until its line moves. It is seen here, and pays for nothing, is not in the books and does not run out here.
- What pays for more than one line cannot be split, because two systems that take visits from one pass would both be wrong. So it all moves with the classes, and until then a workshop here is paid with a card, or with a pass that is only for workshops.
- A booking and the pass that paid for it can move on different days. If the booking moves first, what it took becomes a small pass of its own, which is ours: it is earned here, and a cancel gives it back here. The other pass keeps the visits that the old system says. If the pass moves first, what the booking took stays taken until the old system says that it was cancelled.
- What is archived moves with its line, and the last line takes all that is left with it.
- A merchant without rows in `merchant_lines` changed over at once, or never had another system. Then nothing of this applies.

### Whose day is it

| Question | Clock |
|---|---|
| Session times, attendance, reports by studio | The studio's |
| Billing day, month close, tax rates, pay periods, payouts | The merchant's |
| Is a pass good for this session? | `session.local_on <= expires_on`: compares calendar days, so no clock is needed |
| When does the job mark a pass as expired? | Two days after its last day has ended in every studio zone of the company, since the desk can set right who came for a day after a class. People see it as over at once |

### Schedule

- A series makes sessions 120 days ahead (`made_until_on`), by the studio's own clock. A 09:30 class stays at 09:30 across a clock change. A time that the clock skips or repeats is refused when the series is saved.
- A series that would meet something else in its room, or with its instructor, is refused whole. When the job that plans further ahead meets a clash, it leaves that day out and records `SessionNotMade`.
- A person can move, re-staff or re-size one session. Those fields are marked in `changed_fields`, and later changes to the series leave them alone.
- Changing a series is always "from this day on": the old series ends and a new one starts, so the past keeps its shape. A session whose day is still in the rule keeps its id; one that was cancelled stays cancelled. Sessions with bookings keep their bookings, and clients are told when the time or the day changed. To move Fridays to Thursdays, the change says by how many days (`shift_days`): each session then goes to its day moved by that, and a move that would leave one without a day is refused.
- Rooms and people are taken by rows in `allocations`. Two rows for one resource may not overlap: checked in the same transaction that writes them, using half-open intervals. A person marked as taken by their outside calendar gives a warning, not a refusal.
- Free times for private sessions are worked out from availability minus allocations, by a pure function. They are not stored (section 18).

### Bookings and the waitlist

- Seats taken = booked + attended + holds and offers that have not run out. An expired hold counts as free at once, before the clean-up job runs.
- A hold lasts 10 minutes. It is made only when the person must pay, and one person has at most three at a time.
- When a seat opens, the first in line is booked or offered it, by studio policy. After the cancellation deadline they are always asked first, because they could not give it back for free. An offer lasts `offer_minutes`, but never past the moment booking closes or the last `quiet_minutes` begin. Then nobody is moved, and whoever comes first can book. When the class or the rules move, open offers are shortened to match.
- Whoever joins the line says how they pay (a pass, or at the desk when staff add them), and that still counts when their turn comes.
- A waitlisted person's pass, and whether they are free, is checked again when a place opens for them, never while it is still full. If it no longer works, they are skipped and told why.
- **Changing to another class** is a cancel and a booking in one transaction, by the rules of both. If the new class can't be booked, the old one stays as it was. The first in line gets the place that it leaves, as after any cancel.
  - It is paid in the same way: by the same pass, or by another of theirs if that one is of no use there. Who was to pay at the desk still does. It never turns into a place that has to be paid first.
  - Until the last moment to cancel for free it costs nothing. After that, giving up the old class costs what a late cancel costs, and the page says so first. Staff can let it pass.
  - Clients change within one studio, and never to a class that they have already. A private session is moved, not changed.
- What was cancelled late stays among the bookings, for the client and for staff, with what it cost. It goes once the same class is booked again, or staff let it pass.
- Who cancels late and then books the same class again pays once: the first visit is given back.
- When the studio cancels a class, whoever had cancelled late gets the visit back too.
- A use is earned once (`earned_uses`), when the outcome is final or at a late cancel. Giving it back later undoes that. Sessions from before the studio went live are never earned here.
- Late cancel and no-show: policy says keep the use, charge a fee, or neither. A fee is an ordinary order, so it appears in the books and can be refunded.
  - Who pays a fee gets the visit back. The studio chooses whether everyone pays it, or only who has a pass without a limit; for the others the visit is used up. Who has to pay a deposit pays no fee besides.
  - It is made a day after the session ends (`fees_due`), so the desk can let it pass before. If they come after all, take the place again, or the studio cancels, there is none, and one that was paid goes back.
  - A saved card pays it by itself only if that person said yes to at least this amount when booking (`fee_agreements`), and only on our own pages: a page of a website or an assistant could say yes without them. It is tried once. Otherwise it is a bill.
- **Someone came to a class and never paid.** Where clients may book without a pass and pay when they come, or the desk booked them that way, they get a bill when the visit is settled, a day after the class ends. Until then the desk can take the money, or a pass.
  - A class has no price of its own. What counts is the cheapest single visit (`drop_in`) on sale for it, at the price of the moment of booking, or of the day of the bill if it had none then. Their first visit has the price for new clients. If none is sold for that class, or it costs nothing, there is no bill. So a single visit for 0 that covers only the free classes keeps them free where another one covers every class, also for who had booked before it was on sale. Then the list of the class goes on saying that the visit is to be paid.
  - A pass that they got since and that covers the class pays first, also one that the desk sold them the next morning, which then counts as if it had begun on the day of the class. A gift or a period of a membership that began later does not. The desk can do the same by hand, also once there is a bill. Who joined the course that the class is a part of gets no bill for one day of it.
  - Who did not come gets none: for that there is the fee. Where a studio checks nobody in, whoever booked counts as there.
  - The bill is the same as for a private session (section 18): the payer finds it in their account, the desk among the open bills, staff can let go of it, and it is income of that day. The studio chooses whether it goes out by email, with the two reminders, or not (`unpaid_class`). By email is the standard.
  - A booking that came with an import gets none, because nobody knows whether it was paid in the old system. Once it is changed to another class, that holds for the new one too, and no pass pays for it by itself.
- When the studio cancels a class, every use is returned, and a pass that would run out within 7 days is extended by the policy's days.

### Clients who check themselves in

A tag or a printed code at the front desk opens `/here`, and one press there is a check-in (`OwnCheckInTime`, `booking/arrival.rs`).

- **When:** from 30 minutes before the start until 15 minutes after it, or until the end if that is sooner. Staff have longer: from 12 hours before.
- **What:** a booked place, in person, in that studio. Not a session at the client's home, not one online, nobody on the waitlist, and nobody who was marked as missing: they talk to the desk.
- **Who:** the client, or whoever may book for them.
- **Where:** in a studio that is live and has turned it on. It is off at first (`own_check_in` in the booking rules). A program that saves the rules without naming it leaves it as it is.
- A missing form or an open payment keeps nobody out. The page says so, also when only a deposit is paid and a rest will be due.
- It has the same effects as a check-in by staff, such as the bill for the rest after a deposit. The desk can undo it, and then they can check in again. Once staff checked someone in, a tap changes nothing.

### Courses

A course or workshop is planned with all of its days, and people join it as a whole.

- **Joining is a sale.** A product of the kind `course` names the course. Paying for it gives a pass with one visit for each session that has yet to begin, and books all of them. The price is spread over those sessions, so whoever joins late pays what the sale said for the sessions that are left.
- **All or nothing.** If one session is full, or the client has something else then, nobody joins and nothing is paid. The answer names the day. A session that the client had booked before is not paid twice: if it was still to be paid, the course pays for it.
- **Until when.** Usually until the first session begins. The studio can choose a later moment. Whoever began to pay in time still joins. If that session moves, the last moment moves with it, but a course that has begun does not open again.
- **Single sessions** are only for those who joined, unless the studio lets others book them. Then they take places from the course too. The desk can always make an exception. Whoever has a booking or an offer already keeps it.
- **One more session,** for example instead of one that was cancelled, is possible also after the course ended. It is booked for everyone who joined and costs them nothing. It uses a visit that came back to their pass, or gives them one more. Whoever has something else then is named, so the desk can talk to them.
- **Leaving** is done by the desk. It cancels the sessions that have yet to begin and frees the place, also those they booked by themselves. The visits go back to the pass, and a refund that ends the pass is a step of its own.
- **A cancelled course** cancels its sessions that have yet to begin and takes everyone out. Nothing is paid back by itself: the list of people names each order.
- In a franchise, each owner sells the courses of their own studios.
- The pass lasts for 30 days after the last session, also when that one moves to a later day. Nothing makes it shorter. What is still on it then is income, as with any pass.

Clients can join on the web and pay by card. Nobody holds a place while they pay. If the place is gone when the money comes, or two courses are at the same time by then, the money goes back.

### Passes: which one is used

Among passes that cover the service, the studio and the day, pick by: already paid for this session's course; then a membership's; then the one that runs out soonest; then the fewest uses left; then the oldest. The client can choose another one that is valid. The choice function is pure and has a property test: it never picks a pass that does not cover the session, and never leaves a negative number of uses.

### Passes: what staff can change

- **Give a visit or a pack for nothing.** Its visits are worth $0 in the books. A course place or a membership is sold, not given.
- **Add or take away visits.** The price paid is spread over the new number.
- **Change the last day,** to today or later. A pass that ran out can then be used again. A frozen pass must be unfrozen first.
- **Freeze and unfreeze.** Nothing can be booked with a frozen pass, and it lasts longer by the days that were lost. Days before its first one were not. What was booked before stays.
- **Take it away for good,** once no coming booking has a place with it. Nothing is paid back.

A pass of a membership follows the membership, so none of this works on it. In a franchise, staff change only passes that were sold by the owner of a studio they work for.

A visit becomes income when it is settled, a day after the class. When the pass was sold by another owner, that owner owes the visit's worth to the studio where it took place. A job looks four times a day for passes that ran out, while their seller is not paused. What is left on one, or on a pass without visits, is `breakage_income`. If the pass comes back to life, that entry is reversed.

### Products

```rust
pub enum ProductTerms {
    DropIn     { valid: Validity },
    Pack       { uses: NonZeroU16, valid: Validity },
    Membership { every: BillingInterval, uses: UsesPerPeriod, commitment: Option<Months>,
                 freeze: FreezePolicy, sign_up_fee: Cents, rollover: Option<NonZeroU16> },
    Course     { run: Id<CourseRun> },
    GiftCard   { choices: NonEmpty<Cents>, custom: Option<RangeInclusive<Cents>>, lasts: Lasts },
    Retail     { stock_tracked: Stock },
    Fee        { reason: FeeReason },
    Rental     { per: NonZeroMinutes },
}
pub struct Validity { pub starts: StartsOn /* Purchase | FirstUse */, pub lasts: Lasts /* Days(n) | Months(n) | Forever */ }
pub enum UsesPerPeriod { Unlimited, Count(NonZeroU16) }
pub enum BillingInterval { Weeks(NonZeroU8), Months(NonZeroU8), Years(NonZeroU8) }
```

A price has a first moment, perhaps a last one, and says whom it is for: everyone, new clients, or people with a tag. It is never edited. One without an end holds until the next such price for the same people begins. One with an end stands beside it, for an opening week. A buyer pays the lowest that is for them. Ending a price closes those before it at the moment each was replaced, so any day of the past still has its answer.

A tax rate works the same way: a new version under the same name takes over on its first day, and the products that name the old one follow. So the rate of next year can be entered in December. A rate ends today at the earliest, because what was sold today was taxed with it.

Once someone has a product, its terms and the client level it gives stay, and it can only cover more. Clients see it only while its merchant is live, it is on sale, and it still lets them into something.

### Membership billing

We run the billing calendar ourselves and use the payment provider only to charge. That keeps imported billing dates, freezes and franchise rules exact, and lets another provider be added.

- Periods come from `anchor_day`. The 31st bills on the last day of a short month, and goes back to the 31st after.
- A period is billed at most once, by three locks. The key `(membership_id, period_from_on)` is unique, and the database refuses two periods that overlap. Each period has one order. And one order can have only one payment that might still take money.
- **A new try is a new payment with a new idempotency key, and may start only when the try before is final,** settled by reading from the provider. An `uncertain` try blocks the next one. A declined payment can stay open at Stripe, so a try is `failed` only after it was cancelled there and that was read back.
- **Which card.** A card that pays for a membership in the form is kept, and the page says so. A member can also save one without paying, choose between several, and remove one. Bills go to the card in use, which is the last one they saved unless they chose another. Without a card, a bill waits a week for the desk, or for the member to pay it in the form.
- A charge that the bank declined is tried again after 1, 2, 2 and 2 days (`RetryPolicy`, data). The days count from the last try, so a delay never brings two tries close together. "Card stolen" and similar final answers end the tries at once, and the member has a week from then on. The person is told each time by email, and also when there is a bill and no card. After the last try, or the week, the membership is `past_due` and its passes stand still.
- Another card pays a bill that a card had failed for, at once: a new one, one they choose, or the one that is left when they remove a card. That is also so after the membership came to stand still, but not after it ended. It does not pay what no card was ever charged for, because that person may mean to pay at the desk.
- When the studio's own Stripe account does not work, nothing counts as a try, and no pass stands still for it, for up to 30 days after the bill. After that the bill waits a week like one without a card.
- Sometimes only a person can find out whether a bill was paid: the account was disconnected while a charge was under way, or the money came and had to go back. Then the membership is held for staff, its member cannot pay that bill by card, and nothing is charged until one of them says that billing goes on.
- A card that is saved while the merchant is paused, or while the membership is held, pays what failed as soon as that is over.
- A saved card is not charged while the member has the form for the same bill open.
- The days of a period never change. The paid days that a freeze takes become a period of $0 after it, and the billing day moves to the day after those. A price is earned over the days the member can really use, so a freeze changes nothing that was earned before. The billing job looks for a period before it adds one.
- **A period that is over before it was billed is not charged by itself,** such as after a long pause. A person decides, so nobody finds three months on one card statement.
- An imported membership is never billed for a period that starts before `not_before_on` (section 8).

**Joining.** Someone joins with a sale at the desk or on the web that pays the first period. A fee for signing up is a line of its own, with the same tax. A person has a product once at a time. A price for new clients is for the first period. Each later one costs what everyone, or someone with their tag, paid when the sale was started. One sale can begin several memberships, such as for two children.

**What a period gives.** One pass for its days, worth $0 by itself. The pass of the next period is made ahead, so a member can book a class after the billing day. Visits that move on are added when the period before is over. When the studio cancels a class, the visit goes back to its period, and the period does not get longer. In a franchise, a visit at another owner's studio is worth $0 too, so nothing is owed for it.

**A bill** is an order that waits for its money, with the tax of the billing day. The desk takes the money as for any sale. After 7 days without it the membership is `past_due`: its passes stop, it gives no level, and nothing more is billed. Classes that were booked before stay booked. Once paid, it goes on. If a new period should have begun meanwhile, it begins on the day of the payment, and the days without it come on top of what the member agreed to. If the person was leaving anyway, it ends and they still owe the bill. Only staff let go of a bill. That is dated on the day they decide: the sale, its tax and what was earned of it are taken back then.

**A freeze** begins on a day that is paid for, today or later, and the first day back is known. A member can freeze for as many days in a year as the terms allow, and staff for longer. There is one in each period, none while something is owed, and none over a day with a booking. A pass cannot be used for a day of a planned freeze. The days of a freeze come on top of what the member agreed to. The member keeps their level. It can be called off or cut short. One that ends on the day it began never was.

**Leaving.** A member who leaves stays until the paid days are over, or until the day they agreed to. Staff can end it at the end of the paid days, or today. Leaving ends a freeze, or calls off a planned one. A member who is past due pays first, or asks the studio. The passes made ahead end with it, so a booking that needs one is settled first. Until the last day the member can change their mind.

**When something goes wrong.** Each membership is billed by itself. One that fails is held for a person, and the others go on. While billing is held, the member keeps the level. Someone with a running membership, or with a debt, cannot be archived.

**Income** is written by the day, in one entry for each studio and run of the job, dated the day before. Nothing is earned in a freeze. When a period is paid back and the member stays, it becomes cheaper from its first day. When the membership ends with the refund, the money comes from the days that are left first, and what is then left is income.

**Who does it:** the member, their guardian or who pays, for freezing, leaving and staying. Staff with `passes.adjust` for all of it. Never an agent. What it costs is shown to who pays, and to staff who see the sales of that studio.

### Sales at the desk

- **A sale is worked out first and paid then.** The prices, the discount and the tax hold for half an hour. An order nobody paid by then is given up, and it stops nothing.
- **Cash, a check, or paid elsewhere,** such as with the studio's own card machine. Together the payments are the whole total, to the cent.
- **Each pack is a line of its own,** also when someone buys three. So each pass can be paid back by itself.
- The price is the one for the person who gets the pass. For someone without a name it is the one everybody pays.
- **Someone new has a price for new clients once.** If they buy three, the other two cost what everyone pays. If they paid for something else after the sale was started, it has to be started again. So it does when the client was archived meanwhile.
- A discount can take the whole price away. For a pass that takes the right to give passes, because it is a gift. The desk gives a smaller discount by itself, up to a part of the price of what is sold that the studio sets: 20% to begin with, 0% to 100% in the settings (`DeskPolicy`). More takes the right to give passes. Gift cards are never discounted, so they do not count. The sale says who sold it.
- **A discount code can be used by clients who pay by card and by staff at the desk.** It takes off a part or an amount, and may have a first and a last moment, a limit for all sales and one for each client. It has at least one letter, so the desk never takes one for an amount. Capitals do not matter.
- **Whoever made the code decided what it gives away.** So staff need no right to give passes for it, even when it takes the whole price. It can be used for anything that is sold. A sale that is given up does not count as a use, but one that is paid back does. Of a membership only the first payment is cheaper.
- **When a code leaves nothing to pay, a client alone gets one thing with it, and no membership.** Otherwise one use could empty the shop, or begin a membership without a card for its next period. The desk can still do both.
- Rentals are sold in their own way, because they need more than money. How someone joins a course or a membership is told elsewhere on this page.
- **A refund is for one line or for the tip, and goes with one payment.** It needs a reason and a strong sign-in. If the pass ends with it, no coming booking may have a place with it. What a client is owed goes back in a pause as well.
- **Nobody but an owner or an admin gives money or credit to themselves:** not for what they bought, not for what was bought for them, and not for someone they may book for. The same holds for giving credit and for settling a dispute. Taking credit away from oneself is allowed. This stops the direct way only. Credit for somebody else, and what they do with it, is for the people who read the history and the books.
- **Money that came by card goes back through Stripe, and counts as gone from that moment.** So nobody can pay it back twice while it is on its way. Money that came in another way, or that staff hand back in cash, is only noted.
- **When a refund does not arrive, its money is the studio's again.** The books say so from that day, and the pass or the membership is worth what it was. One that ended stays ended: then the money is income, and the next refund takes from it.
- **Who sold it bears the refund.** Another owner in the franchise keeps what they are owed for visits at their studio. When all the money goes back, the seller's income from classes is lower by those visits, which were given for nothing.
- A visit that is booked and not over yet counts as used. A refund takes its share from income, and the visit is income again when it is settled.

### Credit and gift cards

- **Credit is money that a merchant owes a client, for them to spend there.** It comes from a refund, from a gift card, or from staff who give some. Each change is a row, and their sum never goes below zero. **It never becomes money again,** because staff can give it for nothing: what was paid with credit goes back as credit only. A check, or money noted as paid elsewhere, goes back in the same way or as credit, because nobody here saw it; only an owner or an admin can hand out cash for it. Another owner in the franchise does not take it, because the money is not with them.
- **Credit pays for anything at the desk,** also for a part of it. On the web, the client says so before they buy, and it pays for anything but a membership, which needs a card for its next periods anyway.
- A card is never asked for only a few cents next to credit, because Stripe takes no such payment. Credit pays a little less then.
- **On the web, credit that is not enough is taken when the card has paid the rest.** So nobody loses credit to a payment that never comes. If the credit was spent meanwhile, the card money goes back.
- Staff who may pay money back may give credit and take it back, with a reason and a strong sign-in. What is given for nothing is a cost.
- **A gift card is worth what it costs, and becomes credit once, as a whole.** Its buyer chooses the amount from those on offer. So there is one balance to look after for each client, and no cents left on cards.
- **Its code has 16 letters and digits, and whoever has it can use it.** The buyer can see the code again, and so can the desk if it was sold there. Of one bought on the web, staff never see it. It is stored sealed, with a hash to find it. Trying codes has the same limit as signing in.
- **A gift card that nobody used can be paid back, as a whole.** From that moment its code does nothing. If two payments paid it, each gives back its part. If the money does not arrive, the card is good again.
- After its last day, by the clock of the merchant, it cannot be used or paid back. What was paid for it is then breakage. Some places have laws about how long a gift card must last, so how long is the merchant's choice.

### When a bank takes a payment back

- **What it paid for and is not used stands still.** A pass or a period of a membership pays for no new booking, a gift card cannot be used, and credit that came from it cannot be spent. Staff and the client see why. Nothing is stored about it: it follows from the lines of the balance (the view `stopped_payments`), so when the bank gives the money back, all of it is good again by itself. If a private session was cancelled while the bank had the money for it, that money goes to the client by itself once it is here again, as it would have at the cancel. If a part of that sale was paid back before, or the visit was used for something else, a person decides.
- **What was taken back does not go back a second time.** It lowers what can still be refunded, as money or as credit. So does a refund that someone made in Stripe's own pages. The sale shows it, and a gift card stands still too once all of the payment went back.
- **The lists to take along leave out what stands still,** because whoever reads them takes each line as good. Every table has it. Only a membership goes along with the visits of its period as they are ([section 8](08-import.md#leaving-openmind)).
- **Of credit, only what is still there stands still,** and of a gift card only as much as the bank took. Spending takes the other credit first. When staff take credit away, what stands still goes first, so it can be written off for good, and what comes later is not touched. What was bought with it before stays, and so do bookings that were made, and the membership itself. A person decides about those, and the sale shows how many visits to come it paid for.
- **Staff can settle it,** when the client paid in another way: whoever may pay money back says so with a reason. Then it counts again until the bank takes more. This moves no money, and the history of the client shows it.
- After a restore, a settlement made since the copy is gone. Then things stand still again, which is the safe side, and staff settle it once more.

### Money and the books

Amounts are integers in the currency's minor unit. One order is in one currency, the merchant's.

**An amount stays whole from the database to the screen.** It is `Cents` in Rust, `INTEGER` in a strict table, and a whole number with `format: "cents"` in the API. From that format come the types in TypeScript, where `Cents` is a type of its own: JavaScript has only one kind of number, so `domain/cents.ts` is the one place that adds, subtracts and multiplies amounts, and throws when the answer is not whole. What someone types, and what is shown, is read and written digit by digit (`domain/exact.ts`). Rates are whole too, `Bps` or millionths. Where a share of an amount has to be rounded, `Cents::share`, `Cents::portion` and `TaxRate` do it, half up; `Cents::allocate` divides without losing a cent. The one share taken inside a query, of what a code or a link brought in, rounds the same way. The gates in section 11 refuse most other ways, not every one: a type can still be hidden from them on purpose. Statistics, such as an average in a report on a test, are no amounts and may have parts. What a website reports to a test (`TrackFlagEvent`) can be cents or milliseconds, so it stays a plain number.

**Only currencies with hundredths.** Emails, exports and imports count 100 cents to one whole, so the set-up refuses the currencies that don't, such as the yen.

Every money event writes a balanced entry through one function per event, in `core::books`:

| Event | Debit | Credit |
|---|---|---|
| Sale of a pack, $120 with $0 tax | receivable 120 | deferred_revenue 120 |
| Its payment by card | provider_clearing 120 | receivable 120 |
| A use of that 10-pack | deferred_revenue 12 | revenue_classes 12 |
| The pack runs out with 2 uses left | deferred_revenue 24 | breakage_income 24 |
| Processing fee | processing_fees | provider_clearing |
| Openmind Cloud's share of a card sale (a second line pair in the same fee entry) | platform_fees | provider_clearing |
| That share returned (source: the refund or dispute) | provider_clearing | platform_fees |
| Payout leaves the provider (one that failed is booked back) | bank | provider_clearing |
| A client's bank takes a payment back (a dispute that is won is booked back) | dispute_loss | provider_clearing |
| Refund made at the provider itself | other_expense | provider_clearing |
| Cash counted, and some is missing | other_expense | cash_on_hand |
| Cash taken to the bank | bank | cash_on_hand |
| Gift card sold | receivable | gift_card_liability |
| Gift card turned into credit | gift_card_liability | client_credit |
| Gift card that ran out | gift_card_liability | breakage_income |
| Paid with credit | client_credit | receivable |
| Credit given for nothing | other_expense | client_credit |
| Membership month | receivable | deferred_revenue, then revenue_memberships for each day passed |
| Refund | tax_payable in proportion; deferred_revenue and revenue by the rule below | provider_clearing, or how it is paid back |
| Pay statement released, on the last day of its period | instructor_cost | instructor_payable |
| Pay statement paid | instructor_payable | cash_on_hand, or bank |
| A bill that a person wrote down, such as rent | other_expense | bank, or cash_on_hand |
| Sales tax sent to the state, or tips given to the team | tax_payable, or tips_payable | bank, or cash_on_hand |

- **A sale and its payments are separate entries that meet in `receivable`.** So an order paid with credit and a card, a deposit, or an invoice paid weeks later all follow the same two rules. Goods that are handed over at once, such as a mat, are income with the sale.
- **What a use is worth:** an equal share of what is left on the pass. So the last use takes the last cent, also when a refund lowered the value halfway. Visits of a membership are worth nothing by themselves, because its days are.
- **A refund of a partly used pass:** when the client keeps the pass, it is a lower price for all of it, so the used and the unused part shrink in proportion. When the pass ends, the unused part is paid back first; what is left of it stays on the pass that ended, and is breakage. A later refund takes from that first.
- **Tax rates are in millionths,** because some are finer than a hundredth of a percent. Tax is worked out for each line and rounded half up. A gift card has no tax and no discount: what it buys is taxed.
- **Splitting without losing a cent:** `allocate(total, weights)` gives each part its floor and hands the remainder out from the largest fraction down. Property test: the parts always sum to the total.
- Breakage is recognised on expiry. Whether that is right for a company is an accountant's question, so it becomes a setting per merchant (not built yet). A membership has none, because its price is earned by the day.
- When an amount is corrected, the right entry stands on the day of the wrong one, or on today when that month is closed.
- A wrong entry is reversed, then posted again with the next `revision`.
- A closed month (`book_closings`) takes no new entries. A late correction is dated today and points to the original.
- A nightly job (`CheckBooks`, at three by the company's clock, one merchant at a time) counts the books a second time, from what they should follow from. Both sides of each entry are equal; `receivable` is the sum of the open bills; `deferred_revenue` is the value left on passes, visits that are not final yet, and what is not earned yet of billing periods; `gift_card_liability` is the cards nobody used, less what was paid back of them; `client_credit` is the sum of the clients' credit; `instructor_payable` is the pay statements that are released and not paid. `provider_clearing` is compared with the provider each time its balance is read (the account may have other sales, from the old website for example). What differs is kept in `book_checks` and shown on top of the books, until there is a card for it on the task board. It is never put right by itself. The same count runs after every test of the app.
- **Franchise passes:** when a pass sold by one merchant is used at another's studio, the use posts to `due_between_studios` on both sides. The report shows who owes whom. Openmind does not move that money.

These are management accounts, not a tax filing.

### The report of a month

- **What the books cannot know is written down by a person:** a bill has a day, what it was for (rent, supplies and so on), who got the money, and whether it came from the bank or the drawer of a studio. It is never edited, only taken back. It cannot be older than the books here. Sales tax that is sent on and tips that are handed on are no cost, because they were never income.
- **The report** puts a month beside the one before and the same one a year before, line by line. `other_expense` is split by what the bills were for. What is left of it came about by itself, such as cash that was missing.
- **The split follows the journal,** not the days on the bills. So a closed month keeps its numbers, and a bill that is written down or taken back too late shows in the month in which it counts.
- **Before closing** it lists what to look at: pay that was not released, cash that nobody counted since the month began, a bill that came in both months before and is missing now, Stripe that was not read to the end of the month, and a second count that did not match. None of it is in the way.
- **The accountant** gets two files: the sums of each account, as one entry for the month, and every line of every entry. They have no names of clients. An accountant still has to look at them ([milestone 7](12-build-plan.md)).

### Pay for people who work here

Built (`core::pay`, `app::pay`).

```rust
pub enum PayTerms {
    PerSession    { base: Cents, bonus: Option<Bonus>, who: WhoCounts },
    PerPerson     { each: Cents, least: Cents, most: Option<Cents>, who: WhoCounts },
    PerTaughtHour { rate: Cents, who: WhoCounts },
    Share         { share: Bps, fees: Bps, costs: Cents, member_visit: Cents, least: Cents },
    Hourly        { rate: Cents },
    Salary        { yearly: Cents },
    NotPaidHere,
}
```

- **Terms are agreed with a person in a studio, from a day on.** One set for teaching, one for a single service, one for approved hours, and one for all the rest (`Salary` or `NotPaidHere`). They are never edited: the next ones begin on a day, also one in the past. A salary covers each class and hour without terms of its own, so a manager on a salary who also teaches can be paid for classes or not, as agreed.
- **A statement is for one person, studio and pay period.** The pay period is a setting of the studio ([section 20](20-board-and-time.md)). Until it is released it is worked out each time it is read, and nothing of it is stored.
- **Each line is about one thing**: a session, the hours of a week, a week of salary, or an extra that someone added with a reason. It holds what the thing is worth now, less what earlier statements paid for it. So nothing is paid twice, and what changes after a release comes on the next statement by itself, for half a year.
- **What is missing is a named gap** (`PayGap`), never a guess: no terms, a week that is not approved, a class that is not final, a period that is not over. A statement with a gap cannot be released. What is missing for days that were released already is named too, but holds nothing up.
- **A balance of nothing or less pays nothing** and goes on to the next statement.
- **A person releases.** They send the totals they saw, and if one of them has changed since, nothing is released. A statement can be held back with a reason. A released one never changes. Whoever got nothing for a pay period is named in the later ones, and so is a statement that nobody paid, also when the pay period changes. Then it is marked as paid, by bank, cash, check or payroll, and that can be taken back.
- **A session's money** is what its visits took from passes, without tax, and what was paid after a deposit, and never what was sold that day. A refund does not change it: if it should cost the instructor something, that is an extra. A visit with a membership has no price of its own, so `Share` says what it counts as. Only who leads the session is paid for it. Who did not come, or cancelled too late, counts where the terms say so.
- **A salary** is spread over the days of the year, 364 of them, so each week is the 52nd part.
- **Nobody changes their own pay**, except owners and admins. That also goes for marking it as paid. Managers and bookkeepers see the pay of their studios. Everyone else sees only their own released statements. A program can read pay with the right for money, and can change nothing.

Amounts are before taxes. Openmind files nothing, withholds nothing, and does not work out overtime. The payroll service does, from files with the totals and the lines.

### Segments and tags

```rust
pub enum SegmentRule {
    All(NonEmpty<SegmentRule>), Any(NonEmpty<SegmentRule>), Not(Box<SegmentRule>),
    HasTag(Id<Tag>), HomeStudio(Id<Studio>), Visits { count: Compare<u32>, within: Days },
    LastVisit(Compare<Days>), HasPass(PassQuestion), PassEndsWithin(Days), Booked(ServiceQuestion),
    Spent { total: Compare<Cents>, within: Days }, Joined(Compare<Days>),
}
```

One rule type serves tags kept by a rule, campaign audiences and report filters. It is turned into SQL by one function, and a test runs the SQL and a plain Rust version on the same random data and compares.

### Automatic messages

`due_messages(facts, policy, now) -> Vec<MessagePlan>` decides booking confirmations, reminders, waitlist offers, welcome, pack running out, "we miss you", failed payment and class changes. Each plan has a `dedupe_key` such as `pack_ending:<entitlement>:7d`. Right before sending, the runner asks the same rule again, so a reminder for a class that was cancelled a minute ago is skipped with the reason `no_longer_true`.

Built so far (`core::telling`, `app::telling`), for bookings only:

- Whatever changes a booking notes the news in `booking_news`, in the same transaction. A minute later one email tells a person all of it, so a course is one email, and so is a series that is cancelled. What is no longer true by then is left out. So is a change that the reader cannot see, such as of an instructor whom clients are not shown. In the last minutes before a session its news goes out at once.
- **Clients** hear that they are booked, got a place from the waitlist or are offered one, that the time, room or instructor changed, and that it was cancelled, by whomever. The email has the place with a map, until when they can cancel for free, and a calendar file. Joining the waitlist is no news, and neither are the weeks that a standing time adds by itself.
- **Instructors** hear of the private sessions that others book, move or cancel in their calendar, and of requests that they can answer, if they still work there. A request that is changed over and over is one email an hour. Clients hear of the answer.
- For someone without an address, such as a child, whoever may book for them gets the email.
- **Reminders** come 24 hours before. A studio can choose another time or none (`remind_hours`), and so can each person (`set_my_reminders`). An hourly job plans those that are near. Whoever booked, or was told of something new about the visit, less than three hours before that time gets none.
- Only a live merchant writes to anyone, so what was booked before the studio went live is not confirmed, but it is reminded of. A paused one tells nothing, and what was missed for a day is not told later.
- No email holds the address of a client, what they answered in a form, what they wrote with a request, or the reason that staff noted for a cancelled session.
- Not yet: links to one's own account (they come with the screens), and telling a client on which day a standing time could not be booked.

### Emails to groups of clients

Built so far (`core::consent`, `core::campaign`, `app::consents`, `app::marketing::campaigns` and `sending`):

- **Consent** is one answer per person: yes, no, or not known, which means no. A client chooses it in the account. Staff can note a yes that a client gave them, with the evidence `staff`. If the client said no themselves, only they can say yes again. A program can do neither. `Agreed` is a type that only a yes can make, and a marketing email cannot be built without one, so no other route can send it.
- **The way out** is a link at the end of each email, and a header with which an email program stops them with one request (RFC 8058). Neither needs a sign-in, and neither gets too old. It counts for everyone whose emails go to that address. A person who opens the header's link gets a page that asks first, because some programs open every link.
- **The group** is the clients of one studio, or of all studios of the same legal entity, who fit all that was said (`Audience`):
  - one of these tags, or none of those;
  - came within so many days, at least or at most so many times, for the first time lately, or has not come for so many days and has nothing booked. The first two can count visits to some classes only, and then "at most 0" is for who did not come to those; the other two look at every class, at the studios that are asked for;
  - has a membership, a pass, or neither; the last pass ends soon; few visits are left. The last two leave out who has a membership, or another pass that lasts, so nobody is told to buy what they have. Neither fits a pass whose end nobody can know yet: one that is frozen, or that begins with its first visit and was not used. Who has "neither" does not pay for a membership of someone else, does not wait for one to begin, and has no child who can come. A place in a course is no pass.

  Visits from before the studio moved here (`past_visits`) count too, or a client of many years would look new. They count for no class, because only a name is known.

  A pass is matched on whoever holds it. So an email about a child's pass does not reach the parent yet. If a tag in "none of those" is removed, nobody fits, because nobody can tell who had it. An email keeps the tags and classes it asked for when they are removed, until someone takes them out.

  Waiting for a place that never came is no visit. Someone who never booked fits only where the entity is the whole company, or has their home studio. It is read when the email goes out, not when it was written. One address gets one email, to the person who was added first. If they take their yes back before their turn, nobody at that address gets it. Whoever approves on the screen reads the group in words; a proposal to send names the email only. Whoever may write these emails can learn what one person holds, by asking for a group so small that it has one person in it; no name is shown. A test compares the SQL with a plain rule on people made up at random. The full `SegmentRule`, with "any of" and "not", comes when tags are kept by a rule.
- **A marketer writes, someone who may approve sends.** New words or another group end the approval. An email to the whole company needs the right for the whole company.
- **It goes out in batches of ten**, one after the other in a lane of its own, so a code to sign in with waits for one batch at most, some seconds, and not for the whole list. Cancelling takes whoever still waits out of the line. An email that has no text in the language of the reader or of the company goes out in the first one it has. Right before each one the consent is read again. If an answer is lost, the same email is handed over again with the same key while the email service knows it (23 hours). Amazon SES knows no keys, so there it counts as failed ([05](05-integrations.md)). When three in a row are refused, the fault is hardly theirs, so the rest waits. After a day the rest is given up, and the screen says how many.
- Each ends with the studio's name, its postal address, why the reader gets it, and the link. A studio without an address, or one that is not live, cannot send.
- **What comes back.** Resend tells us at `/hooks/resend`, signed with `RESEND_NEWS_KEY`, and Amazon SES at an address with `SES_NEWS_KEY` in it (`app::marketing::returned`). An address that can't be reached for good is noted in `returned_mail`, and no news or offers go out to it. The yes of its people stays. It ends when another address becomes their main one, or when a code to sign in with, sent to this one, is typed in, here or on a website of the studio. Both keep a list of their own that we do not change: someone takes the address off there too, or the next email brings the note back. A full mailbox is not noted. Whoever calls an email spam has said no themselves, and so has everyone whose emails go to that address. News that comes late or twice does not undo what someone did since. They tell of everything that the account there sent, also of a newsletter from elsewhere, and a complaint counts the same. Staff and the person read that nothing arrives. Emails about bookings and codes still go out, because they take another way.
- **Pictures**: up to five, the same in every language. The first stands above the words, the others below (`core::mail_page`, `app::marketing::email_pictures`). Such an email goes out as a page of HTML beside the same words; one without pictures stays words alone. A picture must be a JPEG or PNG of at most 1 MB, or have a small copy, which is then the one shown. Before someone approves the email, each needs its description, and somebody must have said whether its people agreed. After that a person may still improve the description, but not empty it, and an assistant may not touch it.
  - The address of a picture carries a mark of the instance and is the same for every reader, so nobody can tell who opened an email. We count no openings.
  - It is asked again when the email goes out and each time a picture is loaded: one whose people changed their mind is left out, and in emails that are out already it disappears once the copies nearby are an hour old. An email program may keep its own copy for longer. A picture that a draft, a planned email or one that sends itself still needs can't be removed.
  - Many readers load pictures from the few addresses of one email service, so a picture whose mark is ours does not count against the limit of a network. That one is gone is kept nearby for five minutes.
- **A test to oneself** (`app::marketing::test_emails`): whoever may write an email can have it sent to their own main address, as it was last saved, in a language of their choice. There is no field for another address. It says in its subject and above its words that it is a test. The same code writes the test and the real email (`writing`), and it takes the same way out, so it shows that the email service works too. It needs neither a studio that is live nor a yes to news, changes nothing about the email, and is given up after ten minutes. Its link to stop these emails is that of the reader and works, and it says so. One waits at a time for each person. No program can ask for one.
- Not yet: how many of an email came back, quiet hours and a limit for each person (the emails that send themselves have both), and text messages.

### Emails that send themselves

Built so far (`core::auto_email`, `app::marketing::auto_emails`, `auto_sending` and `letters`), as `due_messages` describes above, for seven occasions: after a first visit, a pass that ends (twice), someone has stayed away, a free class after a long time, bring a friend, and write a review.

- **A studio sets each one**: its words in each language, its number (days, or visits in 60 days), and for a review the link. Usual words are there in English and Spanish. All are off at first. Whoever may approve turns one on, and sees its words and about how many clients it would have been for in the last 30 days. So a person does it on the screen, and a program can only write. A change turns it off again, also one by a program: words that nobody has seen never go out.
- **Who gets which.** Staying away, a free class, a friend and a review want something of the reader, so they need a yes to news. The first visit and the passes tell of what someone has or did, and go to whoever has not said no. All have the link to stop, and that no counts for all of them. A no also counts for whoever shares the address and has said nothing.
- **Once.** After a first visit and after staying away: once ever. A pass: once for each of its two reminders. A free class, a friend and a review: once a year. Nobody gets two of these within three days, and the most pressing goes first.
- **In time only.** Each stays due for a few days (`stays_due`), so turning one on does not write to everyone of the last ten years. Visits from before the merchant went live are no reason, and whoever the import brought over is thanked for no first visit. A first visit is sure once someone was checked in, or a day after the class, when nobody marks them as missing any more. A pass that lasts less than twice the notice gives none, and neither does one whose end nobody can know yet, or a second pass that lasts longer.
- **When.** A job looks at eight in the morning, and what is due goes out between nine and seven at the studio. One that did not get through, or whose turn did not come by then, waits for the next morning. Right before each one the same rule is asked again. What is not true any more is taken out as if it had never been planned, so it can come true again.
- **Which studio writes**: the one where the client was last. Visits count at all studios of the company, so nobody is missed who comes to another one. A closed studio writes nothing.
- **Not asked back.** At the end of the email to someone who stayed away is a link that ends only those (`message_wishes`), without a reason. It asks once more, and the account gives them back.
- They take the way of marketing emails, also those that need no yes, so that a complaint about one never holds up a code to sign in with.
- A child's pass or visit tells nobody yet, unless the child has an address.
- A test compares the SQL with a plain rule on people made up at random.
- Pictures and a test to oneself work as for emails to groups. A test shows three visits left where the words name them, and its page for answers and offers opens nothing, because it belongs to no client.
- **The page behind an email** (`/hello/<token>`) opens without signing in. The token names the email and carries a mark of the instance, so nobody can make one up, and it holds no answer. Whoever has the link can answer, choose the language and take what is offered in the name of the client, but what is taken always goes to the client. The page shows no name, and nothing happens until someone presses, because programs that check emails open every link.
- **Answers to tap**, after a first visit and after staying away: up to eight that the studio writes, the same number in each language, with room for a few words. They are kept in the words of the company's own language, so that they can be counted. They can be given and changed for 90 days, as long as the studio still asks: the page shows the answers as they are now. The studio sees how often each was given, and on the page of a client what that client said. An assistant can't read what someone wrote. The usual ones ask nothing about health or a stage of life.
- **A free class** is a visit or a pack that the studio picks, also one that is not on sale. It covers what that product covers, so what is left out there is not free. The client gets it as a courtesy pass when they take it, not before.
- **More time on a pass**: so many days, taken with one tap, once for each pass, whichever of the two emails it was. Not for a pass of a membership, one that is frozen or one that is over.
- **A promise holds.** What an email offers is kept with it (`auto_email_promises`), so a later change of the settings takes nothing back. A free class can be taken for 30 days, more time as long as the pass is good. A product that is promised can't change what it is, like one that was sold. Only putting it away ends the promise. More time that was taken from the first email is not offered in the second. Whoever turns on an email that gives something away must be allowed to give passes by hand.
- **Another language**: the first line of an email says where to change it, in English or Spanish if the company speaks it and the email is written in it. The page offers all languages of the company. The choice counts for all emails to them.

### Digital sales on phones

`sale_route(digital, platform, storefront) -> SaleRoute`, where the route is `CardInApp`, `ExternalLink` or `NotOffered`. In-person classes use the card form. Anything digital is `NotOffered` in the iPhone app until the store rules in section 13 are confirmed on Apple's own page. The answer comes from the server as data, so a rule change needs no app release.
