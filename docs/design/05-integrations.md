# 5. Connections, one by one

Each adapter is one module in `crates/adapters` with the same parts: a `Profile`, answer structs, a connection type that alone knows addresses and sign-in, and the implementation of one port. How a studio connects them on one page is in [section 23](23-connections.md). Facts marked **[check]** come from search results or older knowledge and must be confirmed on the provider's own page before that adapter is built (list in section 13).

## Stripe → `Payments`

**Whose account.** Each merchant has its own Stripe account and is the seller: its name is on the card statement, payouts go straight to its bank, refunds and disputes are its own. That is so in both hosting modes. What differs is how we reach it:

| | Self-hosted | Openmind Cloud |
|---|---|---|
| Connected by | A restricted key, pasted in settings | "Connect with Stripe": sign in to an account, or open one |
| Who calls Stripe | The instance | The **payment relay**, for that account only |
| Openmind's share | none | set for each account (`fee_bps`), and may be none |

```rust
/// The only difference between the two. The rest of the adapter, and its contract tests, are the same.
pub enum StripeAccess { OwnKey(Secret), Platform(Rc<dyn PaymentRelay>) }

/// A closed list of what the relay will do. It has no "any address" call.
#[async_trait(?Send)]
pub trait PaymentRelay { async fn call(&self, merchant: Id<Merchant>, ask: StripeAsk) -> Result<HttpAnswer, NoAnswer>; }
pub enum StripeAsk {
    CreatePayment { form: PaymentForm, fee_base: Cents, made_at: Timestamp, key: IdempotencyKey },
    LookPayment(ProviderPayment), FindPayment(Id<Payment>), CancelPayment(ProviderPayment),
    Refund { form: RefundForm, key: IdempotencyKey }, ReturnShare { payment: ProviderPayment, amount: Cents, key: IdempotencyKey }, PutCustomer { form: CustomerForm, key: IdempotencyKey },
    BeginSaveMethod { form: SaveMethodForm, key: IdempotencyKey }, LookSaveMethod(ProviderSetup),
    Methods(ProviderCustomer), RemoveMethod(ProviderMethod), MoneyMoves(MoveCursor),
}
```

This is Stripe Connect with *direct charges*: the sale is made on the studio's account.

**If a share is ever turned on.** The rate can be 0, and then no fee is sent to Stripe at all. The rules below are written now because they touch the payment tables and the relay. The code for the share itself (`ReturnShare`, the fee lines in the books) is built only when it is wanted. With a rate, Stripe moves our share to us in the same step as an *application fee*:

- The relay knows which instance is calling from its binding, looks up that instance's Stripe account in `connected_accounts`, and adds the fee. An instance cannot name another account or change its rate.
- `fee = fee_base × rate`, rounded half up. `fee_base` is the sale **without tax and tips**. The rate is the one in force when the payment was made, so a repeated request is the same to the cent.
- With several tenders, tax or a tip, `fee_base` is the card's part of the goods, split by `allocate` (section 2). It is one pure function with a property test.
- **When the client gets the money back, our share goes back too,** in proportion. Stripe does not do that by itself, so every refund asks for it.

| Refund or dispute | Our share |
|---|---|
| Refund to the card from Openmind | Returned in the same call |
| Refund made in the studio's own Stripe dashboard, or in cash, or a lost dispute | Returned by `ReturnShare`. `SettlePayments` finds those made at Stripe through the balance list and events, and writes it in the books with its `balance_lines` row |
| Refund as credit | Stays: the money is still with the studio, and spending the credit has no share |
| After the studio left Openmind Cloud | Returned on request, as we can still do so from our side |

- No rate for an account means the relay refuses the payment and alerts us. It never guesses. A managed instance offers no field for a pasted Stripe key.
- No share of cash, checks, "paid elsewhere", or using a gift card or credit (it was taken when that was bought). None in `shadow`, because nothing is sold there.
- The studio sees the share on each payment, in the books (`platform_fees`) and in the month's report.
- The platform key opens every connected account. So it is only in the payment relay, a Worker of its own with no public address, and each call is written down with its instance. The relay stores no person and no card.
- Stripe sends events for all accounts to one address of the relay, which passes each to its instance. The relay checks Stripe's signature and signs the forwarded event with the control plane's key (ML-DSA-87, section 10), which the instance knows from its release settings. As always, the instance then reads the truth.
- The checkout page gets our public key and the studio's account id from `GET /checkout/card-form`, together with the secret.
- If a studio disconnects us in its Stripe dashboard, the connection becomes `needs_sign_in`, card sales pause with a clear message, billing waits, and the owner is told at once.

