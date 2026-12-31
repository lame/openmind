# 16. Sites

A studio's own website is built by the studio, more and more often by an agent. It gets everything through the API and makes its own schedule, buttons and checkout. **We supply no widgets.** An agent makes a better element for one site than a widget with fifty settings, and the site keeps its own look and words. The one thing we put into a page is the **payment box**, because a card number must stay out of the site's reach.

| The site | Reads | Books and sells |
|---|---|---|
| **Static, own code:** Hugo, Astro, plain HTML | The snapshot at build time, places left from the browser | From the browser, on the site |
| **With a server:** Next.js, Workers, WordPress | From the server or the browser | On the site, from the server or the browser |
| **A builder that takes code:** Wix, Squarespace, Webflow, GoDaddy | From the browser, in an element that an agent writes | On the site, the same way |
| **No code at all,** or a cheaper plan of a builder | | A link to the hosted booking page |
| **Hosted by us** | Pages made in Openmind, by people or agents (below) | On the page |

A static site needs no server of its own: every step of a purchase can be made from the browser.

This section says what a site is and what may happen on it. The requirements, the exact calls and how it is proved are in [section 19](19-site-interface.md).

## One API

| Way | Used for | Why |
|---|---|---|
| **REST** (section 6) | Everything a visitor does: schedule, prices, sign-in, booking, every kind of purchase | The answer comes at once, and every language and agent can use it |
| **Webhooks out** (section 15) | News for a site's server: booked, cancelled, paid, refunded, class changed | A site must not have to ask all the time. They are never needed to finish a purchase, so a static site misses nothing |
| **Rebuild call** | A static site's build address, when something in the snapshot changed, at most every 10 minutes | It is the webhook for a site without a server |

**No second RPC system.** A change is already a call to a named action with typed input, and `@openmind/sdk` makes it look like a function. Another protocol would add work and no ability.

**The SDK has no look.** It holds the typed calls, the sign-in and its renewal, the idempotency keys, the steps of booking and buying as plain states (`bookingFlow`), and `mountPaymentBox`. It comes from npm, and for sites without a build step as one file from the instance, `/sdk/v1.js`. `v1` only gets additions. Everything also works with `fetch` alone, except that the payment box is then an `<iframe>` the site writes itself.

```ts
import { connect } from '@openmind/sdk';
const studio = connect({ origin: 'https://book.example.com' });

const week = await studio.read('/schedule', { studio_id, from: '2027-01-05', to: '2027-01-11' });
await studio.signIn.start({ email });            // a code goes to the visitor
await studio.signIn.finish({ code });              // now every order is under this person's name
const order = await studio.act('/checkout/start', { studio_id, lines });
await studio.mountPaymentBox(element, order);    // our frame, in the site's own checkout
const result = await studio.act('/checkout/check', { order_id });
```

An order that costs nothing is paid at once and needs no box. What the box says is only a hint to look; `/checkout/check` tells what is true.

**No public key.** An instance serves one company, so its address already says whose it is. A key in a page is no secret and would only look like one. What anyone may read (schedule, prices, instructors), any page may read. To sign in, book or buy, the page's origin must be listed in the site's settings.

An origin check only stops browsers. Any program can write any origin. So it never replaces the limits for each network and address, or the check of who is asking.

- An origin is listed whole, with `https`. No wildcard, no `null`, and no address that many customers of a builder share, such as the one Wix uses for its HTML box. Otherwise anybody's page there would count as the studio's.
- **How we know a shared address:** the public suffix list (`crates/core/src/public_suffixes.txt`), and a short list of our own for the rest (`site.rs`). Both are of the day they were taken and never whole: bring the first up to date with each release that touches sites. A website whose address turns out to be shared keeps working until it is changed. Then the address has to go. A site at such an address can still link and be returned to.
- **Return addresses** are a second, weaker list: whole addresses that the hosted page may send someone back to with `back=`. It gives them no power to call. An address on neither list is ignored, and the person stays on the hosted page.
- `localhost` is never listed. A try-out studio takes it by itself.
- Adding an origin has the risk `Access`: an agent gives a link, and a person adds it.

## What may happen on the site, and what may not

