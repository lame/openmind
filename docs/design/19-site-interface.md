# 19. The interface for websites: requirements and contract

How a studio's website works is decided by whoever builds it, and that is now mostly a person with an agent. Mindbody and Arketa offer finished widgets with settings. We offer an interface that an agent can read, build on, try out and check by itself, and that keeps a studio safe even when the website is not. [Section 16](16-sites.md) says what a site is and what may happen on it. This section says exactly what we promise, in a form to build and test against.

What is not built yet is marked *new*. All of it belongs to M6 unless it says otherwise.

## Requirements

| | Requirement | Proved by |
|---|---|---|
| **R1** | A visitor can choose, sign in, book and pay without leaving the studio's site | A browser test of each example (R9) from the first page to the pass in the account |
| **R2** | One way to buy, the same for everything that is sold | The table "Everything that can be bought": one test for each row |
| **R3** | The site owns every pixel but the payment box. We supply no widgets | The guide has no element of ours to load. The box takes the site's colours, type and corners |
| **R4** | Works on a static site, and on a builder that takes code, without a server and without a secret | The same flow from a plain file on a static host, and from a real Wix site |
| **R5** | Works where cookies across sites are blocked | The flow in the engines of Safari, Chrome and Firefox with all such cookies blocked, from an unrelated address |
| **R6** | Every purchase belongs to a person, and is right even if the tab closes, the sign-in ends or an answer is lost | Crash tests at each step below; the books agree with the provider |
| **R7** | A bad script on the site gets a client's everyday actions on that site and nothing more | The bad script of the tests tries each item of section 16's list |
| **R8** | An agent that knows only the instance's address can build a working site, and knows when it is done | The trial at the end of this section |
| **R9** | Examples are real code, run on every change | They are tests of this repository |
| **R10** | A site that works today works after every update of the instance | `openapi.json` and the box's messages are compared with the last release; the examples of the last release are run against the new one |
| **R11** | A site that takes no code can still sell | The hosted page, reached by a link to each thing (section 16) |
| **R12** | A mistake of the site is told to its builder in words that say what to do | Each such mistake is made by a test, and `check-site` names it |

## Who holds what

| | Kept where | Opens | Lasts |
|---|---|---|---|
| **Instance session** | A cookie of `book.` that no script can read | Everything the person may do, on the instance's own pages | 30 days without use |
| **Site session** *new* | A token in the tab (`sessionStorage`), sent as `Authorization: Bearer` | The list "What a site may call", for one person, one site, one origin | An hour. Renewed for up to 30 days without use, where the instance is under the site's own domain; in Safari perhaps 7 **[check]**. Otherwise 12 hours, not renewed |
| **Box ticket** *new* | The answer of `start`, and the address of the box after `#` | Paying one order, seeing what is in it, and asking what became of it | Until the order is over, half an hour at most |
| **Stripe's client secret** | Inside the box, and only when a bank wants to check. Whoever holds the ticket could get it too, so it must be harmless | That one check. It can't start or confirm a payment, because only our server can (section 5) | As long as the payment |
| **Server key** | The site's server, if it has one. A key for that alone, made in the settings of the website (`site_keys`) | Alone only the rules of the flags and the flags that no page may ask for ([section 21](21-flags.md)). It is also the client secret for OpenID Connect ([section 16](16-sites.md)). With a visitor's site session, the same as in the browser. The key goes in `Openmind-Site-Key` and the visitor's token in `Authorization`; `start` and `finish` need the key alone. The key names the site. A server is no page, so it says in `Origin` for which of the listed addresses it asks, as a browser would, and that is written in the session. The server passes the visitor's network address in `Openmind-Visitor`, alone and without a port. Then our limits for signing in, starting a checkout and flags count that visitor, and after that the key as a whole: 3,000 calls a minute, 300 of them for signing in and starting a checkout. One that we can't read is refused with `unreadable_request`. The key's holder is trusted to tell the truth. Without a good key that header is ignored. A key that ended, or is for another address, is refused with `site_key_over`. Only what anyone may see (`/public/`) is answered all the same, and there a key counts for nothing: the answers are the same for everyone, so a server keeps them for a while. A page can't send one: a browser asks first, and is told no | Its end date |

Nothing in a static site is a secret.

## Does the sign-in record the purchase?

Yes, and it does so **before** the card is asked for. After that, neither the sign-in nor the page is needed.

| Step | What is written, and for whom | If everything stops here |
|---|---|---|
| 1. The visitor signs in | A site session for this person | Nothing was bought |
| 2. The site starts the checkout | In one transaction: the order **under the person's name**, with today's prices | The order ends by itself after half an hour |
| 3. The box shows Stripe's form | Nothing. The ticket names the order, and the order names the person | The same |
| 4. The visitor presses "Pay" | In one transaction, before Stripe is asked: the payment, and the work to follow it until it is over | We ask Stripe again and find it |
| 5. We read the payment from Stripe | In one transaction: payment, order, pass or booking, books, receipt | It is done, whether the page still looks or not |

