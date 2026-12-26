# 16. Sites and embeds

Three ways to put Openmind on a website. They can be mixed.

| Way | For | How |
|---|---|---|
| **A. Embed** | Any site, static or dynamic: Hugo, WordPress, Squarespace, Webflow, React | One script and HTML tags |
| **B. Data** | Sites with a build step or a server | A JSON snapshot at build time, the SDK, or the edge package |
| **C. Hosted site** | Studios that want everything in one place | Pages made in Openmind, by people or agents |

## Same address, no sign-in trouble

Mindbody's widget lives on Mindbody's domain. Browsers now keep such third-party storage apart, which can trap people in a sign-in loop. Openmind avoids it: **the instance gets a name under the studio's own domain,** such as `book.example.com`. To the browser, that is the same site as `www.example.com`. Cookies work, people stay signed in on the website and in booking, and there are no pop-ups.

If a studio cannot do that, the schedule still shows in the page, and booking opens as a full page on the instance. The widget finds out by itself which case it is in.

## A. Embed

```html
<script type="module" src="https://book.example.com/embed/v1.js"></script>

<openmind-schedule studio="main" tag="prenatal" days="7"></openmind-schedule>
<openmind-next-classes service="morning-flow" count="3"></openmind-next-classes>
<openmind-offers kind="pack,membership"></openmind-offers>
<openmind-book session="ses_..."></openmind-book>
<openmind-account></openmind-account>
```

| Element | Shows |
|---|---|
| `schedule`, `next-classes`, `session`, `course` | Times, places left, a Book button |
| `times` | Free times for private sessions (section 18) |
| `offers`, `gift-card` | Prices, straight from the shop |
| `book`, `account` | Booking dialog; "Sign in" or "Hi, Ana", passes, next class |
| `videos`, `live` | Library and live room |
| `feed` | Instagram |
| `form` | Contact, partner, rental or waitlist forms, into `inquiries` |
| `instructors`, `reviews` | People, chosen quotes |
| `test` | An A/B test around the site's own HTML |

- **Real elements, not frames.** They take the site's fonts and colours through CSS variables and `::part()`, are read by screen readers as part of the page, and follow the page's language.
- **Content first.** What is between the tags stays until the data is there, and stays for good if scripts are off. So a static site can put real, searchable HTML inside.
- **Small.** 15 KB for the loader, each element loads when it comes near the screen. No framework.
- **Built so far:** `<openmind-feed feed="fed_...">`, in `web/src/elements`, without a library, as it needs none. The site can set `--openmind-gap`, `--openmind-radius` and `--openmind-post-width`, and style the parts `list`, `post`, `picture`, `channel` and `link`. A site with a Content-Security-Policy has to allow the instance in `script-src`, `connect-src` and `img-src`. Whether Lit comes in is decided with the first element that has states.
- **Payment is apart.** The checkout opens in a frame from the instance, so scripts on the studio's site cannot read the card form. On a cross-site address it opens as a page.
- **Events** such as `openmind:booked` and `openmind:bought` come up to the page, so the site's own analytics can hear them. They hold ids and amounts, no names.
- **Versions.** `v1.js` only gets additions. `v2` would run beside it.

**Who may call:** only origins listed in the site's settings can call with a session. From them, only client actions work. Staff routes refuse every outside origin, so a flaw in the studio's website cannot reach the office.

Any script on the studio's site can act as the signed-in visitor there, so it gets less than the instance's own pages. From a site: see the schedule, book with a pass, cancel, see one's own classes and passes. Only in the instance's own frame or page (`CalledFrom::OwnPages`): typing a sign-in code, paying, using a saved card, card settings, address and contact changes, messages, export and erase.

| Page of the instance | May be framed by |
|---|---|
| Sign-in and checkout | The listed origins. A saved card in a frame needs a fresh code or the card's own check, so a hidden frame cannot buy with one click |
| Everything else: account, office, agent consent | Nobody |

## B. Data

