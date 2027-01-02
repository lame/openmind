# 13. Open points

## Choices for Ryan

None of these stops milestone 0. Each has a default that the plan uses until he says otherwise.

| Choice | Default in the plan | Needed by |
|---|---|---|
| License | **Decided by Ryan:** nobody else may host it as a service. Elastic License 2.0 does that, with no end date, and lets studios host it for themselves. The small packages for a studio's own website (`sdk`, `edge`, the examples) are better under MIT, so any site can use them. Outside contributors would need to sign an agreement first. A lawyer should read it before the first outside studio | Done; MIT packages at M6 |
| Who keeps the `ROOT_SECRET` of each managed company | **Decided by Ryan on 2026-12-31:** the control plane keeps a copy that only an offline key opens, and the operator keeps that key ([09](09-hosting.md)) | Done; the operator makes [the key](../offline-key.md) before the first real company |
| Who is the first pilot | One real studio, with its owner's agreement | M4, for real sample exports |
| Name, domain and store accounts for the shared app | "Openmind", if the name is free. Not checked | M5 |
| The exact price of the managed version | Decided outside this repository | M5 for the pilot, M12 for all |
| Which networks after Instagram, Facebook and Google Business | TikTok, YouTube, Threads, then Pinterest and LinkedIn. X and Bluesky if a studio asks | M8 |
| May an owner let an agent send or charge small amounts without asking each time | Yes, off by default, with daily limits the owner sets | M7 |
| Sell video and online group classes inside the iPhone app | No. On the web only | M10 |
| May a visitor pay with a saved card without leaving the studio's site | **Decided by Ryan, 2026-12-26: yes,** with a fresh emailed code typed in the payment box each time (section 19) | Done |
| Signing a waiver on the studio's own site | No. A link to the hosted page, after paying. It is asked for after booking and stops nothing. If a studio may one day demand it before booking, its new clients have to leave the site for that step | M6 |
| Which signatures an ID token for a website may have | `HS256` only, because RSA and elliptic curves do not withstand a quantum computer. Programs that insist on `RS256` cannot sign people in with an instance then. Allowing it for websites would be one more exception in section 10 | When a studio needs such a program |
| Whether someone with an old browser, whose connection a quantum computer could open later, may still come in | **Decided by Ryan, 2026-12-31:** staff may not, clients are warned. Whether clients are refused too is decided later, by the share that each studio sees in its settings (section 10) | When the share of clients is small. Before that, look on a real Cloudflare account whether it names the exchange, also behind the managed service |
| Our payment box, or Stripe's form directly in the site | Our box, with Stripe's form in it. It always shows the true price and terms. Stripe's form alone would give the site more freedom | M6 |

## Checked, with source

Checked on 2026-12-25 in Cloudflare's documentation: Durable Object SQLite limits, alarms (one per object, at least once), 30-day recovery; Workers for Platforms prices, unlimited scripts, no gradual rollout, `caches.default` off; 500 Workers per paid account; Deploy button needs a public repository and creates R2 and Durable Objects; Stream binding with signed tokens and upload from a link; Cloudflare Email is for transactional mail only; Queue subscriptions for mail events; Cloudflare for SaaS on ordinary plans.

Checked in the `worker` crate 0.10 source: SQLite storage with `transaction_sync`, alarms, hibernating WebSockets. Not there: Workflows, recovery bookmarks, the Stream binding.

Checked by running: `schema.sql` and `control-schema.sql` load with all references resolving; the Rust blocks in section 4 compile; clippy's complexity lint stops a function over the limit.

## Tried in milestone 0

On 2026-12-25 and 26, in Cloudflare's own runtime (`workerd`) on one machine, not on Cloudflare. `tests/worker` repeats each of these on every change.