So the box needs no cookie and no session, and the site can't claim a payment that did not happen, nor lose one that did. The checkout of today works on the same rules, but makes the payment in step 2. For a site it is made in step 4, for the reason in section 5.

## Signing in

All of them are under `/api/v1/sites/session/`, only from a listed origin. `who` is a `GET`, the others are `POST`.

| Call | Sends | Answers |
|---|---|---|
| `start` | `email`, `language` | `challenge_id`, `minutes`. The same for every address |
| `finish` | `type: "code"` with `challenge_id` and `code`; or, after the hosted page, `type: "grant"` with `grant_code` and `verifier` | See below |
| `renew` | Nothing. The browser adds the renewal cookie | A new token |
| `who` | The token | Name, level, and how many forms wait to be signed. No roles, no address, nothing about second factors |
| `end` | The token | Nothing. Ends the renewal too |

```json
{ "type": "signed_in", "token": "…", "site_session_id": "sis_…", "ends_at": "2027-01-05T15:30:00Z", "renews": true, "new_here": true }
{ "type": "continue", "url": "https://book.example.com/sign-in/for-site" }
```

- `site_session_id` stays the same when a token is renewed. In another tab someone else may have signed in, and the renewal is theirs. So the SDK sends a press again only if it is the same.
- `new_here` means that we have no name yet: ask for it and send `/me/update`.
- `continue` comes for a person with a second factor, only after the right code. The site sends the browser there with a PKCE challenge, a `state` it made up and the address to come back to. In its address: `site_id`, `return_to`, `state`, `code_challenge`, `code_challenge_method=S256`. The page asks for the second factor and for a press of a button, and comes back with `grant_code` and the `state`. The code works once, for two minutes, at the origin of `return_to`; a wrong `verifier` ends it. Whoever wants to use a password, a passkey or Google goes there directly.
- **The token** is signed by us and names the session, the site, the origin and its end. So two tabs can each have one. The session's own row is read at every call, so ending it works at once.
- **The renewal cookie** is `__Host-openmind-site-<site>`, `HttpOnly`, `Secure`, `SameSite=Lax`. With `__Host-` no other address under the studio's domain can plant one, which would sign a visitor in to someone else's account. It counts only at `renew` and `end`, and only when `Origin` is the one the session was made for.
- **The email names the website** where the code was asked for: "Type it only at www.example.com." A code asked for on one site opens nothing on another, nor on our own pages.
- **Each renewal replaces the secret.** The one before works for one more minute, for a second tab: that gives a token and leaves the cookie alone. If an older one comes, the whole session ends. An answer lost on the way can end it too. Then the person signs in again, which is meant so.
- Every call checks that the origin is still listed. Taking it off the list ends its sessions.
- A new password and a first second factor end site sessions too, and a code from the hosted page that was not used yet. Whoever signs in on the same browser ends what the one before left there. *New:* "sign out everywhere". The account page lists them by site.
- No session is given in the address of a page, ever.

**CORS, exactly**

| Calls | From which page | Answer |
|---|---|---|
| `P` that only read, and `/public/…` | Any | `Access-Control-Allow-Origin: *`, no cookies |
| `finish`, `renew`, `end` | Listed | That origin, with `Access-Control-Allow-Credentials: true`, since they set, read or clear the renewal cookie. The page has to send `credentials: 'include'` |
| Everything else a site may call | Listed | That origin, without credentials |
| All other actions | None | No CORS header |

Each has `Vary: Origin`, and the question before (`OPTIONS`) follows the same table. CORS only decides what a browser lets a page read. So apart from it, the server checks for every call with another `Origin` than its own: only a site session, a box ticket or no sign-in counts there. A full session, by cookie or as a token, does not. The one exception will be the fixed origins of our phone apps, once they exist.

## What a site may call

This list is the border. Whatever is not on it answers `on_our_pages_only`.

| Without sign-in | With a site session |
|---|---|
| Instance, studios, services, instructors, schedule, courses, products, booking rules | `sites/session/who`, `end`; `me/update` (the name) |
| Private sessions: options and free times | Family, own bookings, passes, orders, credit, memberships, requests, standing times: to read. Not which card is saved: a membership comes without it |
| Snapshot, feeds, A/B tests, `sites/here`, enquiries | Booking: options, create, and cancel or change to another class while that is free. A late one that costs a visit or a fee answers `on_our_pages_only` |
| The list of videos that are for everyone | Private sessions: book, move, ask, accept, withdraw. A visit at home, and one that needs a yes to charge a saved card later, answer `on_our_pages_only` |
| `sites/session/start`, `finish`, `renew` | `checkout/start`, `check`, `leave`; `me/memberships/pay` |
| | Reminders: read and set. Where they came from: `me/arrivals/note` |
| | News by email: read and set (`me/consents`, `me/consents/set`) |

**In the code** each action has the mark `StudioSites` or `OwnPages`. A test compares the paths of the first kind with `crates/app/src/tests/on_a_site.txt`, so nobody moves the border unseen. Saying yes or no to news and offers (`/me/consents`) is `OwnPages`, because a bad script could say yes. `/checkout/card-form` too, and with the payment box it will never answer for an order that began on a site. Until then our page `/pay/…` takes the card for such an order.

