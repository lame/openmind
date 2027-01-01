# 28. Moving a studio between self-hosted and managed

A company can leave the managed service for its own Cloudflare account, or come to it from there, with all it has. Both directions are the same move, and the code for it is written once. Section 9 says why this must be easy. This section says how, and what happens to the keys.

> **Status:** built, and not yet tried between two real accounts. The design was read twice before anything was built, by a reader who did not write it, and the finished code once more. That last review found one serious fault (a restore that had begun before the stop could wake the old side after it gave over) and 22 smaller ones. The pull request lists each, and what became of it.
>
> | Part | State |
> |---|---|
> | Rules, keys and tables | built |
> | The old side: ticket, standing still, giving over, forwarding | built |
> | The new side: copying, comparing, starting, calling off | built |
> | The installer's `move-in` | built |
> | The managed service's `move_in` | built |
> | Pages in the app, and the guide | built |
> | A move between two real accounts | open ([#175](https://github.com/lame/openmind/issues/175)) |

## In short

1. The owner makes a **ticket** in the app of the old instance.
2. Whoever sets up the new one (the installer for self-hosting, the control plane for the managed service) makes an empty instance and uses the ticket to **take the root key** over.
3. The new instance **rehearses**: it copies the files, takes a backup from the old one and restores it in an empty database. The old one works on as usual. This can be done as often as wanted.
4. On a person's word the move is made **for good**: the old one stops, the new one copies the rest and checks it, the old one **gives over**, and only then does the new one start.
5. The old address **forwards** until the old instance is deleted, after 90 days.

Everything before "gives over" can be stopped, and the old instance goes on as if nothing had been. After it, no timer, lost message, ordinary restore or older release brings the old one back to work. Only a person can, who says that the new one is lost for good (below). Going back is then a move the other way.

## Four promises, and what keeps each

| Promise | What keeps it |
|---|---|
| Nothing is lost | The last copy is made when the old one no longer changes. It is a normal backup: restored in an empty database first, each table compared by its number of rows and its SHA-256. Files are compared by name, size and checksum |
| Nothing is sent or charged more often than without a move | Never do both run. (An email whose answer got lost in a crash can go out twice today as well.) The new one starts only when the old one has said that it gave over, and one that gave over does not work again unless a person says that the new one is lost |
| The key is not left lying around | The control plane never stores a ticket, or a root key that it could read. What it and the new instance store cannot open a backup |
| A crash at any point does no harm | Where the move stands is saved on both sides, and every step can be repeated. A stopped studio opens again by itself within the hour if the new one is gone |

## The root key goes along

The new instance gets **the same root key**. A new one is not possible today without loss: from the root key come not only sealed columns, which could be sealed anew, but also hashes of recovery codes, the hash that finds a removed address, the links in emails already sent, the keys on the servers of the studio's websites, and the secrets that those servers check our news with. A new key would lock people out, break "stop these emails" links and silence websites.

What follows from it, said to the owner before the move:

- **The side left behind once knew the key.** After leaving the managed service, the sealed copy there is deleted together with the instance, and the operator deletes the files with sealed copies kept elsewhere. After coming to it, the company's own recovery sheet still opens its backups, which is an advantage, and one more thing to keep safe.
- Giving a studio a new root key is a feature of its own, not built yet. When it is, "make a new key" becomes the advice after leaving.

## The ticket

`openmind-move-1.<secret>.<address of the old instance>`: a secret of 32 random bytes, in base64url, and where it counts. From the secret come two values, each by HKDF-SHA-256 with salt `openmind move`. The third is made by the new side:

| Value | Info | Who learns it | What it does |
|---|---|---|---|
| **take** | `take` | the old instance, when it is used | Shows that someone has the ticket |
| **wrap** | `root key` | nobody. It is never sent | Opens the root key |
| **claim** | none: 32 random bytes | the new side. The old instance gets only its hash | Opens all other requests of the move |

**Making it.** Only an owner can, with a fresh sign-in that had a second step; an agent never. The old instance makes the secret, shows the ticket once, and stores the hash of *take* and its root key sealed under *wrap*. It stores neither the ticket nor *wrap*. The cipher is ChaCha20-Poly1305 (RFC 8439) with a random nonce, because the installer can open it with Node alone; *wrap* seals one message ever, so its shorter nonce is no risk. The additional data is the form's name and the address of the old instance. One ticket at a time; a new one ends the one before.

**Using it.** `POST /api/move/take` brings *take*, the address of the new instance and the hash of its *claim*. The first one to come has it: the old instance stores both, answers with the sealed root key, and refuses *take* from then on for any other address. Until *claim* is first used, the same address may ask again and bring another *claim*, because an answer can get lost. With the first use of *claim* the ticket is worth nothing any more: *take* is refused and the sealed root key is deleted. So the new side uses *claim* right after it has put the key in place.

**A ticket is worth as much as the root key** until it is used, and the app says so where it is shown. It ends after 7 days if nobody takes it, and *claim* 30 days after that, but never once the old one gave over: the new one may still have to hear its yes. The owners get an email when a ticket is made and when it is taken, with the address that took it. A ticket stolen and used first shows itself, because the real one is refused. Stopping the move then keeps the thief from the data in the instance, **but they have the root key for good**, since it cannot be changed yet: they could open any backup that they get hold of. The email and the app say so. The owner can stop the move in the app until the old instance stops, which ends *claim* too. After that whoever runs the new side can let go, or the hour is over.

Not chosen: sealing for the receiver's public key (ML-KEM). It would bind the ticket to one receiver, but needs a step where the receiver first sends a key, and a person would still have to check whose it is.

## The managed side and the sealed copy

*Coming in.* It is an operation of its own kind, `move_in`, with the steps bucket, script, address, **wait for the ticket**, look, open the door, **wait for the word**, **move over**. The two waits have no limit. While it waits for the word, an operator says "rehearse", as often as needed, and then "go" with the code of the test email. Neither comes by itself, because only a person knows from which address the studio will write. The door opens early because the instance itself lets nobody in before it is live. If a rehearsal finds that the old side needs a newer release, the operation puts one there itself, because no other operation can run beside it, and waits for another rehearsal. An instance made so never gets a root key of its own, and the health check does not look at it before it is live. An operator hands the ticket over in one request while the operation waits for it. The request holds the secret and the root key only in memory:

1. Makes a *claim*, uses the ticket and opens the root key. Its name must be the one that the old instance gives for its own.
2. Seals it for the offline key and **saves the copy**, under the running operation as today.
3. Only then gives it to the Worker as `ROOT_SECRET`, and answers that the key is on its way: a new secret takes a moment to arrive. The operator sends the same ticket again after a minute. The old instance accepts it from the same address until *claim* is used.
4. When the instance says that it has this key, tells the new instance, through its upkeep door, the old address and *claim*. The instance uses *claim* at once.

A crash in between is mended by sending the same ticket again; the request first looks whether the instance already has its key and *claim*. What is stored is the sealed copy, and *claim* inside the new instance, sealed with the root key. The database of the control plane holds nothing of the ticket.

*Going out.* The control plane has no part in giving the key: the instance itself does, to its owner's ticket. A company that is suspended can also leave: `/api/move/` passes each state of the front door as the upkeep door does, and the closed one also passes the three actions that make, show and stop a ticket. When an instance has moved, its health says so. From then on the front door lets everything through to it, since it only forwards. No rollout touches it, no trouble is reported for it, and it counts as gone for the bill from that day. Upgrade, roll-back and delete are refused from `stopping` until the new one is live or the move was let go. An operator deletes it after 90 days as usual, and with it the sealed copy.

*The self-hosted side* is the installer: `npx openmind-host move-in` asks for the ticket (never as an argument, which others on the computer could read), makes the instance, uses the ticket, puts `ROOT_SECRET` through standard input, and shows the recovery sheet.

## The old instance

New addresses under `/api/move/`, each a small one, opened by *claim* (`take` by *take*). All are refused in a try-out and in a deployment for tests.

| | |
|---|---|
| `POST take` | above |
| `GET state` | Where it stands, the owner who made the ticket and the address that emails come from, release and number of migrations, the name of its root key, the newest good backup, and the **names** of the variables that are set at Cloudflare and not in the app, because those do not travel |
| `POST backup` | Asks for a backup, as the upkeep door does |
| `GET names?after=`, `GET object?name=` | The bucket, 500 names at a time with size and checksum. Never what is under `upkeep/`, and of `backups/` only the one asked for |
| `POST stop-work` | Stops everything until it is let go or gave over. The new side brings the **number of this stop**, 16 random bytes. The same number again gets the same answer and no longer hour; a number that was ended is refused |
| `POST let-go` | Goes on as before. It names the stop, which is ended by it also when the old one never heard of it: a `stop-work` that comes late then finds its number ended. Refused once it gave over |
| `POST give-over` | The last step. It names the stop and the backup |
| `POST live` | The new one works, so the old one may be deleted |

| From | Event | To |
|---|---|---|
| none | an owner makes a ticket | open |
| open | the new instance takes it | taken |
| open, taken | the owner ends it, or its time is over | none |
| taken | stop-work | stopping |
| stopping | nothing runs any more | stopped |
| stopping, stopped | let-go, or an hour has passed | taken |
| stopped, within the hour | give-over, with the number of this very stop, and a checked backup that began after it | moved |

**Stopping.** All the code of an instance runs in one object and begins in two places: a request, or the alarm. Both look at the state first. From `stopping` on, each request but those of the move and of the upkeep door gets the problem `moving`, with a time to try again, and the alarm does nothing but backups. The object counts what it has begun and not finished: a request that has just charged a card can still write that down. When the count is zero and no effect is `running` (or its lease is over, as after a crash), the state becomes `stopped`. The count goes down also when a request is dropped. No effect can be claimed any more, because the claim itself looks at the state, in its own transaction. The backup that is made while stopped does not count. If the object starts anew meanwhile, what it had begun is gone as after any crash, and the effects know how to go on from there. Long work, an import or a queue of apps, looks at the state between its steps and ends. Open live connections are closed. The look comes right after the upkeep door, before the short links, the payment box and the settings, which are answered early today. The Worker in front of the object charges and sends nothing; what it keeps of public lists is a few minutes old at most.

**Nobody can sign in while it is stopped,** not even the owner to call it off. A sign-in also changes things, such as a used recovery code, and the copy would not know. It is an hour at most.

**A "no" is never lost.** Whoever answers a text with STOP, or presses "stop these emails" in their email program, does it once, and nobody sends it again. So the stopped instance keeps such a "no", after it has checked that the address is one of ours: one row for each person or phone number, in a small table. If that is full it answers 503 and never "ok". After `let-go` it carries them out itself. The yes to `give-over` brings them to the new one, which carries them out **in the transaction that starts it**, before any campaign goes on. What comes later is forwarded, and kept and tried again until the new one has it.

**Payments that are uncertain go along.** Section 9 wanted none to be left. It is not needed, and it could hold up a move for days: an uncertain payment is a row that says so, with the number the provider knows it by. Both instances use the company's own Stripe account and key, so the new one asks Stripe the same question that the old one would have asked. What must not happen is that one is *running*, because its result would be written in the old database after the copy. That is what the count is for. News from Stripe that arrives while all stands still is refused with 503, and Stripe sends it again.

**The hour.** `stop-work` sets a time, one hour ahead, at which the old one goes on by itself. `give-over` is refused after it. Both are decided in one transaction of the old instance, so there is no moment when both could be true. The number of the stop keeps a late `give-over` of an earlier stop from handing over an old copy. An alarm is set for the hour, so that jobs go on even if nobody comes by. If the new one hears no answer to `give-over`, it asks again until it gets one, and starts only on a yes. If the answer is that the hour is over, it throws its copy away and is again where the rehearsal left it.

**After giving over** the old one keeps its data, unchanged, until it is deleted. It is the last net. It does no work: no job, no email, no charge. Its alarm only forwards a kept "no". Three doors through which it could wake are shut:

- **A restore** is refused from `stopping` on, but for the one below. It looks twice, because its trial takes minutes: at the start, and again in the transaction that puts the copy in place. If the move stands differently by then, nothing is changed. A restore anywhere else clears the state that came with the copy.
- **An older release**, which knows nothing of moves, must not open this database. So `READABLE_FROM` is raised to the migration that brings the move.
- **An upgrade** changes nothing of the state.

**When one side is lost for good.** The new one may be deleted by mistake after the move, or the old one before it said yes. There is no clever way out: the side that is left is brought to work by an ordinary **restore of its last backup, as after an accident**. So every bill, email, job and server is held until a person has looked, because nobody can know what the other side did. The upkeep door takes it only with the words "the other side is gone", asks the other address three times over 40 seconds, and refuses if anything answers there that proves by a mark from the root key to be the other side, whatever its state. The mark covers the question, the address of who answers and what it answers, so nobody can send a side its own proof back.

This is the one place where a person's word counts for more than the program's. No program can tell a side that is lost from one that cannot be reached for an hour. If the side that was lost comes back:

- An old one that had stopped asks the other address before it goes on after its hour. It hears "I go on", and becomes `moved`.
- A new one that had arrived and waits for its yes never gets one, and never starts.
- **A new one that was already live goes on, and then both work.** The restored one holds its bills, emails and jobs until a person lets them go, so nothing is charged or sent twice by itself, but two places take bookings. So whoever types the words must first be sure, by deleting the lost one or closing its address. The installer and the guide say so.

## The new instance

It does the copying itself, from its own alarm, a step at a time. So the installer and the control plane only have to say "rehearse" and "go", and look how it stands. Files go from bucket to bucket and not through anyone's laptop.

| From | Event | To |
|---|---|---|
| empty, with a root key | the upkeep door gives it the address and *claim* | ready |
| ready | rehearse | rehearsing, then ready with a report |
| ready, after a rehearsal that went well | go | stopping the old one |
| | the old one is stopped | copying |
| | the last backup made after the stop is restored here and compares well, and the files too | arrived |
| arrived | the old one says that it gave over | live |
| arrived | a person says that the old one is gone: a restore as after an accident | live, with all held |
| any before live | a fault that another try does not mend | ready, after `let-go`, with the fault in words |

It must be empty: an instance with a company of its own refuses. From `ready` to `arrived` it serves nobody, by the same look at the state as in the old one. The release must know at least as many migrations as the old one has seen; if not, whoever drives the move puts a newer release there first, before the rehearsal and once more before "go".

**Calling it off** works at any moment until the old one gave over. While the old one has not heard of it, the new side cannot be forgotten or deleted, because only it can tell; at the latest the end of the hour frees both. The new one may be in the middle of a long copy just then, so the move counts its turns: rehearse, go, a fault and calling off are each one more. What the copy wants to write is taken only if the move is still the same and nobody turned it meanwhile.

**Files.** Each name of the old bucket that is missing here, or has another size or checksum, is copied, and the checksum of what arrived compared. They never change under the same name, so most are there before the stop and the last pass is short. At the last pass, a file that the old one does not have any more is removed here: someone may have asked for it to be deleted. Only files; never what is under `upkeep/` or `backups/`. The backup it was moved with is removed after the first own one.

**Email first.** Everyone has to sign in again after a move, and waiting emails would be put aside if this instance could not send. So whoever runs the new side says from which address it will write. It may be another than before: a domain is set up in one Cloudflare account, and a studio may have used one of the managed service. The rehearsal sends the owner who made the ticket a test email from there, with a short code, and "go" wants that code, because only a person can say that it arrived. If the address is another one, it takes the place of `EMAIL_FROM` in the restore. A studio that sends no email says so.

**The restore is another kind than after an accident.** A restore of an old backup must hold everything back, because nobody knows what happened since. Here nothing happened since. So, in the same transaction as the restore:

| | After an accident | After a move |
|---|---|---|
| Messages, memberships, automatic emails | held, a person looks | go on |
| Jobs | stand still | go on |
| Numbers of events | skip ahead | go on |
| Servers that hear our news | paused | go on |
| Who is signed in, and agents | all out | all out: another address |
| Our own address in planned campaigns and emails | stays | becomes the new one |
| Old backups in the list | stay | removed: they are in the old bucket |
| Where the move stands | removed | `arrived`, from the old address |

The last row matters: the copy comes from an instance that had stopped, and says so. Every kind of restore has to put that right, or it would stand still forever.

**Starting.** On the yes, one transaction ends the stop, asks for a first backup, and plans to ask each card account in four days to send its news to the new address too. Not at once: that brings a new secret to check the news with, and Stripe goes on trying for three days to bring what was refused while all stood still, signed with the old one. An account that never had such a secret asks at once, and not again later. What still waits with the old address in it is changed in the same transaction. The old one is told `live`, again and again until it hears, for up to 30 days. The managed service lets an operator delete an old side that never heard it, if they say that they are sure. If the new one is given up before it is live, `let-go` or the end of the hour frees the old one for deletion too.

## Forwarding

The app itself is served without any code of ours, so it does its part: when the old instance answers `moved` with the new address, the page opens the same path there. A link in an old email so still works. For what is not a page, the old one passes the request on to the new address and hands the answer back:

- news from payment, text and email providers, triggers for flags, and links and "stop" links in emails;
- what the studio's own websites ask: public lists, sign-in on a website, checkout, flags.

Everything else gets the problem `moved`. Each request passed on says from which network its visitor came and how often it was passed on, with a mark over these, the method, the path and the time, made from the root key, which both have (a purpose of its own). It is used wherever the network is read, also where declined cards are counted. So the limits of the new one count each visitor's network as if they had come directly, and a studio that moved twice still gets what is sent to its first address. After three times it is refused, so nothing goes in circles. The clocks of the two may differ by a minute.

## What a person has to do

The report of the rehearsal lists what applies, by name, before the last step:

- **Settings made at Cloudflare** and not in the app, such as the address that emails come from and its domain.
- **Passkeys belong to an address** and do not work at another. People sign in with their password and an authenticator app or a recovery code, and add a passkey again. The list names who has no authenticator app. An owner can only make a ticket if they have one, or recovery codes left, so an owner always gets in. Nothing is weakened for anyone.
- **Sign-in with Google and others**, and apps connected by a sign-in: the new address has to be allowed there. The connections themselves go on, because their secrets came along.
- **The check for robots:** the Turnstile widget at Cloudflare has to allow the new address. Otherwise no card can be tried once a check is asked for.
- **Websites that sign people in with this studio** (OpenID) keep the old address as the name of who vouches. It has to be changed there to the new one.
- **Websites** that call the old address, **phone numbers** whose answers go there, **addresses that turn flags on**, where Amazon or Resend send news of returned emails, and agents, which ask for permission anew. All but the agents work through the old address until it is deleted.
- **The old address at Stripe** can be removed there after a week.
- **An own domain.** The managed service has none yet, so a studio that comes with one gets a new address and the old domain forwards.

## Limits

- The copying asks the old one for at most 3,000 things a minute, and a rehearsal lasts at most an hour. A studio with more files than that rehearses again: what was copied stays.
- The 90 days are advice. Nothing keeps the owner of the old account from deleting it earlier.
- A database of about 1.5 GB is too large to be exchanged in one transaction, and a move restores a backup. Until that is solved ([#238](https://github.com/lame/openmind/issues/238)), a very large one fails at the restore, and the old site keeps its data.
- Old backups stay in the old bucket. Self-hosters keep it as long as they like; the managed one is deleted with the instance.
- The studio stands still from the stop to the start: for one of usual size a few minutes, mostly the last backup and its trial. The report of the rehearsal says how long both took.
- An operator of the managed service can stop a move of theirs, but nobody can force one that the owner did not begin.

## How it is tested

- **The states** of both sides in `crates/core`, each event in each state.
- **Two instances in Cloudflare's own runtime,** on one machine, one pulling from the other: a studio with bookings, memberships, a waiting email, an uncertain payment, files and a gift card moves; everything compares; the email goes out once, from the new one; the payment is asked for once; a code of a gift card can still be read; an old link works.
- **What must not wake the old one:** a restore, an older release, an upgrade, the hour, a late `give-over` or `stop-work` of a stop before.
- **A crash at each step** on both sides, and a lost answer to each request, above all to `give-over`. After each: never two that work, and either the old one goes on or the new one does.
- **Keys:** the ticket, *wrap* and the root key are in no database, log or answer but the one of `take`. A second taker is refused. The control plane without its sealed copy does not give a key.
- **The installer and the control plane** against made-up Cloudflares, as for all their other work.
- Not possible yet: a move between two real accounts.