**Any script on the studio's site can do what the page can do.** That is not only the site's own code: a tag manager, a chat box, a reviews plug-in or an app of the builder counts too. No design of ours changes that. So the question for each thing is: what if a bad script had it?

| On the site, in its own design | Only on the instance's own pages |
|---|---|
| Schedule, prices, courses, instructors, free times | Password, passkey, authenticator, sign-in with Google or Apple |
| Sign-in with an emailed code, for this site only | Saved cards: adding, removing, choosing the usual one |
| Booking, waitlist, moving, cancelling while it is free | Ending or freezing a membership |
| Choosing what to buy, the order, its tax and total | Email, phone and home address; so also a private session at home |
| Paying in the payment box: a new card, Apple Pay, Google Pay, or a saved card with a fresh emailed code | Reading and signing forms and waivers |
| The person's name, family, classes, passes and orders | Messages, export, erase, connected agents |
| | Everything for staff |

**What a bad script on the site can still do,** said plainly:

- See the name, classes, passes and orders of a visitor who is signed in there. The name of a class can say something about a person's health. A studio that does not want this links to the hosted page instead.
- Book and cancel for them while the page is open. They get the usual email about each. A cancel that would cost a visit or a fee is possible only on the hosted page. A booking it makes can use up a visit if nobody notices in time; staff can give that back.
- Spend the visitor's credit at this studio on something for that visitor, but not on a gift card. It lands in their own account, they get the usual email, and the studio can give it back.
- Turn news by email on or off for them. Each choice is written down with its time and where it was made, and every such email can be stopped with one press.
- Show another price than the real one around the box. The box shows the true one.
- **Put a false card form in place of ours.** No frame, ours or Stripe's, can prevent that. Only the site can, with few scripts and a Content-Security-Policy. This is also true of every other shop that takes cards in its page.
- **Beg for the code of a saved card** in a false box, for an order of its own making. The email says in its first line what the code pays for and how much, and gift cards can't be paid that way. Who reads neither pays for something that lands in their own account, and the studio can refund it. The script also sees brand, last four digits and end of the saved cards then.
- Ask the server for a sign-in code for the instance itself and beg the visitor to type it. So these emails differ: one names the website, the other says that the code belongs only on `book.example.com`.

What it cannot do: use a saved card without a code that the visitor types for that order, read a form about someone's health, change an address, take over the account, or reach the office.

A studio that wants less on its site can turn off sign-in or payment for it. Then the site shows and links, and the hosted page does the rest.

### Signing in on a site

The instance's own cookie never counts for a call from another address, not even from `www.` to `book.`. A site gets a **site session** instead, kept in a table of its own (`site_sessions`), so it cannot be taken for a full one.

1. The site asks for a code. The challenge is tied to the site, so the code opens nothing else.
2. The right code gives a token for this person, this site and this origin. It opens only the actions marked `StudioSites`, as a client, even if the person is the owner. It lasts an hour and is kept in the tab (`sessionStorage`), so it is there on the site's next page.
3. **Renewal.** Where the instance is under the studio's own domain, the browser also gets an `HttpOnly` cookie that works only at the renewal address, only with the listed origin. It brings a new token for up to 30 days without use, in Safari perhaps 7 **[check]**. A script can use the page while it is open, but cannot carry the sign-in away for longer than the hour.
4. **Elsewhere,** such as when the instance has our address and not one of the studio's, browsers may refuse that cookie. Then the token lasts for 12 hours, in the tab only, and the person signs in again the next day. It is less comfortable, and nothing breaks: there is no loop and no pop-up. It is decided for each listed origin.

Someone with a second factor goes to the instance's page and comes back with a one-use code and PKCE, as a program does in section 15. So does whoever prefers a password or Google. They press a button there each time, since a script could have sent them. We send people back only to a listed origin.

**A site's server** may carry the session itself, in its own `HttpOnly` cookie. That is the safest way, because then the page's scripts never hold a token. It has a key of its own (`site_keys`), which opens nothing by itself: it names the site, and lets limits count the visitor and not the one server.

**A site's server that speaks OpenID Connect** needs no code of ours at all: the instance is the provider, as Google is for many websites. This is for a site with its own accounts, a members' area, or a program that has a field for "sign in with". The site sends the browser to `/oidc/authorize`, the person signs in there in any way they have, and the site's server fetches who it is.

