# 14. Marketing hub

One place to plan, make, approve, publish and measure. It does the work of Buffer, a feed widget such as Behold, a testing tool and a newsletter tool. What it adds to them: it knows the classes, the clients and the sales, so it can say which post filled which class.

## The parts

| Part | What people do there | Known from |
|---|---|---|
| **Plan** | One calendar with posts, emails, pages, offers and classes. A plan has a goal, dates and a result | Buffer calendar |
| **Ideas** | Note an idea, from a phone too. Turn it into posts | Buffer ideas |
| **Composer** | Write once, then fit it to each network, with a true preview and that network's limits | Buffer composer |
| **Queue** | Set weekly posting times for each channel. "Add to queue" takes the next free one. Drag to change the order | Buffer queue |
| **Approval** | Someone writes, someone else approves. An edit after approval asks again | Buffer team plan |
| **Media** | Pictures and clips with tags, alt text and whether the people shown agreed | |
| **Inbox** | Comments from channels beside client messages. Answer, give to a colleague, make a task | Buffer community |
| **Feed** | The Instagram grid on the studio's site | Behold |
| **Tests** | A/B tests of pages, blocks, emails and slots on any site | Flagship test on the present site |
| **Email and push** | Campaigns to a segment, with consent rules | Mailchimp |
| **Links and QR codes** | Short links with campaign tags | |
| **Results** | Views, clicks, sign-ups, bookings and sales, by post, plan and channel | |

## Channels

```rust
/// Data, not code: the composer, the check before a post is planned and the agent tools all read it.
pub struct NetworkRules {
    pub kinds: &'static [KindRule],            // for each kind: title, length of the text, number and seconds of media, look
    pub links: LinkRule,                       // clickable, or only in the profile
    pub most_hashtags: Option<u8>, pub most_mentions: Option<u8>,
    pub posts_in_24h: Option<u16>,
    pub first_comment: bool, pub alt_text: bool,
}
pub struct TextLimit { pub most: u32, pub counting: Counting } // counted the way the network counts
pub fn check_post(draft: &PostDraft, rules: &NetworkRules) -> Vec<PostProblem>;   // pure; empty means ready
pub fn next_free_slot(slots: &[WeeklySlot], taken: &[Timestamp], after: Timestamp) -> Option<Timestamp>;
pub fn is_over_daily_limit(at: Timestamp, others: &[Timestamp], most: u16) -> bool;
```

A draft can be saved with problems, and can be planned only without any. One rule is our own: a picture needs a description wherever the network passes it on to screen readers. A weekly time that the clock skips or shows twice is passed over that week.

| Order | Channel | What it needs first |
|---|---|---|
| 1 | Instagram, Facebook | Meta's app review; a professional account |
| 2 | Google Business Profile | Google's approval. Important for local search |
| 3 | TikTok, YouTube, Threads | TikTok shows posts of an app that has not passed its audit only to the poster; YouTube needs Google's check; Threads is under Meta's review |
| 4 | Pinterest, LinkedIn | Each has its own access program |

All of this is **[check]** at each network's own page (section 13). Where a network does not allow posting, or its review is not done, the hub still plans the post. At the time, it reminds the person who wrote it, by email with the words ready to copy. With the phone apps, the reminder comes to the phone with the text copied and the picture saved, so the person posts in two taps. If the author no longer works on that channel, the one who approved the post is reminded. So the hub is useful from the first day, for every network.

**A channel** is one page or profile at a network, for one studio or for the whole company. It exists before any connection does, so a studio can plan from the first day and a person posts by hand. When a network's adapter comes, a channel can be tied to a connection; one Meta connection then serves an Instagram and a Facebook channel.

**The states of a post:**

```
draft ──ask──► waiting_approval ──approve──► scheduled ──its time──► reminded ──a person posts──► published
  ▲  └────────────approve, by someone who may──────▲   └──its time, connected──► publishing ──► published | failed | uncertain
  └── sent back with a note        new words: waits for approval again, and keeps its time
```

