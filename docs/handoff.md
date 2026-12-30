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
| 79 | A month beside others, bills written down, files for the accountant |
| 80 | Reading Mindbody directly, notes on clients, joining two records of one person |
| 81 | Emails that send themselves, Amazon SES as a second email service |
| 82 | Flags decided on a website's own server |
| 83 | Installer, backups, restore over live data, the first rules of the managed service |
| 84 | News for a website's own server, new builds of static websites, the beginning of the try-out studio |

The batch before it was 78, with 65 to 77.

## Started, not in the batch

| Work | State | Next step |
|---|---|---|
| Managed service | The front door and the control plane run on one machine, against a made-up Cloudflare ([how to run it](managed-service.md)) | A real account, the relay, a payment provider, the button, moving between hosts |
| Try-out studio | It exists, without cards | Made-up cards, then the site checker |

## Not proven yet

- Real Cloudflare, Stripe, Twilio, Mindbody, Google and email services.
- Safari, Firefox and real phones.
- The accountant's files, which an accountant should look at before a studio relies on them.
