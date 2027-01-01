# Openmind: design and implementation plan

Status: **accepted by independent review on 2026-12-25, merged at Ryan's request.** Three rounds by separate Fable 5.2 reviewers: round 1 refused it with five gaps, round 2 accepted it, and round 3 accepted the payment change. A fourth review accepted section 18. Smaller findings of rounds 2 to 4 were settled after each round; the last ones were checked by the author, not reviewed again. The interface for websites (sections 16 and 19) was judged on 2026-12-26 by two more: the first refused it, the second accepted it. Saved cards on a site came after that, and two others judged them in the same way: refused, then accepted. Smaller findings were settled in the same way.

Openmind runs a studio, or a franchise of studios: schedule, bookings, clients, instructors, payments, statements, messages, video, marketing and the website. It replaces Mindbody or Arketa, and tools such as Buffer beside them. The back end is Rust on Cloudflare. One TypeScript app serves web, iPhone and Android. Everything a person can do, their agent can do through the API and MCP.

## Ryan's requirements, and where they are met

| Requirement | Where |
|---|---|
| Rust back end; one portable front end for web and phones; Cloudflare | [1](01-architecture.md), [7](07-frontend.md) |
| One instance for one studio or a franchise; separate companies apart | [1](01-architecture.md), [3](03-data-model.md) |
| Easy self-hosting, or a managed version | [9](09-hosting.md), [5](05-integrations.md) |
| Bring data from Mindbody and Arketa | [8](08-import.md) |
| Class and instructor scheduling, management | [2](02-domain.md), [6](06-api.md) |
| Communication, tagging, tracking, basic analytics | [2](02-domain.md), [3](03-data-model.md), [5](05-integrations.md) |
| Financial statement tracking | [2](02-domain.md), M3 and M7 in [12](12-build-plan.md) |
| Own video hosting and streaming, social media | [26](26-video-live.md), [5](05-integrations.md) |
| What Buffer does, an Instagram feed, A/B tests, one marketing hub | [14](14-marketing-hub.md) |
| All of LaunchDarkly's functionality in the A/B tests | [21](21-flags.md) |
| Full API and MCP server; agents create and manage sites | [15](15-agents-api-mcp.md), [6](06-api.md) |
| Usable by static and dynamic sites; replaces Mindbody on a studio's present site | [16](16-sites.md) |
| Websites built by agents on the API: flexible, secure, checkout on the site | [19](19-site-interface.md), [16](16-sites.md) |
| Connect Google, Mailchimp and other apps in one press | [23](23-connections.md), [5](05-integrations.md) |
| Businesses with only private sessions, or a mix | [18](18-private-sessions.md) |
| A board for tasks and projects, and time cards for other work | [20](20-board-and-time.md) |
| One journey for owners, employees and clients, with administration | [17](17-journeys.md) |
| Specific interfaces, abstractions and data model | [2](02-domain.md), [3](03-data-model.md), [4](04-interfaces.md), [schema.sql](schema.sql) |
| Connection patterns proven in an earlier project | [4](04-interfaces.md), [5](05-integrations.md) |
| Strict types, complexity cap, lint, unit and integration tests in commit hooks | [11](11-quality-gates.md) |
| Build order | [12](12-build-plan.md) |
| A page for variables and secrets, for each environment and each deployment | [22](22-variables.md) |
| What studios count on in other software: reports, fees, texts, leads, a front desk that answers | [24](24-everyday-needs.md) |
| A command line tool that signs in to any instance, hosted or self-hosted, and that agents use well | [25](25-command-line.md) |
| Videos, webinars and online meetings on the studio's own pages | [26](26-video-live.md) |
| Who may do what: people, relationships, limits, agents, desk tablets | [27](27-access.md), [6](06-api.md) |
| Who notices when something breaks: measurements, alerts, dashboards | [33](33-monitoring.md) |
| What is unsure, and choices to make | [13](13-open-points.md) |
| Moving a studio between self-hosted and managed | [28](28-moving.md) |
| A choice of where the records are kept: SQLite, or a PostgreSQL hosted elsewhere | [29](29-data-store.md), designed and not built |
| What people see and can still do while Stripe, emails or texts are down | [34](34-outages.md) |
| How many people may want a class at once, and what slows a large studio down | [30](30-busiest-day.md), measured |
| No loss of data: a ledger of every change at another company, to rebuild any moment | [31](31-ledger.md). The ledger in the database and the sending are built, reading it back is not |
| Nothing slow holds up a studio, and reports have a copy of their own | [32](32-slow-work.md). Reports in short pieces, pauses between jobs and the check are built, the copy is not |

Also: [security and privacy](10-security-privacy.md).

## Twelve decisions that shape the rest

1. **One company, one instance**: a Worker, a SQLite Durable Object and an R2 bucket. No tenant column.
2. **The same signed release** is self-hosted or managed. Managed companies are separate Workers, in Workers for Platforms once there are about 10.
3. **One Durable Object is the authority**, so a booking is read, decided and written in one step. A PostgreSQL elsewhere is designed as a second choice ([29](29-data-store.md)).
4. **Rules are pure Rust** that take facts and return a plan or a named refusal.
5. **Every outside write is a row in `effects`**, saved with the change that needs it. A lost answer becomes "maybe" and is settled by reading.
6. **One client makes every outside call**, behind small ports named for the need.
7. **Each company uses its own Stripe account,** and is the seller. We never hold a studio's money.
8. **We run the membership calendar; Stripe only charges.** Unique periods, and one open payment for each order, prevent double billing.
9. **Imports are rehearsed**, balance to the cent before the switch, and charge or message nobody, because a merchant that is not live cannot.
10. **The hooks run everything**: types, lints, a complexity cap of 10, unit and integration tests.
11. **One registry of commands** makes the API, the MCP tools, the SDK and the CLI. Each has a dry run. Serious steps by an agent need a person.
12. **A studio's website is built on the API,** by the studio or its agent, with no widgets of ours. Only the payment box is a frame from the instance.

## Words

**Company**: our customer. **Merchant**: a legal entity that takes money. **Studio**: a place with its own schedule and team. **Service**: what is offered, such as "Prenatal yoga". **Session**: one class at one time. **Entitlement**, or pass: the right to attend. **Effect**: one piece of work for the outside world. **Port**: a trait for something outside. **Adapter**: the code that fulfils it for one provider.