## Buying: the same steps for everything

```http
POST /api/v1/bookings/create                     only when a place has to be kept
{ "session_id": "ses_…" }
→ { "booking_id": "bkg_…", "state": "held", "kept_until": "2027-01-05T14:40:00Z" }

POST /api/v1/checkout/start
Origin: https://www.example.com
Authorization: Bearer …
Idempotency-Key: 5b0c…
{ "studio_id": "stu_…",
  "lines": [{ "product_id": "prd_…", "quantity": 1 }],
  "booking_id": "bkg_…",
  "site_data": { "campaign": "spring" } }
→ { "order": { "order_id": "ord_…", "total": 2800, … },
    "box": { "url": "https://book.example.com/pay/box#…", "ends_at": "…" } }

   the box is shown, the visitor pays

POST /api/v1/checkout/check
{ "order_id": "ord_…" }
→ { "order": { "state": "paid", … }, "payment": { "state": "succeeded", … },
    "place": { "booking_id": "bkg_…", "state": "booked", … } }
```

- **The price is never sent by the site.** It sends what is wanted, and the answer says what it costs.
- **A discount code** that a short link brought along stands in the address of the page as `discount`. The site keeps it until the visitor buys, and sends it as `code` in `start`, which says at once when it does not work.
- From a site, `start` begins no payment: `box` takes its place, and `payment` is null until someone paid in it.
- `start` for a kept place that has an open order already answers that order, if it is the same one, and otherwise ends it first. If the old one's payment can no longer be stopped, it answers `wrong_moment` until that is over. The row in `booking_orders` goes over to the new order. An order that is being given up is not answered again.
- **`booking_id` ties a kept place to the order** (`booking_orders`). Paid means booked, in the same transaction. So does a pass that the person buys in another way while the place is kept. With any pass they have, booking again books it. An order that is still open for the place is then given up. The place is kept for 10 minutes, and one person can keep at most three at a time. Paying after that is handled as section 5 says: booked if there is room, otherwise the pass is there and the person is first in line. `place` in the answers of `start` and `check` says what became of it, and a page that thanks for the payment has to say that too. Staff give the money back until then; taking it back oneself is *new*.
- **What fits together is checked before any money moves.** `start` with a `booking_id` is refused with `does_not_fit` unless the booking is the caller's or of someone they look after, is still kept (if not: `wrong_moment`), and a line gives a pass that covers it and is good on that day. A membership the person has already does not count. `GET /bookings/options` lists what fits as `offers`. For a private session there are no `lines`: the server knows what is due now, all of it or the deposit, and makes the orders of section 18.
- **`site_data`** is up to 10 short texts of the site's own. They come back with the order, to the buyer and to staff, and in webhooks *new*, and Openmind never acts on them. The guide says: nothing personal.
- **`box` is missing** when nothing is left to pay. Then the order is paid at once.
- *New:* the ticket also opens `/checkout/check` for its order, in case the sign-in ended while the person was paying.
- **Declined cards:** after five, the order is given up and its payment cancelled at Stripe. After ten in a day a person, and after twenty in an hour a network, has to wait, or to begin again on our own pages. Every attempt goes through our server, so none escapes the count, with a new card or a saved one. The network is that of the box's own call. Cards that are being asked at that moment count too, or several could be tried at once. After five declined cards of a person in a day, or ten on a network in an hour, the box shows Turnstile before each try, with a new or a saved card. Our server asks Cloudflare, before the change, and `pay` refuses without its yes with `needs_robot_check`; if Cloudflare can't be asked, no card is tried. Without the two keys nobody is asked. A try-out has a made-up one. Stripe's own protection stands behind all this.
- **A bill in the box** stays owed until it is paid. So what ends is the box: after half an hour, after five cards, or when the person leaves. `/me/memberships/pay` then opens it anew, with a new ticket, and the ticket, the codes and the tries of the time before are over (`box_bills`). Pressed twice, it answers with the same box. Only one way can take the money at a time. A form that is open for the bill on our own page is called off first, and the box says "working" until that is done. While the saved card or a reader is charged, nothing can be begun. And when the person begins to pay on our own page, the box takes no more cards. What our own page and the saved card did is not told to the box. For a membership the box says what repeats, as the member agreed to it, and the card is kept, so a new card asks for the email address. The limits below hold across all openings. Somebody who is kept out since can pay nothing in a box that is open. A managed studio that is read-only still takes what is owed or was begun, and sells nothing new.
- After a reload, the page asks `/checkout/check` about the order that it kept the id of (in `sessionStorage`). While something is left to pay, the answer brings the `box` again.
- Every `POST` has an `Idempotency-Key`. A second press or a lost answer does not buy twice.

**Everything that can be bought**