| The standard's name | Here |
|---|---|
| Issuer | The instance's address with `/oidc`. `/oidc/.well-known/openid-configuration` has all the rest |
| `client_id` | The site's id |
| `client_secret` | A key of its server (`site_keys`), as Basic or in the form. A site without a server cannot use this way, and has the SDK |
| `redirect_uri` | Letter for letter one of the pages to send people back to (`returns`), and at a listed address |
| `scope` | `openid`, and as wanted `email`, `profile`, `offline_access` |
| Access token | A site session, as above: it opens the same list of actions, sent with the key and the site's address. So the site can also book for the person |
| Refresh token | Renews for up to 30 days without use. Each works once, and again for a minute if the answer was lost. An old one that comes back ends the session |
| ID token | Says who signed in, when and how recently, for this site alone. Marked with HMAC-SHA-256 (`HS256`), with the key as the secret |
| `/oidc/userinfo`, `/oidc/revoke`, `/oidc/sign-out` | Who it is now · ends the session · asks whether to sign out here too, then sends back |

- **Whoever is signed in here already is asked by a button,** since any page can send someone to that address. Whoever signs in on that page is not asked twice, because the page says above it what the site will see.
- **`prompt=none` is always answered with "ask them".** Otherwise a site could learn who someone is without their noticing.
- **PKCE or a nonce is needed,** so that nobody can slip someone else's code into a visitor's browser. Without a nonce, use PKCE.
- **Only `HS256`.** The other methods that libraries know are RSA and elliptic curves, which a quantum computer breaks ([section 10](10-security-privacy.md)). Programs that take nothing else do not work with this. ML-DSA has a name in the standard since RFC 9964, and can stand beside it once libraries know it.
- **`sub` is the person's id.** When staff join two records of one person, the one that stays has another `sub` for whoever came in with the other. So a site should also look at the proven email.
- **Signing out.** The site's server calls `/oidc/revoke` first, and then sends the browser to `/oidc/sign-out`.

### The payment box

A frame from the instance, `/pay/box`. It has the amount, what is bought, when it renews, whether the card is kept, and the button to pay. In it is Stripe's own form, in Stripe's own frame.

**Why a frame of ours around Stripe's?** Stripe's form could also stand directly in the site. But:

- The amount, the renewal and the words about keeping the card come from the server and stand beside the button. A site cannot forget them or get them wrong.
- The site loads no script from Stripe and has no code that knows Stripe.
- Only the box asks for the card, so the same box can be tested once for all sites.

The price is a frame in a frame, which has to be tried with Apple Pay and Google Pay. If they fail there, Stripe's form goes directly into the site, and only this part changes.

The site sets a few things: colours, font size, corners, language. The messages between box and site are in section 19.

**Cookies and scripts across sites:**

| Question | Answer |
|---|---|
| Does it need cookies across sites? | **No.** The site hands the box a ticket: signed, for this one order and this origin, good for half an hour, in the part of the address after `#`. The ticket opens only the payment form of that order. Whoever stole it could see that order and pay it |
| Does Stripe need them? | Not to take a card, by what we know **[check]**. Stripe uses its own to tell fraud, and sees less in a frame. So a few more payments may be asked for the bank's check |
| Which scripts from elsewhere? | Stripe's, inside the box only. On the site: none from us, or `/sdk/v1.js` if it wants |
| What must the site's Content-Security-Policy allow? | The instance, in `connect-src` and `frame-src`, and in `script-src` if it loads the SDK from there. Not Stripe |
| Who may frame the box? | Only the listed origins, by `frame-ancestors`. All other pages of the instance: nobody |
| Could the visitor pay for somebody else without knowing? | The box names the account. If a card is kept, it also asks for the visitor's email and compares |
| Can a hidden box take money with one click? | No. A card has to be typed in, and Apple Pay and Google Pay ask in a window of their own. A saved card needs a code from an email, typed each time |
| The bank wants to check (3-D Secure) | It opens inside the box, which grows. If the bank's page does not work in a frame, the person goes on at the hosted page with the same order |
| Messages between box and page | With the exact origin on both sides, checked both ways, and without personal data |
| Does the studio have duties for its site? | Yes. Since 2025 the short card-industry questionnaire (SAQ A) asks a shop with an embedded form to confirm that its site is safe from script attacks **[check]** |