| Question | Answer |
|---|---|
| (a) A Rust Durable Object with alarm, sleeping WebSocket, and `transaction_sync` that undoes on our own error | **Yes, all three.** A socket and its tags outlive the object's sleep. Our error comes back unchanged and nothing is left |
| (b) Recovery bookmarks through the raw binding | **Asking for one works,** and one is kept before each upgrade that changes the database. Reading the database at one works in a real account. Going back to one was not tried |
| (f) TypeScript 7 with `typescript-eslint` | **Not yet.** Version 8.77 stops before 6.1, so we use 6.0.3 |
| (g) What a panic does | **It fails every request that is on its way to that object, not only its own.** The next request gets a new copy, and what was saved before is there. A write in the same moment as the panic may be kept or lost, though its request failed, so a client asks again with the same key. `worker-build --panic-unwind` would keep it to one request, but needs nightly Rust. So we stay on stable, and the lints refuse what can panic: `unwrap`, `expect`, `panic!`, indexing and unchecked arithmetic |
| (h) Size and start of the wasm Worker | **About 4,430 kB compressed** on 2027-01-01. Each new action adds about 4 kB. CI refuses more than 4,800 kB compressed. It was 4,200 and then 4,500 until 2027-01-01, and was raised twice: what v0.1 still lacks needs the room, such as clearer screens, computers at the front desk and photos, nothing cheap is left to take out, and nothing that we know of gets worse by it. That is our own limit, so that a jump in size is a decision. Cloudflare's are 64 MiB before compression on every plan (none after it since 2026-09-04), and one second to start. The size does not decide how fast it starts: on our machine, builds of 10.4, 11.6 and 12.9 MB all answered their first request after 31 to 34 ms, and one of 16.7 MB was no slower. At Cloudflare it starts in 45 ms, measured on 2027-01-01 ([#131](https://github.com/lame/openmind/issues/131)). The space is in many small functions, the largest about 2%: about four fifths is code, and in the rest the largest parts are the descriptions of the actions for agents (90 kB), time zones and SQL. The release is built for size (`opt-level = "z"`); only what packs, locks and signs many bytes, and hashing passwords, is built for speed. Everything for size alone would take off about 20 kB more, but a backup would take twice as long. Smaller settings of `wasm-opt` took off 39 kB, and 11% before compression: about half from `--enable-gc`, which joins functions that are nearly the same, and half from `--low-memory-unused`. They add a few seconds to a build of minutes. In two short load tests of each build, answers were no slower. Tried and not worth it: `opt-level = "s"` (400 kB more), no inlining in LLVM (30 kB more), and a second round of `wasm-opt` (1 kB less) |
| (j) Whole numbers from JavaScript in STRICT columns | **Exact, up to 2^53 - 1 either way.** A larger one is refused before it is written |
| (k) `rmcp` 3.17 in wasm, with the conformance tests | **We write our own small part instead.** The HTTP server of `rmcp` starts tasks and timers of Tokio, which has no runtime in a Worker (read in its code, not run). Ours is `crates/app/src/mcp.rs`. It speaks 2026-07-28 and greets 2025-11-25. `tests/worker/mcp.test.ts` runs 7 scenarios of the official tests: 5 pass whole. In the other two, the checks that fail need tools made for those tests, or prompts and resources, which we do not have yet; the test names each one |
| (m) Hook times | **17 s for all gates with a warm cache, 102 s with an empty one**, on 4 cores. The budget is 90 s warm, so all tests stay in the hook. The tests of the hooks take minutes and stay in CI |

One surprise: the platform counts index entries as written rows. So a statement's row count comes from SQLite's `changes()`.

## Waits for the outside accounts

Ryan decided on 2026-12-25 to go on without them for now. Until then these stay unproven:

| Needs | What it would show |
|---|---|
| A Cloudflare account for Openmind | The shell on a deployed Worker; going back to a bookmark; (c) an object with alarms in a Workers for Platforms namespace; (d) the deploy button; (i) Workers Cache, also in a namespace; the real start time |
| The same, with a domain | (l) sign-in and the payment box on a site at `www.` and at an unrelated address, in each browser and in-app browser |
| Apple and Google developer accounts, and real phones | (e) the app with push |
| Stripe, Meta, Google, Mindbody and Arketa accounts | Everything in the table below that names them |

## Not confirmed yet

Provider pages for Stripe, Mindbody, Arketa, Apple and Meta could not be opened from where this was written, so these rest on search summaries or general knowledge. **Each must be read at the source before the code that depends on it.**