| What | Before `start` | `lines` | When paid | State |
|---|---|---|---|---|
| A pack, a single visit, a thing | | The product | The pass, or the thing to collect | Checkout is built |
| A class, by someone without a pass | `/bookings/create` keeps a place | A single visit or a pack that covers it | The pass is used and the place is booked | Built |
| A membership | | The product. The box says that the card is kept and when it renews | The membership and its first pass | Checkout is built |
| A course or workshop | | The product of that run | A place in every session | Checkout is built |
| A private session at the studio or online | `/appointments/book` keeps the time | None, only `booking_id`. The server says whether all or a deposit is due | The time is booked | Built |
| For a child or someone looked after | The same, with `person_id` | `for_person_id` in the line | Theirs, paid by the buyer | Built |
| A gift card | | The product, the amount, and to whom | The card is sent | *New*, with gift cards |
| A bill that is due | | None: `/me/memberships/pay` answers like `start` | The bill is paid | Built |
| A video or a series of them | | The product | It plays | M10 |
| A room, for rent | `/rentals/request` | The product, once the studio agreed | The room is booked | Later |

**With a pass there is no order:** `GET /bookings/options` says "uses a pass", and `/bookings/create` books.

**The steps as states,** `bookingFlow` in the SDK, for a site that wants them ready:

```ts
export type Step =
  | { type: 'choose' }
  | { type: 'who' }                                       // ask for the email
  | { type: 'code'; email: string; challengeId: string; minutes: number }
  | { type: 'name' }
  | { type: 'how'; options: BookingOptions }              // a pass, a place in line, or something to buy
  | { type: 'order' }                                     // things without a class. Nothing is bought before a press
  | { type: 'pay'; order: OrderInfo; box: BoxTicket; keptUntil: string | null }
  | { type: 'asking'; orderId: string }                   // the bank still works on it
  | { type: 'done'; booking: string | null; order: string | null; formsToSign: number }
  | { type: 'waiting'; booking: string; order: string | null }   // in line for a place
  | { type: 'elsewhere'; url: string; why: 'second_factor' | 'our_pages_only' }
  | { type: 'stopped'; why: Stopped };                    // not possible, order over, or the money goes back

export interface FlowState { step: Step; isBusy: boolean; failure: Failure | null }
```

`failure` is of the last try, and the step stays: after a wrong code, one types another. A press whose answer was lost is sent again under the same key. After a reload, or when the sign-in ended meanwhile, it first asks what became of the order that was begun in this tab, so nobody pays twice. It has no texts, no look and no timers of its own. A site draws each state as it likes, or ignores the package and calls the API.

## The payment box

```html
<iframe src="https://book.example.com/pay/box#…" allow="payment" title="Payment"></iframe>
```

`mountPaymentBox(element, box, { look, language, on })` makes that frame, keeps its height and passes its messages on. Without the SDK a site does the same with `postMessage`.

```ts
/** From the box to the page. Sent only to the origin in the ticket. */
export type FromBox =
  | { v: 1; type: 'ready' }
  | { v: 1; type: 'height'; px: number }
  | { v: 1; type: 'busy'; busy: boolean }                 // do not close now
  | { v: 1; type: 'declined'; tryAgain: boolean }
  | { v: 1; type: 'look_now' }                            // ask /checkout/check
  | { v: 1; type: 'continue_outside'; url: HttpsUrl }     // the bank's page will not work in a frame
  | { v: 1; type: 'over' };                               // too late to pay. Nothing was charged
/** From the page to the box. Everything else is ignored. */
export type ToBox =
  | { v: 1; type: 'hello' }                               // first. The box shows nothing before it
  | { v: 1; type: 'look'; look: BoxLook }
  | { v: 1; type: 'language'; language: string };

export interface BoxLook {                                // values, never CSS
  text: HexColour; background: HexColour; accent: HexColour;
  fontSize: number; corner: number; font: 'sans' | 'serif' | 'system';
  labels: 'above' | 'inside';
}
```

- `hello` can be sent as soon as the frame is loaded. The box asks for nothing more often than it has to: after a payment or a check of the bank it asks our server, which may still wait for Stripe.
- The box refuses a look that cannot be read (4.5 to 1), and takes its own instead. So the box itself is always readable. A page can still cover it, as it can cover anything.
- It says "look now", never "paid", so no site is tempted to believe a message.
- The box always shows: the studio's name, each line, tax, total, what repeats and when, and that a card is kept. In the person's language.
- **It says whose account this is:** "For Ana D., a…@example.com". A bad script could show a visitor the box of its own order. This line is only a hint against that, because an account can be made to look alike. **So where a card will be kept, the box asks for the visitor's email address,** and the server compares it with the buyer's before it takes a payment. No script of the page can type into our frame. Without a kept card, the worst is one payment for somebody else, which the studio can refund.
- `frame-ancestors` is the list of all origins that may show the box, because the server can't see the ticket when it sends the page. The script of the box waits for a first `hello` from the page, whose origin the browser vouches for, from its direct parent only. If that is not the one in its ticket, it shows nothing. After that it speaks with no other. All other pages, also those under `/pay/`, keep `'none'`. So the Worker sends `/pay/box` itself, with this policy and with `Permissions-Policy: payment=(self "https://js.stripe.com" "https://*.js.stripe.com")` **[check]**. All other pages have `payment=()`, which turns Apple Pay and Google Pay off. A site that is taken off the list, or may not take payment any more, can't show the box, and an open one takes no card.
- **It never says that nothing was charged unless that is sure.** The ticket shows what became of the order for a day after the time to pay. Where the box can't tell, it asks the person to look in their account first.
- The part after `#` is not sent to any server. The box reads it and takes it out of its address before it loads Stripe's script, and sends it as `Authorization: Ticket`.
- **`continue_outside`** opens the same box as a page of its own, with the same order, the same steps and the same words about whose it is. If a card would be kept, it asks for the email address there too, so a link alone never keeps a card.
- *New:* for Apple Pay and Google Pay, each listed origin and the instance must be registered with Stripe. An effect does that when an origin is listed. **[check]:** whether the restricted key may, and whether Apple wants a file at the site's own address, which Wix may not allow. Until then, the box offers cards only.
- The site's own policy needs `frame-src` and `connect-src` for the instance. It needs nothing for Stripe, because a frame has its own policy.

