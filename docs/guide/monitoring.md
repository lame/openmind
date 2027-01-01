# Be told when something breaks

Openmind can send measurements to a place of yours, which shows them and tells you when a person is needed. You don't have to: **Settings**, then **System health**, always shows how your installation does, and each owner gets an email when something in it has been wrong for an hour. But when Openmind is down, or can't send emails, it can't call you. This can. Once it is set up, those emails to the owners stop, so make sure that the alerts reach someone.

What is sent is about the program, never about people: no names, no addresses, nothing that someone typed. The whole list is in [the design](../design/33-monitoring.md#what-is-sent).

There are two ways. Either way you set three values at Cloudflare [at the end](#connect-openmind).

| | Your own computer | A service |
|---|---|---|
| What you need | A computer that is always on, with Docker or Podman, 2 GB of free memory and about 20 GB of disk | An account at a service that takes OpenTelemetry over HTTP, as JSON |
| Dashboard and alerts | Come with it | You bring them in, or make your own |
| Who has the measurements | Only you | That service too |

Use another computer and another network than the one you open Openmind with. Something that is down can't say so.

## On your own computer

1. Copy the folder `deploy/monitoring` of this repository there, and go into it.
2. Make a file `.env` in it. Only you may read it (`chmod 600 .env`):

   ```
   RECEIVER_KEY=<openssl rand -hex 32>
   DASHBOARD_PASSWORD=<openssl rand -hex 16>
   SITES=[https://book.example.com/api/health]
   ```

   Several sites go between the brackets, with a comma and a space between. Each ends with `/api/health`.
3. Copy `settings/alertmanager.example.yaml` to `settings/alertmanager.yaml`, and write in it who is told and through which mail server. The password of the mail server goes alone into `settings/mail-password`. For a phone, use any service that takes a webhook: put its address into `settings/phone-address`, and take the `#` away before the line with that name. Take away only the `#`, because the spaces count.
4. Give it an address. Either way, only HTTPS may reach it.
   - **With Cloudflare Tunnel,** no port has to be open. At Cloudflare, under **Zero Trust**, **Networks**, **Tunnels**, make a tunnel, and lead an address such as `otel.example.com` to `http://collector:4318`. Put its token as `TUNNEL_TOKEN` into `.env`. The tunnel is in `compose.tunnel.yaml`, which step 5 names. What goes through this tunnel is safe from a quantum computer later. If a firewall limits what the computer may call, the tunnel also needs `api.cftunnel.com`.
   - **With a web server of your own** that has a certificate, lead the address to `http://127.0.0.1:4318`. It should offer `X25519MLKEM768`, as current versions of Caddy and nginx can.
5. Start it: `docker compose -f compose.yaml -f compose.tunnel.yaml up -d`, or only `docker compose up -d` if you have your own web server.
6. Open `http://localhost:3000` on that computer. The name is `admin`, the password is the one from `.env`. Don't lead a public address to this page. From elsewhere, use `ssh -L 3000:localhost:3000`, or a VPN: put the address that the computer has in the VPN as `DASHBOARD_BIND` into `.env`, and the page is open only there, at `http://<that address>:3000`. Never put `0.0.0.0` or a public address there: the page has no HTTPS, and a firewall on the computer may not hold it back. If the page is gone after the computer was off, the VPN came up too late: start it again as in step 5. If port 3000 is taken, set `DASHBOARD_PORT`. Then set `DASHBOARD_URL` to the address that you open, because the alerts link to it.

**After each change** to one of these files, run the command of step 5 with `--force-recreate` at its end. Without that, the old one stays in use. Then look at `docker compose ps -a`: all lines have to say `Up`. If `alertmanager` keeps restarting, nobody is told anything, and `docker compose logs alertmanager` names the line that is wrong.

**Try it once,** and again when you changed who is told. Add an address that does not exist to `SITES`, such as `https://nobody.example.com/api/health`, and start it again as above. Within five minutes you should be told. Then take it out.

**How long it is kept:** numbers 180 days, traces 14 days, faults 30 days. `KEEP_NUMBERS`, `KEEP_TRACES` and `KEEP_FAULTS` in `.env` change that, as `180d`, `336h` and `720h`.

**If that computer breaks,** nobody tells you about your site either. A service that expects a sign of life can: put the address it gives you into `settings/heartbeat-address`, and take the `#` away before the line with that name in `alertmanager.yaml`. It gets a call every five minutes.

**On a server that does something else too,** it takes at most 2 GB of memory, and the other work goes first when the processor is busy. To change that, put any of these into `.env`. The values here are the usual ones:

```
COLLECTOR_MEMORY=192
PROMETHEUS_MEMORY=256
ALERTMANAGER_MEMORY=96
TEMPO_MEMORY=768
LOKI_MEMORY=256
GRAFANA_MEMORY=384
TUNNEL_MEMORY=96
CPUS=0.5
```

The memory is in MiB. `CPUS` is for each of them: half of one processor at most. A program that needs more memory than its limit is stopped and starts again, and then its line in `docker compose ps -a` says that it is up for a short time only. Give it more.

**To keep the data on another disk,** make a folder there for each part, and name the place in `.env`, with the slash at its end:

```
mkdir -p /mnt/disk/monitoring/{prometheus,alertmanager,tempo,loki,grafana}
chmod 700 /mnt/disk/monitoring
DATA=/mnt/disk/monitoring/
```

The first two lines are commands, the third goes into `.env`. The second keeps other users of the server out. Do it before the first start: what was measured until then stays where it was, and the dashboards no longer show it. After the start, look into the folders. If they are empty, the slash is missing. The disk has to be there before the monitoring starts, also after the computer was off: otherwise new folders are made on the first disk, and the dashboards look empty. `findmnt /mnt/disk` shows if it is.

**To update it,** take the folder of a newer release, and run the command of step 5 with `--force-recreate`. Your `.env` and the other files in `settings` stay.

### With Podman

It is the same, with these differences. They were tried with Podman 4.9 and `podman-compose` 1.0.6, as Ubuntu 24.04 has them, and as root.

- Write `podman-compose` wherever a command here says `docker compose`, and `podman-compose ps` without `-a`: it shows all by itself.
- The limit of memory leaves swap out. If the server has swap, the programs may take up to 2 GB of that too.
- Podman starts nothing by itself after the computer was off. `systemctl enable podman-restart` makes it do so.
- Podman hands the proxy of your shell on to the programs, and then they don't find each other. If `env | grep -i _proxy` shows one, unset those before you start it.
- On Fedora, Red Hat and others with SELinux, the programs may not be allowed to read the files of the folder. `chcon -R -t container_file_t .` in it allows that, and the same is needed for the folder in `DATA`. We have not tried it there.
- We have not tried it without root. Where the system doesn't let users limit the processor, nothing starts.

## With a service

Look there for the address for **OTLP over HTTP** and for the header with its key. These headers work: `authorization`, `api-key`, `x-api-key`, `dd-api-key`, `x-honeycomb-team`, `x-honeycomb-dataset`, `x-axiom-dataset`, `x-scope-orgid`, `x-sentry-auth` and `signoz-ingestion-key`.

- A service with Prometheus rules can take `rules/openmind.yaml`. It needs the counts that our collector makes from the traces, as the metrics generators of most services do under other names. Alerts that go by `openmind_trouble` and `openmind_database_ready` work without that.
- One with Grafana can take `grafana/dashboards/overview.json`.
- Have it look at `https://book.example.com/api/health` every minute from outside. That is the most important alert.
- Say there how long it may keep the data, and add it to your list of services that work for you.

## Connect Openmind

At Cloudflare, open **Workers & Pages**, your Openmind, **Settings**, then **Variables and Secrets**, and add:

| Name | Type | Value |
|---|---|---|
| `OTEL_EXPORTER_OTLP_ENDPOINT` | Text | The address of your receiver, such as `https://otel.example.com` |
| `OTEL_EXPORTER_OTLP_HEADERS` | Secret | For your own computer `authorization=Bearer%20` and then the `RECEIVER_KEY`. For a service `name=value` as it says, with `%20` for a space, and a comma between two |
| `OTEL_SERVICE_NAME` | Text | The address of your installation without `https://`, such as `book.example.com` |

They stay when you install a new release. Open a page of Openmind: it shows in the dashboard within a minute. The first numbers come within five.

Turn off **Traces** and the export of logs in Cloudflare's own **Observability**: those would hold whole addresses.

**What it costs at Cloudflare:** your Openmind wakes up every five minutes, and makes a few more calls for each request. Calls that a Worker makes are not charged. The wakes are about 9,000 a month, far within what the plan includes.

**To turn it off,** take the three values away.

## When an alert comes

Each says what to do. To find the cause, open the dashboard and go from top to bottom. If a client read out a reference, type it in at the top: it finds the fault.
