# 9. Self-hosted and managed

The same signed release runs in both. A test suite runs against both set-ups before every release.

## What a release is

`openmind-<version>.tar.gz`: the compiled Worker with its migrations inside, the web app, a manifest and a signature (ML-DSA-87, section 10). Nobody who installs it needs Rust.

- **The manifest** says the version, the schema version, the oldest version that may go straight to this one, whether it is a security release, what is new, the Worker's settings, the two secrets, and each file with its size and SHA-256.
- **The signature** covers the exact bytes of the manifest, so also every file. It is checked before anything in the manifest is read, and nothing is written to disk before all files are checked. An archive with a file too many, a link or an unsafe path is refused.
- **Building and signing are two steps.** CI has no key, because anyone may open a pull request. Whoever makes a release builds it, compares the SHA-256 of the manifest if someone else built it too, and signs it on a computer that has the key. The steps are in [ci-and-releases.md](../ci-and-releases.md).
- `deploy/src/trusted-keys.ts` lists the keys the installer trusts. It is empty until there is a real one.

## Self-hosted

**Needs:** a Cloudflare account on the Workers Paid plan (from $5 a month) with R2 turned on, and a Stripe account to take cards. A domain in Cloudflare is needed only for Cloudflare Email or an own address.

**Way 1, in the browser:** a "Deploy to Cloudflare" button on a small public repository that holds the current release and its settings. Cloudflare copies it to the person's GitHub or GitLab account, creates the bucket and object, asks for the settings and deploys. This way needs a public repository. The product's source can be separate from it. Two of the settings are secrets: `ROOT_SECRET` and `SETUP_CODE`. The guide page makes both in the person's browser, with a button to copy them and a recovery sheet to save. An instance without a strong enough value for each answers only with "finish the set-up". Everything else, such as the address of its emails, is set later in the app ([22](22-variables.md)).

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

Each company is one Worker with its own Durable Object, bucket and secrets. The first studios run as ordinary Workers. From about 10 on they are in a **Workers for Platforms** namespace. Ordinary Workers stop at 500 per account.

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

**Our access:** operators see health and counts, not client data. To look inside, the owner makes a `support_access` row in their own instance, with an end time. The operator's request is signed by the control plane (ML-DSA-87) and names that row. The instance checks the signature, the row and the end time. The control plane cannot make the row. Everything done under it is logged on the company's own audit page.

## Moving between them

1. Create the new instance.
2. Rehearse: export, load, compare counts and money totals.
3. Set the old one to read only. Wait until no payment work is running or uncertain; the move does not go on before that. Copy the rest, check again.
4. Change the address. The old one forwards for 90 days.

Cards do not move, because they are in the company's own Stripe account. Leaving Openmind Cloud means pasting a restricted key of that account and disconnecting our platform; the customers and saved cards stay **[check]**. Videos are ingested again from the masters. Connections are signed in again, because their secrets are sealed with each instance's own key. Phones that added the studio by code follow the directory by themselves; the others get a notice from the old address.

## Use and price

Self-hosting is free. What the managed service charges is decided outside this repository. What the code needs:

- **Everything that costs us money has a meter** (`usage_days`), counted per studio. A type of use without a meter and a unit cost cannot be turned on in the managed service. Video is the largest: it is counted by minutes stored and watched. Milestone 1 measures a simulated month.
- **Prices and unit costs are dated data,** in the control database, never constants in code. Each month a job compares the sum of all meters with the providers' real bills, and a difference opens a task before invoices go out.
- **Amounts round up** to the next cent.
- **Large use is paid as it happens.** When a studio's open use passes a limit, or the limit its owner set, it is charged then, not at the end of the month. If that charge fails, new video, live and bulk mail pause. Booking never does.
- A try-out studio (section 15) has no video. Its mail and payments are made up, no connection can be added, and it ends after 14 days without use. Its kind is fixed when it is made.
- Whether studios run as ordinary Workers or in a namespace is only a different `Host` adapter. Nothing changes for a studio.

The owner sees the use and the expected invoice on one page, every day.

## Backups

- **Point-in-time recovery** from Cloudflare covers the last 30 days, for mistakes noticed quickly.
- **Our own backup** goes to R2 nightly, encrypted, and can be opened without Cloudflare's help.

*How it is made:* the object reads all tables in one go, without a pause, so nothing can change in between. It packs and seals the rows as it reads them, in parts of 1 MB. Then it writes the parts to R2. For a database of 100 MB the studio waits a few seconds, at three at night. Only the packed parts stand in memory. A copy of more than 64 MB packed is refused, and the settings page says that it failed: the platform gives 128 MB of memory. Before a company comes near that, a larger method is built: the same read in pages, with changed rows read again at the end. The settings page shows the size.

*The form:* a gzip file of lines of JSON, cut into parts. Each part is sealed with a key made from `ROOT_SECRET`, for its backup and its place in it, so a part that is changed, swapped or missing is noticed. `tools/open-backup` opens a downloaded one on any computer. **Without `ROOT_SECRET` no backup opens,** so the recovery sheet of the installer matters.

Cloudflare also has an export of an object's database, new this month. Its page says it is meant for debugging and not for backups, can miss the latest writes, and cannot be loaded back. So we do not use it for this.

Then the copy is read back from R2: every part must open, and every table must have as many rows as were read. From M3 on the journal sums are compared too. Only then is the manifest written, read back too, and the copy called a backup. Each week one is restored in an empty database: a Durable Object of a class of its own (`TrialDatabase`), which can send nothing and is wiped afterwards. There the foreign keys are checked, and every table must come out with the same hash. A person can ask for both on the settings page.

An instance without a bucket makes no backups, and the settings page says that the last try failed.

**Restore** is a preview by default, takes a backup of the present first, runs the erasures again, and holds all effects until a person has seen the list. An old backup must not send old emails or charge old bills. *So far:* the preview, which shows how much of each thing a backup holds and how much there is now, and the trial restore. Restoring over the live data comes with upgrades and moving in M5.