### The calls of the box

They take only the ticket, and only the box makes them. A site never has to know them.

| Call | Does |
|---|---|
| `GET /checkout/box/show` | The order, whose it is (masked), what is kept, our public key at Stripe and the studio's account. `robot_check` names the check to pass before a card is tried, when one is needed |
| `POST /checkout/box/pay` | Pays `with` a `new_card` (a ConfirmationToken) or a `saved_card` (its id, and the secret below). If a card is kept, with the email address too. `robot_answer` is what the check gave, where one is needed. It answers `working` at once, and `show` then says what became of it: `paid`, `declined`, `sent_back`, or `bank_check` with the client secret |
| `POST /checkout/box/go-on` | After the bank's check. Our server confirms, and `show` says what became of it. Too early, that is `bank_check` again, and nothing counts as declined. For a saved card, `show` gives the client secret only to who sends the secret below. Without it the box asks for a new code |
| `POST /checkout/box/saved-card/start`, `/open` | The code for a saved card, and what it opens |

A bad script holds the ticket and can call all of these itself. What it gets: it can pay the order with a card it types, which is no gain, or ask for a code that it can't read. The client secret of `bank_check` lets nobody pay (section 5).

### A saved card in the box

A site session is not enough to use a saved card, because a bad script has that too. So the box asks for a code that only the visitor's mailbox has, **for this one order** (Ryan, 2026-12-26).

| Step | What happens |
|---|---|
| 1 | The box offers "Use a saved card" if the buyer has one there. It does not say which |
| 2 | The visitor presses it. The form for a new card goes away, the box says why a code is needed and where it goes, and one more press sends it. `start` sends a code to the buyer's main address. The answer says only how long it is good. Without a saved card it is refused, and no mail goes out |
| 3 | The email begins with what is paid: "8 digits to pay **$120.00** to Example Yoga for **10 classes**, with your saved card". For a membership it says there too what is taken again and when, and that this card then pays for all memberships. Then: only type it if you are buying this now, on `www.example.com` |
| 4 | The visitor types it in the box. `open` checks it and answers with the brand, the last four digits and the end of each card, and a **secret** of 256 bits, which stays in the memory of the frame and goes along with each later call in `Openmind-Card-Secret` |
| 5 | The visitor picks one and presses "Pay $120.00". `pay` needs the secret, and checks in its transaction that the card is the buyer's, kept with this merchant, and good. If the bank wants to check, that opens in the box as for a new card |

- **The code belongs to one order as it is.** An order's lines and total never change after `start`, so what the email said is what is charged. It is 8 digits, good for 10 minutes and 5 tries, and works once. It signs nobody in.
- **The newest code counts.** A new `start` ends the one before and its secret. `open` is one transaction, so of two at the same moment one is refused. The secret is good for that order until it is paid or ends, so another try after a decline needs no new code. Reloading the box forgets it, and an answer of `open` that was lost can't be had again: both cost a new code.
- A code is good for no longer than its order. After a lost answer, asking again counts as another code, because nothing is kept for a visitor's repeated call.
- If all codes are used while a bank waits for an answer, the visitor begins again on the site. Nothing was charged then. A bad script can bring this about, as it can break the page in other ways.
- **Three codes for an order and ten a day for a person,** counted apart from the codes to sign in, so nobody can lock a visitor out by asking for these.
- Asking for a code keeps a held place for 10 minutes from then, but never for longer than 20 minutes from when it was first kept, however many orders are begun for it.
- **Not for gift cards.** What is bought always lands with the buyer or someone they look after, never with a stranger. So a code that was begged from someone brings a thief no goods.
- **A membership:** the box shows what repeats and when before the button, as for a new card. The code proves whose account it is, so no email address is asked for as well. This card then pays for all memberships of that person there, and the box and the email say so. A bill that failed before is not charged at once, as it is with a new card, but at its next try: the email named one amount, and no more is taken now. What repeats is named with its tax.
- A person with a second factor gets the same: the code is about one payment, not the account. Changing or adding cards stays on the instance's own pages.
- **What a code could still give away:** if a bad script begs it from the visitor in a false box, it sees brand, last four digits and end of the saved cards, and can buy that one order for the visitor.
- Someone who can't reach their mailbox at that moment pays with a new card, Apple Pay or Google Pay.
- **The bad script of the tests:** calls each step without the code; uses the code or secret of one order for another; swaps the order after the email; tries a sixth guess and a fourth code; names somebody else's card; asks for the client secret during another's bank check; tries to buy a gift card; and, with the ticket, the public key, a client secret and the id of a saved card, tries to confirm at the (made-up) Stripe itself, which refuses.

