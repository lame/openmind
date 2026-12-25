# Openmind: design and implementation plan

Status: **draft for review**. No product code is written from this until it is accepted.

Openmind runs a studio, or a franchise of studios: schedule, bookings, clients, instructors, payments, statements, messages, video and social posts. It replaces Mindbody or Arketa. The back end is Rust on Cloudflare. One TypeScript app serves web, iPhone and Android.

## Ryan's requirements, and where they are met

| Requirement | Where |
|---|---|
| Rust back end; one portable front end for web and phones; Cloudflare | [1](01-architecture.md), [7](07-frontend.md) |
| One instance for one studio or a franchise; separate companies apart | [1](01-architecture.md), [3](03-data-model.md) |
| Easy self-hosting, or a managed version they pay us for | [9](09-hosting.md) |
| Bring data from Mindbody and Arketa | [8](08-import.md) |
| Class and instructor scheduling, management | [2](02-domain.md), [6](06-api.md) |
| Communication, tagging, tracking, basic analytics | [2](02-domain.md), [3](03-data-model.md), [5](05-integrations.md) |
| Financial statement tracking | [2](02-domain.md), M7 in [12](12-build-plan.md) |
| Own video hosting and streaming, social media | [5](05-integrations.md) |
| Specific interfaces, abstractions and data model | [2](02-domain.md), [3](03-data-model.md), [4](04-interfaces.md), [schema.sql](schema.sql) |
| Connection patterns inspired by Mat & Maternity | [4](04-interfaces.md), [5](05-integrations.md) |
| Strict types, complexity cap, lint, unit and integration tests in commit hooks | [11](11-quality-gates.md) |
| Build order | [12](12-build-plan.md) |
| What is unsure, and choices to make | [13](13-open-points.md) |

Also: [security and privacy](10-security-privacy.md).

## Ten decisions that shape the rest

1. **One company, one instance**: a Worker, a SQLite Durable Object and an R2 bucket. No tenant column.
2. **The same signed release** is self-hosted or managed. Managed companies are separate Workers in Workers for Platforms.
3. **One Durable Object is the authority**, so a booking is read, decided and written in one step.
4. **Rules are pure Rust** that take facts and return a plan or a named refusal.
5. **Every outside write is a row in `effects`**, saved with the change that needs it. A lost answer becomes "maybe" and is settled by reading.
6. **One client makes every outside call**, behind small ports named for the need.
7. **Each company uses its own Stripe account.** We are never in the flow of money.
8. **We run the membership calendar; Stripe only charges.** One unique row per period makes double billing impossible.
9. **Imports are rehearsed**, balance to the cent before the switch, and charge or message nobody.
10. **The hooks run everything**: types, lints, a complexity cap of 10, unit and integration tests.

## Words

**Company**: our customer. **Merchant**: a legal entity that takes money. **Studio**: a place with its own schedule and team. **Service**: what is offered, such as "Prenatal yoga". **Session**: one class at one time. **Entitlement**, or pass: the right to attend. **Effect**: one piece of work for the outside world. **Port**: a trait for something outside. **Adapter**: the code that fulfils it for one provider.
