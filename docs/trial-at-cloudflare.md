# The first trial at Cloudflare

The order in which Openmind is tried in a real account, for [#131](https://github.com/lame/openmind/issues/131),
[#132](https://github.com/lame/openmind/issues/132) and [#109](https://github.com/lame/openmind/issues/109). Each step says when it is
done. What broke gets an issue of its own. The studio is made up. **No real client's data goes in:** that has
[its own list](real-data-checklist.md), and needs an account that is used for nothing else.

## How far it is

As of 2027-01-02. The releases were built from the source and signed with a key made for the trial.

| Step | Seen |
|---|---|
| 1, 2 | Installed twice. The Worker starts in 45 ms. `doctor` finds nothing except that no release is published on GitHub |
| 3, 4 | The owner is in with a passkey, and a code by email came to the inbox. No confirmation was sent yet |
| 5 | Done in the installation of step 8, with the 624 bookings and 2,209 paid orders that the load test left. In `openmind` there is one person and one studio |
| 6 | Restored into a new installation under the same address, which was down for about a minute and a half. All that was there came back, with the passkey and the recovery codes. The backups of both installations opened with `tools/open-backup` and the root secret alone, and with a wrong one they did not. Timed work stays paused after a restore until `held --then drop` or `send`. The installation of step 8, after an upgrade and with two bookings and a purchase made since the backup: 26 seconds, no request failed, one waited 5 seconds. Bookings, orders, card payments, gift cards, credit and the books were those of the backup, to the cent. What is kept as of today on purpose was: emails that had gone out, and since when an address is proven. After that restore, timed work ran again, a client signed in with a code and booked in 0.2 seconds, and the books balanced |
| 7 | 0.1.1 to 0.1.2, back, and forward again: about 17 seconds each. Asked twice a second, the address always answered. Then to 0.1.3 in 21 seconds: all 52 answers came, the slowest after 0.7 s. That one adds the copy for reports, so there is no way back to 0.1.2. None of them changes the tables of the main database. One that does, from 103 to 104 steps, went in the installation of step 8 in 20 seconds, back in 15 and forward in 16. All answers came, and the numbers stayed the same. 235 of 238 tables were identical, and the others note the upgrade itself. The database as it was before could be read at its bookmark with `cf durable-objects export --bookmark …`, from about 100 seconds after the upgrade on. That changes nothing in the live one. On 2027-01-02 `openmind` went from 0.1.3 to 0.1.6, with the new arrangement of the screens, in 22 seconds and from 103 to 107 steps: every answer came, the slowest after 1.1 s, and what was in it stayed the same |
| 8 | Done, [section 30](design/30-busiest-day.md#at-cloudflare). The last installation served steps 5 to 7 and is deleted |
| 9 | Open |

Found on the way and mended: the database was made far away (`--near`), the installer waited too long for a new address, and `doctor` did not
see the key exchange of an address of one's own.

## Before the first step

- The account has the Workers Paid plan, R2, and the address set up for sending email.
- Nothing in the account is named `openmind` or `openmind-files`, and the address leads nowhere.
- A normal sign-in to Cloudflare reaches everything in the account, not only Openmind. In an account that
  runs other things, create and change only what the table below names.

| What the installer makes | Name |
|---|---|
| A Worker with three kinds of Durable Objects: the database, the copy for reports, and where a backup is tried | `openmind` |
| A bucket, for pictures, backups and short-lived keys of the installer | `openmind-files` |
| The custom domain, with its DNS record and certificate | the address after `--domain` |
| For step 8 only, the same again without a domain | `openmind-load`, `openmind-load-files` |

The limits on requests have the numbers 1001 to 1005. Cloudflare counts them for the whole account, so another
Worker there with one of these numbers would share the count.

## The steps

1. **Install from the source.** Build and pack a release ([how](ci-and-releases.md)), signed with a key that
   is made for the trial and never trusted by anyone else: `release:sign -- <folder> <key file> --trial`, which writes to `target/trial`. Then `create --near … --domain … --release … --trust …`.
   *Done when* the address answers and the recovery sheet is put away.
2. **Look.** `doctor`, and how long the first and the tenth answer take. *Done when* each line is fine or has an issue.
3. **Sign in as owner.** Set up the studio, a passkey or an authenticator app, and a password.
   *Done when* the owner is in after signing out once.
4. **A few emails.** Set `EMAIL_FROM`, then send a code to sign in and one confirmation, only to addresses of
   the person who tries it. Cloudflare counts emails for the whole account. *Done when* both arrived and did not land in spam.
5. **Play a day** with a few made-up clients, so that there are people, bookings and money to compare.
   Write down the three numbers.
6. **Back up and restore.** `backup`, one booking more, then `restore --backup … --yes` and `held`.
   *Done when* the three numbers are those of the backup, and `tools/open-backup` opens it with the root secret alone.
7. **Upgrade.** Install a second release, `go-back`, and `upgrade` again. Then read the database at the bookmark
   from before the upgrade. *Done when* the three numbers stayed the same each time.
8. **The busiest day,** in an installation of its own, which keeps its emails and sends none. It needs a yes of its own
   from whoever pays, because Cloudflare bills by use and has no limit that stops one Worker alone.
   `create --near … --name openmind-load`, then set the variable `TRY_OUT` to `yes` in the dashboard **before** anybody opens the
   set-up page: later it is refused. The test does the set-up itself. It [ends by itself](design/30-busiest-day.md#to-run-it-again)
   after so many requests or minutes.

   ```bash
   SETUP_CODE=… npm run load:rush -- --at https://… --people 200 --only opens --requests 5000 --minutes 10
   ```

   Look at the use in the dashboard, and only then go on, with `--people 600 --requests 10000` and then `--people 1000 --requests 15000`. Each run needs a new, empty
   installation. It shares the limits 1001 to 1005 with `openmind`, so nobody should use that one meanwhile.
   *Done when* the times are in section 30.
9. **Phones.** The whole day again, on an iPhone and an Android phone.

## Taking it down

In this order, and only these names. Deleting is for a person to do, or to say yes to.

1. Export what should stay.
2. Delete the Worker `openmind-load`, and then its bucket `openmind-load-files`. This can go as soon as step 8 is done. Both were deleted on 2027-01-01.
3. Delete the Worker `openmind`. Its databases, its custom domain and the DNS record go with it. That was so on 2027-01-01.
4. Empty and delete the bucket `openmind-files`.
5. Look under DNS that the record of the address is gone, and remove the address from Email Sending if nothing else uses it.
6. Throw away the recovery sheet and the key of the trial.
