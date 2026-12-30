# Handoff

State of the work on 2026-12-26, for picking it up without earlier context.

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
| 65 | Client groups for emails, returned mail |
| 66 | Card reader, deposits, no-show fees |
| 67 | Attendance, retention, sales and instructor reports |
| 69 | Website integration: saved cards, SDK, guide for LLMs |
| 70 | Full export, faster imports |
| 71 | The `openmind` command line tool |
| 72 | Going live by line of business, practice mode |
| 73 | Feature flag screens, script for websites |
| 75 | Text messages |
| 76 | Staff pay |
| 77 | Faster first load, phone menu, passkeys |

## Started, not in the batch

| Work | State | Next step |
|---|---|---|
| Monthly money report and accountant's files | Finished and reviewed | Open the pull request |
| Emails that send themselves | Finished and reviewed | Next batch |
| Amazon SES as a second email service | Written, review found faults | Fix them, above all that emails due during an outage are lost |
| Hosting, installer and upgrades | The installer goes back, repairs, backs up and restores. There is a guide for self-hosters, and the rules of the managed service. None of it has run on a real account | Workers of the managed service, the button, moving between hosts |
| Client notes, joining duplicate clients, reading straight from Mindbody | Written, review found 13 faults, none fixed | Fix them, then a later batch |
| Try-out studio, builds of static websites, news for a website's own server | The first two are done, the last is half done | Finish the news, then the site checker |
| Flags decided on a website's own server | Built | Join with the server keys from 69, then review |

## Not proven yet

- Real Cloudflare, Stripe, Twilio, Mindbody, Google and email services.
- Safari, Firefox and real phones.
- The accountant's files, which an accountant should look at before a studio relies on them.