| Point | If it is wrong | When |
|---|---|---|
| Alarms and Rust Durable Objects work inside a Workers for Platforms namespace | Managed instances become ordinary Workers, across several accounts when there are hundreds. That needs another `Host` | Before the first real company |
| Cloudflare's API as the managed service uses it: uploading a Worker with its files into a namespace, Durable Object migrations there, secrets, deleting a bucket that is not empty, and use through GraphQL. Read in its documentation, tried only against a made-up one | `crates/cloud/src/cloudflare.rs` is corrected | Before the first real company |
| Alarms reach the promised pace while requests are busy | Move the effect runner into a second object | M1 |
| Stripe Connect: direct charges with Stripe setting the processing price and no platform cost; existing accounts can be connected; saved cards stay usable when a studio leaves | Platform costs become a metered cost like any other. The port stays the same | M0, with Stripe |
| Stripe's approval of the platform; terms and sales tax on our invoice | Managed studios paste a restricted key, as self-hosted ones do | M5 |
| Stripe: creating webhook endpoints with a restricted key; that both keys of an account name it in the same place; the adapter, written from the types of Stripe's own library, against a real test account | The person pastes the webhook secret; the adapter is corrected | M3 |
| Stripe's card readers: a restricted key may use them; what a reader does with a card while its payment is cancelled; how soon it says that it is off; whether it goes on by itself after a refused tap, as we take it, or stays on the payment until we clear it; that a payment by its card is paid back like any other. Interac cards in Canada are not asked for yet, because Stripe pays them back only at a reader. Read in the types of Stripe's own library, not tried | Staff type the amount into the studio's own card machine, as before | M7, with a real reader |
| Stripe's form in our frame in a studio's page: works without cookies across sites; Apple Pay and Google Pay there (Stripe's pages, by search, ask for `allow="payment"` and for both addresses to be registered, and Apple Pay needs Safari 17); the bank's check in a small frame | Stripe's form goes directly into the site, or the person pays on the hosted page | M6 |
| Payments from a site: with `confirmation_method: manual` no browser can confirm one, not even with the client secret and the id of a saved card. Stripe's form without a PaymentIntent, its ConfirmationToken made in our frame, and `handleNextAction` there. Read in the notes of Stripe's own libraries, not tried | No saved cards in the box, and no intent with a customer on a site: memberships are then bought on the hosted page | M6, before the box |
| Registering each origin for Apple Pay and Google Pay: whether a restricted key may, and whether Apple wants a file at the site's address | The box offers cards only on that site | M6 |
| The renewal cookie of `book.` in Safari: 30 days, or 7 when `book.` points to another company's servers | People sign in again after a week | M6 |
| Card-industry rules for a site that shows the box: which questionnaire, and what the studio must confirm about scripts | The hosted page is advised for studios that cannot confirm it | M6 |
| Wix, Squarespace, Webflow, GoDaddy, WordPress.com: which plan takes code, whether it runs in the page or in a frame, and at which address | That builder gets a link to the hosted page | M6 |
| Mindbody: price and daily limit of calls, app approval by the studio, which lists exist, contents and price of the full export | More comes from files; the estimate screen changes | M4 |
| Mindbody's API, tried so far only against a made-up one: the names of the fields of private sessions and sales; whether the `ServiceId` of a visit is the number of the client's pass; how a pass without a limit shows what is left; whether a booking that was cancelled early is still in the list; whether uses are already taken off for bookings to come. Of its notices: whether a cancel also sends the notice of the new status, which alone says if it was late; whether the number of a booking in them is the `Id` of the visit in the list; whether their time is that of the booking; whether a studio can have a second subscription | The adapter is corrected; that part comes from files | A real studio is read |
| Arketa: fields and paging of the Partner API; credit and gift cards only in reports; who controls the Stripe account | More comes from files; clients re-enter cards | M4 |
| Both: whether their terms limit using the API to move away | Use files the studio exports itself | M4 |
| Workers Cache works inside a namespace | The front door caches | M0 spike |
| The wasm Worker starts fast enough on Cloudflare | Split the edge part from the object into two Workers | M0 spike |
| A wait while the books are counted at night, one merchant at a time. In plain SQLite on our own machine about 5 seconds for a million visits and a million entries | Count only what changed since the last closed month | An instance of that size |
| The nightly backup of a very large database ends within the 15 minutes that Cloudflare gives a timed task. On our own machine 1.5 GB took 77 seconds and 46 seconds of computing, of which a task gets 5 minutes. So 10 GB may come near | Go on in the next task where this one stopped | The first real instance, or before a company passes 5 GB |
| ML-DSA passkeys of a real password manager or phone. Tried with the test device in Chromium 159 only; that the built-in ones of Apple, Google and Windows do not make them yet comes from articles, not from the makers | They keep getting the older kinds | When such a device is at hand |
| The installer checks signatures with `@noble/post-quantum`, because Node knows ML-DSA only from 24.7 on, and people have older ones. Its author says that nobody independent has audited it yet | Node's own check, once 24.7 is old enough to ask for | M12 |
| Assistants in use support the newest MCP version and metadata-document clients | The version before, and clients registered by an admin | M1 |
| Apple: in-person classes by card; online group classes and recorded video need in-app purchase; links out allowed in the US | `sale_route` data changes | M9 |
| Apple and Google: one app for many studios, with a studio picker | Branded apps come sooner | M9 |
| Sign in with Apple: the form it posts, the signed note in place of a secret, `nonce` and PKCE. Google's own list of addresses was read at the source, Apple's was not | Apple stays off; the emailed code and passkeys do the same | Before Apple is turned on |
| Google's rights: whether `calendar.app.created` and `calendar.freebusy` count as sensitive, what the review wants, the limit of 100 people before it, and that an "internal" app needs none. From search results; Google's pages could not be opened from here | The page keeps its warning longer; the calendar link needs no right at all | Before the managed service offers it |
| The Google and Mailchimp adapters, written from the types of their own libraries (`@googleapis/calendar` 20.2, `@googleapis/drive`, `@mailchimp/mailchimp_marketing` 3.0), against real accounts. At Mailchimp above all: that `last_changed` is when someone left, what a write to an archived member does, and that `sort_field=last_changed` works for members. At Google Drive: that an id made beforehand is taken for a folder and a table too, that adding it twice answers 409, that a file's content is replaced with `PATCH`, what a file in a folder that is in the bin says of itself, that `supportsAllDrives` lets us go on after a person moved the folder to a shared drive, and which reasons a no about one file has. When restoring a backup is built: a file added after that backup is not known in it, and would be added a second time | The adapter is corrected | When there are accounts |
| Whether Google takes new booking partners for fitness classes, with booking inside Maps, and on what terms; what Wellhub asks of a booking system | The studio puts its booking link on its Google profile, which needs no approval | Before either is built |
| Intuit's questions before real companies can connect; Zoom's review | They come later, or the studio sends files | Before each adapter |
| Google and Meta: a sign-in broker for self-hosted instances | Self-hosters register their own app | M5, M8 |
| TikTok, YouTube, Threads, Pinterest, LinkedIn, Google Business: access, audits | The hub plans and reminds; a person posts | M8 |
| Cloudflare R2 keeps and gives pictures. Tried with Cloudflare's own local program, not at Cloudflare | An S3 bucket behind the same port | M8 |
| The limits in `core::social`: length of texts, seconds of video, number of pictures, posts in a day. They come from search summaries of 2026-12-26; where two pages differ, the smaller one is used | One table changes | Before each network's adapter |
| How each network shows a post, `Look` in `core::social`: the letters before "more", and the shapes of pictures. They come from guides by others of 2026, as the networks publish little. Least sure: 80 letters at Google Business (one source), how Pinterest and YouTube show a text in the feed, and the shapes at Threads and LinkedIn | One table changes; the preview says that it is only rough | When a real account exists: post once at each network and compare |
| Whether keeping the campaign tags in a browser tab until sign-in needs consent somewhere, such as in the EU. They hold no id, and are gone with the tab | They are kept only after consent there | Before the first studio in the EU |
| Meta: scopes, daily limit of posts, reel rules, comments | Fewer post kinds | M8 |
| Resend: that its terms allow news and offers sent one by one; the adapter, written from the types of its own library, against a real account; that its answers mean what we take them for; that its webhook signs as Svix describes, and calls an address that is gone `Permanent`; and whether we can take an address off its list of those it sends nothing to, once it works again, which needs a key that may do more than send. Its own pages could not be opened from here | Another provider behind the same port | Before the first email to a group |
| Amazon SES: the adapter, written from what Amazon's own library `botocore` knows of its interface, against a real account; that a name or address that is not verified is refused with the words "not verified"; that a topic of Amazon SNS sends what its guide shows, and is confirmed by a plain request. The signature of a request is the same as that of `botocore`. Amazon's own pages could not be opened from here | Resend, behind the same port | Before the first email through Amazon |
| Amazon S3 for the [ledger](31-ledger.md): the adapter, written from what `botocore` knows, against a real bucket with locks; that a policy can refuse whoever does not ask that a name is new; and how long a change takes to get there. The signature of a request is the same as that of `botocore`. Amazon's own pages could not be opened from here | Another company that speaks the same language, behind the same port | Before an installation relies on it ([#219](https://github.com/lame/openmind/issues/219)) |
| Emails to groups in a very large company: the count of a group took 0.2 to 1.5 s for 100,000 people with 600,000 to 2 million bookings on our own machine, and everything else waits meanwhile. The list of emails counts its people each time it is read. With a slow email service, a code to sign in can wait for a batch, about 40 s at worst | Counts that are kept, and a runner that sends several things at once | Before a company of that size |
| Emails with pictures were never opened in a real email program, nor sent through a real account at Resend or Amazon | Words alone, which every email carries beside its page | Before the first email with pictures. A test to oneself shows it |
| A backup that is put back brings back what a picture's people had said at that time. If they changed their mind since, websites and emails show it again until someone notes it once more | The restore carries that over, as it does a no to news | Before a studio puts back a copy on its own |
| Bringing a friend: someone who makes a second account with another address passes for new. They must buy and come for the client to get anything. The client gets no email about the credit. A friend whose first visit is free brings the client nothing | A limit for each client; a message | If a studio sees it misused |
| Discount codes in marketing: a visit to a page of a studio's own site passes `discount` on only if that site does. Two merchants of one company can have a code of the same name; a link then brings the name, and the merchant that the client buys from decides. Adding up all codes took about 0.2 s for 30,000 sales with a code | A link names the merchant too; sums kept by day | When a company has several merchants, or after about 100,000 such sales |
| Whoever approves an email that an assistant proposes to send sees its name and time, and finds the words and the number of people under Marketing | The proposal shows them itself | Before assistants send for a studio |
| If the address of one person becomes that of another while an email goes out, that address can get it twice | A key by address | When it happens |
| Restoring and going back worked in a real account on 2027-01-01, also over a step of the database, with 624 bookings and 2,209 paid orders ([the trial](../trial-at-cloudflare.md)). Not tried there: rollback over versions with other secrets, going back to a bookmark, and a restore of a large database within the time the platform gives | A new instance beside the old one, filled from the bucket | Before anyone hosts a real studio |
| After a restore, connected apps may ask for a new sign-in, because some services change the key at each use and only the newest works | Said to the person after the restore | When it happens |
| A backup that is put back shows a client's photo again that was removed since, if the [ledger](31-ledger.md) still has it. A photo that was added since stays in the bucket, where nobody sees it and nothing deletes it ([#297](https://github.com/lame/openmind/issues/297)) | Staff remove it once more. The restore carries removals over, and clears what no record names | Before a studio with photos puts back a copy on its own |
| Files that were deleted after a backup are missing after its restore | Files are kept 30 days after nothing shows them | Before studios with many files |
| Worker Previews at Cloudflare for test deployments: that a Preview reaches the live Worker by a service binding, that its address has the form we read its name from, and that it takes the part `previews` of our settings as it is. Read in Cloudflare's documentation of 2026-12, and tried with two Workers in its local runtime | The values are given to each Preview with a command | Before the first test deployment |
| Cloudflare Stream and RealtimeKit: nothing was tried with a real account. The adapters follow the types of Cloudflare's own libraries and what an earlier project learned from both. Least sure: that Stream takes an upload address from a browser on any origin, that its player starts inside our page under our rules, and that the kit joins, asks for the stage and shows captions with the settings of our roles. The room was tried in Chromium with a stand-in for the meeting | The adapter or the rules of the page are corrected | Before the first studio adds a video or plans a webinar |
| The live room in Safari, in Firefox and on a phone; a webinar with 500 guests | Fewer seats, or the room at another address | The same |
| `@cloudflare/realtimekit-ui` and `@cloudflare/realtimekit-virtual-background` name no licence in their packages; `@cloudflare/realtimekit` names Apache-2.0. We serve the files as they are | Ask Cloudflare. Without the first the meeting needs a screen of our own; the second is only for backgrounds | Before a release that others host |
| The meeting kit brings an old `uuid` with a known fault: a missing check of length when it writes into a buffer that it is given. The kit does not use it so, as far as we saw. There is no newer kit | An override of the version | With each new version of the kit |
| What a guest of a webinar agreed to about news is kept word for word in the list of guests, and is deleted with it after 90 days. On the person stays that they said yes at a sign-up, and when | The words are kept with the consent | If a studio has to show them later |
| Signing up for a webinar has no check against robots. What there is: 30 requests a minute from one network, seats, names of letters only, and at most five emails to one address for each webinar | Turnstile, which the website interface needs too | Before the first public webinar |
| Turnstile in the payment box: Cloudflare's public test keys were tried on 2026-12-31, with its real address and script, in a frame and under the rules of our page. Not tried: a widget of one's own, and what a person has to do in it when Cloudflare is in doubt | The two keys taken out again: then nobody is asked | Before the first studio that sets the keys |
| Someone who watches a video can share its address until the pass runs out, which is an hour after the length of the film | A shorter pass that the page renews | If it is misused |
| Twilio: nothing was tried with a real account. The adapter follows the types of its library and search results of 2026-12. Unproven: that an API key may read and change the messaging service, that the state of the registration reads as we expect, that the messaging service names its account, and that answers arrive as a form | Another provider behind the same port | Before the first studio connects one |
| Twilio: terms, prices, sender registration | Another provider behind the same port | Before the first studio connects one |
| Whoever turns on texts could type the number of someone else. That person gets one text, which says how to end them | A code by text first | If it is misused |
| A class of the early morning is moved to another day during the night before: the text waits until 8:00, too late for whoever sets out. The email goes at once | Texts know the time from before | If it goes wrong |
| If staff change a client's number, texts go to the new one without a new yes | The yes is kept with the number | If it goes wrong |
| OpenRouter: which providers keep nothing, limits for each key, tools with the models on offer | Another provider behind the same port | Before the front desk |
| The laws and network rules that [section 24](24-everyday-needs.md) marks **[check]**: fees charged to a saved card, card fees passed on, asking for reviews | That part stays off where it is not allowed | Before each part |

## Main risks

| Risk | What we do |
|---|---|
| The scope is large | Each milestone is useful alone. The pilot is after M7, not at the end. The hub, video and hosted sites are not needed for it |
| Rust on Workers has fewer users than TypeScript | The `worker` crate is named in three crates only. Rules, SQL and adapters are ordinary Rust and could move |
| One object per company is a bottleneck | Load test in M1, short job steps, a known way to split |
| Wrong books | Journal checks each night, an accountant's review in M7, "management accounts" wording |
| Old systems export bad data | Named problems on each row, rehearsals, zero-difference report |
| Self-hosted instances fall behind | One-click upgrades, 12-month support window, feature lists |
| An agent makes a costly mistake | Previews, change sets, daily limits, approval, history with undo |
| Networks change or refuse access | Each is one adapter; the reminder way always works |
| Commit hooks get slow and are skipped | A time budget, measured in CI |