Orders begin only after sign-in, at most five open ones for each person, and declined cards are counted (section 19). So the box is a poor tool for trying out stolen cards.

**Saved cards** can be used in the box, after a fresh code by email each time (Ryan, 2026-12-26). The steps are in section 19. A gift card is never paid with a saved card, credit or another gift card on a site, because a bad script could send it to itself. That takes the hosted page. Someone who has a pass books on the site without paying at all.

## Sites made with a builder

What an agent does for each, by search results of 2026-12-26. **[check]** each on the builder's own page before the guide is written; plans and rules change often.

| Builder | How | Needs |
|---|---|---|
| Wix | A custom element, written by an agent, with its code at Wix or elsewhere. Not the HTML box, which is a frame on an address that others share | Premium plan, own domain, no ads |
| Squarespace | A code block or code injection | Core plan or higher, or an older plan with that right |
| Webflow | A code embed | A paid site plan, as far as we know |
| GoDaddy | An HTML section | Not known: whether it runs in a frame of its own. If so, a link |
| WordPress | A block or small plug-in | Own hosting, or a plan of WordPress.com that takes plug-ins |

- **An own domain comes with it.** Whoever has one can also point `book.` to the instance, so the sign-in lasts. Without `book.`, all still works with the shorter sign-in.
- What such an element shows may be missed by search engines. The agent puts the main facts into the page as ordinary text too, or uses what the builder offers for that.
- Apps of the builder run in the same page. The table of what a bad script can do counts here most, because the studio often does not know them all.

**Without code:** a button or menu entry leads to the **hosted booking page** at `book.example.com`, with the studio's colours and logo. Each class, course, offer and free time has its own address, so a link can go straight to it: `/book?session_id=…&back=…`. After it the person comes back to the site. This works in any builder, on every plan, in an email and on a poster. It is also the fallback whenever a script on the site fails.

## Made for agents

- **`/llms.txt`** on each instance leads to a guide for this version, `/developers/sites.md`: the steps of each purchase, what may be on the site, each problem code and what to tell the visitor, and what the builders allow. The description of the API is in `/openapi.json`.
- **Examples to copy, not to load.** The guide has whole small examples for plain HTML, React, Hugo, Astro and Wix. The site owns its copy and changes it at will. We run them all as tests.
- **A try-out studio** with made-up clients, cards and mail, on the agent's own computer or in the net. An agent goes through sign-in, buying and cancelling there by itself.
- **`npx openmind check-site <address>`** opens a page in a browser and says what is wrong: origin not listed, blocked by the page's policy, a price or time that differs from the API, a class by another clock than the studio's, a key in the page, a button that no keyboard reaches, a card field that is not ours. An agent runs it until nothing is left.
- By MCP: "Connect my website" as a prompt, and reading the site's settings. Listing an origin needs a person.

## Data for a build

`GET /api/v1/public/snapshot?language=en` gives services, prices, instructors, courses and the next 60 days in one file, with ready schema.org data, each under the id of what it tells of. A build reads it, so the page is complete for search engines and without scripts. When something in it changes, `RebuildSite` calls the site's build address, which the owner enters in the settings of the website: every 10 minutes at most, and once a day, because the days it shows move on. The job `WatchForSites` compares a mark of the whole snapshot without the places left, so nothing that a page shows can be forgotten. Places left are asked from the browser. They are a hint: only the booking decides.

**A/B tests on sites with a server:**

```ts
import { chooseVersion } from '@openmind/edge';     // Workers, Pages Functions, middleware
const version = await chooseVersion(request, { test: 'home', waitMs: 400 });
```

`chooseVersion` picks an A/B version before the page is sent, so nothing jumps. It answers with the present version on any problem. A static page asks from the browser, with the public addresses of section 14.

It draws the version itself, from test settings it keeps for a minute, so a page does not wait for the instance. The draw is the same pure function in TypeScript and Rust, checked with shared test vectors. Only "seen" and goals go to the instance, in batches, with a limit for each network address and at most 200,000 units a test.