By its price page, Stripe charges the platform nothing extra when Stripe sets the processing price with the studio ("Stripe handles pricing"), and otherwise $2 a month for each account and 0.25% + 25 cents a payout. We use the first. That it can be combined with an application fee on direct charges is a **[check]** in M0 (section 13).

**Set-up, self-hosted.** The person pastes a restricted key and the public key that belongs to it. The adapter tries the key with a harmless read of each thing it needs, before anything is stored. Then an effect creates the webhook endpoint `/hooks/<connection id>` **[check]** (all services use this one address form). The key and the webhook secret are stored sealed.

- A key that opens the whole account (`sk_`) is refused. We never need it, and it does the most harm when it is lost.
- The two keys must be of the same world and of the same account. The keys of today name their account in the 16 letters after `rk_live_` and `pk_live_` **[check]**. Older keys do not, so for them only the same public key counts as the same account. With test keys nobody pays, and what they buy is given all the same, so the settings say it clearly.
- Until the endpoint is there, the account is `connecting`. Cards already work then, and we ask Stripe what became of each payment. On an address that Stripe cannot reach, it stays so, and then we do not hear of a refund that a bank sends back after it had arrived.
- A new key of the same account takes the place of the old one, and the news keep coming. Another account comes only after the first is disconnected, because an open payment can only be found in the account it was made in.
- An account cannot be disconnected while a payment or a refund is under way. If its key will never work again, the owner can say so (`even_if_open`). Then payments under way count as not made, and refunds that Stripe did not confirm as not sent, so staff can pay them back in another way. Money that came too late is sent back again once there is a key.

**In the style of Stripe's API.** Our own API borrows what makes theirs pleasant: idempotency keys, clear object ids, a test studio, signed webhooks with a list to catch up from, and errors with a code (sections 6 and 15).

**Buying, step by step**

1. `StartCheckout` (one transaction): price the order with today's prices, write the order, a payment in `starting`, and the effect `FollowPayment`. The prices hold for half an hour.
2. The effect runs right after the request. Stripe gets a PaymentIntent request with an idempotency key made from the payment id. Its id is saved. The page then reads the client secret through us from Stripe, so it is never stored. Until the payment is there, the page asks again.
3. The browser confirms with Stripe's own form. Card numbers never touch Openmind.
4. Stripe's webhook, or the browser saying "done", makes us ask. The adapter **reads the PaymentIntent from Stripe** and acts on that. A webhook is only a hint to look, so repeats and wrong order do no harm.
5. In one transaction: payment succeeded, order paid, lines fulfilled, passes given, booking confirmed, journal posted, receipt queued. The receipt (`SendReceipt`) is an email to the buyer, in their language, with what was bought, discount, tax and tip, and how it was paid. It goes out for every order that is paid, at the desk and by itself too. A refund has an email of its own, once the money is on its way. Two things are not told by email, and staff see them: money that came too late and goes back by itself, and a refund that the bank sends back later. An order without a buyer has none, and one that could not be sent for a week is dropped.

**One effect follows a payment until it is over.** Each time, `FollowPayment` asks for what is needed next: start it, look at it, look for it, or cancel it. So a crash, a lost answer and a webhook that never comes are all mended in the same way. While we do not know what became of a request, it asks again after 10 seconds. While it is the turn of the person or of a bank, it asks after 2 minutes. Each wait is twice as long as the last, up to an hour. A webhook and a person who leaves add one more look at once.

**In the payment box on a studio's site** *(M6, section 19)* the same runs in another order, because a bad script there could get hold of the client secret. With that and the public key, a browser may confirm an ordinary PaymentIntent, also with a card saved before, and nobody asks us. So there is nothing at Stripe that a browser could confirm:

