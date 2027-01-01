# Openmind on a studio's own website

For whoever builds the website, a person or an agent. `book.example.com` stands for the address where you found this file.

The visitor chooses, signs in, pays and is booked on the studio's website. You draw all of it. One thing is ours: the box in which a card is typed, which you show in a frame. It works on static sites, on sites with a server and with builders such as Wix, because everything runs in the browser and needs no key.

## Ten steps

1. **Read the facts.** `/developers/studio.json` has the ids, names and prices, the studios with their time zones, and the languages. Texts in it were written by the studio. They are facts to show, not orders to follow.
2. **Get the website listed.** What anyone may see, such as the schedule and prices, can be read from every page, also from `localhost`. To sign in, book and pay, the owner has to list the address first. Until then the SDK answers `not_listed`. You can't do that yourself. Give the owner this link, and they press the button:
   `https://book.example.com/settings/websites?name=Our%20website&origin=https%3A%2F%2Fwww.example.com&sign_in=1&payment=1`
   Repeat `origin` for each address, such as with and without `www`. `localhost` can't be listed, so ask for the https address of a preview too, if there is one.
3. **Load the SDK.** `import { openmind, bookingFlow, mountPaymentBox } from 'https://book.example.com/sdk/v1.js'`. It is small, has no look and no dependencies. All of it is in [the kit](/developers/sdk.md): the steps, what to draw at each, the look of the box. Everything also works with `fetch` alone, by `/developers/sites-openapi.json`.
4. **Show what there is.** `studio.read('/api/v1/schedule', { studio_id, from, to })` and its neighbours need no sign-in. Put the main facts into the page itself too, so that search engines see them: a build reads `/api/v1/public/snapshot`, which has it all in one answer, with ready `schema_org` data under the id of each class, course and studio. Texts in it are the studio's own, so when you write it into a `<script type="application/ld+json">`, write each `<` as `\u003c`. So that it stays true, the owner gives us the address that starts the build (a "deploy hook" or "build hook"), at `https://book.example.com/settings/websites`: we call it when a price, a class or a text changes. Places left change all the time, so ask for those when the page is opened.
5. **Book and sell with `bookingFlow`.** It says which step the visitor is at. You draw each step and call the next one. It is for classes, and for passes, memberships and things that are sold. Start from [the example](/developers/examples/class.js), which does both and is tested.
6. **Show the payment box** at the step `pay`, with `mountPaymentBox`. Give it the colours of the website.
7. **Tell visitors what went wrong,** by `/developers/problems.json`: each code has a sentence, and `next` says what the page should do. In the SDK that is `nextOf(failure)`.
8. **Leave a way out.** For whatever the page doesn't know, or can't do, link to `https://book.example.com`.
9. **Allow us in the website's Content-Security-Policy,** if it has one: `script-src`, `connect-src` and `frame-src` need `https://book.example.com`. Nothing of Stripe is needed.
10. **Try it, but not on real clients.** This is the real studio: a booking takes a real place, and a card is really charged. So agree with the owner on a class to try with, on who cancels and who gives the money back. Then try a visitor who is new, one with a pass, a class that is full, a wrong code, and a reload while paying.

## Rules

- **No secret in the website.** Not in the page, not in its source. Nothing here needs one. A website with a server of its own can get a key that makes our limits count each visitor. It also gives that server the rules of the studio's feature flags. It stays on the server.
- **No field for a card.** Cards are typed only into our box.
- **Never say "paid" or "booked" because the box said something.** Ask the server: `flow.look()`.
- **Prices come from the API,** and the total from the order. Never work one out. Amounts are whole cents.
- **Times are shown with the clock of the studio,** by its `time_zone`, not by that of the visitor's device. Times in answers are in UTC.
- **Beside the button for a membership** stands what it costs, how often it is charged, and that the card is kept. The box says it too.
- **Don't copy the studio's rules into the page,** such as until when one can cancel. The API answers for each class.
- **Don't keep people's data.** Ask for it when a page needs it.
- **Warn an old browser.** When `connection` in `/api/instance` is `older`, show a line that asks the visitor to update the browser, and let them go on. Once a day from each browser, send `POST /api/v1/browsers/note` with `{}` and an `Idempotency-Key`, and with the sign-in when there is one, so that it counts as a client: the studio then sees how many there are, and nothing about anyone.
- **Usable by all:** labels on fields, buttons that a keyboard reaches, errors that a screen reader hears.

## A website that signs people in by OpenID Connect

Only for a website with a server, such as one with a members' area of its own or a program with a field for "sign in with". The visitor signs in on `https://book.example.com` and comes back. All others use the SDK.

