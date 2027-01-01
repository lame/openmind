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

To be told when something is wrong, set up [a monitoring](guide/monitoring.md), list each company's address in its `SITES`, and give the control plane `OTEL_EXPORTER_OTLP_ENDPOINT` in `wrangler.jsonc` and `OTEL_EXPORTER_OTLP_HEADERS` as a secret. Each company's Worker gets both with its next release, under the name of its Worker.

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
| `POST /v1/instances` | `account_id`, `name`, `ring`, `release`, `moves_in` | Makes an instance. With `moves_in: true` it begins a `move_in`, which waits for a ticket. The name is in its address and is never used again |
| `POST /v1/instances/{id}/set-up-code` | | Makes a code for the owner's first visit. It is shown once and stored nowhere. Refused with `no_sealed_key` when there is no copy of the root key that the instance has, and with `moving` while a move is under way or a `move_in` is not done |
| `POST /v1/instances/{id}/ticket` | `ticket` | Hands over the ticket of a studio that comes in. Only while the operation waits at `wait_for_ticket`. Answers `{"state":"key_on_its_way"}` (202) until the key is in the instance, then `{"state":"begun"}` (200). The ticket, the claim and the root key are kept nowhere |
| `POST /v1/instances/{id}/rehearse` | `email_from` | Asks the new side to rehearse, and answers with where it stands. Only while the operation waits at `wait_for_word`. `email_from` is the address the test email comes from, or `null` |
| `POST /v1/instances/{id}/go` | `email_code` | Gives the word to move over for good, with the code of the test email or `null`. Only while the operation waits at `wait_for_word` |
| `POST /v1/instances/{id}/call-off` | | Stops a move in before the old instance gave over. Works at `rehearse`, `wait_for_word` and `move_over`, also when the operation needs a person |
| `GET /v1/instances/{id}/move` | | Where the new side stands now, or 404 |
| `POST /v1/instances/{id}/upgrade`, `/roll-back` | `release` | Moves one instance to a release. Rolling back to the one it should already have puts that one again. Refused with `moving` for the old side of a move |
| `POST /v1/instances/{id}/door` | `door`: `open`, `read_only` | Stops changes by the staff, or lets them again. Refused with `moving` for a moved one |
| `POST /v1/instances/{id}/suspend`, `/resume` | | Closes it but for exports, or opens it. Refused with `moving` for a moved one |
| `POST /v1/instances/{id}/delete` | `name`, `is_sure` | Deletes a closed one **with its data and backups.** The name has to be typed. One still `making` needs no closed door. Refused with `moving` while the old side is `stopping` or `stopped`, or has `moved` and may not be deleted yet, while the new side is `going`, `copying` or `arrived`, and while the old side has not heard yet that a move was called off. A moved one that may be deleted needs no closed door. One that is moving in, has its key and does not answer is refused with `does_not_answer`, because it may be live already. `is_sure: true` deletes that one all the same, and a moved one that never heard that the new side works. Look first at the new address. The log keeps that it was said |
| `POST /v1/operations/{id}/try-again`, `/let-go` | | For an operation that waits for a person, and `let-go` also while one waits. Refused with `moving` for a `move_in` at `move_over`: try again, or call off |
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

## A studio that comes in

1. The owner makes a ticket in the app of their old instance and sends it to you by a way that you trust. It is worth as much as the root key until it is used.
2. Make the instance with `POST /v1/instances` and `moves_in: true`. It makes the bucket, puts the script there, gives the address and waits at `wait_for_ticket`. It never gives a root key or a set-up code of its own.
3. Send the ticket with `POST /v1/instances/{id}/ticket`. The request takes the ticket at the old instance, opens the root key in memory, seals a copy for the offline key and saves it, and only then gives the key to the instance. If the key is not there yet it answers 202 `key_on_its_way`; send the same ticket again after a minute. Once the key is there it tells the new instance to begin, and the operation goes on to `look`, then opens the door and waits at `wait_for_word`. Two ticket requests never run at once; the second gets `busy`.
4. Put the sealed copy outside this Cloudflare account with the other sealed copies.
5. With `POST /v1/instances/{id}/rehearse`, with the address the studio will send email from or `null`, the new side copies the files and takes a backup in a try-out. `GET /v1/instances/{id}/move` shows where it stands. If the old instance needs a newer release, the operation puts one there itself and waits for the word again (`rehearse_again`).
6. When the rehearsal went well and the owner has the code of the test email, `POST /v1/instances/{id}/go` with that code, or `null` when the studio sends no email. The operation follows the move until the new side works, then the instance runs as any other.
7. `POST /v1/instances/{id}/call-off` stops a move in before it is final, or `let-go` ends the operation. At `move_over`, `let-go` is refused with `moving`: try again or call off.