**Static sites:** `GET /api/v1/public/snapshot.json?locale=en` gives services, prices, instructors, courses and the next 60 days in one file, with ready schema.org data. A build reads it. When something in it changes, `RebuildSite` calls the site's build address, at most once every 10 minutes. There are ready partials for Hugo, and examples for Astro, Eleventy and Next.js.

**Live parts on a static page:** build the class into the page, and add `<openmind-next-classes>` for places left.

**Sites with a server:**

```ts
import { createClient } from '@openmind/sdk';
const studio = createClient({ origin: 'https://book.example.com', key: env.OPENMIND_KEY });
const answer = await studio.read('/schedule', { from: '2027-01-05', days: 7 });

import { chooseVersion } from '@openmind/edge';     // Workers, Pages Functions, middleware
const version = await chooseVersion(request, { test: 'home', waitMs: 400 });
```

`chooseVersion` picks an A/B version before the page is sent, so nothing jumps. It answers with the present version on any problem.

It draws the version itself, from test settings it keeps for a minute, so a page does not wait for the instance. The draw is the same pure function in TypeScript and Rust, checked with shared test vectors. Only "seen" and goals go to the instance, in batches, with a limit for each network address and at most 200,000 units a test.

**Who the visitor is:** a random id in a first-party cookie, set by the server's answer for the whole domain, so `www.` and `book.` share it. Safari can cut such a cookie to 7 days **[check]**. So goals count within 7 days unless changed, and the result page says so.

## C. Hosted site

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

- `crates/sites` turns blocks into HTML at the edge, with the same elements as way A for the live parts. Pages are complete without scripts, and quick.
- **Draft, preview, publish.** Edits change drafts. A preview link works for a week. Publishing makes a release that never changes; going back is one tap.
- **Look:** a theme is a set of tokens (colours, type, space, shape), with five to start from. The contrast check applies.
- **Languages:** each page knows its translations. A list shows what is missing or older than its original.
- **Search:** sitemap, canonical and language links, schema.org, redirects when an address changes.
- `ShowRule` has an end date, so an offer or a notice retires by itself. Anything that expires carries its end.
- A link page for social profiles is an ordinary page with a `LinkList`.

**With an agent:** "Build me a site from my old one" reads the public pages the person names, drafts pages, theme and menu, and gives a preview link. A person publishes. Pictures are used only when the person says they own them.

## Moving a site that uses Mindbody

The site stays as it is, static or dynamic, and Openmind replaces Mindbody behind it. The first pilot is the first real test of ways A and B. The website's own code changes only when its owner asks for each step.

| Today | With Openmind |
|---|---|
| Mindbody schedule widget and its sign-in helpers | `<openmind-schedule>` |
| Links into Mindbody's shop | Links to `book.` for each offer, or `<openmind-book>` in the page |
| Prices kept by hand | From the snapshot at build time |
| Class cards kept by hand | From the snapshot |
| Next class times and places left | `<openmind-next-classes>` |
| Sign-in and an account page | `<openmind-account>`, and the instance's account page |
| Video library, live workshops | `<openmind-videos>`, `<openmind-live>` |
| Instagram grid from a feed service | `<openmind-feed>` |
| A/B test of a page | `@openmind/edge` and the hub |
| Enquiry forms, rental slots | `<openmind-form>`, `inquiries`, room rentals |
| Client emails, instructor statements, tasks | Inside Openmind (M7) |
| Referrals, guest passes for workshops, class sync to Google Calendar | Inside Openmind in M7. Live workshops keep their present room until M10 |
| Buffer | The hub |

**Order:** (1) Put `book.` in place while the merchant is in `shadow`, seen by staff only. (2) Schedule and prices side by side on a preview of the site; a script compares each class and price with Mindbody. (3) On the cut-over evening, one switch in the site's settings changes all widgets and links. (4) The switch can be turned back for the site, but after cut-over the bookings live in Openmind. (5) Remove the old code after 30 quiet days. (6) Then feed, tests, video and forms, one at a time.

Old links to Mindbody in sent emails cannot be redirected by us. So the studio's old Mindbody page should show a short notice while it is still open.