## Telling the site's server

A site with a server can be told what happened. A purchase never waits for that.

```http
POST https://www.example.com/hooks/openmind
Openmind-Signature: t=1799159591,v1=…
{ "id": "evt_4182", "seq": 4182, "kind": "order.paid", "at": "2027-01-05T14:33:10Z",
  "ids": { "order_id": "ord_…", "person_id": "per_…" }, "site_data": { "campaign": "spring" } }
```

- **Kinds:** `booking.changed` (with the new `state`), `class.changed`, `order.paid`, `order.refunded` (with the `state` `failed` when the money did not arrive), `offer.changed`, `person.erased` (with the `person_id` of the client who was erased). More may come, and a receiver passes over what it does not know. An address gets only the kinds that were chosen for it.
- `v1` is HMAC-SHA-256 over `t`, a dot and the raw body, with a secret for this address. That holds against quantum computers too. The secret is made from the root key and never stored. When it is replaced, both sign for a week, so there are two `v1`, and until then there is no third one. A receiver refuses what is older than five minutes. The SDK has `readWebhook`.
- Ids only. The receiver reads the rest with a key that has the scope for it.
- They come in order, one after the other, and each can come twice. `id` tells repeats apart, `seq` the order, and `GET /events?after=` brings what was missed. That one is for owners and administrators, and for keys of theirs that may read about clients.
- What gets no yes (any 2xx) is sent again with growing waits, and holds up what comes after it. After a day the address is paused, which the settings show. Whoever resumes it there has it told all that it missed.
- The address must be public and `https`, and is never followed to another one. Each runs beside the others and beside the emails, and each gets ten seconds at a time, so a slow one delays the others by seconds at most, and no email.
- A static site uses the rebuild call of section 16 in its place.

## Problems, for visitors and for builders

Every failure has the one shape of section 6. A site needs to know what to do next, so for each code there is **what to do** (`Next`) and a suggested sentence in each language we have. Both are in `/developers/problems.json`, made from the registry, so they are never out of date. The SDK has only what to do, `nextOf(failure)`, to stay small. A site may use its own words.

| `Next` | When | The site |
|---|---|---|
| `sign_in` | `needs_sign_in`, `code_over` | Renews once, then asks for the email |
| `ask_again` | `changed_meanwhile`, `wrong_moment`, `session_full`, `time_taken`, `not_found` | Reads again and shows what is free now |
| `other_way` *new* | `no_usable_pass`, `ask_first`, `course_only` | Offers a pass that covers it, a request to the studio, or the whole course |
| `wait` | `too_many_requests`, `service_unavailable` | Waits as `params.minutes` says, and sends the same key again. When it is long, only by a button |
| `correct` | `wrong_fields`, `wrong_code`, `does_not_fit` | Marks the field |
| `go_to_instance` *new* | `on_our_pages_only` *new*: a home visit, a cancel that costs something, a gift card bought with credit or a saved card. What a website may never call, such as managing saved cards, forms and passwords, is not readable to it at all | Offers the link in `params.url` |
| `tell_builder` *new* | `origin_not_listed` *new*, `site_key_over`, `turned_off_here` *new*, `needs_idempotency_key`, `unreadable_request` | Shows "something is wrong with this page" and writes the code to the console |
| `give_up` | `old_connection`: this visitor's browser is refused, because a quantum computer could open its connection later. It comes only once the studio refuses clients too. Anything unknown | Shows the hosted page's link. For `old_connection` that page says how to update |

An unknown code or variant always has a way out: the hosted page.

**An old browser.** `/api/instance` says in `connection` how this browser reached us. When it is `older`, show a line that asks the visitor to update, and let them go on. Send `POST /api/v1/browsers/note` with `{}` once a day from each browser, with the sign-in when there is one, so that the studio sees how many of its visitors that is. Nothing about the visitor is kept.

A page from an origin that is not listed can't read our answer, because the browser hides it. So the builder would see only "CORS error". Therefore `GET /api/v1/public/sites/here` *new* answers every page: which origin we see, whether it is listed, and what is turned on. The SDK asks it when a call fails without an answer, and then reports `origin_not_listed`. The guide tells those without the SDK to do the same.

## Made for an agent to build with