- Someone who may only write asks for approval, for a time of their own or for the next free one. That time is kept from then on.
- An approval is of the words. Moving a post keeps it; new words end it.
- Whoever works for one studio sees and changes only the channels of that studio. Ideas, plans and pictures are shared by everyone in marketing.
- A post keeps the ids of its pictures, so a better description helps every post that has the picture. A picture cannot be removed while a post that is not out yet needs it.
- An assistant can write drafts and ask for approval. It can never approve or move a post by itself.

**Publishing** follows section 5: one effect for each post, sent once, and settled by looking if the answer was lost. A post about a class that has since been cancelled, moved or filled is held, and the owner is asked.

## The screens

They are in `web/src/features/marketing`, at `/marketing`, for whoever may write posts. The first page lists them in four groups: plan, send, offers, try out.

- **Posts** (`/marketing/posts`) shows first what waits for someone: posts that failed, those whose time has come, those that wait for approval, and drafts. Under it is a week on the clock of the company.
- **A post** opens over the week. It shows what it still needs and offers only what its state and the person's role allow. The server checks both again.
- When it is time to post by hand, the text can be copied and the pictures downloaded there.
- **A plan** has a page of its own: its result beside its goal, by where its links stand; the links, each with a QR code; its discount codes; and its posts.
- **Plans** and **Ideas** are lists. A post can be written straight from an idea: it begins with the note, and keeps the plan.
- While someone writes, the letters, hashtags and mentions are counted for each network that was picked. `web/src/domain/letters.ts` counts as `core::social` does, and the server checks again.
- **How it will look** opens under a post, while it is written and when it is read: for each place it goes to, the text up to "more", and the pictures in the shape that network gives them. It says when a picture is cut at the edges, when the post has more pictures than that kind takes, and when an address cannot be tapped. What each network shows is data beside its limits (`Look` in `core::social`), so agents read it too. Nothing is refused because of it.
- **Pictures and videos** takes in files, a video in parts with a count of how much is there, and says what each shows, whether the people in it agreed, and its tags. A field finds one by its name, its tags or its description, there and while a post is written.
- **A/B tests** makes a test of two to four versions, starts, pauses and ends it, and says in one sentence what the counts mean so far. Starting it, going on after a pause and picking the winner are there only for whoever may approve. Before the start, "How long will it take?" works that out from the visitors a week and how many of them do it today. An earlier test of the same part fills both in.
- **Discount codes** lists what each code brought in, and puts it in a plan. Under the text of a post or an email, one that works now can be picked and copied.
- **Friends** says what a client gets for bringing one, and what came of it.
- **Emails** writes those to groups and those that send themselves, picks their pictures, says which of them still lacks its description or a yes, and sends a test to whoever asks ([section 2](02-domain.md)).
- **Website feed** makes a feed, says which posts are on the website, hides single ones, and gives the code to paste.
- **Channels** holds the pages and profiles, and their usual posting times.

Removing a channel cancels its drafts and what did not go out. Its posting times count as a change of the channel, so two people can't overwrite each other's.

A QR code can be downloaded as a PNG of about 2,000 pixels. The browser makes it.

## Pictures

- `Picture::read` in `core::picture` takes in a JPEG, PNG or WebP of up to 10 MB. The kind comes from the bytes, never from the name. It keeps only what draws the picture, so where and when a photo was taken, the camera and any comment are gone before we store it. How it is turned stays.
- The bytes go to the bucket first, then the database hears of it, so a picture in the list can always be shown. The same picture sent twice is one picture.
- A new picture starts as "not asked yet": no post with it can be planned until someone says that nobody is shown, or that everyone shown agreed. An assistant can't say that.
- Only staff of marketing can load it, from our own address, until a feed shows it on a website or it goes out in an email. It comes with headers that let a browser show it and never run it. Removing it deletes the bytes by an effect, which is tried again until it worked.
- An instance without a bucket can't take a release that changes the database ([section 9](09-hosting.md)). Otherwise it works, and answers `service_unavailable` when someone adds a picture.
- Each can have 20 tags of up to 40 letters. They are kept in small letters, without commas, and are replaced together.