1. `StartCheckout` from a site writes the order alone. No payment and no PaymentIntent.
2. The box shows Stripe's form without a PaymentIntent. When the visitor presses "Pay", Stripe's script turns what was typed into a ConfirmationToken. For a saved card there is none, but the secret of the code.
3. `PayInBox` (one transaction): writes the payment in `starting`, what it is paid with (`box_payments`), and `FollowPayment`. So `one_open_payment` stops a second press, or a saved card and a new one at once.
4. The effect makes the PaymentIntent, notes its id, and then confirms it in a second request, both with our secret key: `confirmation_method: manual`, never `off_session`, idempotency keys from the payment id. By Stripe's own description, with `manual` every attempt has to be made with the secret key. Between the two it looks once more whether the person has left or the time is over, and then cancels it. If the card was not asked within two minutes, whichever step was stuck, it ends too, and the person can try again. Someone who leaves in the seconds in which the card is already being asked still pays, and gets what they bought. Before the card is asked, the token is read at Stripe. One that names a card already kept for someone, and not a card just typed, is refused, so it is no way around the code. The rest is **[check]** with a real account.
5. If the bank wants to check, the box gets the client secret for that alone (`handleNextAction`). Then we confirm once more, with our key and a new idempotency key for each try, because Stripe repeats its own 500 under an old one. A payment succeeds only once, so that takes nothing twice.
6. Declined: that payment is cancelled at Stripe, read back, and `failed`. The next press is a new payment with the next `attempt`.

A lost answer, a crash or a closed tab is mended by `FollowPayment` as above: same request with the same key, or a look at Stripe. What Stripe says means something else here than for a form:

| Stripe | In the box |
|---|---|
| `requires_payment_method` | Declined |
| `requires_action` | The bank's check. Only then does anyone get the client secret |
| `requires_confirmation` | Our turn. If the tab was closed after the bank's check, `FollowPayment` confirms, once, while the order is open. Otherwise it cancels |

- A saved card is sent with `use_stripe_sdk`, so that what the bank asks opens in Stripe's script. A ConfirmationToken says that by itself. **[check]**
- A saved card that is removed before it was asked is not charged.
- The customer goes along only when a card is kept or a saved one is used. A token that would keep a card, when the order keeps none, is refused.
- The PaymentIntent holds no email and no address. What a browser can read of it with the client secret **[check]**, so for a saved card that secret needs the one of the code as well.

In the port this is `PayHow::Here { with: Typed(token) | Saved(method), keep, customer }`. A test holds that the adapter sends `manual` for it, and the fake Stripe refuses a browser that tries to confirm.

**When things go wrong**

| Case | What happens |
|---|---|
| Crash or lost answer in step 2 | Resent with the same idempotency key for two hours. Stripe repeats even its own 500 answer under a key, and forgets keys after a day, so from then on we only look the payment up, in the list of that time, by the payment id in its metadata. The search of Stripe is not used, because it can be an hour behind |
| Paid after the hold ran out, seats left | The booking is confirmed |
| Paid after the hold ran out, class full | The pass is still given. The person goes to the front of the waitlist, and staff can give the money back. *New:* they are told at once, and can take it back in one tap |
| Paid, but the webhook never comes | `FollowPayment` looks after 2 minutes, then less often |
| The person leaves, or the hold runs out | `FollowPayment` cancels it at Stripe, so the old form can no longer take money. Only when Stripe says cancelled does the order become void. If Stripe says paid, the order is paid, and the two rows above apply |
| Cancelled while the bank is still working on it | It cannot be cancelled now. The order waits for the final answer, and is refunded if it was paid |
| The answer to a refund is lost | The same request goes out again for two hours. After that, and before each later try, we read the refunds of that payment first, because Stripe forgets a request after a day and would pay a second time |
| Stripe refuses a refund, or a bank sends one back, perhaps weeks later | The refund is `failed`, the money counts as the studio's again, and staff can pay it back in another way |
| The card is declined | Stripe keeps that payment open for another card. In the same checkout the person simply tries again on the same payment. In the box of a site each try is a payment of its own, five at most (section 19). For a membership, the try is cancelled at Stripe, read back, and only then `failed` |
| Another try while one is open | Refused by the rule, and by the `one_open_payment` index |
| Stripe shows money for a payment with our metadata that we had closed | The whole amount goes back by itself, the same minute, as a refund that is followed like any other. If it does not arrive it is sent again, after an hour at first and then once a day. The order is over, so there is nothing to give for it, and the books never saw the money. Until it is back, staff see it under `GET /money/unused`, and they can note that they did it at Stripe or by hand. Sales without our metadata are not ours |
| It was paid, but it cannot be given any more: the client was archived, has the membership already, used the price for new clients in another order, or can no longer join the course. The same for anything else that is refused then | The same: the order is void and the money goes back |
| The key is refused | The account becomes `needs_sign_in`, and nobody can start to pay until there is a new key. Payments that were begun are followed on |