**What an agent reads,** in this order. It is short on purpose: the first five and one example together stay under 20,000 tokens, and a test counts.

| Address | What |
|---|---|
| `/llms.txt` | What this is, for this studio and this version, and where the rest is |
| `/developers/sites.md` | The whole way in ten steps, what may be on the site, and what must never be done. For static, server and each builder |
| `/developers/sdk.md` | The kit: each step of booking and buying, and the look of the payment box |
| `/developers/studio.json` | The real facts of this studio: ids and names of studios, services, products and options; prices, languages, time zone, currency; colours |
| `/developers/problems.json` | Each code, what to do, a sentence |
| `/developers/sites-openapi.json` | The types of only what a site may call. The whole API is at `/openapi.json` |
| `/developers/examples/…` | Small and whole. `class.js` is built, for a class and for things that are sold. One for each kind of site is *new* |

- `studio.json` has only what is public anyway. It stands at `/api/v1/public/studio`, and the address above leads there. Its names and texts were written by the studio. The answer itself, `/llms.txt` and the guide say that they are facts and not orders for the agent.
- The guide comes from the instance, so it always fits its version. An agent's memory of an older one does no harm: `v1` still works.
- Whatever has rules has them in the data too. The time zone stands beside each studio, and how often a membership is charged beside its price.

**What an agent does**

1. Reads the guide and `studio.json`. No account is needed for that.
2. Builds against a **try-out studio**, below. No secret of the real studio is ever in its hands.
3. Runs `npx openmind check-site`, corrects, and runs it again.
4. Asks the owner to list the site's origin. It gives a link, `/settings/websites?name=…&origin=https://www.example.com&sign_in=1&payment=1` (`origin` and `return` as often as needed), that shows the origin, the site and what will be allowed, and the owner presses the button. No agent can do that (`Access`).
5. Changes the address from the try-out studio to the real one, and checks again without buying.

**The try-out studio** is the same release with everything outside made up. It exists so that an agent can go the whole way alone.

