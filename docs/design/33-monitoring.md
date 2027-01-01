# 33. Monitoring: who notices when something breaks

A studio can't work while Openmind is down, and the first to notice should not be a client. So each installation says how it does, in OpenTelemetry, to a place that the operator chooses. That place draws the dashboards and tells a person. Ryan asked for it on 2026-12-31 ([#220](https://github.com/lame/openmind/issues/220)).

> **Status:** built, and tried on one computer with the real Worker and the receiver below: the site taken away, requests made to fail, backups made old. Not tried at Cloudflare. How to set it up is in [the guide](../guide/monitoring.md).

## In short

1. **Openmind sends, and something outside it alerts.** What is broken can't be trusted to say so. The receiver also looks at each site from outside, and misses the numbers that should come every five minutes.
2. **Nobody waits for it.** It goes out after the answer, once and never again if that fails. Without a receiver, or with one that is down, everything works as before.
3. **Nothing about a person can be in it,** because the types have no place for it. A test proves it with marked values.
4. **Any receiver of OpenTelemetry over HTTP will do.** One made of free programs is in `deploy/monitoring`, with the dashboards and alerts as files.
5. **It is optional.** An installation without it still has the health page, which goes by the same limits, and writes to its owners itself ([below](#without-a-monitoring)).

## What is sent

`crates/core/src/telemetry.rs` writes it, as OTLP in JSON. We write it ourselves, because Cloudflare's own traces hold whole addresses, and with them what someone searched for.

| Kind | What | When |
|---|---|---|
| Trace | One for each request and each alarm: our name for the route, the status, how long. In it each call to another service: which, which step, how it ended, how many tries. And the work of the database: statements, rows read and written, and the most rows of one transaction | Within about a second after the answer |
| Fault | A line for each fault: in which part, one word or a sentence of our own, and the reference that the person saw | With its trace |
| Numbers | See the next table | Every 5 minutes, by the object's own alarm. So they also prove that timed work runs |

| Number | Meaning |
|---|---|
| `openmind.database.ready` | 1, or 0 when the installation can't start after an update |
| `openmind.database.size`, `openmind.database.full` | Bytes, and percent of the 10 GB that one database may have |
| `openmind.backup.age` | Since the newest good backup |
| `openmind.job.late`, `openmind.job.faults` | For each timed job: how long overdue, and how often it failed in a row |
| `openmind.sending.due`, `.late`, `.many_tries`, `.failed`, `.needs_person` | What is to go out to other services, and how it fares |
| `openmind.ledger.waits`, `.late`, `.copy_late`, `.proof_age` | Only with a [ledger at another company](31-ledger.md): changes that have not arrived, how long the oldest of them or the sign of life is overdue, how long a full copy is, and how old the last full copy is that was proven |
| `openmind.trouble` | 1 for each thing that needs a person, by the limits in `crates/core/src/watch.rs`. The health page shows the same |

**Left out on purpose:** the address as it was asked for, its query, ids in it (an address that we do not know is `other`), headers, bodies, the network address, the browser, who is signed in, which studio of the company, SQL, and the words of any fault that another program wrote. Of those only the part is sent where it happened. The line in the Worker's own log has the rest.

**How that is kept:**

- A fault can carry words only if its type is `Plain`. Everything else compiles only without them. The short code that another service gave is left out too.
- `tests/worker/logs.test.ts` sends marked values through nearly every action and an import, and looks for them in everything that a receiver got, with a call that fails and a fault among it.

## How it goes out

- `crates/platform/src/recording.rs` notes in memory what a request does, for that request alone. The company's object hands its notes to the Worker with its answer, in a header that the Worker takes off again. So one request is one trace, and only the Worker sends.
- The Worker gathers for a second and sends after the answer has left. It waits 5 seconds at most, and does not try again. What does not arrive is lost: a trace is worth less than the memory it would wait in.
- Nothing is measured inside a transaction but two counters in memory.
- The object wakes itself every 5 minutes for the numbers, also when nothing is due. While a studio moves, and after it has moved, it says only that it is there.
- A try-out studio sends nothing. A test deployment says that it is a test, and no alert listens to those.

## The settings

They are the usual ones of OpenTelemetry, and are set at Cloudflare, not in the app: they must work when the database does not.

| Name | What |
|---|---|
| `OTEL_EXPORTER_OTLP_ENDPOINT` | Where to, such as `https://otel.example.com`. Without it nothing is measured |
| `OTEL_EXPORTER_OTLP_HEADERS` | The key, such as `authorization=Bearer%20…`. A secret. Only the names of headers that receivers are known to use are taken: see `crates/adapters/src/telemetry.rs` |
| `OTEL_SERVICE_NAME` | What the alerts call this installation. Its address is best, such as `book.example.com`: then one alert about a site that is down keeps the others about it quiet. `openmind` if left out |

Of the managed service, the control plane has the first two and gives them to each company's Worker with its next release. The name is that of the Worker.

## The alerts

They are in `deploy/monitoring/rules/openmind.yaml`, each with what to do. Few, so that each is read.

| Alert | When | How soon |
|---|---|---|
| The site does not answer | Three looks in a row, or it can't start after an update | 3 minutes |
| Requests fail | 5 or more in ten minutes, and more than 1 in 100. Not those that are as they should be: before the set-up, while it moves, and while the host has shut it | 1 minute |
| Bookings are slow | One in twenty takes over 2 seconds, and at least two of half an hour's bookings | 5 minutes |
| No numbers came | Timed work stands still, or the receiver can't be reached | 22 minutes |
| No backup from last night | The newest good one is older than 36 hours | 30 minutes |
| Timed work does not run, keeps failing, or waits since a restore | Over 15 minutes late, 3 faults in a row, or nobody has used `held` yet | 10 minutes |
| Messages or payments are stuck, or were given up | Over 15 minutes late or 7 tries; 5 given up in a day, or one that needs a person | 15 minutes |
| The database fills up | 70% | An hour |
| Changes do not reach the ledger at another company | For more than 5 minutes | 10 minutes |
| No full copy there | 2 hours after it began without a first one, or 2 days after the week is over | 30 minutes |
| The ledger is not proven | A weekly proof failed, none came to an end for 15 days, or for 3 days what was replaced could not be marked, a note of a deleted client could not be sent, or an uploaded file is missing in one of the two places | 30 minutes |
| The ledger is off | Its settings can't be right, or were taken away within the last 30 days | 10 minutes |
| The certificate ends | In less than 7 days | 6 hours |
| The weekly check of packages is red | Only for whoever looks after Openmind itself | An hour |

The first four are told at once and again every two hours, the others twice a day.

**Who watches the monitoring?** It sends a heartbeat every five minutes. A service elsewhere that expects it can tell a person when it stops. Without one, a broken computer with the monitoring on it is noticed only by looking.

## Without a monitoring

Then the installation writes to its owners by email when something needs a person, and once more when all is well again ([#227](https://github.com/lame/openmind/issues/227)). `Vigil` in `crates/core/src/watch.rs` decides, `crates/app/src/watch/telling.rs` writes.

- **What:** the troubles of the health page, each with what to do. Of what was not sent it says the kind, how many, when last, and which page to open, with a link once the installation knows its address. Nothing about a client is in it.
- **When:** something has been wrong for an hour, and the same for its end. It looks each hour, and each quarter of an hour while something is on. So the email comes one to two hours after the fault.
- **How often:** each trouble once, however long it lasts, and never more than one email a day. An end, or another trouble, waits until the day is over. One that was gone for an hour and comes back is told again. An email that reached no owner counts for nothing, and comes again after a day.
- **An end** is told when nothing is wrong any more. Of what was given up or waits for a person it says only that nothing more went wrong, because that counts for a day.
- **Emails that found no sender ready,** as before the address for them is set up, raise no alarm once there is one. The look lets them go again after it has counted, and each email that goes out lets the others go ([#279](https://github.com/lame/openmind/issues/279)). A code that is over by then is forgotten. Anything else that is too late to help counts as given up, which needs nobody until it is five in a day. The email to the owners is not sent if what it is about was mended before it could go out. After a restore such emails wait with the others, because they may have gone out since the backup.
- **To whom:** everyone with the role of an owner who may sign in, in their own language.
- **Not** where `OTEL_EXPORTER_OTLP_ENDPOINT` is set, because then the monitoring tells someone. Nor in a try-out or a test deployment, nor without an address to send from.
- **After a restore** it goes on while other messages and timed work wait, and begins anew. That they wait is a trouble too, until someone runs `held`.

**It doesn't replace the look from outside.** If the emails are what is broken, if timed work stands still or if the site is down, no email comes. The guide says so to whoever relies on it.

## The receiver beside other work

`deploy/monitoring` is often put on a server that does something else too ([#248](https://github.com/lame/openmind/issues/248)).

- **Each program has a limit of its own,** for memory and processor. Together they may take 2 GB. No program gets more than half a processor, and when the processor is short, each gets only a small part of what another program gets. Loki, Tempo and Grafana are told their limit, because they don't ask for it themselves. The collector refuses what comes in before it reaches its limit, and Openmind doesn't send again what was refused.
- **The most goes to Tempo,** which keeps the traces. It gathers them in pieces of five minutes, because finishing a piece takes memory. With its usual half an hour and half the memory it was stopped again and again, at 50 requests a second.
- **The data lies** in volumes, or in a folder that `DATA` names, on any disk.
- **As root inside, but without its rights.** In a folder of the operator's the programs could not write under their own users. So they run as root in their container, and may do nothing of what root may but read and write files.
- **Docker and Podman** both run the same file. So it has no profiles, no default inside a default and no short names of images: the `podman-compose` of Ubuntu 24.04 does not know the first two, and Podman may refuse the third.

**Tried on 2027-01-01** on one computer with 4 processors: 50 made-up requests a second for 21 minutes, then 400 a second for 5, while someone had the dashboard open. Docker got about 180,000 requests. None was refused, and no program was stopped. Tempo took up to 651 MiB of its 768, Grafana 329 of 384, the others less than half of theirs. With Tempo away for 45 seconds, what came for it waited in the collector. An older version of the programs had a longer run like it with Docker and with Podman. The present ones ran with Podman for half a minute only. Not tried: a whole day, a server with other work on it, and Podman without root.

## The dashboard

`deploy/monitoring/grafana/dashboards/overview.json`, in the order of the questions that someone has at night: Is it up? What fails, and why? What is slow? Which other service is it? How are timed work, backups and the database? A point leads to its trace, and a reference that a client read out finds the fault.

## Limits

- Receivers that take only protobuf or gRPC need a collector in between.
- A request that Cloudflare itself cuts off, for its time or its memory, sends nothing. The look from outside sees it, if it happens often.
- One trace lists 16 calls and 8 faults, those that failed first. `openmind.left_out` says how many more there were.
- What was given up, or needs a person, counts for a day. After that the alert ends, also if nobody did anything.
- Within one alarm the jobs are not told apart in the counts of rows. A job that fails is named.
- What is sent in the last second before the Worker is taken down is lost.
- The emails to the owners come only while emails and timed work go. An installation that is down says nothing by itself.