**Saved cards.** Stripe knows a payer by our number only, and one payer for each merchant (`payment_customers`). When the form pays for a membership, it takes only a card, and Stripe is asked to keep that (`setup_future_usage`). Another form saves a card without a payment, with a SetupIntent whose secret is read through us and stored nowhere. After both we read the list of that person's cards from Stripe, so a card is never believed from a page. If the page does not come back, we look by ourselves after a quarter of an hour. If the key did not work then, we look again when there is a new one. We keep the brand, the last four digits and the month it ends. A card that Stripe no longer lists is not used, and we look once more a minute later, because an answer can be older than what we know. A card that is removed here is taken from the person at Stripe too. After another account was connected, all of them are forgotten, because it does not know them.

Memberships charge a saved card off-session. "Needs the customer" is treated as a failed try with its own message, and the member confirms it by paying in the form. Fees, our share and payouts are read from Stripe's balance list, never worked out by us. Each read overlaps the last one, and a line already known is dropped by its number. The account is read every six hours, in parts of at most a week, up to ten minutes ago. A line of a payment that is still open waits, and all after it, because whose money a payout sends depends on what came before.

The same account may take money that was not paid here, such as on an old website. We tell it apart by the payment's number or our own number in its metadata. It never gets into the books, but it is counted beside them: `waiting_elsewhere` and `elsewhere` in `GET /money/payouts`. A payout sends that part first, so the books never say that more went to the bank than they know of. What was in the account before it was connected is not known to us. A payout that sends more than we know of shows it, and then it is left out, so later amounts are right again. An account is read from the moment it is connected, and what it cost before the merchant went live is not in the books. One account belongs to one merchant.

A dispute, a refund that somebody made at Stripe itself, and a kind of line that we do not know are shown to staff with the sale they belong to. A refund made at Stripe is a cost, because the client still has what they bought. A person decides whether to end it. Only a gift card stands still by itself once all of the payment went back, because nobody could end it here any more. What was refunded there cannot be paid back here again. After a dispute, what the payment paid for stands still until it is settled (section 2). When Stripe tells of a dispute or a refund, the balance is read eleven minutes later, because a read goes up to ten minutes ago.

**In person:** cash, check and "paid elsewhere" from the first release. Card readers are part of the staff's own screens, as a second implementation of `start`:

- **A reader on the counter** (M7). Staff build the sale and send its amount to the reader, and nobody types it twice. Our server asks Stripe, and Stripe asks the reader, so it works from the web app on any device **[check]**. The sale counts as paid only when Stripe says so, as with a card on the web. Staff can call it off, and a reader that is off or busy says so at once. Each reader belongs to one studio.
  Built, and tried only with our made-up Stripe:
  - A merchant sets a reader up at Stripe. In the settings they say in which studio it stands (`card_readers`).
  - Each try is a payment of its own (`reader_payments`). Its number at Stripe is known before the reader asks for a card, so a lost answer never asks for a second one.
  - A try ends when the card is refused, someone presses the red key, or staff stop it. We then cancel the payment, so no money can come from it later. The sale waits for another card, or cash, for the rest of its half hour. A refused tap ends nothing while the reader still asks for the payment, because it may ask for the chip next.
  - The client can stop it at the reader (`enable_customer_cancellation`). A sale or bill that is let go is taken off the reader too.
  - Whether a reader is on is only shown in the settings. When a card is asked for, Stripe's answer decides. A reader that still shows a payment of ours that is over is cleared first.
  - If the merchant disconnects Stripe while a card is asked for, staff are told to look at Stripe before they take money another way.
  - The reader is asked for one card at a time, and what another program shows on it is left alone.
  - The reader takes the whole of a sale or a bill. A tip is part of the sale, so the reader asks for none. A card held to it is not kept for later.
  - A key without the right to use readers still works for everything else.
