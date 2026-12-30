# 21. Feature flags

A flag decides which variation of something each visitor gets: on or off, a text, a number or any JSON. It changes what a site or an app shows without a new version of it. The model is LaunchDarkly, whose documentation was compared on 2026-12-26 through a search engine, because its own pages could not be opened from here.

A/B tests of words stay as they are ([section 14](14-marketing-hub.md)). A test on a flag is below.

## What there is

| Thing | What it is |
|---|---|
| **Flag** | A key that never changes, a kind of value, 2 to 20 variations, a purpose, tags, and whom to ask. Made once for both environments |
| **Setting** | How the flag decides in one environment. Every setting a flag ever had is kept |
| **Environment** | `live`, which visitors see, and `test`. An instance is one project, so there are no more |
| **Segment** | A group of visitors by rules, by a list of keys, or both. The same in both environments, unlike at LaunchDarkly, because a second copy of each would have to be kept equal by hand |
| **Who** | For whom it is asked: one or more kinds (`visitor`, `person`, `device`, ...), each with a key and what is known of it |

## How it decides

The first of these that applies:

1. The flag was never set in this environment, or is archived: no answer, and the page shows what it has.
2. It is off: the `off` variation.
3. Another flag that it needs is off or gives something else: the `off` variation.
4. The visitor is named, until a time if one is given.
5. The first rule whose questions are all true. A question compares an attribute (one of, starts with, ends with, contains, pattern, numbers, times, version numbers) or asks for a segment, and can be turned around. Someone without the attribute never fits, either way.
6. Everyone else.

Points 5 and 6 give one variation, a split by shares, or a **gradual** change: from one variation to another in steps, such as 1% for a day, 10% for three days, then everyone. The share follows from the clock, so no job has to run, and `hold` stops it where it is or `go_back` ends it, at once. `go_on` lets a change that was held grow again from the share it has, as if no time had passed. A change that waited for its hour or for a second person starts when it is made. So does one that comes back with an earlier setting or is copied from the other environment, unless it runs there already. Editing one that is held does not let it go on: only `go_on` does. The clock also runs while the flag is off, so whoever turns it on later starts in the middle, and the page says so.

The draw is a keyed hash of the flag, the kind and the key, or of an attribute, so that a family or a device gets the same. Whoever has the new variation keeps it while the share grows. A visitor without an id gets the first variation of a split, and the old one during a gradual change.

```rust
/// Everything is read before, so that deciding never waits. `None` for a flag that is not there.
/// Each flag and each segment is looked at once, however many ask for it.
impl<'a> Deciding<'a> {
    pub fn new(who: &'a Who, known: &'a dyn Known) -> Self;
    pub fn decide(&mut self, flag: &'a str) -> Option<Decision<'a>>;
    pub fn is_in(&mut self, segment: &'a str) -> bool;
}
/// What a person changes, one meaning each: turn on, add a rule, name a visitor, go back, ...
pub fn apply(setting: &Setting, steps: &[FlagStep], now: Timestamp) -> Result<Setting, NoSuchRule>;
```

A change is a list of steps, with the versions of the setting and of the flag that were seen. So what a person approved is what is set, also if someone changed a value meanwhile. All steps are made or none. Going back to an earlier setting, and copying from the other environment, is the step `replace`.

## Asking from a site

`GET /api/v1/flags/evaluate?visitor=…&who=…&flags=…&environment=…` answers the variation and the value of each flag. It works from a static page and needs no key. Any page may read it, and with a sign-in only a listed website of the studio. A page treats a slow, broken or missing answer as "use what I have". It names the flags it wants, because every answer reads the flags that are asked for and those they need.

