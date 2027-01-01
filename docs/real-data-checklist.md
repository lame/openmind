# Before real client data goes in

For the rehearsal with a real studio's data ([#125](https://github.com/lame/openmind/issues/125)). **Every box below is
ticked before the first real file is chosen.** Where each kind of data lies, and who can read it, is in
[section 10](design/10-security-privacy.md#where-client-data-lies).

As of 2026-12-31 nothing here was tried on a real Cloudflare account. Steps marked **(not tried)** come from Cloudflare's
documentation. If one turns out otherwise, stop, and change this page first.

Copy the list into a private note and tick it there. This repository is public, so no name of the studio, no address of the
installation and no number of clients belongs in an issue or a pull request.

## The idea

The rehearsal gets **an installation of its own that is deleted afterwards**, and nobody but a few named people can open its
address. It has no way to write to a client. Then most risks fall away, and at the end one deletion takes everything,
backups included.

So the rehearsal need not wait for [#116](https://github.com/lame/openmind/issues/116) (a second factor for all staff),
[#117](https://github.com/lame/openmind/issues/117) (deleting one client's data) and
[#118](https://github.com/lame/openmind/issues/118) (the wide review). **The week of practice
([#126](https://github.com/lame/openmind/issues/126)) and daily work wait for all three:** there the data stays, and staff
and clients sign in.

## 1. Permission

- [ ] The studio's owner has said yes to this rehearsal, in writing: which files, who sees them, and when they are deleted.
- [ ] A day is set on which everything is deleted, at most 30 days after the first file.

## 2. The Cloudflare account

- [ ] It has the Workers Paid plan, R2 turned on, and a domain **in this same account**. A new, cheap domain will do.
- [ ] The account is used **only for Openmind**. Whoever may edit Workers in an account can read a whole database there, and
      whoever may read R2 can fetch each file. An account shared with a website, its build and its tools gives all of these
      the clients too.
- [ ] Under **Manage Account, Members**: only people who need to be there. Each has two-factor sign-in, and **2FA
      Enforcement** is on.
- [ ] Under **Manage Account, Account API Tokens** and under each member's **My Profile, API Tokens**: no token reaches this
      account, except one that you can name the use of. No program uses a member's Global API Key.
- [ ] No assistant, connector or build service is connected to this account.
- [ ] The computer that runs the installer belongs to one of these people. The installer signs in to Cloudflare there, and that
      sign-in stays until it is ended: whoever has it can do all of the above.

## 3. The installation

- [ ] It is the signed release of [#130](https://github.com/lame/openmind/issues/130), or a package that Openmind's maintainer
      made and signed for this ([how](ci-and-releases.md#the-signed-package)). The maintainer confirms that the change of
      [#181](https://github.com/lame/openmind/issues/181) is in it.
- [ ] It was made with `openmind-host create`, not with the button, because `doctor` does not know those.
- [ ] The recovery sheet is in a password manager, and nowhere else. **So is the set-up code,** which is printed apart from the
      sheet and is needed once. Then the terminal is closed. If the code is lost before the set-up, `create` makes a new one.
- [ ] It has an address at a domain of the account, not one at `workers.dev`.
- [ ] No test deployments, no preview addresses, and no other Worker with this bucket or database.
- [ ] `openmind-host doctor` says `ok` for the bucket: "it has no public address". It warns that emails cannot go out.
      That is right here. It also says `ok` for "withstand quantum computers". If it says `wrong` there, turn on TLS 1.3 as it tells you.
- [ ] Whoever opens it uses an up-to-date browser. Openmind refuses staff with an old one, because a quantum computer could
      open its connections later. Try it once with an old one, or with a browser where the new exchange is turned off.
- [ ] In the dashboard, the Worker's **Observability** shows traces off and no export of logs to another service.
      Openmind's own [monitoring](guide/monitoring.md) may be on: nothing about a person is in what it sends.
- [ ] **Cloudflare Access** stands before the whole address, for the named people only, as an application for the *hostname*
      and not for the Worker, because of the live updates **(not tried)**. Only `/api/upkeep/*` is let through without it,
      or the installer cannot work. That path has a key of its own, good for an hour.
- [ ] From a private window, the address shows Access and nothing of Openmind.

## 4. Nothing can reach a client

- [ ] `EMAIL_FROM` is not set, and no other email service is connected.
- [ ] **Within a day of typing the set-up code, and in the same browser,** the owner's account got a password, then an
      authenticator app, and the recovery codes are in the password manager. Without email there is no other way back in. If
      that did not happen, delete the installation and begin again: there is nothing in it yet.
- [ ] That one account is the only one. Someone else could not sign in without an email. It is used by one person, on a device
      that is theirs.
- [ ] Stripe, Twilio, Google, Mailchimp and social networks are not connected. So saved cards are left out of this rehearsal.
- [ ] The old system is not connected directly either: only files are brought. Its sign-in would open far more than is needed.
- [ ] No website is connected, no assistant or command line tool is signed in, and no address for news is set.

## 5. A trial with made-up data, up to the deletion

- [ ] Made-up files were read and applied, and a second run changed nothing.
- [ ] In the bucket, a file of the import was downloaded and opened: it is not readable. A backup neither.
- [ ] A backup was made and restored. After that everyone is signed out and all work stands still, so: sign in again, run
      `openmind-host held`, then `openmind-host held --then drop`, and `doctor` once more.
- [ ] The import was taken back, and its files are gone from the bucket.
- [ ] The logs of the Worker were read. No name, address or number of a made-up client is in them.
- [ ] **The whole installation was deleted as under "Afterwards", and nothing of it was left.** If something was left, find out
      how it goes, and write that here, before any real data: the owner was promised that it can be deleted.
- [ ] Then it was made anew, and sections 3 and 4 were ticked again for the new one.

## 6. The computer that the files come from

- [ ] Its disk is encrypted, and nobody else uses the account on it.
- [ ] The files lie in one folder that no cloud service copies: not on the desktop, in downloads, or in iCloud, Dropbox,
      Google Drive or OneDrive. Time Machine and other backups leave the folder out.
- [ ] They came by download from the old system, not by email or chat. If they did come that way, they are deleted there.
- [ ] No file is opened in an online spreadsheet, or given to an assistant or another service, unless the owner's yes says so.
- [ ] Only the columns that the import reads are asked for. No health notes and no card numbers.

## During the rehearsal

- Bring one file about clients first, look at the result, and then the rest.
- Problems go into an issue as what is wrong with the *form* ("the date has no year"), never with a line of a file.
- Don't download the full export or a backup. If one is needed, it goes into the same folder.
- If anything looks wrong with who can see it, take that person's access away first, then look for the reason, and tell the studio's owner the same day.

## Afterwards

**"Take it all back" is not enough:** backups keep what it removed for 30 days, and the first of a month for a year. An
import that was never changed over also keeps its files until someone takes it back. So the whole installation goes:

- [ ] What was learned is written down without a client in it. Balances are kept as sums and counts only.
- [ ] The Worker is deleted first, so that no nightly backup comes after.
- [ ] Under **Durable Objects**, none of `CompanyStore`, `TrialDatabase` and `ReportsCopy` is left **(not tried)**. Cloudflare's documentation
      says that deleting a class deletes its data for good. It does not say so of deleting a Worker.
- [ ] In R2, the bucket is emptied and deleted.
- [ ] The application at Access and any token made for this are deleted.
- [ ] The installer's sign-in on the computer is ended: `npx wrangler logout`.
- [ ] The files on the computer and everything downloaded are deleted, and the bin is emptied.
- [ ] The recovery sheet is deleted last. Whatever backup was forgotten somewhere can't be opened after that.
- [ ] The owner is told that it is done, and on which day.