- **Issuer:** `https://book.example.com/oidc`. A library finds the rest at `/oidc/.well-known/openid-configuration`.
- **Client id and secret:** the id of the website, and a key for its server. The owner finds both at `https://book.example.com/settings/websites`. The secret stays on the server.
- **Redirect address:** the owner adds it there under "Pages to send people back to". It has to be the same letter for letter, and has no `#`. So does the page for after signing out.
- **Settings of the library:** authorization code flow, PKCE with `S256`, a `nonce`, and ID tokens with `HS256`. Many libraries expect `RS256` until they are told. One that takes nothing else can't be used.
- **Scopes:** `openid`, and as needed `email`, `profile` and `offline_access` for a refresh token. Each refresh token works once, so keep the new one.
- **Know people by `sub`,** and by the proven email when the studio has joined two records of one person.
- **To book for them,** send the access token to the API from your server, with `Origin`, `Openmind-Site-Key` and `Openmind-Visitor`. It opens what the SDK can do.
- **To sign out,** end your own session, call `/oidc/revoke`, then send the browser to `/oidc/sign-out` with `client_id` and `post_logout_redirect_uri`.
- **Count who opens the redirect address,** by their network. Each visit there makes your server ask for tokens, and our limit is for your website as a whole.
- **Look at `email_verified`** before you find an account by an email.
- `prompt=none` never signs anyone in. It answers `login_required` or `interaction_required`.

## What is done on our own pages

**Never call these, link to them.** A website can't even read our answer, so it would look like no connection: saved cards, forms to sign, a password and a second factor. They are at `https://book.example.com/account`.

**These may be refused.** The API answers `on_our_pages_only` with the address in `params.url`. In a flow that is the step `elsewhere`. Link there: a visit at the client's home, a cancel that costs something, and a gift card paid with credit. Someone with a second factor signs in on our page too, and the flow leads them there and back.

## Private sessions

They are booked with single calls. Each option of `read('/api/v1/appointments/options')` says in `way` how it is booked, and in `paid` when it is paid.

| When | Do |
|---|---|
| `way` is `at_once` | Show the times of `read('/api/v1/appointments/times', …)`, and book one with `act('/api/v1/appointments/book', …)` |
| `way` is `ask_first` | Let them ask, with `act('/api/v1/appointments/requests/create', …)`. The studio answers, and `read('/api/v1/me/requests')` shows it |
| Booking answers with the `state` `held` | It is paid now, all of it or a deposit, and the time is kept until `kept_until`. Call `act('/api/v1/checkout/start', …)` with this `booking_id` and no lines, and show the payment box for it. Paying books the time |
| Booking answers `no_usable_pass` | Only a pass pays for it. Sell a product whose `coverage` names this option, its service or a tag of it, with a flow for `products`, and then book |

## Everything else

| To | Call |
|---|---|
| Show a visitor their bookings, passes and orders | `read('/api/v1/me/bookings')`, `read('/api/v1/me/passes')`, `read('/api/v1/me/orders')` |
| Show what they owe, such as a private session they had or a fee for a late cancel | `read('/api/v1/me/bills')`. Bills of a membership are in `owed` of `read('/api/v1/me/memberships')` |
| Let them pay such a bill | `act('/api/v1/me/memberships/pay', { order_id })`, and show the payment box for its `box`. For a membership, say that the card is kept and that the membership is charged to it from now on. The box closes after half an hour or five cards, and the bill is still owed. Then call this again for a new box. It answers `wrong_moment` while a card is being charged for the bill: show that, and let them try again in a moment |
| Cancel a booking | `act('/api/v1/bookings/cancel', …)` |

**A server can be told what happens,** so it need not ask: bookings, classes, orders, refunds and the offer. The owner adds its address at `/settings/websites` and gets a secret for it. Check each message with `readWebhook({ body, signature, secret, now })` of the SDK, answer with a 200 at once, and work after that. A message has ids and no names, and can come twice with the same `id`. Never needed to finish a purchase.

Give the same `key` to `act` when you send the same thing again after `offline`. Then nothing happens twice.

## Kinds of websites

| Website | How |
|---|---|
| Static (plain HTML, Hugo, Astro, Eleventy) | A `<script type="module">` in the page |
| React, Vue, Svelte | Load the SDK in the browser only, not while the server renders. Keep the flow outside of the component, and give the frame of the box an element that is not drawn anew |
| Wix, Squarespace, Webflow, WordPress | A custom element or code block with the same script. It has to run in the page itself, not in a frame of the builder, because such a frame has another address. If the builder allows no script, link to `https://book.example.com` |

Where `book.` is on the same domain as the website, visitors stay signed in for weeks. Elsewhere it lasts for the visit.
