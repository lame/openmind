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

## The path of a record

```
 SourceReader ──► OutsideRecord ──► translate ──► ImportRecord ──► import_rows
 (API or file)     as it was sent     per source     one shape       verdict for each
                                                                         │
      report ◄── reconcile ◄── apply (small steps) ◄── a person says yes ◄┘
```

```rust
/// The one shape. Everything after this point knows nothing about Mindbody or Arketa.
pub enum ImportRecord {
    Location(..), Room(..), Staff(..), Service(..), Product(..),          // set-up
    Person(PersonIn), Guardian(..), Tag(..), Note(..), SignedForm(..), Consent(..),
    PassBalance(PassIn), MembershipState(MembershipIn), Credit(..), GiftCardBalance(..),
    Series(..), Session(..), FutureBooking(..), WaitlistEntry(..),
    Appointment(..), StaffHours(..),       // private sessions, section 18
    PastVisit(..), PastSale(..), SavedCard(CardLink),
}
pub struct PassIn {
    pub outside_id: OutsideId, pub person: OutsideId, pub product: OutsideId,
    pub uses_left: UsesLeft, pub bought_on: Option<Date>, pub expires_on: Option<Date>,
    pub value_left: ValueLeft,           // Known(Cents) | FromPrice(Cents) | Unknown
}
pub struct MembershipIn {
    pub outside_id: OutsideId, pub person: OutsideId, pub payer: Option<OutsideId>, pub product: OutsideId,
    pub price: Cents, pub interval: BillingInterval, pub next_bill_on: Option<Date>,
    pub paid_through_on: Option<Date>, pub committed_until_on: Option<Date>,
    pub state: OutsideMembershipState,   // Active | Frozen { until } | Cancelling { on } | PastDue { owed }
    pub uses_left_this_period: UsesLeft,
}
/// A value we could not read is a named problem on that row, never a guess and never a blank.
pub enum RowProblem { Missing(Field), Unreadable(Field), UnknownReference(Field), Conflict(ConflictKind), NotSupported(Field) }
```

`import_rows` holds the translated record. The raw answer or file stays in the private bucket and is deleted 60 days after cut-over.

## Two kinds of data

**What is true now** becomes real Openmind rows: people, passes with uses left, memberships with their next billing day, credit, gift cards, future classes and bookings. Money owed to clients enters the books as one opening entry for each pass or balance (`opening_balance`: debit opening_equity, credit deferred_revenue or another liability).

**What happened before** becomes `past_visits` and `past_sales`. Staff see it on the client's page, and reports can include it, clearly marked. It never enters the journal. Rebuilding years of old accounts from exports would give books that look exact and are not.

First-visit, last-visit and visit counts look at both, so "new client" offers are not given to people with ten years of history.

## Matching

- `outside_refs` is the first test: a record seen before is updated, never doubled.
- A new person is linked to an existing one only on a verified same email **and** a matching name. Same email with another name is usually a family, so it becomes a second person who shares the address. The first by most recent visit gets the sign-in; staff can change it.
- Same name and phone or birth date, with another email, is shown as "maybe the same" and never joined automatically.
- Old staff names map to people, old pricing options to products, and old class types to services in `import_mappings`. We suggest matches by name. A person confirms each one that affects money or passes.
- A Mindbody pricing option with no match can be turned into a product that is not on sale, so an old pass keeps working exactly as sold.

## The four runs

| Run | What it does | What it must never do |
|---|---|---|
| **1. Rehearsal** | Reads everything, translates, matches, and gives the report. Writes only import tables | Touch real rows |
| **2. Apply** | Writes real rows in small steps. The merchant becomes `shadow` | Charge, message, expire, mark no-shows or post to the books. `shadow` makes each of these impossible (section 2, *Live or not live*) |
| **3. Catch up** | Reads what changed since. As often as wanted, daily if they like. In `shadow` the old system is right: outcomes, balances and new bookings replace ours | Overwrite set-up that staff changed in Openmind; such rows become questions |
| **4. Cut over** | A last catch-up, then the checklist. Then, in one transaction: the merchant becomes `live`, and the opening entries are posted | Start while a check is red |

**Nobody gets a message by accident.** Before the switch, `shadow` blocks it. After the switch, `due_messages` looks only at things that happened after `live_from_at`: an imported booking gets its reminder, but no confirmation, welcome or "we miss you" is sent for the past. The studio sends the "we have moved" message itself.

**Imported bookings know what paid for them.** For each pass, the new entitlement gets `uses_granted` = uses left plus the future bookings it already paid for, and one use row for each of those bookings. So a later cancel gives the use back to the right pass. Whether the old system had already taken those uses off is a fact of each source, `FutureUses::AlreadyTaken` or `NotYet`, set by the reader and proven on real samples **[check]**. If the source does not say which pass paid, our own choice rule picks one, the use row is marked `assumed`, and the report lists it.

**The books open at the switch,** not at Apply. So catch-up can change balances freely without correcting entries. Before the switch there are none.

**Nobody is charged twice.** At cut-over:

1. The studio turns off autopay in the old system and confirms it here, with the date. We cannot see or do this for them, so the screen says exactly where to click.
2. We read memberships once more. Any whose next billing day has already passed, or changed since the last run, is listed for a person to decide.
3. The first Openmind period starts at the old `next_bill_on`. `not_before_on` is set to that day or the cut-over day, whichever is later.
4. On the first billing morning, the owner gets the list with totals and must approve it. After that it runs by itself.

**Cards**

| Way | When |
|---|---|
| The old processor sends the cards to the studio's own Stripe account, under Stripe's import process. Stripe gives a file that maps old ids to new ones, which `SavedCard` reads | Mindbody, and any other processor |
| The customers already are in a Stripe account the studio controls: connect that account and link by customer id | Possibly Arketa **[check]** |
| Each client gets a personal link to add a card | Always possible, and the fallback |

Card transfers take the other companies' time (Stripe says up to 10 business days after it gets good data), so the checklist starts them first. Card numbers never pass through Openmind.

**Consent.** A clear yes in the old system is copied with the evidence `import`. Missing or unclear becomes `unknown`, which means no marketing. A no stays a no.

**Signed waivers** come as "signed on this date", with the document when there is one. Without either, the client signs again at the next booking.

## The report

It compares both sides and must balance before the switch:

- people read, created, linked, skipped, with a problem
- active memberships, and the sum of the next bills
- passes, uses left and value left, by product
- credit and gift card totals, to the cent
- future bookings by class, and each full class compared by name
- every problem row, with the reason and a link to fix it

A difference must be zero or signed off by name with a note. The report is kept.

## Going back

Until cut-over, `Undo` removes what a run made and puts the merchant back to `setup`. Nothing in the books or outside has to be undone, because nothing happened there. After cut-over there is no automatic undo: real bookings and payments exist. The old system should stay open for 30 days, read only, and the full Mindbody export should be asked for before its access ends. The checklist has both.

## Size and pace

An `ImportStep` job reads one page or applies up to 200 rows, then yields, so a live studio stays quick. The run shows an estimate of calls and cost before it starts, and has a hard cap (`calls_cap`). Large files are read from R2 in ranges. An import is tested with 100,000 made-up people and 2 million visits.

## Leaving Openmind

`Export` gives everything as documented CSV files plus the media, at any time, for free, in both hosting modes. The reader named `openmind` can take it back in. It is also how a company moves between self-hosted and managed. A platform people can leave is easier to choose.
