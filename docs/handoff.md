# Handoff

State of the work on 2026-12-30, for picking it up without earlier context.

## Start here

1. Read `docs/design/`: section 12 is the build order, section 13 the open points.
2. Read `docs/ci-and-releases.md` for how changes are reviewed and merged.
3. Take up one or two items from the table below at a time.

## How work is merged

- Finished work is joined into one large batch, and the six checks run once for the whole batch.
- Single pull requests stay drafts and are tested locally.
- `main` needs all six checks and an up-to-date branch.
- Generated files are never merged by hand: take either side, then run `npm run gen`.

## The batch that brings this file

| Pull request | What it adds |
|---|---|
| 86 | A board that is easier to use, planning the week, time to the minute, board emails, a person's own Google Calendar |
| 87 | Websites sign people in with Openmind, and staff manage accounts |
| 89 | Videos, webinars and online meetings |
| 90 | The rules of who may do what in Cedar, beside today's check, in tests only |

The batch before it was 85, with 79 to 84. The first was 78, with 65 to 77.

## Started, not in the batch

| Work | State | Next step |
|---|---|---|
| Managed service | Its rules are written, and nothing runs them | The Workers for it, the button, moving between hosts |
| Rules of who may do what | They are compared with today's check in tests, and decide nothing yet | Step 2 in section 27 of the design |
| Pictures in emails to clients, and a test to oneself | Built, with screens, on the branch `claude/project-thread-7b9etk` | Open one in real email programs, sent through a real account |
| Try-out studio | It exists, without cards | Made-up cards, then the site checker |

## Not proven yet

- Real Cloudflare, Stripe, Twilio, Mindbody, Google and email services.
- Safari, Firefox and real phones.
- The accountant's files, which an accountant should look at before a studio relies on them.
