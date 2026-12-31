# Running the managed service

For whoever runs Openmind for other companies. Why it is built this way: [section 9 of the design](design/09-hosting.md#managed-openmind-cloud). The license lets nobody but its owner offer this to others.

> **Never run on Cloudflare yet.** It is tested in Cloudflare's own runtime on one machine, against a made-up Cloudflare. The steps below follow Cloudflare's documentation and have not been tried on an account.

## Setting it up, once

Everything is in one Cloudflare account with Workers for Platforms, R2 and a domain. In `crates/control`:

```bash
npx wrangler dispatch-namespace create openmind-instances
npx wrangler r2 bucket create openmind-releases
npx wrangler kv namespace create OPENMIND_DIRECTORY
```

1. Put the KV id in `wrangler.jsonc` of both `crates/control` and `crates/front`. They must be the same.
2. In `crates/control/wrangler.jsonc` set `ACCOUNT_ID`, `DOMAIN` (companies get `{name}.{DOMAIN}`) and `RELEASE_KEY`, the name and the public key of whoever signs releases, with a space between. To change keys, put the new one in `RELEASE_KEY_NEXT` until all releases in use are signed with it. (One variable holds 5 KB, which is one key.)
   Set `OFFLINE_KEY` too, the name and the public half of [the offline key](offline-key.md) that opens the companies' root keys, with a space between. The control plane does nothing without it.
3. Give the front door the route `*.{DOMAIN}/*`, with a proxied DNS record for `*.{DOMAIN}` and a certificate that covers it.
4. Give the control plane an address of its own on another host name, or it answers nobody. Cloudflare Access in front of it is a good second lock. Its key is then not the only thing that keeps others out.
5. Make the secrets:

```bash
npx wrangler secret put CLOUDFLARE_TOKEN   # an API token of this account
npx wrangler secret put OPERATORS          # one line for each operator: name, a space, hash of the key
```

6. Deploy both, the control plane first: `npx wrangler deploy` in `crates/control`, then in `crates/front`.

The token needs to edit Workers scripts and R2 storage, and to read Account Analytics. It can change every company's Worker, so it belongs nowhere else.

An operator's key, and what goes into `OPERATORS`:

```bash
KEY=$(openssl rand -base64 32 | tr '+/' '-_' | tr -d '=')
printf %s "$KEY" | openssl dgst -sha256 -binary | openssl base64 | tr '+/' '-_' | tr -d '='
```

The operator keeps the key. Only its hash is stored. To take someone's access away, remove the line.

## The calls

JSON over HTTPS, with `Authorization: Bearer <key>`. What an operator changes is in the audit list with their name. A refusal is `{"refusal": "<word>"}`, with status 409 when the state does not allow it.

| Call | Body | What it does |
|---|---|---|
| `GET /v1/accounts` | | Companies and how they stand with their bills |
| `POST /v1/accounts` | `company_name`, `owner_email`, `is_ours` | Adds a company. One that is ours gets no invoices |
| `POST /v1/accounts/{id}/notice` | `invoice_id` | Writes down that a notice about this unpaid invoice was sent |
| `GET /v1/instances`, `GET /v1/instances/{id}` | | What runs, and its operations |
| `POST /v1/instances` | `account_id`, `name`, `ring`, `release` | Makes an instance. The name is in its address and is never used again |
| `POST /v1/instances/{id}/set-up-code` | | Makes a code for the owner's first visit. It is shown once and stored nowhere. Refused with `no_sealed_key` when there is no copy of the root key that the instance has |
| `POST /v1/instances/{id}/upgrade`, `/roll-back` | `release` | Moves one instance to a release. Rolling back to the one it should already have puts that one again |
| `POST /v1/instances/{id}/door` | `door`: `open`, `read_only` | Stops changes by the staff, or lets them again |
| `POST /v1/instances/{id}/suspend`, `/resume` | | Closes it but for exports, or opens it |
| `POST /v1/instances/{id}/delete` | `name` | Deletes a closed one **with its data and backups.** The name has to be typed |
| `POST /v1/operations/{id}/try-again`, `/let-go` | | For an operation that waits for a person |
| `GET /v1/releases` | | |
| `PUT /v1/releases` | the `.tar.gz` | Takes in a signed release |
| `POST /v1/releases/{release}/offer`, `/withdraw` | | Only an offered one can be installed. Withdrawing also ends its rollout, and the upgrades to it that have not begun to change anything |
| `GET /v1/rollout` | | The newest rollout, and which companies it leaves out and why |
| `POST /v1/rollout`, `/v1/rollout/carry-on`, `/v1/rollout/end` | `release` | Begins one, goes on after it stopped, or ends it. `carry-on` also takes `leave_out`, a list of instances that the rollout then skips |
| `GET /v1/health` | | The last look at each instance |
| `GET /v1/usage?month=2027-01`, `PUT /v1/usage` | a list of `instance_id`, `on_day`, `meter`, `amount` | Use of each day. Requests and files are read by themselves. The rest is put in by hand until the relay counts it |
| `PUT /v1/rates` | `kind` (`price`, `cost`), `meter`, `from_on`, `micros_per_thousand` | What 1,000 units cost from a day on, in millionths |
| `PUT /v1/monthly` | `from_on`, `amount_cents` | The fixed part of a month |
| `POST /v1/invoices` | `month` | Drafts the invoices of a month that is over and whose use was read |
| `GET /v1/invoices?month=2027-01` | | |
| `POST /v1/invoices/{id}/release`, `/paid`, `/void` | | Lets a held one go on, or writes down what happened to it |
| `POST /v1/invoices/{id}/sent` | `due_on`, today or later | Writes down that it was sent. From here on it can be late |
| `GET /v1/sealed-keys` | | The sealed copy of each company's root key. Only [the offline key](offline-key.md) opens them |
| `GET /v1/audit` | | What operators, rollouts and late payment did |

No email goes out and no card is charged: an operator sends the invoice and says so afterwards.

## A new company, from start to end

1. Add the account, then the instance. It takes a minute or two; `GET /v1/instances/{id}` shows the step.
2. Fetch the sealed copies again and keep the file outside this Cloudflare account: [the offline key](offline-key.md).
3. Ask for the set-up code and give the owner the address and the code, by a way that you trust.
4. When they leave: they take an export, then `suspend`, then `delete`. That also deletes the sealed copies here. Delete the files with them that you kept elsewhere.

## When something is wrong

| What you see | What to do |
|---|---|
| An operation says `needs_person` | Read its `step` and `last_fault`, such as `no:403:10000`: Cloudflare said no, with its status and its own number for why. `try-again` after the cause is gone. `let-go` ends it as failed and mends nothing: the instance may then run another release than the list says. `roll-back` to the release in the list puts that right |
| A rollout stopped | `GET /v1/health` names the ill one. Mend the cause, or roll that company back, then `carry-on`. One that was rolled back is skipped. One whose upgrade always fails goes into `leave_out` |
| `no_sealed_key`, in an operation or in `GET /v1/health` | The company runs with a root key of which there is no copy, so its backups are lost if its Worker is. If it has no data yet, delete it and make another, with another name. Otherwise take an export now: a copy cannot be made later, because nobody can read the key |
| `root_key_not_named`, in the same places | The release that runs there is too old to say which root key it has, so nobody can tell whether there is a copy of it. Upgrade it. A new company needs a newer release |
| `use_not_read` when drafting | The use of a day is missing. It is read again for 30 days back. After that, put it in by hand |
| The control plane is down | Studios go on as they were. Only changes wait |