**Who the visitor is:** a random id in a first-party cookie, set by the server's answer for the whole domain, so `www.` and `book.` share it. Safari can cut such a cookie to 7 days **[check]**. So goals count within 7 days unless changed, and the result page says so.

## What is built, and what changes

- **`<openmind-feed>` goes.** It is in `web/src/elements` and at `/embed/v1.js`. No site uses it, because nothing is deployed. Its two public addresses stay: the posts as data and their pictures (section 14). Its code becomes one of the examples to copy, and the office shows the address and a text for an agent in place of the tag. It is taken out in M6, before anyone can depend on it.
- **What a site may call** is marked in the code. The exact list and the rules for CORS are in section 19.

## Hosted site

**Pages are typed blocks, not HTML.** That is what makes them safe for agents, easy to edit and possible to translate.

```rust
pub struct PageBody { pub title: Text, pub description: Text, pub share_image: Option<Id<File>>, pub blocks: Vec<Block> }
pub struct Block { pub id: BlockId, pub kind: BlockKind, pub show: ShowRule } // ShowRule: from, until, audience
pub enum BlockKind {
    Hero(Hero), Text(RichText), Picture(Picture), Gallery(Gallery), Columns(Columns), Quote(Quote), Faq(Faq),
    CallToAction(CallToAction), Map(MapBlock), Spacer(Space), Notice(Notice),
    Schedule(ScheduleBlock), NextClasses(NextClasses), Offers(OffersBlock), Course(CourseBlock), Instructors(InstructorsBlock),
    Videos(VideosBlock), Feed(FeedBlock), Form(FormBlock), Reviews(ReviewsBlock), LinkList(LinkList),
    Frame(OutsideFrame), // only from an allowed list, such as a map or a podcast
}
```

- `crates/sites` turns blocks into HTML at the edge, with scripts of our own for the live parts. They are not offered to other sites. Pages are complete without scripts, and quick.
- **Draft, preview, publish.** Edits change drafts. A preview link works for a week. Publishing makes a release that never changes; going back is one tap.
- **Look:** a theme is a set of tokens (colours, type, space, shape), with five to start from. The contrast check applies.
- **Languages:** each page knows its translations. A list shows what is missing or older than its original.
- **Search:** sitemap, canonical and language links, schema.org, redirects when an address changes.
- `ShowRule` has an end date, so an offer or a notice retires by itself. Anything that expires carries its end.
- A link page for social profiles is an ordinary page with a `LinkList`.

**With an agent:** "Build me a site from my old one" reads the public pages the person names, drafts pages, theme and menu, and gives a preview link. A person publishes. Pictures are used only when the person says they own them.

## Moving a site that uses Mindbody

The site stays as it is, static or dynamic, and Openmind replaces Mindbody behind it. The first pilot is the first real test of this section. The website's own code changes only when its owner asks for each step.

| Today | With Openmind |
|---|---|
| Mindbody schedule widget and its sign-in helpers | The site's own schedule, from the API |
| Links into Mindbody's shop | The site's own checkout with the payment box, or links to `book.` for each offer |
| Prices and class cards kept by hand | From the snapshot at build time |
| Next class times and places left | One call from the browser |
| Sign-in and an account page | Site session, and the instance's account page |
| Videos and webinars | Links to the instance's pages `/videos` and `/webinars` |
| Instagram grid from a feed service | The feed's data, drawn by the site |
| A/B test of a page | `@openmind/edge` and the hub |
| Enquiry forms | The site's own form, sent to `inquiries` |
| Emails, tasks and other tools beside the site | Inside Openmind, as each milestone brings them |

**Order:** (1) Put `book.` in place while the merchant is in `shadow`, seen by staff only. (2) Schedule and prices side by side on a preview of the site; a script compares each class and price with Mindbody. (3) On the cut-over evening, one switch in the site's settings changes the schedule, the checkout and all links. (4) The switch can be turned back for the site, but after cut-over the bookings live in Openmind. (5) Remove the old code after 30 quiet days. (6) Then feed, tests, video and forms, one at a time.

Old links to Mindbody in sent emails cannot be redirected by us. So the studio's old Mindbody page should show a short notice while it is still open.
