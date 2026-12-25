# 9. Self-hosted and managed

The same signed release runs in both. A test suite runs against both set-ups before every release.

## What a release is

`openmind-<version>.tar.gz`: the compiled Worker, the web app, migrations, a manifest (version, schema version, needed bindings, settings with descriptions) and a signature. It is built once, by CI, from a tag. Nobody who installs it needs Rust.

## Self-hosted

**Needs:** a Cloudflare account on the Workers Paid plan (from $5 a month) with R2 turned on, and a Stripe account to take cards. A domain in Cloudflare is needed only for Cloudflare Email or an own address.

**Way 1, in the browser:** a "Deploy to Cloudflare" button on a small public repository that holds the current release and its settings. Cloudflare copies it to the person's GitHub or GitLab account, creates the bucket and object, asks for the settings and deploys. This way needs a public repository. The product's source can be separate from it. Two of the settings are secrets: `ROOT_SECRET` and `SETUP_CODE`. The guide page makes both in the person's browser, with a button to copy them and a recovery sheet to save. An instance without a strong enough value for each answers only with "finish the set-up".

**Way 2, in a terminal:**

```
npx openmind-host create      signs in through Wrangler, creates what is needed, deploys, prints the address
npx openmind-host doctor      checks settings, connections, limits, backup age, release age
npx openmind-host upgrade     checks the signature, takes a backup, deploys, checks health, or goes back
npx openmind-host backup | restore | export
```

The installer is TypeScript in `deploy/`, and strict like the rest. It keeps no secrets on disk and is safe to run again: each step first looks at what exists.

**First visit:** `/set-up` asks for the `SETUP_CODE` (the installer makes and prints one), then for the owner's email, company, studio, time zone and currency. Five wrong codes lock the page until a new code is set. It closes for good after use.

**Upgrades:** the settings page says when a release is out, and what is new. With way 1, a small workflow in their repository opens a pull request for each release. The company decides when. Security releases are marked. A release supports direct upgrades from the 12 months before it.

**What self-hosters may use from us, all optional:** push relay, Google and Meta sign-in broker, studio code directory. Nothing else calls home. There is no telemetry unless they turn it on.

## Managed (Openmind Cloud)

Four Workers in `crates/cloud`, in our account:

| Worker | Job |
|---|---|
| **Front door** | Looks up the host name, applies limits, and passes the request to that company's Worker. Holds no studio data |
| **Control plane** | Customers, plans, billing, releases, operations. Its own D1 database ([control-schema.sql](control-schema.sql)) |
| **Relay** | Push, broker, directory, email delivery news |
| **Payment relay** | The only holder of our Stripe platform key (section 5). No public address except Stripe's events |

Each company is one Worker with its own Durable Object, bucket and secrets. The first studios run as ordinary Workers. From about 10 on they are in a **Workers for Platforms** namespace, for the reasons under *What we charge*. That plan costs $25 a month and includes 1,000 Workers, then $0.02 each. Ordinary Workers stop at 500 per account.

What this gives: a company's Worker can reach only what is bound to it. A bug in one query cannot show another company's clients, because they are not in that database.

Two things we accept: gradual rollout by share of traffic is not offered inside a namespace, so we roll out by rings of companies instead. And `caches.default` is off there. A new instance's object is created with a location hint near the studio.

```rust
/// What the control plane asks of the hosting platform. Every call can be repeated safely.
#[async_trait(?Send)]
pub trait Host {
    async fn ensure_bucket(&self, name: &BucketName, region: Region) -> Written<()>;
    async fn put_script(&self, spec: &ScriptSpec) -> Written<ScriptVersion>;
    async fn put_secret(&self, script: &ScriptName, name: SecretName, value: &Secret) -> Written<()>;
    async fn ensure_hostname(&self, name: &Hostname, for_script: &ScriptName) -> Written<HostnameState>;
    async fn probe(&self, origin: &Origin) -> Result<InstanceHealth, ServiceFault>;
    async fn delete_script(&self, name: &ScriptName) -> Written<()>;
}
pub trait Metering { fn add(&self, instance: InstanceId, meter: Meter, amount: u32); }
```

An operation (create, upgrade, roll back, suspend, export, delete) is a list of named steps saved in `operations`. After a crash it goes on from its step.

**Shared services.** Stream, Email and RealtimeKit belong to our account. An instance does not get account-wide keys: it calls the relay through a service binding, and the relay checks which instance is asking and that the video, room or sending domain is its own. So `VideoHost`, `LiveRooms` and `MessageSender` each have a second small adapter, `ViaRelay`, that passes the same contract tests.

**Rollout:** our own test company, then ring 1 (companies that opted in), ring 2, ring 3. The next ring starts after a day with healthy numbers. Going back means deploying the release before, which works because schema changes take two releases.

**Custom domains:** Cloudflare for SaaS. The company adds one DNS record.

**Not paying:** reminders, then read-only after 21 days, then suspended after 60, with export open the whole time. Deletion only after 90 more days and three notices. Clients' bookings are never held hostage.

**Our access:** operators see health and counts, not client data. To look inside, the owner makes a `support_access` row in their own instance, with an end time. The operator's request is signed by the control plane and names that row. The instance checks the signature, the row and the end time. The control plane cannot make the row. Everything done under it is logged on the company's own audit page.