## When a studio leaves

The instance gives its root key to the new side itself, from a ticket its owner made. Nothing here needs to be done until the health look sees it as the old side of a move and records `moved_at` and `moved_to`:

- From then on the front door lets everything through to it, because it only forwards. The address goes on passing visitors and old links to the new one until the instance is deleted.
- No rollout touches it, no trouble is reported for it, and it counts as gone for the bill from the day it moved.
- `upgrade`, `roll-back`, `suspend`, `resume` and `door` are refused with `moving`, and `delete` too until the new side is live or the move was let go (`may_be_deleted`). When it may be deleted, no closed door is needed.
- After 90 days, delete it as usual. That removes its data, its bucket and its sealed copy here. Delete the files with sealed copies that you kept elsewhere too: the old side once knew the key, and the copy is of no use to a studio that left.

## When something is wrong

| What you see | What to do |
|---|---|
| An operation says `needs_person` | Read its `step` and `last_fault`, such as `no:403:10000`: Cloudflare said no, with its status and its own number for why. `try-again` after the cause is gone. `let-go` ends it as failed and mends nothing: the instance may then run another release than the list says. `roll-back` to the release in the list puts that right |
| A rollout stopped | `GET /v1/health` names the ill one. Mend the cause, or roll that company back, then `carry-on`. One that was rolled back is skipped. One whose upgrade always fails goes into `leave_out` |
| `no_sealed_key`, in an operation or in `GET /v1/health` | The company runs with a root key of which there is no copy, so its backups are lost if its Worker is. If it has no data yet, delete it and make another, with another name. Otherwise take an export now: a copy cannot be made later, because nobody can read the key |
| `root_key_not_named`, in the same places | The release that runs there is too old to say which root key it has, so nobody can tell whether there is a copy of it. Upgrade it. A new company needs a newer release |
| `use_not_read` when drafting | The use of a day is missing. It is read again for 30 days back. After that, put it in by hand |
| The control plane is down | Studios go on as they were. Only changes wait |

### What the words mean

A refusal or `last_fault` is one short word. Words that came from an instance are kept only if they are known.

| Word | Meaning |
|---|---|
| `moving` | The studio is moving between hosts and stands still, or its move has not finished. Try again later, or call it off |
| `not_waiting` | The operation is not at the step that request answers. `GET /v1/instances/{id}` shows its `step` and `state` |
| `ticket_not_good` | Not a ticket of the form this release knows, or one from this instance's own address |
| `ticket_unknown` | The old instance does not know such a ticket |
| `not_empty` | The instance already holds a studio |
| `wrong_place` | Someone at another address used the ticket first, and has the root key. Tell the owner to end the move in their app, and do not go on |
| `taken` | The ticket was used already. If you did that in an earlier try, ask for a new one. If not, someone else has the root key: as above |
| `over`, `moved` | The ticket has run out, or the old instance already gave over |
| `does_not_answer` | Only at `delete`: this one has its key and may be live, but does not answer now. Look at it first, then say `is_sure` |
| `wrong_root_key` | The sealed root key does not open to the name its old instance gave |
| `wrong_email` | The address for the test email is not one a studio may send from |
| `wrong_code`, `code_over` | The code of the test email was wrong, or was tried too often. Rehearse again |
| `gave_over` | The old instance already gave over, so calling off is too late |
| `already_moving`, `wrong_address` | Answers of the new side when its upkeep door is asked to begin |
| `needs_newer_release` | The old instance has seen more migrations than the release here knows. A newer one is put in its place before the rehearsal or the move |
| `rehearse_again` | The operation put a newer release in place; the operator rehearses again |
| `no_move` | The new side has no move to follow |
| `later` and `no:…` | The platform did not answer, or said a clear no. Read the status and its number |
