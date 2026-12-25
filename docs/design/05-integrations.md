# 5. Connections, one by one

Each adapter is one module in `crates/adapters` with the same parts: a `Profile`, answer structs, a connection type that alone knows addresses and sign-in, and the implementation of one port. Facts marked **[check]** come from search results or older knowledge and must be confirmed on the provider's own page before that adapter is built (list in section 13).

## Stripe → `Payments`

**Whose account.** Each merchant connects its own Stripe account with a restricted key, in both hosting modes. We are never in the flow of the money, and cards stay with the company.

**Set-up.** The person pastes a restricted key. The adapter checks each permission it needs with a harmless read, creates the webhook endpoint `/hooks/<connection id>` **[check]**. All services use this one address form, and stores the key and the webhook secret sealed. A key that can do more than needed is reported.

**Buying, step by step**

1. `StartCheckout` (one transaction): price the order with today's prices, hold the seat, write the order, a payment in `starting`, and the effect `StartPayment`.
2. The same request runs that effect at once. Stripe gets a PaymentIntent request with an idempotency key made from the payment id. Its id is saved. The page then reads the client secret through us from Stripe, so it is never stored.
3. The browser confirms with Stripe's own form. Card numbers never touch Openmind.
4. Stripe's webhook, or the browser saying "done", leads to `CheckPayment`. The adapter **reads the PaymentIntent from Stripe** and acts on that. A webhook is only a hint to look, so repeats and wrong order do no harm.
5. `SettlePayment` (one transaction): payment succeeded, order paid, lines fulfilled, passes given, booking confirmed, journal posted, receipt queued.

**When things go wrong**

| Case | What happens |
|---|---|
| Crash or lost answer in step 2 | Resent with the same idempotency key. After 23 hours the key may be forgotten by Stripe, so from then on we only look it up by the payment id in its metadata |
| Paid after the hold ran out, seats left | The booking is confirmed |
| Paid after the hold ran out, class full | The pass is still given. The person goes to the front of the waitlist, is told at once, and can take a refund in one tap |
| Paid, but the webhook never comes | The `SettlePayments` job looks at every payment that is not final after 2 minutes, then less often |
| The person leaves, or the hold runs out | `CancelPayment` cancels it at Stripe, so the old form can no longer take money. Only when Stripe says cancelled or failed does the order become void. If Stripe says paid, the order is paid, and the two rows above apply |
| Cancelled while the bank is still working on it | It cannot be cancelled now. The order waits for the final answer, and is refunded if it was paid |
| Another try while one is open | Refused by the rule, and by the `one_open_payment` index |

Memberships charge a saved method off-session. "Needs the customer" is treated as a failed try with its own message and a link. Fees and payouts are read from Stripe's balance list by cursor, never worked out by us.

**In person:** cash, check and "paid elsewhere" from the first release. Card readers come later, as a second implementation of `start`. Tap to Pay needs Stripe's native SDK, so it needs a small native plugin **[check]**.

## Email → `MessageSender`

| Adapter | Service mail | Marketing |
|---|---|---|
| Cloudflare Email | yes | **no: its terms allow only transactional mail** |
| Resend | yes | yes **[check]** |

A company needs at least one. Marketing stays switched off until a sender that allows it is connected. Each marketing email has a one-click unsubscribe header and link, the postal address, and goes out only to people with a `granted` consent.

Delivery news: Cloudflare Email reports through a queue subscription for each sending domain. In self-hosting, the installer can add a tiny consumer Worker that passes them to `/hooks/email`. In the managed service the relay does it. Without it, mail still works, but bounces are not seen, and the health page says so. The consumer is one more Worker in the release, off by default.

## Push → `MessageSender` (`PushRelay`)

An iPhone or Android app can only be sent pushes with the app owner's keys. There is one Openmind app in the stores, so the keys are ours, and a self-hosted instance cannot have them. So we run a small **relay**, also free for self-hosters:

- The instance registers once and signs each request with its own key pair.
- The phone gives its push token to the relay and gets back a random handle. The instance only knows the handle, bound to that instance.
- By default the push says only "You have a message from <studio name>", and the app fetches the text from the instance. The relay stores tokens and daily counts, not messages.
- A company with its own branded app uses its own keys through a direct adapter.

## Google Calendar → `Calendar`

Writes only in a calendar the app creates, as in Mat & Maternity. Each event has a hash of its content, so nothing is sent when nothing changed. Busy times from an instructor's own calendar are read as start and end only. Every instructor also gets a private calendar link (`busy.rs`, `signed.rs` from PR 1), which needs no Google account at all.

Sign-in: Google wants a registered app. The managed service uses ours through the **broker**. A self-hoster can use the broker, or their own Google app.

**The broker** holds the client secrets of our Google and Meta apps. It runs the sign-in and hands the tokens to the instance, sealed with the instance's public key. It refreshes on request and keeps no tokens. Whether each provider's terms allow this for self-hosted instances is a **[check]**. If not, self-hosters register their own app, with a guide.

## Instagram, Facebook and other networks → `SocialChannel`

Planning, approval, the queue, the feed and the inbox are in [section 14](14-marketing-hub.md). This is what the Meta adapter does:

- We keep the schedule. At the time, the effect makes the media container, waits for it to be ready, and publishes. The publish call cannot be repeated safely, so its `resend` is `Never`; `find` looks through recent posts to settle a `Maybe`.
- Media needs a public address while Meta fetches it. We use a signed file link that works for one hour.
- A company needs a professional account. Our app needs Meta's review before other companies can use it, which takes time, so it is started early (milestone 0).
- The likes and views come back daily, and the link carries campaign tags, so bookings from a post are counted.

## Video → `VideoHost` (Cloudflare Stream)

1. The browser or phone sends the file in parts of about 20 MB to the instance Worker, which writes them to R2 as a multipart upload. A lost part is sent again; an upload can go on after the app was closed. One way in for every client and size, and it needs no extra keys.
2. `IngestVideo` gives Stream a signed link to the master, using the Stream binding. The binding is not in the Rust crate, so a small typed wrapper is written, or the REST API is used.
3. `VideoPlayback` checks access (public, members, a pass that includes video, staff), then returns a signed playback token for 2 hours. Videos need signed addresses from the start.
4. Progress is saved every 15 seconds and at pause.

**The master stays in R2.** So a company can change video host or hosting mode without losing its library. It costs extra storage, shown on the settings page.

## Live classes → `LiveRooms` and `VideoHost`

- **Interactive** (people see each other): Cloudflare RealtimeKit, following Mat & Maternity's `realtime.mjs`. Everyone gets a personal pass, issued only to a booked person, shortly before the start. Visits are read afterwards and mark attendance.
- **Broadcast** (one teacher, many viewers): a Stream live input. Its recording becomes a draft video.
- After `retention`, `forget` removes the guests' details at the provider, and only counts remain.

## Newsletter tool → `Audience` (Mailchimp)

For companies that want to keep it. One way only: people with consent, their name, language and tags. Unsubscribes come back by webhook and change our consent row. The seam has no "add without consent" call.

## SMS → `MessageSender` (Twilio)

Designed for, built after launch. In the United States, texting needs a registered sender and clear consent, so it has its own consent row and is off by default.

## Mindbody and Arketa → `SourceReader`

Read only. No write call exists in these adapters, so Openmind cannot change the studio's old system. Section 8.