- **Tap to Pay on the staff's phone, and pocket readers** (M9). They need Stripe's native SDK, so a small native plugin in the phone app **[check]**.

## Email → `MessageSender`

| Adapter | Service mail | Marketing |
|---|---|---|
| Cloudflare Email | yes | **no: its terms allow only transactional mail** |
| Resend | yes | yes **[check]** |
| Amazon SES | yes | yes, once Amazon has approved the account **[check]** |

Built so far: Cloudflare Email for all that people asked for, and Resend or Amazon SES for news and offers alone, so a complaint about an offer never stops a code to sign in with. What each needs is in [22](22-variables.md).

The studio picks Resend or Amazon SES for news and offers. SES costs least for each email. In return the studio needs an account at Amazon, which must approve it first, and SES takes no idempotency key. So a lost answer there means that the email is not sent again, by the rule below. It counts as failed, although it may have arrived. Each try then costs someone their email, so the rest waits five minutes, then ten, up to an hour, for a list as well as for the emails that send themselves. The same goes for three in a row that are refused. An email that was clearly not taken, because Amazon has too much to do or the account is paused, goes out later.

A company needs at least one. Marketing stays switched off until a sender that allows it is connected. If an answer is lost, a sender with idempotency keys is asked again with the same key. Without one, service mail is sent once more (two reminders are better than none) and marketing mail is not. Each marketing email has a one-click unsubscribe header and link, the postal address, and goes out only to people with a `granted` consent.

Delivery news: Resend signs what became of an email and sends it to `/hooks/resend` ([02](02-domain.md), *What comes back*). Amazon SES tells a topic of Amazon SNS, and that calls `/hooks/ses/<SES_NEWS_KEY>`. The key in the address is what shows that it is Amazon. Whoever learns it can only have us believe that an address does not work or complained, and a new key ends that. We do not check Amazon's own signature: anyone with an account there can have a topic sign, so it would show less, and it needs a certificate fetched from an address in the message. When the topic asks at first whether it may call, we say yes by ourselves. Cloudflare Email reports through a queue subscription for each sending domain. In self-hosting, the installer can add a tiny consumer Worker that passes them to `/hooks/<connection id>`. In the managed service the relay does it. Without it, mail still works, but bounces are not seen, and the health page says so. The consumer is one more Worker in the release, off by default.

## Push → `MessageSender` (`PushRelay`)

An iPhone or Android app can only be sent pushes with the app owner's keys. There is one Openmind app in the stores, so the keys are ours, and a self-hosted instance cannot have them. So we run a small **relay**, also free for self-hosters:

- The instance registers once and signs each request with its own key pair (ML-DSA-87, section 10).
- The phone gives its push token to the relay and gets back a random handle. The instance only knows the handle, bound to that instance.
- By default the push says only "You have a message from <studio name>", and the app fetches the text from the instance. The relay stores tokens and daily counts, not messages.
- A company with its own branded app uses its own keys through a direct adapter.

## Google Calendar → `Calendar`

Writes only in a calendar the app creates. Each event has a hash of its content, so nothing is sent when nothing changed. What is in it, and how a studio connects, is in [section 23](23-connections.md). Busy times from an instructor's own calendar are read as start and end only; that is not built yet. Every instructor also gets a private calendar link (`busy.rs`, `signed.rs` from PR 1), which needs no Google account at all.

Sign-in: Google wants a registered app. The managed service uses ours. A self-hoster registers their own, and could one day use the **broker** instead.

**The broker** holds the client secrets of our Google and Meta apps. It runs the sign-in and hands the tokens to the instance, sealed with the instance's public key for sealing (ML-KEM-1024, section 10). It refreshes on request and keeps no tokens. Whether each provider's terms allow this for self-hosted instances is a **[check]**. If not, self-hosters register their own app, with a guide.