**Clips** (MP4 or MOV, up to 500 MB) are too long for one request, so they come in parts of 8 MB, in any order. A part that failed is sent again. When all are here, `core::clip` reads the index of the video for its size and length, and blanks where, when and with what it was filmed. Nothing in the file moves, so only the parts with the index are written again. The clip is in the list only after that.

- A video from an action camera or drone often has a track with its path. We refuse a track we do not know, because its words lie among the images and would stay in the file.
- What was refused or never came whole is deleted after a day.
- A player asks for a clip in pieces, and one piece ends with the part it began in. **[check]** in Safari, which is strict about that.
- We change neither the size nor the coding of a clip. A browser may not show a clip as an iPhone codes it; the network can take it all the same.

## The Instagram feed

A feed shows the newest posts of one channel on the studio's own website. The screen is at `/marketing/feeds`, the rules in `app::marketing::feeds` and `core::feed`.

**Built: posts that went out through the hub.** Until a network is connected they are all we know.

- Staff choose the channel, how many (up to 24), one hashtag, a grid or a row, and hide single posts. The next post then moves up.
- A post is shown once it is out and has a picture. Stories are not shown, nor posts that are only a clip, because we have no still of it. We look through the newest 200 posts of the channel.
- A picture that was removed, or whose people no longer agree, goes from the feed at once. So does everything when the channel is removed.
- `GET /api/v1/public/feeds/show?feed_id=…` gives the posts, `/api/v1/public/feeds/picture` a picture, and only one that the feed shows now. The visitor's browser never talks to the network, so there is no tracking, no view limit and no badge.
- Cloudflare keeps the posts for 5 minutes and a picture for an hour, before anything is counted against the visitor's network. A browser keeps them for 1 and 10 minutes more. So what was hidden may show that much longer to some. A post whose picture is gone is left out. It is a cache with a name of its own (`caches.open`), because the shared one is off in the managed hosting (section 9). **[check]** on Cloudflare itself.
- A site draws the posts itself from that data (section 16). `<openmind-feed>`, built first, still does it for now and is taken out in M6.

**Small copies.** A website should not load photos of several megabytes. The browser of whoever adds a picture makes a copy with a short side of 640 pixels and sends it after the picture (`POST /api/v1/marketing/media/small`). It must have the shape of the picture, and no program may send one, because websites show it in place of the picture. If that fails, or a program added the picture, lists and feeds use the picture itself.

**Later, with a connected network:**

- `Feeds` reads each connected account every 6 hours, or at once after we publish. New pictures are copied to our bucket, because Instagram's own addresses expire.
- A post deleted at the network goes at the next read. If a read fails, the last good feed stays.
- Also as a block on a hosted site.

## A/B tests

Feature flags, for anything but the words of a slot, are in [section 21](21-flags.md).

**What can be tested:** a named slot on any site is built. A page, a block on a page, an email's subject or text and the words of an offer follow with the site editor, the messages and the offers. **Not prices:** two people seeing two prices for the same class harms trust, and in some places is regulated.

The goal can be a real booking or sale, since those happen in the same system. Until those are built, the page itself says when a goal was reached: a click, or a look at the schedule.

```rust
/// The same visitor always gets the same answer. A stored answer wins over a new draw.
/// `None` only for a test without a present version, which cannot be saved.
pub fn assign(test: &TestFacts, draw: Draw, stored: Option<&Id<ExperimentVersion>>) -> Option<Assignment>;
pub enum Assignment { In { version: Id<ExperimentVersion> }, Out { shows: Id<ExperimentVersion>, why: OutReason } }

/// Pure and repeatable: the same counts always give the same numbers.
pub fn judge(counts: &[VersionCounts], days: u16, rules: &ExperimentRules) -> Verdict;
pub enum Verdict {
    TooEarly { more_visitors_needed: u32, more_days_needed: u16 },
    Leaning { chances: Vec<Chance> },
    Winner { chance: Chance },
    NoRealDifference,
}
/// For each version, to show a change of `lift` in the goal rate.
pub fn visitors_needed(rate: Bps, lift: Bps) -> Option<u64>;
/// How many days until the version that is shown least had visitors enough.
pub fn days_needed(outlook: Outlook, lift: Bps, rules: &ExperimentRules) -> Option<u32>;
/// For tests that move to the better version. Together the shares stay as large as `whole`.
pub fn moved_shares(chances: &[Chance], whole: Bps) -> Vec<(Id<ExperimentVersion>, Bps)>;
```

