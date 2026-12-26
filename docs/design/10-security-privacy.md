# 10. Security and privacy

## What we protect, and from whom

| Threat | Answer |
|---|---|
| One company sees another's data | Separate Worker, database, bucket and keys. No shared table |
| A client sees another client | `Need` on every command and query, checked in one place. A test calls every route as every role, for someone else's record |
| A stolen session | Random 256-bit token, stored as a hash. Ends after 30 days without use. Listed and closable by the person. Clients confirm serious steps with a new emailed code. Staff who can refund, export, pay, connect or give roles must have a passkey or an authenticator app, and have used it in the last 10 minutes |
| Guessing codes | 8 digits, 10 minutes, 5 tries, one use. 5 codes an hour for one address, 30 sign-in calls a minute from one network. The answer is the same whether the account exists or not |
| Forged webhook | Signature over the raw body, time window, receipt kept. And we read the truth back before acting |
| Cross-site requests | `__Host-` cookie for our own pages, `SameSite=Lax`, origin check on each change. Phones use a bearer token, never the cookie |
| Injected script | Strict content security policy with no inline script. Rich text is a small typed format, not HTML |
| Harmful upload | Type found from the bytes, size limits, served from a separate host with `nosniff` and no cookies |
| A leaked database copy | Credentials and push tokens are sealed; backups are encrypted |
| A bad employee | Roles by studio, sensitive notes apart, an audit page the owner sees, exports logged and announced to owners |
| A bad package | Lock files, few dependencies, `cargo deny` and `npm audit` in CI, install scripts off, signed releases |
| Our Stripe platform key is stolen or misused | Only the payment relay has it. It has no public address except signed events, does a closed list of calls, picks the account itself, writes each call down, and alerts on unusual sums. The key can be replaced in minutes |
| Someone else's page calls as the visitor | Only origins listed in `sites` can sign someone in, and the instance's own cookie counts for no other address (section 16) |
| A bad script on the studio's website | It has a site session at most: a client's everyday actions on that site, for an hour at a time, or 12 where it can't be renewed. No saved card, form, address, export or staff route. It can see the visitor's classes, and it can show a false card form; only the site itself can prevent that (section 16) |
| A visitor pays into somebody else's account | The box and the hosted page say whose account it is. Before a card is kept, the visitor types the buyer's email in the box, where no script of the site reaches, or is signed in on the hosted page as the buyer |
| A code typed on a website opens the account | A code asked for by a site opens only a session for that site. The email for the instance itself says where alone it may be typed |
| An agent does too much | It has less power than its person, daily limits, previews, and approval by a person for serious steps (section 15) |
| Text written by a stranger steers an agent | Client text is marked as untrusted in tool answers, and serious steps still need a person (section 15) |
| Someone listens to live updates | A browser uses its cookie and the origin check. A phone asks for a one-use ticket, good for 30 seconds, and connects with it |
| A public sign-up flood | Rate limits, and Turnstile only when limits are hit |

## Signing in

Ryan asked for these ways on 2026-12-26: email and password, outside providers, and two factors with an authenticator app or a passkey. The emailed code stays, because it also proves an address and replaces a lost password.

| Way | Counts as | Notes |
|---|---|---|
| Emailed code | one factor | Works for everyone from the first minute, with nothing to remember |
| Email and password | one factor | At least 10 characters, no rules about signs, refused when it is a well-known one or only digits. Kept as Argon2id. A new password ends the other sessions, and stops every program and key that acts for the person |
| Google, Apple and others | one factor | OpenID Connect, with a state, a nonce and PKCE. A provider is one row of data: address, keys, name. An address counts only if the provider says it is verified. Then it is the same person as before. Google vouches only for its own mailboxes: another address may have a new owner, so there the emailed code opens what is already here |
| Passkey | **two factors** | The device checks the face, finger or PIN, and must say so. It belongs to one address: after a move to another domain, people add it again. We ask for no proof of the device's maker |
| Authenticator app | the second factor | Six digits, each works once |
| Recovery code | the second factor | Ten come with the first passkey or app, for a lost phone. Each works once |

**The second step.** Who has a passkey or an authenticator app is asked for it after any way that counts as one. The first step then answers with a challenge that is good for 10 minutes, not with a session. Clients choose whether to have a second factor. Staff who can refund, export, pay, connect or give roles cannot take those steps without one.

**How much a sign-in is worth** wears off after 10 minutes, and the person shows a factor again before a serious step. One factor is enough for a client's own affairs. For staff it is not, because their mailbox may be open on the desk: they need two. To set a password or add a first passkey or authenticator app, one factor within the last 10 minutes is enough, since a new member of staff has no second one yet. Every such change is told to the person by email, and a new password or a first second factor signs their other devices out.

**Guessing.** An address gets five emailed codes and ten wrong passwords an hour, and the other ways stay open. A code takes five tries. After three second steps that failed, the next has to wait an hour. A wrong address and a wrong password give the same answer in the same time.

**A lost password** has no route of its own: the person signs in with an emailed code and sets another. The code itself is stored nowhere: it is worked out from the challenge and the root key. A wrong try is counted even though the request is refused.

**The first set-up** works once, with the installer's code, and signs the owner in. Five wrong codes close it until a new code is set.

## Keys

Each instance has one 256-bit root secret, made at install and held as a Worker secret. Separate keys come from it by HKDF with a purpose: sealing, signed links, address hashes, backups. Sealed values carry a key number, so a new root can be brought in step by step: seal new values with the new key, reseal the old in a job, then drop the old. A purpose or key number that does not match fails to open. The installer prints a recovery sheet, because without the root secret a backup cannot be read. An owner who lost their email or passkey gets back in with the recovery sheet: for a self-hosted instance by setting a new `SETUP_CODE` in Cloudflare, which opens only the page that names a new owner email, and tells the other owners. For managed companies we keep an escrow copy, sealed to an offline key.

## Personal and health data

A yoga or prenatal studio's notes can say a lot about a person's health. So:

- Notes and answers can be marked sensitive. Then they are left out of search, exports by default, the event log and everything a front-desk role sees.
- Answers to forms are stored sealed, all of them. The client reads them. A guardian reads those they gave themselves, and of others only the ones that are not sensitive, because the desk can make anyone a guardian. They are also open to staff with `people.sensitive` who also book for clients (owner, admin, manager), and the instructor of something the client has booked, until a day after it. The desk sees the answers that are not sensitive, and that the others were given. This holds for the whole company, as the list of clients does. Programs and agents can neither read answers nor sign. When staff add an email for someone who had one, choose another main one, or remove one, that is told to the address that was the main one before. Still open: a client who never had an address can be given one by the desk, which could so sign in as them, and there is nobody to tell.
- Logs hold ids, codes and times. `Email`, `Phone` and `Secret` print as their type name, and a test sends marked values through every route and searches the logs for them.
- A private session and a client's home address never appear on a public route, in a message or in a calendar (section 18).
- Children have no sign-in, no marketing and no public name.
- A person can download and erase their data without asking anyone.
- The managed service's list of processors, a data agreement and a breach plan are needed before the first outside customer. A lawyer must check them. Openmind makes no claim to be a HIPAA product.

## When something breaks

`GET /health` says only up or down. The staff health page shows connections, waiting effects, late jobs, backup age, database size and the last failed check. Each fault has a reference number that links a person's message to a log line. The managed service watches all instances and alerts us; a self-hosted one emails its owner.