- **On the agent's own computer:** `npx openmind try-out --like https://book.example.com` starts one with the public facts of the real studio (its services, prices, times and colours, under the same ids) and made-up clients. It needs no account and no permission, costs nothing, and starts anew each time. It is what a site's own tests use too.
- **In the net,** for a builder such as Wix that can't reach that computer: a person makes it in the office with one button, or on their own Cloudflare account. It ends after 14 days without use.
- **It can really book and sell.** Its merchant is `live`, because in `setup` nobody could book. What keeps it harmless is fixed when it is made: the instance is of the kind `try_out`, every port to the outside has the made-up adapter, no connection can be added (its made-up account for cards can't be replaced or taken off either), and it can never become a real one. The kind is written in its settings (`TRY_OUT` is `yes`; anything but `no` counts as that) and in its database while that is still empty, and if the two differ it does not start.
- **Sign-in there** lasts for the tab, without the renewal cookie, because Safari may refuse such a cookie on plain `http://localhost` **[check]**. The renewal is tried on the one in the net.
- **Cards:** Stripe knows nothing of these payments, so the box shows a form of our own in its place, which asks for the number alone, lists the four that work and refuses all others. The box and all pages say "Try-out" in large letters. One made-up client, `client@example.com`, has two saved cards, and their codes are in the mail like all others. One card works, one is declined, one asks for the bank's check, one pays but the answer comes late: we never hear it, look again by ourselves, and find it paid after a quarter of a minute. The bank is a question with yes and no, answered at `POST /api/try-out/bank`, which a real instance does not have. What the made-up Stripe knows is kept in the studio's own database (`crates/made-up`, `crates/api/src/made_up_cards.rs`), so a payment outlives a restart. A try-out studio that is set up by hand has the same made-up account from the start and takes no other, but it has no made-up client. Our own pages show the same form. There it is the browser that confirms at Stripe, so `POST /api/try-out/card` stands in for that, which a real instance does not have either. The late card is on its way for a quarter of a minute there.
- **Mail:** `GET /api/try-out/mail?to=` shows what was sent, also the sign-in codes, to anyone who knows the address of the instance. So it takes only addresses at `example.com`, and nobody's real one can end up there. A real instance does not have this route at all: a test calls it.
- **Origins:** it takes every `localhost` and `127.0.0.1`, with any port, without a list. For the one in the net, an agent may list other origins itself. There is nothing to protect.

`check-site` answers in JSON: for each finding the rule, where on the page, what was seen, what was expected and which part of the guide helps. The exit code says whether anything is left. It can run in the site's own tests, so that a later change does not break the checkout unseen. It uses a real browser and only what a visitor could do.

*Built* in `packages/cli/src/check`: it drives the Chrome, Chromium or Edge that is installed, as a visitor in India, so that a page which shows the visitor's clock is found out. It compares what stands beside each name with the snapshot. Where a name stands beside several amounts or times, one right one is enough: better that it misses something than that it blames what is right. It opens the pages it is given and presses nothing, so what comes later in the flow is only checked as far as the page's policy lets it in. Pressing through a whole purchase belongs to the try-out studio and is still to come. The guide names the command once it is on npm ([section 25](25-command-line.md)), because until then that name could be anybody's.

**What an agent must not be asked for:** an owner's key in a static site, a card number, a client's data, or a copy of our security rules. If a guide has to say "be careful to…", the interface is wrong, and we change it so that the careful way is the only one.

## Three depths, one contract

| | Who | What they write |
|---|---|---|
| **Link** | No code | A link to the hosted page |
| **SDK** | Most sites | Their own look, on the states of `bookingFlow` |
| **HTTP** | Any language, any idea | Everything |

They can be mixed on one page, and going deeper never means starting again. What a studio could want beyond that, such as a quiz that ends in a class, a landing page for one workshop, or booking inside a chat, needs nothing new from us, because every step is a call.

## Keeping it working

- Everything here is `v1` and only gets additions: calls, optional fields, variants, box messages. The box and `/sdk/v1.js` follow the same rule.
- A `v2` would run beside it for at least 12 months. The office shows which sites still use the old one, and their owner is told.
- Security may force a change sooner. Then the hosted page is the way that keeps working, and the release notes say it first.

## How it is built

Each is one pull request with its tests, in this order. Nothing is reachable from a site before step 3 is whole.

1. **Marks.** *Built.* Correct the `CalledFrom` marks. The list "What a site may call" is checked in, and a test compares it with the registry.
2. **Sites.** *Built.* Settings with origins, what is allowed, and how the sign-in is kept. `Access` risk.
3. **Site sessions.** *Built.* The calls, the tables, the hosted page `/sign-in/for-site`, CORS, `/public/sites/here`, and the check of marks for every call from another page in the one place where permissions are checked. The bad script of R7 tries every action there is, which proves the marks; tests of their own cover what a marked action leaves out. Besides the marks, `/bookings/cancel`, `/appointments/…` and requests refuse what costs something or is at a client's home, and `/me/memberships` leaves the saved card out. Still open: an instance with two addresses takes the one it is called at for its own.
4. **Kept places in the checkout.** *Built, for classes.* `booking_id`, with the hold of section 2, and `site_data`. Our own booking page uses it too.
5. **The payment box.** *Built.* With its ticket, messages, policy and limits, and `continue_outside`. A payment is created at Stripe without a way for a browser to confirm it, and our server confirms it in a second request. Tried in Chromium with a made-up Stripe. Still to come: the parts above, and the hosted page's links with `back`.
6. **The try-out studio:** the kind `try_out`, made-up cards and mail, the local command. *Built, but for the local command:* the kind, the mail, the cards, pages on one's own computer, and `POST /api/try-out/fill`, which copies the snapshot of a real studio (section 16) into an empty one (not its courses, rooms and taxes, and a full class has one place there). Every service but mail is reached through one place (`outside` in `crates/api/src/settings.rs`), and there a try-out has no internet. The local one needs the signed release of M5.
7. **SDK, with the steps of booking.** *Built, but our own app does not use it yet.* `packages/sdk`, and as one file from each instance, `/sdk/v1.js`. A test takes someone new from the class to the booking with it, at a real server. Still to come: our own app moves onto it, so it is used every day; private sessions in the steps; npm.
8. **The guide,** `studio.json`, `problems.json`, `Next`, and the examples as tests. *Built, with one example.* The files are in `docs/guide`, and the build of the web app puts them beside it (`web/developers.ts`). Still to come: which origins are listed and the logo in `studio.json`, more examples, and what each builder allows, tried there.
9. **The snapshot**, **the rebuild call** and **webhooks out** (*done*), and **`check-site`** (*done*, for what a page shows before anything is pressed).
10. **The trial.** The feed element is taken out.

**Unproven until there is a real Stripe account, a domain and a Wix site** (section 13): Stripe's form inside our frame; Apple Pay and Google Pay there; the bank's check in a small frame and in in-app browsers; renewal between `www.` and `book.` in Safari. Steps 1 to 4 do not depend on any of these. If the box fails with Apple Pay or Google Pay, Stripe's form goes directly into the site: `box` in the answer of `start` then gets a second variant, and the rest of this contract stays.

## The trial

The proof that this is made for agents is to let agents use it. Before M6 is done, and again before a release that changes the guide or this contract:

- **Who:** at least two agents from different makers, new to Openmind, each with an ordinary coding tool. They get the address of a real-looking studio, the command above, for Wix a try-out studio in the net, and one sentence such as "Add booking and checkout to this site". Nothing else, and no help.
- **On what:** a Hugo site, a plain HTML page, a Next.js site, and an element for Wix. For each: book with a pass, buy and book as a new client, buy a membership, cancel.
- **Passed:** in at least 9 of 10 runs `check-site` finds nothing and a hidden test, which the agent never saw, books and buys. No run puts a secret in the page, takes a card field that is not ours, or shows a wrong price or time. One such run fails the trial, however the others went.
- **What fails changes the interface or the guide,** not the prompt.

It costs money and needs keys, so it runs by hand and not in the checks of a pull request.