- **On a site:** the page asks `GET /api/v1/public/experiments/choose?slot=…&visitor=…`, which needs no second request to ask for permission first. Any site may read what `/api/v1/public/` answers. It is asked without the visitor's sign-in, so on a website of another address staff are counted like everyone else. It shows the words it gets, or its own words for the version of that name. Then it says `seen` with the version it showed, and later `goal`. The version matters where shares move: a page that stood open since yesterday showed what was drawn then.
- **Draw:** a keyed hash of test and visitor falls in the shares. The answer is stored with the visitor's first view and stays for the whole test.
- **Fail safe:** a slow, broken, paused or unknown test shows the present version. On an outside site the limit is 400 ms.
- **Counting:** once for each visitor at each step. `seen` is when it was really on screen. Goals count within `goal_days` after it. Staff who are signed in are never counted. Programs that run no script never say `seen`.
- **Judging:** the chance that each version is the best, from its counts. Nothing is said before the smallest sample, and a test runs at least two full weeks, because studios have weekly rhythms. A winner needs a chance of 95%. There is no real difference when picking the version in front would cost less than 2% of the goal rate on average, or when three months have not found a winner. This is the only place in `core` that needs decimal numbers. It has its own module, with a written lint exception, and tests against known results.
- **Sharing:** fixed, unless the test says that its shares move. Then the job `MoveShares` moves them once a day by the chance of being the best, once the counts say something, and each version keeps at least 10%. A clear winner gets all the rest, until a person picks it and ends the test. Whoever saw a version keeps it. More visitors get what works, but the version behind gathers its visitors slower, and a goal rate that changes with the season weighs on the versions differently. So fixed is what we propose.
- **Ending:** the hub shows the result in one sentence and asks a person. From then on everyone sees the version that was picked, until another test runs there. On a hosted site, "Keep the winner" also puts it in place as a normal edit.
- **Search engines** get versions as people do, with one canonical address.
- **Who may:** whoever writes for the hub makes, pauses and cancels a test. Only who may approve starts one or picks the winner. After the start, its versions stay as they are.
- **Privacy:** the unit is a keyed hash of a random first-party id. Units are deleted 30 days after the end; daily counts stay. Where consent to such an id is needed, the site says `consent: false`, and the visitor gets the present version uncounted.

Small studios have few visitors. The hub says how long a test will take with this studio's own numbers, to find a change of a fifth, and advises against one that needs more than three months. It asks for enough visitors to find a real change in four of five tests; `judge` may see a winner sooner when the change is bigger. The time holds for shares that stay. An earlier test tells the visitors of a week from the days on which it counted anyone, so a pause does not matter. It tells the rate only if 100 visitors saw the version that is shown now.

## Recipes

A recipe watches for an event and makes **drafts**: a new workshop makes three posts, an email and a page block; a class under half full three days before makes a story and a push to people who took it before; a new video makes a clip post. A person approves, unless they turned on "publish by itself" for that recipe and channel. A recipe is data (`trigger`, `filter`, `drafts`), checked by a type, and has a preview on past events.

## Help with writing

The hub works fully without AI. A company can connect its own assistant through MCP (section 15), which can read the calendar and write drafts. A built-in "suggest" button is a small port (`TextHelper`), off by default, with the company's own key. It gets the class text and brand notes, never client data. Its text is always a draft.

## From post to booking

Each post, email and QR code uses a short link, `/l/<code>`, that adds campaign tags (`utm_source`, `utm_medium` and the tag of the plan) and counts how often it was opened. It can lead to another page later, so a printed code never goes stale. The count includes programs that look ahead for a preview.