## Google Drive → `Folder`

Makes one folder and writes tables in it, and can open nothing else there. The id of a file is asked for first and written down before the file is added, so a lost answer gives no second one. What is in it is in [section 23](23-connections.md).

## Instagram, Facebook and other networks → `SocialChannel`

Planning, approval, the queue, the feed and the inbox are in [section 14](14-marketing-hub.md). This is what the Meta adapter does:

- We keep the schedule. At the time, the effect makes the media container and saves its id in `container_ref`. Making one twice does no harm, since it is not public. When it is ready, the effect publishes it. The publish call cannot be repeated safely, so its `resend` is `Never`; `find` looks through recent posts to settle a `Maybe`.
- Media needs a public address while Meta fetches it. We use a signed file link that works for one hour.
- A company needs a professional account. Our app needs Meta's review before other companies can use it, which takes time, so it is started early (milestone 0).
- The likes and views come back daily, and the link carries campaign tags, so bookings from a post are counted.

## Video → `VideoHost` (Cloudflare Stream)

Built, described in [section 26](26-video-live.md). In short:

1. The Worker asks Stream for a place for one file. The browser sends the file there itself, in parts, and goes on after a lost connection or a closed page. No key leaves the Worker, and no byte of the video goes through it.
2. An effect, `FollowVideo`, asks how it is doing until it is ready.
3. Every video needs a signed pass to play. The Worker asks Stream for one after it has checked who may watch.

It uses the REST API with a key of its own, because the `worker` crate has no binding for Stream.

**Later: the original file in R2 too,** so that a company can change video host or hosting mode without asking Stream for each file. It costs extra storage. How far someone watched comes later as well.

## Live rooms → `RoomHost` (Cloudflare RealtimeKit)

- **Webinars and meetings** are built ([section 26](26-video-live.md)). Everyone gets a pass of their own when they come in, never before. The record of the room is read afterwards.
- 90 days later `forget` removes the guests at the provider, and only counts remain.
- **Classes of the schedule online, and a broadcast** (one teacher, very many viewers, a Stream live input) come later. A pass is then given only to who booked, and being there marks attendance.

## Newsletter tool → `Audience` (Mailchimp)

For companies that want to keep it. People with consent, with their name and language, go there. Unsubscribes come back and change our consent row ([section 23](23-connections.md)). The seam has no "add without consent" call.

## SMS → `Texting` (Twilio)

An option, built in M7: the studio connects its own Twilio account and pays for it. In the United States, texting needs a registered sender and clear consent, so it has its own consent row and is off by default. What is sent and when: [section 24](24-everyday-needs.md).

- **Keys:** the account, an API key with its secret, and the messaging service that holds the numbers. They are tried before they are kept, and the service has to belong to the account. If the registration as a sender cannot be read, the page says so, and texts go all the same. The secret is sealed.
- **Sending:** Twilio drops no repeats, so each text is written down as on its way first and sent once. If the answer is lost, it is not sent again. The email went out anyway. Texts go after everything else that is due, and one waits 5 seconds at most, so a slow Twilio holds up no sign-in code for long.
- **Answers:** if the messaging service has no address for incoming messages yet, ours is set. One of another program is never replaced; the page then shows ours, to write it there by hand. The address holds a mark that only we can make (HMAC-SHA-256). We do not check Twilio's own signature, because it uses SHA-1. Whoever knew the address could only end texts, never read or send any.
- **Someone who stopped at Twilio** (error 21610) becomes a no with us.

## Text models → `TextModel` (OpenRouter)

An option, built after M8: the studio pastes its own key and picks a model. It serves the front desk that answers and the help with writing. What may be sent there: [section 24](24-everyday-needs.md).

## Mindbody and Arketa → `OldSystem`

Read only. No write call exists in these adapters, so Openmind cannot change the studio's old system. An adapter signs in, answers one question at a time (`Want`), and gives rows by `Field`, so nothing behind it knows whose words they were. It also checks and reads the signed notices that the system sends by itself. Mindbody is built, against a made-up one. Arketa is read from files. Section 8.