- **Only flags marked for sites** are answered, except to a website's own server. Anyone can read what they say, in the test environment too, so a flag hides nothing by itself. What must stay secret is decided on a server.
- **What a page says of a visitor is only that**: it can say anything. The kind `person` is the exception. We fill it from the sign-in and drop what the page sent: `level`, `tags`, `has_pass` and `is_staff`. So a rule on members can be trusted, with no signature by the site (LaunchDarkly's secure mode). It works for someone who signed in on the studio's own site ([section 19](19-site-interface.md)), whose page then sends the token of the site session, and on the instance's own pages. `has_pass` means a pass that can be used today.
- **The reason is never sent to a page**, because it could tell a client which tag staff gave them. The variation itself can hint at it: do not write a rule on a tag whose effect its bearer should not see.
- **Nothing is stored** about a visitor by asking.
- `who` stands in the address, so it is for coarse things such as a country, never for names or addresses of people.

## The script for websites

`/embed/flags-v1.js` on the instance is one small file without a look of its own. A static page imports it from there, and so can a build. It is the calls above, with what every site would have to write again:

```js
import { openFlags, rememberVisitor } from 'https://book.example.com/embed/flags-v1.js';
const flags = openFlags({ flags: ['new-heading'], visitor: rememberVisitor() });
await flags.ready;                                   // 0.8 seconds at most, and it never fails
heading.textContent = flags.value('new-heading', 'Move with us');
flags.shown('new-heading');                          // tests, and whether the flag is still in use
form.addEventListener('submit', () => flags.track('trial-form-sent'));
```

- **The page always has something to show.** Without an answer, or with a value of another kind than the page has, `value` gives what the page has.
- **The next page waits for nothing.** The last answer to each question is kept in the browser for a day and used at once, and the new one is asked for behind it. `onChange` says when a flag gives something else, such as one that was turned off in a hurry. Every five minutes it asks again.
- **`rememberVisitor` keeps a random id** in the browser. It is for visitors who agreed to that. Without `visitor` nobody is drawn and nothing is kept. `rememberVisitor` gives none where the browser keeps nothing, or one person would count as many. `forgetVisitor` takes both away, and every open page goes on without the id. A site with ids of its own calls `change({ visitor: undefined })`.
- **Someone who signed in:** `token` gives the site session, and `change` asks anew, with whatever it is not told as before. Then it says again what is on the screen, so that what they buy and book counts. An answer kept for someone signed in is not used for whoever comes after they signed out.
- What was seen arrives before what was done after it, or the event would count for nobody. An event that got no answer is sent once more with the same id.

The page of a flag shows this code ready to paste. The packages of section 19 will bring the same with types.

## On a website's own server

A website with a server of its own can decide flags there: the page is right from its first byte, no visitor waits for a question to us, and a flag can hide something. The server needs the key of [section 19](19-site-interface.md). `GET /api/v1/flags/rules?environment=…` gives it the settings, the values, the running tests and the key of the draws, and refuses everyone else. `/embed/flags-server-v1.js` does the rest. Most servers can't import from an address, so the site keeps a copy of the file.

```js
import { openFlagRules } from './flags-server-v1.js';
const rules = openFlagRules({
  instance: 'https://book.example.com', site: 'https://www.example.com', key: process.env.OPENMIND_SITE_KEY,
});
// For each request:
const flags = rules.for({ flags: ['new-heading'], visitor: idOfTheirs, network: addressOfTheirs });
await flags.ready;
const heading = flags.value('new-heading', 'Move with us');
flags.shown('new-heading');
flags.close();
```

- **The same answer as ours.** The decision is written a second time, in TypeScript. `npm run gen` lets the Rust code decide made-up flags for made-up visitors, and a test asks the copy the same. Whoever changes how a flag decides changes both, or that test fails.
- **What only we know stays here.** A flag that asks who signed in or whom a segment names is not in the rules, nor is one that needs such a flag. The same goes for patterns and times, which other languages read a little differently. The rules list these flags, and the script asks us for them alone, visitor by visitor. An id that is named in a flag itself does travel. A key that is in neither list decides nothing, and nobody is asked.
- **Every flag**, also those that no page may ask for. The server decides what it shows, so whoever writes it must not pass on the rules. A test still needs a flag for sites.
- **New rules** are asked for when the ones it has are older than 30 seconds, behind the visitor who comes then. When they are twice as old, that visitor waits for the new ones. So a flag turned off in a hurry is off a minute later at most, as long as the instance answers.
- **Without an answer the old rules stay**, however old. Before the first answer the page has what it has. A visitor waits three quarters of their `wait` at most, and nobody waits behind a question that takes long. After one that failed the script rests for five seconds. It writes a line to the log of the server when something is wrong, such as an ended key. Ending a key stops new rules, not the ones a server already has.
- **A server that sleeps between visitors** passes `later: (work) => context.waitUntil(work)`, or what was seen may never arrive.
- **The key of the draws** tells what a visitor gets, and nothing else. Whom a test counted is marked with another key, so nobody can find a visitor in it.

## Who may

| | Person | Their agent |
|---|---|---|
| Make a flag that no site may ask for; change the name, texts and variations of any | `marketing.edit` | Does it alone |
| Make a flag for sites | `marketing.approve` | Proposes it |
| Set it in `test` | `marketing.edit` | Does it alone |
| Turn it off in `live` | `marketing.edit`, because that must be quick | Proposes it |
| Anything else in `live`; archive; show it to sites | `marketing.approve` | Proposes it |
| A segment | `marketing.edit`, and `marketing.approve` once a live flag uses it | Proposes it |
| Try it for a client, by their id | also `people.view` | The same |
| Plan a change, and take back one's own before it is approved | `marketing.edit` | Does it alone |
| Approve a planned change of `live` | `marketing.approve` | Never: it proposes the change itself |
| Say that a flag needs two people | `marketing.edit` | Does it alone |
| Say that it does not any more | `company.edit` | Never |
| An address that turns a flag on or off | `marketing.approve` | Never |

A new flag decides nothing until someone sets it, so making one never changes a page. Once it was set in either environment, its variations keep their values and none can be taken away, only added. So the history tells what people saw. One that another flag needs stays too. A flag that an active one needs can't be archived, and a segment in use can't be removed. An archived flag can still be set, so that it lets go of a segment or fits again before it comes back.

**Limits**, because each page view reads them: 300 flags in use, 40 kB for the values of a flag, 100 kB for a setting or a segment, 100,000 names in a segment, 5 patterns in a question, and 20 flags or segments one behind the other. Of a list that is known of a visitor the first 100 count.
`can_go` says that a flag was for a while only and everyone has had the same for a week. Then the code can go on without it.

## Changes that wait

A change can be written down now and made later (`plan_flag_change`): at a time, or as soon as someone approves it. It holds steps, not a finished setting, so two planned changes can both be made. The step `replace` can't be planned: it would undo what was changed until then, such as turning the flag off in a hurry. In `live` a plan does nothing until someone who may approve it does. One whose time has passed by then is made at once. In `test` it needs a time and no approval.

When its time comes, a timed job (`ChangeFlags`) makes the steps on whatever is set then, all or none, and checks the result as if someone pressed the button. A plan that does not fit any more, because a rule is gone or a value is not what was seen, changes nothing and shows as `failed`. The same goes for an edit of a gradual change that was ended or let go on since then, or it would start again what a test took back. So does one that a person approved alone, if the flag needs two people by then. The history names who approved it.

**Two people.** A flag can ask for a second person (`two_people`). Then its `live` setting changes only by a plan that someone other than its maker approved. One person can still turn it off, archive it or hide it from sites, because taking something away must be quick, and set it in `test`. While it is on, it can't be brought back from the archive or shown to sites: turn it off first. What it uses is not covered: a segment, or another flag that it needs. That other flag can ask for two people too.

**Addresses for other services** (`create_flag_trigger`). A service that watches a website calls `POST /t/<secret>`, and the flag is turned off, or on. The secret is shown once, and only its hash is kept. The address keeps working when whoever made it has left, until someone ends it. An ended one stays in the list, because the history names it. Opening it in a browser does nothing, and turning off a flag that is off changes nothing. The Worker keeps no line for each request in its logs (`invocation_logs`), because the address would stand there. An address can turn a flag that needs two people off, but never on. The history shows the address, because no person did it.

## Tests on a flag

A test compares what a flag gives. It changes nothing by itself: the flag already has a **split** or a **gradual change** in one place, a rule or everyone else, and the test counts what comes of it.

**A metric** says what is counted of each visitor: whether something happened, how often, an amount (added up or on average, or a percentile of all), or whether several steps were taken in their order. It has an event, whether more is better, and for how many hours after the first view an event counts. How it counts never changes, or old results would mean something else.

| Event | Who says it |
|---|---|
| `order-paid`, with the price after discounts and without tax or tip, in cents | Openmind, for an order that someone decided on. The next period of a membership is none |
| `class-booked` | Openmind, when a client books a class or a private session themselves. A course counts once, when they join it. What the desk books for them does not count |
| Any other name | The page, with `POST /api/v1/flags/track` and a random id for each event, so that a request sent twice counts once. It can say anything, so take money from `order-paid` |

**Counting.** An answer for a page names the test that counts this visitor (`flag_test_id`). When the value is on the screen, the page says so (`POST /api/v1/flags/seen`), with the same visitor id. The first view counts, once, and only if the draw really gives this visitor that variation: an old copy of a page could say another one. If the page says it again after someone signed in, what they buy and book counts as well. A flag that draws by `person` counts each person once. Only keyed hashes are kept, another one in each test, and they go 30 days after the end. The result stays. Staff who are signed in are never counted, on the website neither, and neither is anyone who was named or had no id to draw by.

**A gradual change is compared fairly.** While 10% have the new variation, they are compared with the 10% who would get it last, not with everyone else. So both sides come on the same days, and nobody changes sides while they are compared. That works until half of all have it, so no step of a change under test may be above 50%. After the last step everyone gets it.

```rust
/// The same numbers always say the same. `present` is the variation that is there today, and `least`
/// the visitors that must count on each side.
pub fn compare(measured: &[Measured<'_>], present: &str, judging: Judging, least: u32) -> Vec<Judged>;
/// Too early, shares wrong, better, better but worse elsewhere, today's is best, or nothing sure.
pub fn says(watched: &Watched<'_>, method: Method, least: Thresholds) -> Says;
/// The first measure that got worse.
pub fn went_worse(watched: &Watched<'_>) -> Option<usize>;
```

| Way of judging | What it is | When it may speak |
|---|---|---|
| `chances` | How likely each variation is to be better, with nothing believed before (Bayesian) | After the planned days |
| `fixed` | A test of the difference of two averages, two-sided. The spread of each side is its own, and with at least 20 on each side a normal curve is close enough | Once, after the planned days |
| `sequential` | The same as a mixture test, right at every look | Any day |

- **Many comparisons** can be made up for, strictly (Bonferroni) or so that few of the answers are wrong (Benjamini and Hochberg), over all metrics and variations together.
- **The first metric decides.** The others must not get worse. If one does, the result says `mixed`.
- **The shares are checked**, in a way that is right however often one looks. If chance alone would ever make the numbers of visitors so uneven in less than one of a thousand tests, something counts wrong, and the test says only that.
- **Few visitors:** nothing is said before each variation has as many as the plan asks for. A metric that leaves out who did nothing, such as the average order, needs that many who did it: two buyers who paid the same would look sure. A percentile near 100 needs some hundred visitors before it has a value. An average of money needs far more visitors than a yes or no, because a few large orders decide it.

**Groups** (`groups_by`). A test can ask to know up to 3 things of each visitor, such as the country the page says or the level of a client. Then the result also says what each of the 20 largest groups did, if at least 10 visitors are in it. The correction for many comparisons counts all groups and metrics together. Still they give ideas for the next test, not proof. It is written down at the first view and never later: whoever saw the new variation and then bought a pass would otherwise stand in the group of those with a pass because of what they saw. So the level of a client is known only of those who were signed in by then. What names or reaches someone is refused by the name of the attribute (key, id, name, email, phone, address and the like, and anything inside another attribute). Values that look like an email address or a phone number, or are longer than 40 letters, are left out, and nothing about a person comes from the page.

**Less noise** (`uses_before`, known as CUPED). Regulars buy a lot with either variation, and that hides a small difference. For averages of `order-paid` and `class-booked` a test can take away what follows from what the same person did in as long a time before they saw it. That is right only for a past that is known before anyone saw a variation. So it is used only of those who were signed in at the first view. Whether someone signs in later can come from what they saw, and their past would then tell the variations apart where nothing differs. Of everyone else there is no past, and nothing changes. So it helps in places that clients see after they signed in, and hardly on a home page.

**Kept out of everything new** (a holdout), and **tests that exclude each other**, need no parts of their own. Both are a flag that others need:

- *Holdout*: a flag `new-things` gives 95% `on` and 5% `off`, and every new flag needs its `on`. Whoever got `off` has the `off` variation of all of them and is in none of their tests. A test on `new-things` itself says what everything new brought together. Its page must ask for `new-things` too.
- *Exclusion*: a text flag `checkout-tests` splits its visitors into `a` and `b`. One flag needs `a`, the other `b`, so nobody is in both tests.

The draw of each flag is its own, so none of this makes the groups of a test uneven.

**Taking it elsewhere** (`list_flag_test_visitors`). One line for each visitor, with what they saw, on which day, what they did and what was asked to know. For a spreadsheet, a warehouse or other statistics. The visitor is a hash that is another one in each test. Still, whoever has the list of orders can find someone by what they paid. So it needs `people.view`, and `money.view` where a metric counts orders, and an agent needs the same two grants.

**Is it still in use?** A page can say once, when the visitor leaves, how often it showed each variation (`POST /api/v1/flags/shown`). `get_flag_use` tells it by day, for a year. Nothing about the visitor is kept. It also says when any page last said so at all, because an empty list means something only if the pages do. Then a flag that no page showed for weeks can go from the code. A request that comes twice counts twice, and whoever wants to could make the numbers up, so they decide nothing.

**Going back by itself** (`when_worse`), for a gradual change. Every five minutes a job (`WatchFlagTests`) looks at the tests that ask for it, always with the `sequential` way, because it looks so often. If a metric got worse, everyone gets the variation of today again (`go_back`), or the change stands still (`hold`). If the shares are wrong, or fewer visitors came than the plan asks for by the time everyone would get it, the change is held too. The history says why. If the job itself came too late for that, the test ends with `too_few`. Each time, the keeper of the flag and whoever changed its setting last get an email, in their own language, if they still do marketing.

This needs no approval, also for a flag that needs two people, because whoever approved the change approved what it starts from, and going back only takes something away. Of a split nobody approved that everyone gets one of its parts, so a test on a split does nothing by itself. Then a person decides (`stop_flag_test` with `keep`).

After a hold a person looks at the results and says `go_on` or `go_back`. If the test still runs and there are still too few visitors, it is held again ten minutes before the end.

**What someone could do from outside.** A page is public, so anyone can send views and events that never were. The draw is checked, but a program can make up visitors until enough have the new variation. At worst a release goes back or stands still without a reason, never forward, and the history shows it. Where that matters, take `order-paid` as the metric, or watch the results without `when_worse`.

**What ends a test:** a person; a measure that got worse; the end of a gradual change; 92 days, for a split or a change that is held; archiving the flag or hiding it from sites; and every change to what is tested, because from then on visitors get something else. That is the split or the steps themselves, the draw, the flags it needs, and the questions of the rule and of those before it. Turning the flag off, naming a visitor, holding a change or letting it go on does not end it, and neither does a change to a segment. To test again, make another test: each has its own visitors.

| | Person | Their agent |
|---|---|---|
| Make a metric; make, start or stop a test | `marketing.edit` | Does it alone |
| Stop it and give everyone one variation | `marketing.approve` | Proposes it |

A start shows nobody anything new, so it needs no approval. Pages must be able to ask for the flag. At most 30 tests run at once. Prices are never tested.

## Order of work

1. **Flags**: all of the above. Built.
2. **Safe releases**: changes planned for a time, changes that a second person approves, and addresses that turn a flag on or off when another service calls them. Built.
3. **Tests on a flag**: metrics, tests, and releases that go back by themselves, as above. Groups, less noise, holdouts and exclusion, export, and how often a flag is used. Built. Webhooks for changes come with those for everything else ([section 19](19-site-interface.md), step 9).
4. **Screens** in the marketing hub, an email when a release goes back by itself, and the script for websites, with an answer kept for the next page. Built.
5. **Deciding on a website's own server**, without a question to Openmind for each visitor. Built.

## What is left out, and why

| At LaunchDarkly | Why not here |
|---|---|
| Tests inside a data warehouse; Slack, Jira, Datadog, ServiceNow and the like | They need accounts elsewhere. Webhooks and the API reach them |
| Session replay, error and performance monitoring | A product of its own, and it records what clients do |
| Configuration and judging of AI models | Openmind calls none. A flag with JSON can hold a prompt or the name of a model |
| Relay proxy | It spares servers a connection to LaunchDarkly. Here the instance is the studio's own |
| Shares of a test on a flag that move to the better variation by themselves | Tests of words do that. A flag keeps no visitor on what they saw first, so moving its shares would change what people see in the middle of a test |
| Migration flags | They move a database between two systems with code on both sides. A text flag can hold the stages |
| About 30 SDKs | A script for websites, the REST API and MCP |
| Removing old flags from code by itself; finding flags in code | Needs access to the site's code. The studio's agent has that, and `can_go` tells it which |
| Workflows and release policies | LaunchDarkly is retiring them |
| Deleting a flag for good | Archiving keeps the history |
| More projects and environments, teams, SSO | One instance is one company. Roles and sign-in are those of Openmind |