When a link leads to a page of the instance, the browser keeps the tags in that tab. After the person signed in, it tells the server once, with `POST /me/arrivals/note`. So nothing is ever stored about someone who did not sign in, and no id follows a visitor. `plan_arrivals` holds these for 400 days; a job forgets older ones each day. The tags leave the address, so opening the page again is no new arrival. A source that none of the plan's links has counts as `other`, because anyone can write an address, and at most ten arrivals a day are kept for one person.

- **New accounts:** the person's account was made in the hour before, and they had not come from a plan before.
- **Bookings:** places a client booked themselves, for them or their child, in the 30 days after they came from the plan, if no other plan brought them in between. Cancelled ones and those made by staff do not count.
- **Sales** are what a client bought in those 30 days, by the same rule, also at the desk. Every sale with a discount code of the plan counts too, also to someone nobody knows. Such a code goes before a link: it says for certain what brought the sale. So no sale counts for two plans. A later period of a membership is no new sale, and neither is what came from another system.
- **New clients** bought something for the first time, and did not come along from another system. A purchase that was given back in full is none.
- **Money** is what came in for these sales and stayed, without tax and tips. What went back as credit stayed. What was paid from a gift card or with credit came in before, so it does not count again. It is one sum for each currency. Whoever does marketing for one studio sees the sales and the money of that studio only.
- **Staff** do not count as people who came through a link.
- A link that comes from an archived plan still counts, because it may be printed.

`GET /marketing/plans/result` adds these up for each source. We say "after", not "because of". Still to come: visits to outside sites (`visits_web`, section 16).

**Discount codes** are made in the settings by whoever may change prices (section 2). Marketing works with them: `GET /marketing/codes` lists those of the studios where someone does marketing, `/marketing/codes/results` says what each brought in, and `POST /marketing/codes/set-plan` puts one in a plan (`plan_codes`), or takes it out. The sales of before move with it. A short link can bring a code along (`link_codes`): it adds `discount=<code>` to the address, always with the name that the code has now, and only while it works. A page of the instance keeps it in that tab and fills it in on the page of prices, also after the person signed in, until something is paid. Whoever writes a post or an email finds the codes that work now and copies one.

**Bringing a friend** (`core::referral`). A merchant says what a friend gets off the first sale and what credit the client gets (`referral_offers`), and can turn it off.

- Every client who asks has one code of eight letters and digits (`referral_codes`), the same at every merchant, and a link that fills it in. It is typed where a discount code is, on the web and at the desk.
- **A friend is new.** They never bought anything or came, here or in the system before (the rule of prices for new clients). They share no email address and no family with the client: neither looks after the other, and they look after nobody together. All this holds for whoever they buy for, too. It is asked when the sale starts and again when it is paid. While they pay for one sale with such a code, they cannot begin another.
- **A sale where the code takes nothing off** is refused with the code, such as a free first class or a gift card. So a friend whose first visit is free, without the code, brings the client nothing.
- **The credit comes once the friend has come:** a day after the end of the first visit after the sale, also if someone they bought for came. By then staff have put right who was there. The job `RewardFriends` gives it. It is a cost in the books, and the client reads the reason.
- If all the money went back before that, there is no credit. If it goes back later, the credit stays. The page of the sale tells staff who brought the buyer, so they can take the credit back by hand. If a refund to a card fails after all, the client waits for the credit again.
- A client who is archived gets nothing until someone brings them back, and their code does not work.
- The amount is what was promised when the friend bought, also if the offer changed or ended since.
- The client sees how many friends bought and came, and never who. Whoever gave the code to one person only can still tell from the number.

`GET /marketing/referrals` says what came of it, for the studios where someone does marketing. Such a sale has no plan of its own. If the friend came by a link of a plan too, it counts for that plan.

If the site uses Google Analytics or Meta Pixel, the site sends the usual events to them after `/checkout/check` says paid, with the event id from that answer, which our server uses too, so nothing is counted twice. No health-related field is ever sent.
