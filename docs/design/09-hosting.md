# 9. Self-hosted and managed

The same signed release runs in both. A test suite runs against both set-ups before every release.

## What a release is

`openmind-<version>.tar.gz`: the compiled Worker, the web app, migrations, a manifest (version, schema version, needed bindings, settings with descriptions) and a signature. It is built once, by CI, from a tag. Nobody who installs it needs Rust.

## Self-hosted

**Needs:** a Cloudflare account on the Workers Paid plan (from $5 a month) with R2 turned on, and a Stripe account to take cards. A domain in Cloudflare is needed only for Cloudflare Email or an own address.

**Way 1, in the browser:** a "Deploy to Cloudflare" button on a small public repository that holds the current release and its settings. Cloudflare copies it to the person's GitHub or GitLab account, creates the bucket and object, asks for the settings and deploys. This way needs a public repository. The product's source can be separate from it.

**Way 2, in a terminal:**

```
npx openmind-host create      signs in through Wrangler, creates what is needed, deploys, prints the address
npx openmind-host doctor      checks settings, connections, limits, backup age, release age
npx openmind-host upgrade     checks the signature, takes a backup, deploys, checks health, or goes back
npx openmind-host backup | restore | export
```

The installer is TypeScript in `deploy/`, and strict like the rest. It keeps no secrets on disk and is safe to run again: each step first looks at what exists.

**First visit:** `/set-up` asks for the one-time code printed by the installer, then for the owner's email, company, studio, time zone and currency. The page closes for good after that.

**Upgrades:** the settings page says when a release is out, and what is new. With way 1, a small workflow in their repository opens a pull request for each release. The company decides when. Security releases are marked. A release supports direct upgrades from the 12 months before it.

**What self-hosters may use from us, all optional:** push relay, Google and Meta sign-in broker, studio code directory. Nothing else calls home. There is no telemetry unless they turn it on.

## Managed (Openmind Cloud)

Three Workers in `crates/cloud`, in our account:

| Worker | Job |
|---|---|
| **Front door** | Looks up the host name, applies limits, and passes the request to that company's Worker. Holds no studio data |
| **Control plane** | Customers, plans, billing, releases, operations. Its own D1 database ([control-schema.sql](control-schema.sql)) |
| **Relay** | Push, broker, directory, email delivery news |

Each company is one Worker in a **Workers for Platforms** namespace, with its own Durable Object, bucket and secrets. The plan costs $25 a month and includes 1,000 Workers, then $0.02 each. Ordinary Workers stop at 500 per account.

What this gives: a company's Worker can reach only what is bound to it. A bug in one query cannot show another company's clients, because they are not in that database.

Two things we accept: gradual rollout by share of traffic is not offered inside a namespace, so we roll out by rings of companies instead. And `caches.default` is off there, so the public page cache is in the front door.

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

**Our access:** operators see health and counts, not client data. To look inside, the owner gives a grant with an end time. Everything done under it is logged on the company's own audit page.

## Moving between them

1. Create the new instance.
2. Rehearse: export, load, compare counts and money totals.
3. Set the old one to read only, copy the rest, check again.
4. Change the address. The old one forwards for 90 days.

Cards do not move, because they are in the company's own Stripe account. Videos are ingested again from the masters. Connections are signed in again, because their secrets are sealed with each instance's own key. Phones that added the studio by code follow the directory by themselves; the others get a notice from the old address.

## What it costs to run

For one studio with 1,000 clients and 200 classes a month, requests and storage are expected to stay within the $5 Workers plan. Video is the real cost: Stream charges by minutes stored and watched. Milestone 1 measures a simulated month, and milestone 9 sets plan limits from real numbers. No price for customers is proposed here.

## Backups

- **Point-in-time recovery** from Cloudflare covers the last 30 days, for mistakes noticed quickly.
- **Our own backup** goes to R2 daily, encrypted, and can be opened without Cloudflare's help.

*How a copy is made while the studio is working:* mark the start; turn on change-noting (triggers write the keys of changed rows to `backup_changes`); copy each table in pages; then, in one transaction, copy the changed rows again and close. The result is the database at that one moment. If many rows changed, a catch-up round is run first, so the last step stays short.

Then the copy is checked: hashes, row counts, foreign keys, journal sums. Only then is it called a backup. Each week, one is restored into an empty test object and compared.

**Restore** is a preview by default, takes a backup of the present first, runs the erasures again, and holds all effects until a person has seen the list. An old backup must not send old emails or charge old bills.
