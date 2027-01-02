# Host Openmind yourself

For someone who runs a studio, or helps one, and does not write code. You copy a few commands and answer a few questions.

> **Look first whether there is a release.** It is out when [this page](https://github.com/lame/openmind/releases) lists one. Until then, do not run the commands below.
>
> **The releases that begin with 0.1 are for trying out,** with made-up clients. Do not run a studio on them yet. What nobody has tried for real is [at the end](#what-was-never-tried-for-real).

Openmind then runs in your own Cloudflare account. You pay Cloudflare directly, the data is yours, and nobody else can open it. In return you install new releases and keep one secret safe.

## What you need

| What | Why | Cost |
|---|---|---|
| A [Cloudflare account](https://dash.cloudflare.com/sign-up) on the **Workers Paid** plan | Openmind runs there | From $5 a month ([prices](https://developers.cloudflare.com/workers/platform/pricing/)) |
| **R2** turned on in that account | Backups and pictures are kept there | Free up to 10 GB ([prices](https://developers.cloudflare.com/r2/pricing/)) |
| A domain at Cloudflare | For an address such as `book.yourstudio.com`, and to send email | What the domain costs |
| [Node.js](https://nodejs.org) 22.20 or newer, or 24.5 or newer, on your computer | Runs the installer | Free |
| A [Stripe](https://stripe.com) account | Only to take cards | Stripe's fees |

Without a domain you get an address that ends in `workers.dev`. You can add a domain later. Then open Openmind there and change or save anything as an owner, and the links in emails lead to the new address.

## Install it

You type one command, and the installer does the rest.

1. Open a terminal. On a Mac that is the app **Terminal**, on Windows **Command Prompt**.
2. Run this, with your own address:

   ```
   npx openmind-host create --near enam --domain book.yourstudio.com
   ```

   The first time, it asks whether it may install the package `openmind-host`. Type `y` and press Enter.

   After `--near` comes the region where most of the studio's people are. The database is made there, and it cannot be moved later: far away, every page is slow. `enam` is the east of North America, `wnam` the west, `weur` western Europe. Run the command without `--near` to see all of them.

   Leave `--domain …` away if you have none. If the address leads somewhere already, the installer stops and says so, because it would replace what is there.
3. Your browser opens, and Cloudflare asks whether the installer may work in your account. Agree.
4. Wait. A new address can take a few minutes. If the installer says that the address does not answer yet, run the same command again later. It goes on where it stopped, and never makes anything twice.
5. The installer prints a **recovery sheet**. Print it or put it in your password manager **now**. It is shown once.
6. It also prints a link and a **set-up code**. Open the link, type the code, and answer the questions about your studio.
7. Add a second way to prove that it is you, a passkey or an authenticator app, **in the same browser and on the same day**. The page leads you there, and nothing else opens before. Keep the recovery codes it shows. Then set a **password** on the page that follows: until email works, an authenticator app and the recovery codes get you in only after a password. If you missed the day, begin again with a new installation.

### The recovery sheet

It has the **root secret**. Every backup is locked with it. If your Cloudflare account is lost and you do not have the root secret, no one can open your backups, and that includes us. Keep it outside Cloudflare, and never send it to anyone.

### In the browser, with a button

**This way is not out yet.** It needs no terminal. But the commands `doctor`, `upgrade`, `go-back`, `backup`, `restore` and `held` do not know an installation that was made with it, so nothing takes a backup before an upgrade or puts the release before back by itself.

1. Open the Openmind keys page, and save the **recovery sheet** it shows. Print it or put it in your password manager **now**.
2. Press the **Deploy to Cloudflare** button on the small public Openmind repository.
3. Cloudflare copies that repository to your GitHub account and asks for `ROOT_SECRET` and `SETUP_CODE`. Paste both values from the keys page. For `NEAR`, type the region where most of the studio's people are, such as `enam` for the east of North America, `wnam` for the west, or `weur` for western Europe. It cannot be changed later.
4. Wait for the first deploy to finish. Cloudflare makes the bucket and the Worker for you.
5. Open the address Cloudflare gives you, add `/set-up` at the end, and enter the set-up code. Then answer the questions about your studio.
6. Add a second way to prove that it is you, a passkey or an authenticator app, **in the same browser and on the same day**. The page leads you there, and nothing else opens before. Keep the recovery codes it shows. Then set a **password** on the page that follows: until email works, an authenticator app and the recovery codes get you in only after a password. If you missed the day, begin again with a new installation.
7. Make the copy **private**. In the copy, open Settings, then General, and change its visibility.

## Send email

Openmind sends codes to sign in, confirmations and receipts. It cannot do that until you say from which address.

1. At Cloudflare, open **Email Service**, then **Email Sending**, and add your domain. Cloudflare adds what the domain needs.
2. In Openmind, open **Settings**, then **Variables and secrets** in the group **Technical** (`/settings/variables` at your installation's address), and set `EMAIL_FROM` to an address of that domain, such as `hello@example.com`.

The plan includes 3,000 emails a month. After that Cloudflare charges for each thousand ([prices](https://developers.cloudflare.com/email-service/platform/pricing/)).

## Videos and webinars

Both need more of your Cloudflare account, and are paid by use there. Leave this out if you want neither.

1. At Cloudflare, turn on **Stream** for videos, and **Realtime** for webinars and online meetings.
2. Under **My Profile**, then **API Tokens**, make one key that may edit Stream and nothing else, and one that may edit Realtime and nothing else.
3. In Openmind, open **Settings**, then **Variables and secrets**, and set `CLOUDFLARE_ACCOUNT_ID`, `STREAM_TOKEN` and `REALTIME_TOKEN`.

If your domain uses Cloudflare's **Google tag gateway**, leave it off for the address of Openmind. It would put Google's program into the pages, also into the live room.

## The check for robots

When many cards are declined, the payment box asks visitors to show that they are a person. This is optional. Without it, nobody is asked.

1. At Cloudflare, open **Turnstile**, and make a widget in mode **Managed**. As its hostname, give the address of Openmind itself, not the address of the studio's website: the box is our page. Use this widget for nothing else.
2. In Openmind, open **Settings**, then **Variables and secrets**, and set `TURNSTILE_SITE_KEY` and `TURNSTILE_SECRET_KEY`.

## See whether all is well

```
npx openmind-host doctor
```

It checks everything, and says what to do about each thing that is `wrong`. Run it once a month, and whenever something seems off. It changes nothing in Openmind.

In Openmind, **Settings**, then **System health** shows whether backups, reminders and payments go as they should. When something has been wrong for an hour, each owner gets an email that says what to do, and another one when it is over. Never more than one a day. That email can't come when emails are what is broken, or when nobody can open Openmind at all. To be told then too, [set up monitoring](monitoring.md). It takes over from these emails.

## Install a new release

### If you used the button

A workflow in your copy checks for a new release once a day and opens a pull request by itself. The pull request has the new files and the notes of the release.

1. Make a backup under Settings, then Backups.
2. Read the notes, then merge the pull request. Merging deploys the new release.
3. If something goes wrong, go back on Cloudflare's Deployments page, or revert the merge.

If no pull request comes, the workflow may not be allowed to open one. In your copy, open Settings, then Actions, then General, and turn on `Allow GitHub Actions to create and approve pull requests`. Until it is on, the workflow opens an issue with the same notes instead.

On GitLab no proposals come. Clone your copy, run `npx openmind-host@latest propose --folder .`, and merge what it changes.

### If you used the terminal

```
npx openmind-host upgrade
```

The installer checks that the release is really ours, makes a backup, installs it, and looks whether your studio works. If not, it puts the release before back by itself. Security releases are marked in `doctor`. Install those within a few days.

If something only goes wrong later:

```
npx openmind-host go-back
```

Your data stays as it is. Now and then a release changes something that cannot be put back in this way. The installer tells you before it installs such a release.

Before an upgrade changes your database, Openmind notes where your data was, as a **bookmark** of Cloudflare. `upgrade` and `doctor` show it for 30 days. You need it only if an upgrade damaged something and the backup from right before it is no help. Cloudflare's own tool can then write the database as it was at that moment to a file, without changing anything. This worked when we tried it with a made-up studio:

```
npx cf durable-objects export --worker openmind --class CompanyStore --name company --bookmark <bookmark>
```

It needs version 1.2 of that tool or newer. If its answer says `incomplete`, the file lacks the end, and right after an upgrade it may say `Bookmark is not in cold storage yet`. Wait a minute or two, and run it again.

The commands `doctor`, `upgrade`, `go-back`, `backup`, `restore` and `held` do not know an instance that was made with the button.

## Backups

Openmind makes one each night, and tries one each week to see that it really works. You find them under **Settings**, then **Backups**. They are kept for 30 days, and the first one of each month for a year.

To make one now:

```
npx openmind-host backup
```

They lie in your Cloudflare account. That helps when something goes wrong in Openmind, but not when the account itself is lost. So download the newest folder from the bucket now and then: at Cloudflare, open **R2**, then the bucket that ends in `-files`, then `backups`. Or let Openmind copy every change to another company by itself: [Keep a second copy outside Cloudflare](second-copy.md).

## Bring an old backup back

Do this only when there is no other way. **Everything that was entered since the backup is gone afterwards:** bookings, new clients, payments.

1. See which backups there are:

   ```
   npx openmind-host restore
   ```
2. See what one would bring back. Nothing is changed yet:

   ```
   npx openmind-host restore --backup bak_…
   ```
3. If it is the right one, add `--yes`. The installer makes a backup of today first, so you can come back.
4. Everyone has to sign in again.
5. Go through the list that the installer prints. The most important one: compare the payments at Stripe since that day with the orders in Openmind.
6. Emails, bills and reminders stand still until you have looked:

   ```
   npx openmind-host held
   ```

   Then choose. With `held --then drop` no email or text of then is sent, and campaigns that were planned are called off, so plan them again. With `held --then send` they go out now. Payments and refunds that were on their way are looked up at Stripe either way. If you are not sure, take `drop`, because most of it was already sent before.
7. Memberships that were due, or that changed or ended since, are not charged until you open each one. End it if they have left. Otherwise press **Go on charging**, and look whether the pass of this month is there.

The installer carries over what it still knows of today: who has left the team, how everyone signs in, who wants no more emails, who may act for whom, what each website may do, what was sent, which months and bills were paid, and which money went back or was used: refunds, gift cards, credit, ended passes and paid wages. What clients bought since the backup is gone, so give those passes again, and the credit of clients who are newer than it. If you restored the wrong backup, first restore the newest one from before that restore, and then the right one. The installer refuses the other order. The next pay statement can take back pay for classes or hours that the backup does not know, so look at it before you release it. A bill that was paid since shows as let go, because the payment itself is only at Stripe. Servers of your own that are told what happens are paused, because one of them may have been removed since. Turn them on again under **Settings, Websites**. **If it says that it could not read the data of today, or if you restored into a new instance, it knows none of this.** Then every membership waits, and the emails that send themselves are off. **Go on charging** charges the month that runs now, also if it was paid already, so look at Stripe first. Open bills for private sessions and fees may have been paid as well, and clients can pay them again, so let go of those that Stripe has. Refunds, used gift cards, spent credit, ended passes and paid wages since the backup are open again too, so compare them with your own notes before you pay anything back. Look at who works here too, at who may sign in, and at the websites and addresses that you removed since.

## Move a studio here from another Openmind

You can move a studio from another Openmind to this Cloudflare account, with everything it has. The old instance does the work, and the old studio works on as usual until the last step. It takes about an hour.

You need:

- The old Openmind instance that runs the studio now.
- An owner of the old studio who can sign in with a second factor: an authenticator app or a recovery code.
- A Cloudflare account set up as under **What you need**, and a domain there if the studio sends email from one.

1. In the app of the old instance, sign in as an owner. Open **Settings**, then **Move to another host**, and make a ticket. It is shown once, and it is worth as much as the root secret. Do not send it by email or write it anywhere.
2. Here, run the command, with your own address if you have one:

   ```
   npx openmind-host move-in --near enam --domain book.yourstudio.com
   ```

   Leave `--domain …` away if you have none. Do not give the address where the old studio works now: it would be gone before the move. The installer stops if the address leads somewhere already.
3. When the installer asks, paste the ticket. It is never shown again or kept.
4. The installer prints a **recovery sheet**. It holds the same root secret as before the move, with the new address. Keep it somewhere safe.
5. When it asks, give the address that emails will come from, or leave the line empty if the studio sends none. That domain has to be set up for sending in this Cloudflare account. The owner who made the ticket gets a test email with a code.
6. Wait for the rehearsal. It copies the files and tries a backup without stopping the old studio. It shows what matched, and what a person has to do after the move.
7. Type `move` to go ahead, `again` to rehearse once more, or anything else to stop for today. If you gave an email address, type the code from the test email.
8. Wait. The old studio stops for at most an hour while the last copy is made and checked. Then the new instance starts at the new address.

During the hour, nobody can sign in at the old address. The installer shows each step: the old studio is stopping, it stands still and is copied, everything has arrived and is waiting for the last word. If something fails before the last word, the old studio goes on as before, and the installer shows what went wrong.

To call the move off before the last word:

```
npx openmind-host move-in --call-off
```

The old studio goes on as before. If it is already too late, the installer says so, and the move finishes by itself.

To let go of a move from the new side:

```
npx openmind-host move-in --forget
```

This works only before the old studio was stopped. If the move is under way, call it off first. After that, a new ticket can be used.

After the move:

- Everyone signs in again at the new address, with their password and an authenticator app or a recovery code.
- Passkeys belong to the old address. Everyone adds them again. The old app shows who has no authenticator app.
- Sign-in with Google and other providers must allow the new address.
- Your own websites, phone numbers and flag addresses still work through the old address until it is deleted. Agents ask for permission anew.
- Keep the old instance for 90 days before you delete it. Until then, the old address passes visitors on to the new one.

If the command stops half way, run it again. It goes on from where it stopped. If it asks for the ticket again, give the same one.

If the new instance is lost for good after the move, the old one can be brought back with its last backup: `npx openmind-host restore --backup bak_… --yes --other-side-is-gone`, in the account of the old one. **Be sure first that the new one is really gone**, and delete what is left of it. If it only did not answer for a while, both would take bookings from then on. An old instance that was made with the button is not known to `restore`. Begin again with a new instance from its backup, as under **If Cloudflare is lost**.

To move a studio the other way, to the managed Openmind service, the owner makes a ticket in the app the same way, under **Settings**, then **Move to another host**, and gives it to whoever runs the service.

## If Cloudflare is lost

With the recovery sheet and a downloaded backup you can begin again in a new account. If you keep [a second copy outside Cloudflare](second-copy.md#get-everything-back), follow that page instead: it brings back more.

1. In the new account, make a bucket named `openmind-files`, and upload the folder of the backup so that it lies at `backups/bak_…` again.
2. Write the root secret from the recovery sheet to a file, such as `root.txt`, with nothing else in it.
3. Run:

   ```
   npx openmind-host create --near enam --root-secret root.txt
   npx openmind-host restore
   ```
4. Restore the backup as above. Then delete `root.txt`.

## When something is wrong

| What you see | What to do |
|---|---|
| The page does not open | Run `doctor`. If the instance does not answer, run `create` again: it installs the same release once more and touches no data |
| `doctor` says that the database was refused | Run `go-back`, or `upgrade` if a newer release is out. Add `--without-backup` if the installer asks for it: the data is still there, but no new backup can be made of it |
| `upgrade` says that the signature is not right | Stop. Do not install that file. Tell us |
| A new instance made with the button says that it is not available | Look at Cloudflare under the Worker, **Settings**, **Variables**. `NEAR` has to be one of `enam`, `wnam`, `sam`, `weur`, `eeur`, `apac`, `apac-ne`, `apac-se`, `oc`, `afr`, `me`. Correct it there and in `wrangler.jsonc` of your copy |
| A command stopped half way | Run it again |
| You have several Cloudflare accounts | Add `--account <id>`. The installer lists the ids |
| You lost the recovery sheet, and Openmind still runs | Nothing is lost yet. But Cloudflare does not show a secret again, so a backup will not open in a new account. Use **Settings**, then **Export**, for a copy of your data without that lock, and keep it safe |

## What was never tried for real

The installer ran in a real Cloudflare account on 2027-01-01, used by the people who make Openmind: it installed, sent a code to sign in, made a backup and brought it back, upgraded, went back and upgraded again. The largest studio in it was made up, with about 600 bookings and 2,200 paid orders, and the numbers stayed the same to the cent. All of this passes its tests, but **nobody has yet tried it for real:**

| What | What to do about it |
|---|---|
| Following this guide without writing code otherwise | Tell us where you got stuck |
| The installer on Windows | Use a Mac or Linux if you can |
| An upgrade or a restore of a studio with years of data | Download a backup first |
| Taking cards, memberships and refunds with a real Stripe account | Compare with Stripe each day |
| A whole day at the desk, and real phones | Keep your present system beside it |
| Bringing data over from Mindbody or Arketa | Look at the report before you accept it |
| Moving a studio between two installations | Keep the old one for 90 days |
| Text messages, emails that send themselves, videos and webinars | Try them with your own number and address first |
| The check for robots, and monitoring | Look at Settings, then System health, yourself |
| Signing in with Google or Apple, Google Calendar, Google Drive and Mailchimp | Keep a password and an authenticator app |

Tell us what breaks by [opening an issue](https://github.com/lame/openmind/issues). Anyone can read it, so write nothing about a client there.

## Take it down

Export your data first, under **Settings**, then **Export**. Then delete the Worker and the bucket at Cloudflare. There is no command for it, so that no one does it by mistake.