## Moving between them

1. Create the new instance.
2. Rehearse: export, load, compare counts and money totals.
3. Set the old one to read only. Wait until no payment work is running or uncertain; the move does not go on before that. Copy the rest, check again.
4. Change the address. The old one forwards for 90 days.

Cards do not move, because they are in the company's own Stripe account. Leaving Openmind Cloud means pasting a restricted key of that account and disconnecting our platform; the customers and saved cards stay **[check]**. Videos are ingested again from the masters. Connections are signed in again, because their secrets are sealed with each instance's own key. Phones that added the studio by code follow the directory by themselves; the others get a notice from the old address.

## What it costs to run

For one studio with 1,000 clients and 200 classes a month, requests and storage are expected to stay within the $5 Workers plan. Video is the real cost: Stream charges by minutes stored and watched. Milestone 1 measures a simulated month.

## What we charge

**Cost plus: each studio pays what it costs us, plus a small margin, and never less than a minimum.** The aim, set by Ryan, is to never run at a loss, not to earn much. Self-hosting is free.

```
month = the larger of   minimum
                        share of fixed costs + sum of (what was used × its unit cost × (1 + margin))
```

| Part | Default in the plan | Why |
|---|---|---|
| Minimum | $25 a month | One studio alone covers all fixed costs |
| Share of fixed costs | $15 a month | Used in the sum above when a studio uses a lot |
| Margin on use | 30% | Covers card fees on our invoice, rounding and a price rise that we notice late |
| Share of card sales | **None** (`fee_bps = 0`) | Not needed to cover costs. It can be turned on later, for new accounts or with notice (section 5) |
| Features | All of them | One plan |

**Fixed costs** are what we pay however few studios there are. The rule from Ryan: **one studio must already cover them.** So the managed service starts small:

| | From the first studio | From about 10 studios |
|---|---|---|
| Studios run as | Ordinary Workers, one for each, on the $5 plan | Workers for Platforms, $25 |
| Apple developer account, $99 a year **[check]** | $8.25 | $8.25 |
| A domain | about $1 | about $1 |
| Fixed, a month | **about $14** | **about $34** |

Each company still has its own Worker, database and bucket in both, so nothing changes for a studio. Only the `Host` adapter differs. The move to the bigger plan is made when it is needed, and only if the studios of that month already pay for it, which a test checks. Whether the $25 comes on top of the $5 plan is a **[check]**; at 10 studios it holds either way.

With one studio, the worst case is a studio that uses about $7.70 a month: it pays $25, and about $1.80 is left after its use, all fixed costs and card fees (3.6% + 30 cents assumed). With less or more use, more is left. A test runs this sum for every use from $0 to $2,000 and fails if the result is ever below zero.

**What keeps it from going below:**

- **Everything that costs us money has a meter** (`usage_days`), counted per studio. A type of use without a meter and a unit cost cannot be turned on in the managed service.
- **Unit costs are dated data** (`unit_costs`). Each month a job compares the sum of all meters with the providers' real bills. A difference above 5% opens a task before invoices go out. Invoices use the higher of the two for each meter.
- **The minimum is paid in advance,** at the start of each month. There is no free trial that costs us money: a try-out studio (section 15) has no video, no mail and no payments, and ends after 14 days.
- **Amounts round up** to the next cent.
- **Large use is paid as it happens.** When a studio's open use passes $25, or the limit its owner set, it is charged then, not at the end of the month. If that charge fails, new video, live and bulk mail pause. Booking never does.
- A price rise by a provider is passed on from the next month, as the terms say. A higher margin or minimum needs 60 days' notice.

*Examples:* a studio without video is expected to use a few dollars a month, so it pays $25. One with 6,000 minutes of video, watched for 60,000 minutes a month, costs $30 + $60 = $90 at Cloudflare Stream's prices (its page, 2026-12-25), so it pays $15 + $117 = $132, and its other small use.

The owner sees the use, the cost and the expected invoice on one page, every day.

*What this does not cover:* Ryan's own time for support. If that grows, the minimum is the number to raise.

## Backups

- **Point-in-time recovery** from Cloudflare covers the last 30 days, for mistakes noticed quickly.
- **Our own backup** goes to R2 nightly, encrypted, and can be opened without Cloudflare's help.

*How it is made:* the object reads all tables in one go, without a pause, so nothing can change in between, and packs them in memory. Then it writes the packed parts to R2. For a database of 100 MB the studio waits a second or two, at its quietest hour. M1 measures this. Because rows are packed as they are read, databases up to about 300 MB should fit in the memory limit; that is an estimate until M1 measures it. Before a company comes near that, a larger method is built: the same read in pages, with changed rows read again at the end. The settings page shows the size.

Cloudflare also has an export of an object's database, new this month. Its page says it is meant for debugging and not for backups, can miss the latest writes, and cannot be loaded back. So we do not use it for this.

Then the copy is checked: hashes, row counts, foreign keys, journal sums. Only then is it called a backup. Each week, one is restored into an empty test object and compared.

**Restore** is a preview by default, takes a backup of the present first, runs the erasures again, and holds all effects until a person has seen the list. An old backup must not send old emails or charge old bills.
