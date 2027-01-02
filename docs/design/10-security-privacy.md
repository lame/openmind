# 10. Security and privacy

## What we protect, and from whom

| Threat | Answer |
|---|---|
| One company sees another's data | Separate Worker, database, bucket and keys. No shared table |
| A client sees another client | `Need` on every command and query, checked in one place. A test calls every route as every role, for someone else's record |
| A stolen session | Random 256-bit token, stored as a hash. Ends after 30 days without use. Listed and closable by the person. Clients confirm serious steps with a new emailed code. Staff who can refund, export, pay, connect or give roles must have a passkey or an authenticator app, and have used it in the last 10 minutes |
| Guessing codes | 8 digits, 10 minutes, 5 tries, one use. 5 codes an hour for one address from one network, 20 from all of them, 30 sign-in calls a minute from one network. The key of a website's server lets it name its visitors, who count the same, 300 a minute for all of them. So a stolen key lets a thief ask for more codes, not guess one: tries count for each code. An owner ends it in the settings. The answer is the same whether the account exists or not |
| Forged webhook | Signature over the raw body, time window, receipt kept. And we read the truth back before acting |
| Cross-site requests | `__Host-` cookie for our own pages, `SameSite=Lax`, origin check on each change. Phones use a bearer token, never the cookie |
| Injected script | Strict content security policy with no inline script, and with trusted types: the browser refuses any text that would become a part of the page or a script. The pages that show Stripe's form do without the second. Rich text is a small typed format, not HTML |
| Harmful upload | Type found from the bytes, size limits, served from a separate host with `nosniff` and no cookies |
| A leaked database copy | Credentials and push tokens are sealed; backups are encrypted. Names, addresses and bookings are not sealed, see "Where client data lies" |
| Someone reads the bucket | Backups and the files of an import are sealed with keys that are not in it |
| A bad employee | Roles by studio, sensitive notes apart, an audit page the owner sees, exports logged and shown to every owner |
| A bad package | Lock files, few dependencies, `cargo audit` and `npm audit` in CI ([how](../ci-and-releases.md#known-vulnerabilities-in-packages)), install scripts off, signed releases |
| Our Stripe platform key is stolen or misused | Only the payment relay has it. It has no public address except signed events, does a closed list of calls, picks the account itself, writes each call down, and alerts on unusual sums. The key can be replaced in minutes |
| Someone else's page calls as the visitor | Only origins listed in `sites` can sign someone in, and the instance's own cookie counts for no other address (section 16) |
| A bad script on the studio's website | It has a site session at most: a client's everyday actions on that site, for an hour at a time, or 12 where it can't be renewed. No form, address, export or staff route. A saved card only with a code that the visitor gets by email for that one order. It can see the visitor's classes, and it can show a false card form; only the site itself can prevent that (section 16) |
| A bad script pays with a saved card by asking Stripe directly | A payment that began on a site can be confirmed only by our server, with the secret key (section 5) |
| A visitor pays into somebody else's account | The box and the hosted page say whose account it is. Before a card is kept, the visitor types the buyer's email, or a code sent to it, in the box, where no script of the site reaches, or is signed in on the hosted page as the buyer |
| A code typed on a website opens the account | A code asked for by a site opens only a session for that site. The email for the instance itself says where alone it may be typed |
| An agent does too much | It has less power than its person, daily limits, previews, and approval by a person for serious steps (section 15) |
| Text written by a stranger steers an agent | Client text is marked as untrusted in tool answers, and serious steps still need a person (section 15) |
| Someone listens to live updates | A browser uses its cookie and the origin check. A phone asks for a one-use ticket, good for 30 seconds, and connects with it |
| A public sign-up flood | Rate limits. No check for robots yet ([section 13](13-open-points.md)) |
| Stolen cards tried in the payment box | After five declined cards of a person in a day, or ten on a network in an hour, the box asks for a Turnstile check before each try, and `pay` refuses without its yes (`needs_robot_check`). Without the two keys nobody is asked |

## Signing in

Ryan asked for these ways on 2026-12-26: email and password, outside providers, and two factors with an authenticator app or a passkey. The emailed code stays, because it also proves an address and replaces a lost password.

| Way | Counts as | Notes |
|---|---|---|
| Emailed code | one factor | Works for everyone from the first minute, with nothing to remember |
| Email and password | one factor | At least 10 characters, no rules about signs, refused when it is a well-known one or only digits. Kept as Argon2id. A new password ends the other sessions, and stops every program and key that acts for the person |
| Google, Apple and others | one factor | OpenID Connect, with a state, a nonce and PKCE. A provider is one row of data: address, keys, name. An address counts only if the provider says it is verified. Then it is the same person as before. Google vouches only for its own mailboxes: another address may have a new owner, so that one opens nothing and begins no account. The person uses the emailed code |
| Passkey | **two factors** | The device checks the face, finger or PIN, and must say so. It belongs to one address: after a move to another domain, people add it again. We ask for no proof of the device's maker. We ask for a kind that a quantum computer cannot forge first, see "Cryptography" |
| Authenticator app | the second factor | Six digits, each works once |
| Recovery code | the second factor | Ten come with the first passkey or app, for a lost phone. Each works once |

**A passkey offers itself.** Where the browser can, it stands among the suggestions of the field for the email address, so nobody has to find the button. Each view of the page asks the server for that, so it counts as reading and not as a try to get in. The account page tells the device which passkeys still open the account, and the device stops offering the removed ones.

**The second step.** Who has a passkey or an authenticator app is asked for it after any way that counts as one. The first step then answers with a challenge that is good for 10 minutes, not with a session. Clients choose whether to have a second factor. Whoever holds a role needs one: until a sign-in has shown it, they are only a client ([27](27-access.md#signing-in)). They cannot remove their last one.

**How much a sign-in is worth** wears off after 10 minutes, and the person shows a factor again before a serious step. One factor is enough for a client's own affairs. For staff it is not, because their mailbox may be open on the desk: they need two. To set a password or add a first passkey or authenticator app, one factor within the last 10 minutes is enough, since a new member of staff has no second one yet. Whoever set up the instance has a day for the first one, because no email reaches them yet. Every further one needs the second factor. Every such change is told to the person by email, and so is a used recovery code, a new set of them, another service that signs them in, and a program that may act for them. A new password or a first second factor signs their other devices out and stops their programs. A second factor that is added after the only one was removed counts as a first one, and does the same. Whoever changes phones replaces the app instead: that signs the other devices out, and the programs stay.

**Guessing.** From one network, an address gets five emailed codes and ten wrong passwords an hour, and the other ways stay open. Of the newer addresses (IPv6), a whole range that one can rent, of 48 bits, counts as one network here. So a stranger who tries from one network does not keep the person out, who comes from another. From all networks together it gets twenty codes and fifty wrong passwords an hour. After that, this way is closed for everyone until the hour is over, and the other ways stay open. What is kept to count them is a mark with our own key of the address and the network together, so it does not tell where someone was. A code takes five tries. What cannot be a code, such as five digits, is refused before it is compared, and counts as no try. After three second steps that failed, the next has to wait an hour. A wrong address and a wrong password give the same answer in the same time.

**A lost password** has no route of its own: the person signs in with an emailed code and sets another. The code itself is stored nowhere: it is worked out from the challenge and the root key. A wrong try is counted even though the request is refused.

**The first set-up** works once, with the installer's code, and signs the owner in. Five wrong codes close it until a new code is set.

**What staff can do about someone's sign-in.** Whoever may change clients sees how a client signs in, and never a password or a code. They can sign a client out everywhere, which stops the programs that act for them too, and keep one out with a reason that only the team sees: every later sign-in is refused, here and on the studio's websites, and programs stop. The person learns of it only after they proved who they are, so a stranger cannot find it out. Someone who lost their phone and their recovery codes asks the studio, which takes the second factors away after a sign-in of its own with all factors. Programs that acted for that person stop. The person is told by email. Of someone who works here it takes every other way in too, and leaves a code to the main address. For someone who works here only who gives roles can do any of this, and for an owner only another owner. Keeping someone out holds for the record and not for the human: with another address they can begin anew, as anyone can.

**Own addresses.** A person adds an address with a code sent there, and removes one as long as another that signs them in stays. The main address, as it was before, hears of each change. An address that signs in someone else is refused, and the studio can join the two records.

## Keys

Each instance has one 256-bit root secret, made at install and held as a Worker secret. Separate keys come from it by HKDF with a purpose: sealing, signed links, address hashes, backups. Sealed values carry a key number, so a new root can be brought in step by step: seal new values with the new key, reseal the old in a job, then drop the old. A purpose or key number that does not match fails to open. The installer prints a recovery sheet, because without the root secret a backup cannot be read. An owner who lost their email or passkey gets back in with the recovery sheet: for a self-hosted instance by setting a new `SETUP_CODE` in Cloudflare, which opens only the page that names a new owner email, and tells the other owners. For managed companies we keep a copy, sealed to an offline key ([section 9](09-hosting.md)).

The sign-in at the system that a studio leaves ([section 8](08-import.md)) is a real person's password, because Mindbody has no other way in for a server. It is sealed like the other credentials, goes only to that company, is in no answer, log or export, and is forgotten at the change over. The page advises a person made only for this. The key that its notices are signed with is sealed together with it. A notice is checked over the exact bytes that came, before anything in it is read, and what it says about a person besides their number there is not kept. The key with which the studio's website passes on what that system answered can do only that. We keep its hash, tell the website nothing about anyone, and refuse a body with a field that we did not ask for.

## Cryptography

Ryan decided on 2026-12-26 that all cryptography here follows post-quantum standards. Large quantum computers would break the usual pairs of keys (RSA and elliptic curves). They do not break ciphers, hashes and marks with 256-bit keys.

**The standard for all we choose ourselves:**

| For | We use | State |
|---|---|---|
| Sealing with our own key: backups, the [ledger](31-ledger.md) at another company, the files of an import, addresses, form answers, secrets of other services | XChaCha20-Poly1305, 256-bit key | in use |
| Sealing a root key for a move: the ticket's *wrap* key | ChaCha20-Poly1305 (RFC 8439), 256-bit key, used once with a random nonce | in use for the move ([section 28](28-moving.md)). The installer can open it with Node alone, and its shorter nonce is no risk because the key seals one message ever. XChaCha would need another crate there. The additional data is `openmind-move-1` and the old instance's address |
| Marks, signed links, keys made from the root | HMAC-SHA-256 and HKDF-SHA-256, 256-bit key | in use |
| Tokens, sums of files and tables | SHA-256; tokens hold 256 random bits | in use |
| Passwords | Argon2id | in use |
| Passkeys | ML-DSA-87, 65 or 44 (FIPS 204, RFC 9964), when the device can | in use |
| Sealing to a key whose other half is elsewhere: the copies of the managed companies' root keys, and the tokens that the broker hands to an instance | ML-KEM-1024 (FIPS 203) with AES-256-GCM | in use for the copies; the broker when it is built |
| Our signatures that others check: releases | ML-DSA-87 | in use. The installer and the managed service refuse a release without it. The installer trusts [one key of ours](../ci-and-releases.md#the-key) |
| Our other signatures that others check: support requests, events passed on by the relay, and what an instance asks of the push relay | ML-DSA-87 | when it is built |
| What we send to websites (events), and what the draws of flags are made from | HMAC-SHA-256, 256-bit key or longer | in use |
| Short codes that people type | Gift cards and recovery codes have 80 random bits, a set-up code more. A sign-in code has eight digits, few tries and ten minutes. An old system's gift card code can be shorter. Of all of them only a mark with our own key is kept, beside the sealed code of a gift card, so nobody can find them out from that by trying. The rows of an import hold what the old system said until they are forgotten ([below](#where-client-data-lies)) | in use |
| Connections that the installer and the command line tool make | X25519 with ML-KEM-768, with every address that can, as Cloudflare's can. Both refuse a Node that does not know it, because the root key and tokens go through them. They do not refuse an address that cannot | in use |

A backup needs no pair of keys, because the instance that seals it also opens it, each night, to prove that it can be restored. ML-KEM there would add a step and no strength.

**What stays outside it,** because someone else sets the rule. Each changes when they do:

| Part | What it uses | Why, and what it means |
|---|---|---|
| Passkeys of phones and computers that do not know ML-DSA | ES256, or RS256 on some Windows PCs | At the end of 2026 1Password says it makes ML-DSA passkeys, and we found no announcement for the ones built into Apple, Google and Windows devices. Refusing the older kinds would leave most people without a passkey. A passkey keeps its kind for life. For a better one on the same device, the person removes it and adds it again |
| Signing in with Apple | ES256 | Apple takes our note to it only so. It lasts an hour |
| Signing in with Google and Apple | their own signatures | We do not rely on them: the answer comes straight from the service over HTTPS |
| The name of a member at Mailchimp | MD5 of the address | Mailchimp names them so. It protects nothing, and the address goes there anyway |
| Authenticator apps | HMAC-SHA-1 | The one kind that all apps know. A quantum computer gives no useful help against it; the six digits are the limit |
| HTTPS from a visitor, the exchange of keys | X25519 with ML-KEM-768, where the browser can. Staff whose browser cannot are refused, clients are warned | Cloudflare offers it to everyone, and `openmind-host doctor` checks that the address does. How that is done, and what still comes in, is [below](#old-browsers) |
| HTTPS from a service that calls us, such as Stripe with news of a payment | What that service can | Refusing it would stop the payments. The news is signed, and holds no card number |
| HTTPS from us to Stripe, Google, Mailchimp and others, the exchange of keys | X25519 with ML-KEM-768, where they can | Cloudflare offers it by itself on most plans, and for a domain on the Enterprise plan once its *automatic key exchange* has chosen it. It must not be required: a service that cannot would stop working. Stripe says that it finishes this for its API by the end of 2026. [Its plan](https://stripe.com/pqc). [Someone's test on 2026-12-08](https://www.apitracker.io/post-quantum/stripe) still got the older exchange |
| The managed service hands a company its root key through Cloudflare's API, and a move takes it from one instance to the other | HTTPS, as in the row above. In a move the key is also sealed with the ticket's *wrap* key, which that request does not carry | Both ends are Cloudflare, which offers the new exchange. A Worker cannot insist on it |
| Between Cloudflare's own machines, such as from the Worker to its database and its bucket | Cloudflare's own | Cloudflare writes that it is still changing these to ML-KEM. What we seal is sealed before it goes there |
| Picture and sound of an online meeting | What the browser and Cloudflare Realtime agree on (DTLS) | We found no word from Cloudflare that this withstands a quantum computer, so count on it that it does not. Nothing of a meeting is recorded by us |
| Passes to watch a video | Cloudflare Stream signs them | They end by themselves. Forging one needs such a computer while it lasts |
| Email and texts on their way | Whatever the mail services and phone companies use | We cannot require more. So nothing in an email or a text counts as secret for good. A sign-in code in one ends after ten minutes |
| HTTPS, the certificates | RSA or elliptic curves | Browsers trust no post-quantum certificates yet. This matters only once such a computer exists: what is recorded today stays closed wherever the exchange above was used |
| Webhooks from Stripe and others | HMAC-SHA-256 | Theirs, and good |
| Requests to Amazon, for email and for the ledger | HMAC-SHA-256 with Amazon's key | Theirs, and good. Its notices to us carry a key of ours in the address, and we do not rely on Amazon's own signature |
| Signing in on a website with its own server (OpenID Connect) | HMAC-SHA-256 (`HS256`), with the website's key of 256 bits | Good, and the only method we offer. Most libraries know it. A program that insists on RSA or elliptic curves cannot be used |
| Answers to texts, from Twilio | A mark in the address, HMAC-SHA-256 | Twilio signs with SHA-1 only, so we do not rely on that. The address can end texts and do nothing else |
| Push messages and the app stores | whatever Apple and Google ask for | when it is built |

<a id="old-browsers"></a>
**Old browsers: staff are refused, clients are warned.** Ryan decided this on 2026-12-31. Whoever works at a studio sees what is about everyone, so they may not come in over a connection that a quantum computer could open later. A client is told to update and can go on, because some older phones never get an update. Too old are iPhones and iPads before iOS 26, and most browsers from before the end of 2024.

- **How.** Cloudflare tells the Worker which exchange a connection used. For staff every call answers `old_connection`, also with a sign-in from before, and so does a sign-in, after a right code or password, and the link by which someone hosts a webinar or a meeting without signing in. An app of a phone counts as a browser. The names of the exchanges are read in `crates/core/src/connection.rs`, the rule is in `crates/app/src/older_browsers.rs`, and what is let through in `crates/api/src/connection.rs`.
- **What the person sees.** Staff get one page, in English or Spanish, that says how to update and lets them sign out. A client sees a warning above every page. A studio's own website learns it from `connection` in `/api/instance` and says it in its own way ([section 19](19-site-interface.md)).
- **How many there are.** Our web app says once a day, and once more after a sign-in, that this browser was here. We keep one number for each day, kind of connection, and staff, clients or nobody signed in. Nothing says whose browser it was, and no receipt is kept of the request. Under "Business" in the settings the owner sees the share of the last 30 days. The numbers go after a year. A studio's own website is counted only if it sends the same. Strangers can add to the row "not signed in", so the row of the clients is the one to go by.
- **Refusing clients too** is a button there. Then nobody comes in with an old browser, signed in or not, and nobody can book online with one. A backup from before does not bring the old rule back.
- **What comes in all the same.** The web app's files, which are the same for everyone, and pictures and posts that anyone may see. Programs that are no browser: the services that call us, and a program that acts for someone with a token of its own, unless it sends an `Origin` or a cookie as a browser does. The exchange of tokens at `/oauth` and `/oidc`, which shows nothing of the studio. Pictures in emails, a link of a campaign, which only leads on to a page, signing out, counting, and saying no to more emails. The empty page of the payment box, whose own questions are then refused. A request that the server of a website sends with its key, or that an instance passes on after a move: there that server, or the old instance, has the connection to the visitor.
- **What it cannot do.** The Worker runs after the connection was made. So what an old browser sent first is already on its way when we refuse it: a cookie, or the password of someone who works here and did not heed the warning above the page to sign in. Where Cloudflare does not say which exchange was used, the request comes in. Someone who works here and signs in on a studio's website is a client there.
- **If TLS 1.3 is turned off for the domain,** no browser can make the better connection, and staff are locked out, the owner too. `doctor` says so, and how to turn it on.

An instance so has two pairs of keys: one to sign (ML-DSA) and one to be sealed for (ML-KEM). No one pair does both.

The ML-DSA code is the `ml-dsa` crate, whose authors say that nobody independent has audited it yet. ML-DSA passkeys depend on it, and the check of a release in the managed service. The installer uses `@noble/post-quantum`, which nobody independent has audited either.

The ML-KEM code is the `ml-kem` crate, from the same authors, and nobody independent has audited it either. A test opens a copy that OpenSSL sealed, so both follow the standard in the same way.

`check-cryptography` refuses the usual names of the older kinds of key, of SHA-1, MD5 and 128-bit keys, and of settings that could take the new exchange away from a connection, and packages for the older kinds, anywhere else. It stops a slip; a reviewer still looks. A new exception goes into its list and into this table.

Everything here was gone through again on 2026-12-31 ([#187](https://github.com/lame/openmind/issues/187)). What someone else decides is worth another look twice a year: passkeys of Apple, Google and Windows, Apple's sign-in, Stripe, and certificates.

## Personal and health data

A yoga or prenatal studio's notes can say a lot about a person's health. So:

- Notes and answers can be marked sensitive. Then they are left out of search, exports by default, the event log and everything a front-desk role sees.
- Answers to forms are stored sealed, all of them. The client reads them. A guardian reads those they gave themselves, and of others only the ones that are not sensitive, because the desk can link a guardian to anyone. They are also open to staff with `people.sensitive` who also book for clients (owner, admin, manager), and the instructor of something the client has booked, until a day after it. The desk sees the answers that are not sensitive, and that the others were given. Where a company has several merchants, staff of one see the answers and notes of a client only if that client has something to do with their merchant: a booking or a visit, a request, a pass, a membership, credit or a card there. Staff can book any client of the company, which leaves a trace, so this keeps apart what is apart and is no wall between owners. Whoever has their role for the whole company sees them everywhere. Programs and agents can neither read answers nor sign. When staff add an email for someone who had one, choose another main one, or remove one, that is told to the address that was the main one before. An address that staff wrote down later, or that came from another record, does not open an account that keeps a card or answers to forms, or that of someone who works here, until the person proves it. If the client lost the old address, a manager lets them in with the new one: every saved card is forgotten and every address is told. Only a manager removes an address that signs someone in.
- When two records are joined, every address of both is told, no card goes along, and what is of worth takes a manager. In a company of several merchants that is a manager at each whose client the person is. When someone gets a guardian, the person, their other guardians and the new one are told, and a guardian hears when it ends. Nobody but an owner or administrator names themselves. A link that was made while the guardian worked here ends with their last role.
- Whoever gives someone their first role, or makes them an owner, says which email opens the account. At that moment every other way in ends: open sign-ins, here and at websites, programs, the password, passkeys, the authenticator app with its codes, other services and other addresses. All addresses are told. A person who was a client before sets these up again, and saves a card again if the email is new here. How someone who works here is reached is then changed only by who gives roles, and for an owner only by an owner. A record that is joined into theirs brings no way in, and an import does not touch their addresses.
- Logs hold ids, codes and times. `Email`, `Phone` and `Secret` print as their type name, and a test sends marked values through nearly every action, and through an import, and searches the logs for them.
- A private session and a client's home address never appear on a public route, in a message or in a calendar (section 18).
- A photo of a client is optional. The browser makes it a small square, and the server takes in no large one and keeps only what draws it, so not where it was taken. Everyone with `people.view` sees it, an instructor sees those of whom they teach until a day after the class, and the client and whoever may book for them see their own. It has no public address, and no program, assistant or website gets one. Nothing is computed from a face. The screen tells staff to ask first.
- Children have no sign-in, no marketing and no public name.
- A person can download and erase their data without asking anyone, once nothing is open between them and the studio. An owner or admin can erase a client ([section 3](03-data-model.md#forgetting-a-person)).
- The managed service's list of processors, a data agreement and a breach plan are needed before the first outside customer. A lawyer must check them. Openmind makes no claim to be a HIPAA product.

## Where client data lies

Cloudflare encrypts all that it stores, with keys of its own (AES-256). That helps against a stolen disk, not against someone
who may use the account. "Sealed" means more: with a key made from the root secret, which is in neither the database nor the
bucket. **Whoever may edit Workers in the account can read the whole database, and can put in a program that reads the root
secret too.** So the account itself is the innermost wall, and [the checklist](../real-data-checklist.md) begins with it.

| Where | What | Sealed by us | Who can read it | How long, and how it goes |
|---|---|---|---|---|
| Database (a Durable Object) | Everything: people, bookings, money, notes, guests of webinars, messages that wait, and the answers to requests, kept so that a repeated one does nothing twice | Only answers to forms, home addresses, credentials, codes and gift card codes. Names, emails, phone numbers and notes are not, because we search and sort by them | Staff by role. Whoever may edit Workers in the account | Until the client is erased; guests of webinars 90 days, answers to requests 30 days. Cloudflare can bring back any moment of the last 30 days, so what was deleted is gone for good only after that |
| Bucket, `<file>/<number>` | Files of an import: a studio's whole list of clients | **Yes,** each part for its place | Only the import. No route gives them out again | Deleted when a person takes the file away, when a newer one took its place, when the import is taken back, or 60 days after the change over, and then not before the first bills of the memberships that came over were let go. Without any of these they stay. Where there is a [ledger](31-ledger.md), sealed there for 90 days more |
| Database, tables of the import | The same rows, translated, and what the old system said | No | Owners and admins. Past visits also everyone who may see clients, and programs that such a person let read them | As the files |
| Bucket, `backups/` | A copy of the whole database, each night | **Yes** | Who has the root secret and the bucket | 30 days, the first of a month a year. What was deleted in the app stays in them that long. A restore erases again who was erased |
| The [ledger](31-ledger.md) at another company, only where an installation was given an account there | Every change, a copy of the whole database each week, and the files of an import, pictures and clips | **Yes** | Who has the root secret and a key to that account. That company sees names of files, sizes and times | Each file is locked for 90 days. What a newer, proven copy replaced is marked, and goes 90 days later by the company's own rule. That rule comes with the template that sets the bucket up, and was not tried at Amazon yet. The sealed notes of who was deleted stay, so that they stay deleted after a rebuild |
| Bucket, `erasures/` | For each client who was erased: their id here, the day, and keyed hashes of their addresses and of their number in the old system | **Yes** | Who has the root secret and the bucket, and even they find no address in it | For good, or an old backup could bring them back |
| Bucket, `<file>/<number>` | Pictures and clips that staff upload | No, they are made to be shown | Staff, and everyone once published. The bucket has no public address, and `doctor` looks for one | Until deleted, and sealed for 90 days more in the ledger, where there is one |
| Bucket, `<file>/<number>` | Photos of clients, one each | No, they are made to be shown | Who may see that client, as [above](#personal-and-health-data) | Deleted at once when it is replaced or removed, and with the client. Sealed for 90 days more in the ledger, where there is one. A nightly backup holds no picture, only which one was shown: after a restore the letters of the name stand in place of one that is gone, or the picture itself comes back from the ledger, and one that was added after the backup stays in the bucket unseen ([what is open](13-open-points.md)) |
| Bucket, `upkeep/door/` | The hash of the installer's key | It is a hash | Of no use to a reader. **Whoever can write into the bucket can make such a key at any time,** and has the installer's rights with it, which include a restore | A key works for an hour. The installer deletes it after each visit |
| The empty database for trials of backups | A whole backup, opened | No | Who may edit Workers in the account | Wiped after each trial, and by an alarm after an hour if one breaks off. Whether Cloudflare can bring it back for 30 days, as it can the other one, is not proven |
| Logs of the Worker | Ids, codes, times | They hold nothing personal. The types of our faults have no room for a value, and a test sends marked values through nearly every action, and through an import | Who may see the account's logs | As long as Cloudflare keeps them. Lines for each request, and traces, are off, because an address can hold what someone searched for |
| Your own monitoring, if you have any ([section 33](33-monitoring.md)) | How long requests took, how they ended, our names for what failed, counts. No address as it was asked for, and nothing about who asked | It holds nothing personal. The types have no place for it, and the same test looks for its marked values in all that is sent | Who may open the dashboards | In the receiver that we provide: numbers 180 days, traces 14, faults 30. Elsewhere as set there |
| Cloudflare's own statistics about the domain | Addresses of some requests, which can hold what someone searched for. With Access, who signed in there | No | Who may see the account's statistics | By Cloudflare's rules. Not looked at yet |
| Cache at Cloudflare | Public lists and pictures only | No | Everyone, as they are public | Lists minutes, pictures up to an hour. All that needs a sign-in says `no-store`, or `private` for a picture |
| The person's browser | The session's cookie, what is typed and not sent yet, pictures that were looked at, and the name of a video that is being sent | No | Who uses that device | The session ends 30 days after its last use, or when the person signs out. Pictures a day, photos of clients an hour |
| Full export | All, on the computer of whoever asked | No, it is for other programs | An owner or admin with a strong sign-in. Each owner sees that it happened. Nothing is kept on our side | That person deletes it |
| Reports as files | What the report shows, made in the browser | No | Who may see the report. It is not written down that they saved it | That person deletes them |
| A backup opened with `tools/open-backup` | All, where it is written to | No | Who has the root secret and runs it | That person deletes it |
| Test deployments | A database and a bucket of their own, with nothing from the live one | As above | As above | They must never get real data |
| A move to another host | The bucket as it is, so pictures unsealed, and a backup. The root key goes along | The files of an import and the backup: **yes** | The new side, once an owner made a ticket ([section 28](28-moving.md)) | The old side stays 90 days, then a person deletes it |
| Assistants and the command line tool | What the person who let them in may see. The tool keeps its key in a file that only that person's account on the computer can read | No | Who has that key, and whoever runs the assistant | Until the person ends the access |
| Services that the studio connects | What each needs: an address for an email, a name for a payment, a video for Stream, the guests of a room for Realtime | Over HTTPS | That service, and for an email whoever has the mailbox | By its rules. None is connected at first. Who is erased here is deleted at Stripe, Mailchimp and Twilio too, while they are connected. Not at the service that sends emails, in the old system, or at a service that was disconnected before: a person does that there |

**Not proven until it runs at Cloudflare:** what deleting a Worker does with its database, how long logs stay on the plan in
use, and Cloudflare Access before an Openmind.

## When something breaks

`GET /health` says only up or down. The staff page **System health** shows what waits to go out, late or failing timed work, the age of the newest backup and the size of the database, and says what needs a person. Each fault has a reference that links a person's message to a log line. An installation can send its measurements to a monitoring that alerts someone ([section 33](33-monitoring.md)). The managed service gives that to each of its instances. One without it writes to its owners by email.
