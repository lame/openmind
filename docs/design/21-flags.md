# 21. Feature flags

A flag decides which variation of something each visitor gets: on or off, a text, a number or any JSON. It changes what a site or an app shows without a new version of it. The model is LaunchDarkly, whose documentation was compared on 2026-12-26 through a search engine, because its own pages could not be opened from here.

A/B tests of words stay as they are ([section 14](14-marketing-hub.md)). Part 3 below lets a test run on a flag too.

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

Points 5 and 6 give one variation, a split by shares, or a **gradual** change: from one variation to another in steps, such as 1% for a day, 10% for three days, then everyone. The share follows from the clock, so no job has to run, and `hold` stops it where it is or `go_back` ends it, at once.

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

- **Only flags marked for sites** are answered. Anyone can read what they say, in the test environment too, so a flag hides nothing by itself. What must stay secret is decided on a server.
- **What a page says of a visitor is only that**: it can say anything. The kind `person` is the exception. We fill it from the sign-in and drop what the page sent: `level`, `tags`, `has_pass` and `is_staff`. So a rule on members can be trusted, with no signature by the site (LaunchDarkly's secure mode). It works for someone who signed in on the studio's own site ([section 19](19-site-interface.md)), whose page then sends the token of the site session, and on the instance's own pages. `has_pass` means a pass that can be used today.
- **The reason is never sent to a page**, because it could tell a client which tag staff gave them. The variation itself can hint at it: do not write a rule on a tag whose effect its bearer should not see.
- **Nothing is stored** about a visitor by asking.
- `who` stands in the address, so it is for coarse things such as a country, never for names or addresses of people.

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

A new flag decides nothing until someone sets it, so making one never changes a page. Once it was set in either environment, its variations keep their values and none can be taken away, only added. So the history tells what people saw. One that another flag needs stays too. A flag that an active one needs can't be archived, and a segment in use can't be removed. An archived flag can still be set, so that it lets go of a segment or fits again before it comes back.

**Limits**, because each page view reads them: 300 flags in use, 40 kB for the values of a flag, 100 kB for a setting or a segment, 100,000 names in a segment, 5 patterns in a question, and 20 flags or segments one behind the other. Of a list that is known of a visitor the first 100 count.
`can_go` says that a flag was for a while only and everyone has had the same for a week. Then the code can go on without it.

## Order of work

1. **Flags**: all of the above. Built.
2. **Safe releases**: changes planned for a time, changes that a second person approves, a release that goes back by itself when a measure gets worse, plans of steps to use again, and addresses that turn a flag on or off when another service calls them.
3. **Tests on a flag**: goals of our own (a count, an amount, several steps in a row), measures that must not get worse, groups kept out of every test, tests that exclude each other, a check that the shares came out as planned, a second way to judge (fixed or sequential, with corrections for many comparisons), less noise from what was known before, results by attribute, and export.
4. **Screens** in the marketing hub, and the packages for sites of [section 19](19-site-interface.md), with an answer kept for the next page and a rule set for servers.

## What is left out, and why

| At LaunchDarkly | Why not here |
|---|---|
| Tests inside a data warehouse; Slack, Jira, Datadog, ServiceNow and the like | They need accounts elsewhere. Webhooks and the API reach them |
| Session replay, error and performance monitoring | A product of its own, and it records what clients do |
| Configuration and judging of AI models | Openmind calls none. A flag with JSON can hold a prompt or the name of a model |
| Relay proxy | It spares servers a connection to LaunchDarkly. Here the instance is the studio's own |
| Migration flags | They move a database between two systems with code on both sides. A text flag can hold the stages |
| About 30 SDKs | TypeScript packages, the REST API and MCP |
| Removing old flags from code by itself; finding flags in code | Needs access to the site's code. The studio's agent has that, and `can_go` tells it which |
| Workflows and release policies | LaunchDarkly is retiring them |
| Deleting a flag for good | Archiving keeps the history |
| More projects and environments, teams, SSO | One instance is one company. Roles and sign-in are those of Openmind |
