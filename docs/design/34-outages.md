# 34. When Stripe, emails or texts are down

What people see and can still do while one of the services that we do not run gives no answer. An outage of Cloudflare itself is not
planned for, because then there is nothing of ours to show anything.

## What works and what waits

| Down | What still works | What waits, and then finishes by itself |
|---|---|---|
| **Stripe** | The schedule, booking with a pass or credit, check-in, and sales for cash, a check, credit or a pass. Signing in | A checkout that has begun (its card form opens when Stripe is back), refunds to a card, the charge of a membership, saving and removing a card |
| **Emails** | All of the above with cards. Signing in with a password, a passkey or another account. Texts | Codes, as long as they are valid. Confirmations, receipts and reminders, as long as they still help |
| **Texts** | Everything. Each text stands beside an email with the same news | Texts that still help |

Money is never taken twice, and no one loses a membership over an outage: a charge that got no answer uses up none of the tries
(section [5](05-integrations.md)). At a card reader and in the payment box nobody waits much longer than three minutes. Then it
says that nothing was taken.

Three things do get lost or stay slow:

- A code to sign in with stops being valid after ten minutes, so after a longer outage the person asks for a new one. The screen says so.
- News that comes too late to help is dropped, such as the reminder of a class that is over.
- When Stripe took a **refund** and failed with an answer of its own (a 500), it gives that answer again for a day. We do not send the
  refund under a new key at once, because it could go out twice. It is looked up after two hours and sent again when Stripe has forgotten the first.

## One service does not hold up the others

All that goes outside is a row in `effects` (section [4](04-interfaces.md)). `Lanes` (`crates/ports/src/effects.rs`) says which kind of
service a row needs: emails, marketing, texts, cards, connected apps, or the rest. `effects::run_due` runs each kind beside the others,
and looks for new work every second while one of them is slow. So a code that someone asks for while Stripe hangs goes out
within seconds. Codes go before other emails.

The platform opens six connections at once. So each kind has a limit of its own, and two kinds that hang leave room for at least one more. An email
that gets no answer is given up after 15 seconds and tried again.

## Noticing it

`crates/app/src/outages.rs` keeps one row for each kind in `service_troubles`, only while it gives no good answer:

- **A fault** is no answer, an answer of the provider's own trouble, or "too many requests". A clear no is none: it can be our own, such as a
  key that was withdrawn, which has its own message. Nor is what can be about one request alone, such as an email that the server of its
  reader refused.
- **From the second in a row on,** people are told, and the service rests: ten seconds, then twice as long, up to a minute. What waits is
  tried at least once a minute, a few at a time, and what was never tried goes first, so one that can never go out holds up nobody.
  The first questions about a payment go before later ones.
- **The first good answer** deletes the row, and all that waited goes at once.
- **An email that went out** also lets those go that had found no sender ready, if they still help.
- **Without a try for 15 minutes** it is no longer said, because then nobody knows.

Marketing is noticed in the same way, but it is not shown, and its own waits stay, because a lost answer there can cost someone the email.

A company with several Stripe accounts has one row for cards, because Stripe is one service. In a quiet studio a single email that always
fails without a reason can look like an outage, until the next one goes out.

Stripe keeps its first answer to a request, also a failure, and marks it with `idempotent-replayed`. Such an old failure says nothing
about Stripe now. A payment in a form, and the customer it needs, are then made under a new key. That is safe, because nobody can fill in a form that we
never heard of. Where money can move without a person, with a saved card or at a reader, no second payment is made.

## What people read

`GET /api/v1/outages` says which of `cards`, `emails` and `texts` are down, and since when. Anyone may ask, also a website of the studio. It names no
one, and it says nothing that a visitor could not find out by trying.

| Who | Where | What |
|---|---|---|
| Staff | On top of every page. It comes and goes by itself, through the live updates | Each that is down, since when, what they can take instead, and not to start a payment or refund again |
| Client | Where they wait for a code | That it is late, comes by itself, until when it helps, and the other ways to sign in |
| Client | On the payment page, before the card form is there | That nothing was taken, and that the form opens by itself |
| Client | On the prices, and where a card is saved, once it was noticed elsewhere | That cards do not work now, and what does |

Anywhere else a client is told nothing, because nothing there stands still.

## What was tried

Tests take each service down and bring it back: `crates/app/src/tests/cards/outages.rs`, `crates/app/src/tests/texts.rs`, `web/src/app/outages.test.tsx`.
Not tried: a real outage, and how Cloudflare shares its connections while several services hang.
