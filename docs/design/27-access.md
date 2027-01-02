# 27. Who may do what: the whole access system

Status: **the design was accepted by independent review on 2026-12-30.** Three rounds by separate Fable 5.2 reviewers refused it, the fourth accepted it. Its last small remarks were worked in and not reviewed again. Ryan chose the engine, Cedar inside Openmind, on the same day. It is built in twelve steps, and the table at the end says how far it is. **Until step 4, today's check decides** (`core::access`, [section 4](04-interfaces.md) and [section 6](06-api.md#roles)). Where this section says "today", it means the code before step 1.

## The engine

[Cedar](https://www.cedarpolicy.com) is an open source language and engine for rules like "this caller may do this to that, when". It is written in Rust and runs inside the server, beside the data, so a decision needs no other service and can be made inside a transaction. A test checks every rule against the types of its facts. Engines that are a service or a database of their own do not fit one instance with one Durable Object.

It adds about 600 kB to the compressed Worker, and 0.2 to 0.3 ms to a decision in Node.js on a 2.3 GHz server. Neither was measured at Cloudflare yet. Step 4 does so before the engine decides anything. The goal is at most 1 ms for 95 of 100 decisions, and at most 5% fewer requests a second.

**How it stands in the code.** `ports::decide` has the interface `Decider` and what goes in and out of it. `crates/policy` fulfils it. Nothing else may name the crates of Cedar, and the check of borders sees to that.

| File in `crates/policy/rules` | Holds |
|---|---|
| `base.cedar` | The rules that people write for groups of actions |
| `clients.cedar`, `bookings.cedar`, and one more for each area | The rules that people write for single actions, when the answer depends on what an action is about |
| `takes.cedar` | The rules for actions that take more for one thing, or one input, than for another. The action says what it takes, and the rules check it |
| `types.cedarschema` | What the rules can ask about |
| `generated/actions.txt` | Each action, and the groups it is in: which permission opens it, which scope, which sign-in |
| `generated/permissions.cedar`, `generated/holds.cedarschema` | One rule for each permission and each scope, and their types |

Three things that a rule cannot see for itself:

- **The engine leaves out a rule that fails,** also one that would have stopped the act. So any error counts as a no, and sums are made in Rust with checked arithmetic before the rules see them.
- **An unknown action is a no.** `npm run gen` writes the groups, and a hook refuses a change that forgets it.
- **What to do about a no** comes from the rule that stops the act: it carries `@answer`. The engine is asked once, and for an agent once more about its owner. After a no it is asked again with the best sign-in the caller could show and as if a person had agreed. Only when that gives a yes is the caller told what is missing.

**How it is tested.** `crates/app/src/tests/rules.rs` asks the rules and today's check about every action, for every role in each place with each sign-in, roles of the company's own, several roles at once, agents with each scope, and websites. Both must give the same answer and the same reason. Each rule is also taken away once, and the comparison has to notice. It covers what an action asks for before it reads anything, with the action's example. An action that looks at data before it answers, or asks for more for one input than for another, has `about`. It reads whose the thing is, where it is and what it takes, and `RULED_BY` says which rules use that. `crates/app/src/tests/about.rs` then runs the whole action on made-up studios, for every role in each place, for the person it is about and for their agents, and compares. Each of these rules is taken away once as well.

A rule asks whether a permission is held at one of the places of an action. So an action whose needs name different places cannot be said this way, and `npm run gen` refuses it. An action about several things, such as two channels, asks one question for each, and the first no counts.

**What the actions still check themselves after step 2,** because it is not a question about one act:

- Lists, reports and accounts of colleagues leave out what the caller may not see. Step 3 gives them the caller's reach.
- `propose_changes` and `preview_changes` look at each change on its own. Each change is an action, and is asked as that action.
- A sale that gives something away for nothing takes `passes.adjust`. Whether it does is only known once the prices are worked out. That is what step 6 does for all amounts.
- A discount by hand above what the studio lets the desk take off takes `passes.adjust` too, for the same reason (`DeskPolicy`).
- A short link can bring a discount code with it. A code of another seller is wrong input, as if it did not exist.
- Who may watch a video, or enter a meeting by a link. That follows from what someone bought or was sent, not from a role.
- `finish_connection` looks up what the visit to the provider was begun for. The rules decided about that when it began, and only the same sign-in can end it.
- The second person. A task that waits for a review is only finished by someone who may approve tasks (`move_task`, `change_task`, `create_task`). A live flag that two people change is changed by a plan that another one approves (`approve_flag_plan`, and every action that calls `check_alone`).
- The state of a thing. The desk cannot drop an unpaid bill that was not made at the desk (`drop_sale`). A membership with an unpaid period is not ended by its owner (`end_my_membership`), and one whose terms allow no break is not frozen (`freeze_my_membership`). A private session that a client may not move themself is moved by staff (`move_appointment`). Some of these say "not allowed" today, though it is about the thing and not about who asks.
- `allow_openid` asks for a fresh sign-in when the website asks for one. That is in the request, not in what it is about.
- `get_flag_rules` and `read_test_variables` are opened by a key, not by a person.
- Some things are only for our own pages, though the action may be called by a studio's website: a visit at the client's home (also in `accept_offer`), a gift card paid with credit, a late cancel by the client, and `pay_my_bill` as a whole. **The rules let these through, so the checks in the actions have to stay.**

## Identity: who exists

| Who | Meaning | Lives in | Can sign in |
| --- | --- | --- | --- |
| Person | One human in one company: client, staff, or both | `people` | Yes |
| Child | A person with a guardian | `people`, `guardianships` | No, until they are an adult |
| Agent | A program that acts for one person | `agents` (new) | Only through its own sign-ins |
| Website | A studio's own site, on the list of websites | `sites` | Its server has a key that opens nothing by itself |
| Desk computer | A computer or tablet that one studio keeps ready at its desk | `desk_computers` | Only together with a person's PIN, or with their whole sign-in |
| Openmind's own work | Timed jobs and deliveries | In the code | No |
| Openmind support | A person at the host, let in by the owner for a time | `support_access` (designed, not built) | By a signed request from the control plane |

**One person, one record, many relationships.** An instructor who also takes classes has one record. There are no separate staff and client accounts. What they may do depends on their relationships and on where they signed in: on a studio's website they are only a client.

**A company is the border.** A person who goes to studios of two companies has two records that do not know each other. The managed service's own accounts, for the bill and the upgrades, are a third thing and give no access to a studio's data.

**The life of a record:** active, archived, merged or erased, as today. Archived, merged and erased people cannot sign in, and their agents stop.

**Joining two records.** As today, a record with a role, or one that has taught, never goes. It can only be the one that stays. Passes move over. New: each website keeps the identifier it knows. A table `openid_subjects` (website, identifier, person) holds the old identifiers. If a website knew both, it receives the one of the record that remains and a list of the former ones, once per sign-in.

**Children.** New: a guardian adds a child themself. Today only the desk can. Linking an existing child to another guardian is done by the desk, and every guardian is told. The desk cannot link itself (built, and all of them are told; only an owner or administrator can). A link that was made while the guardian worked here ends with their last role (built). A record that can sign in, has a role, or belongs to an adult cannot become a child.

- *May book* means: book and cancel for the child, also with the child's own passes, and see the child's schedule and forms.
- *May pay* means: buy for the child with one's own card. A saved card is only ever used by the person it belongs to.
- A guardian can end their own link. Only the desk ends another's.
- If the last guardian is archived, nobody can book for the child, and the desk gets a task to find who looks after them. The last guardian cannot be erased before someone else looks after the child.

On the 18th birthday, in the studio's time zone, the link ends and the guardians are told. **No address on the child's record opens a sign-in by itself,** because it was often a parent's. If the record has an address that no guardian uses, an invitation goes there, and the young adult confirms their name and birth date. Five wrong tries end it. If it is a guardian's address, or there is none, the desk gets a task to ask for the right one. The age is a setting, because it differs by country. Without a birth date nothing ends by itself, and the desk sees a task once a year.

## Signing in

The ways to sign in stay as they are. Three things change.

**1. Staff powers need two factors.** Staff means: anyone who holds a role. A session knows how many factors were used. With one factor, a staff member has only their powers as a client, and the app asks for the second factor before it opens the staff side. A passkey counts as two. A PIN on a registered desk device does too, for desk work only. Google or Apple count as one, because they do not tell us how the person signed in there.

**2. Staff are invited.** (Built so far: whoever gives a first role, or makes an owner, names the email, and every other way into the account ends then. The invitation takes its place.) Who may give a role enters an email address and the role. The invitation lasts 7 days and works once. The person proves the address, types a **joining number**, adds a second factor, and only then holds the role. The joining number has 8 digits, is shown once to the inviter, and is passed on in person or by phone, never by email. Five wrong tries end the invitation. If the person already has ways to sign in, they see all of them and keep only those they know, and all their open sign-ins end. The page shows the name on the record first, because a family can share one address. So someone who has read or taken over the mailbox can neither use the invitation nor have a passkey waiting there. At that moment the server checks again that the inviter may give it.

**3. The desk tablet.** See below.

Details that follow from the first rule:

**Built on 2026-12-31** ([#116](https://github.com/lame/openmind/issues/116)): the first rule for the app, agents and websites. The joining number, the reset with it and the recovery sheet come with [#121](https://github.com/lame/openmind/issues/121), the desk tablet later. How it works now:

- **Roles are held back, not refused.** Someone with a role who showed one factor has no roles in that sign-in. The roles are kept beside, only to know when to answer `needs_second_factor`. So a check that nobody thought of sees a client.
- **What counts as two:** a passkey, or a code from the authenticator app or a recovery code after a first step. The person must also have a factor at that moment. So someone whose factors were reset is held back at once, everywhere.
- **Work that is one's own**, such as teaching a class or one's own pay, needs both factors too.
- **Agents, keys and the link of someone who leads a webinar** have the roles of a person only while that person has a second factor, and do none of that person's own work without it. Someone who works here lets a program in only with both factors. The first second factor ends every program let in before it, because one factor was enough to let it in.
- **Someone new** signs in with a code, adds a passkey or an authenticator app, sees the recovery codes, and is in. The app leads them there.
- **The first owner** has a day after the set-up to add a factor without signing in again, since no email can reach them yet. If the day passes, or the browser forgets them, the installation is deleted and made anew: nothing can be in it.
- **Another factor** needs the one they have. An authenticator app can be replaced by the next one, which counts once it showed a code. So whoever came in with a recovery code can change to a new phone without ever being without a factor. That signs out everything else, because the old phone may be lost.
- **Until the first factor is there,** nobody who works here adds or removes an address or links another service.

**Still to come:** the joining number, as a second check when someone new, or someone whose factors were just reset, adds the first factor. The person is also told by email. And an owner who lost everything has no way back but another owner.

- **The first owner** sets up the company with the set-up code of the installation, which stands in for the joining number. Set-up is only finished when a second factor is added and the recovery sheet is shown.
- **A further role** for someone who already works with two factors needs no invitation. They are told.
- **The last second factor** cannot be removed by someone who holds a role. They add another one first.
- **During a reset** of someone's factors, their agents stop too, until the new factor is there.
- **A desk PIN** is set from a sign-in with two factors.

| Strength | How it is reached | Lasts | Opens |
| --- | --- | --- | --- |
| Usual | Any sign-in | The session | Client powers. With two factors: everyday staff work |
| Fresh | Signing in again | 10 minutes | Changing how one signs in |
| Strong | Again with all factors the person must have (staff two, clients one) | 10 minutes | Money going out, roles, exports, connections, agents' limits |

**Getting back in.** A client uses the emailed code. Staff use a recovery code, or someone who may help them (below) resets their second factor with a strong sign-in. A reset gives a joining number too, and staff powers stop until a new factor is added with it. An owner uses the recovery sheet. The last owner of a managed studio who has lost everything asks us: we check who they are, tell every owner and admin, and wait 72 hours before a new set-up code works. The studio's own server enforces this, not our control plane: it writes down the request, tells the owners and admins itself, lets any of them stop it, and refuses the code until the time has passed. Today the set-up code works once and never again, so this is new. Self-hosters do this with their own secret.

**Who may help whom.** Whoever can change how someone is reached can soon sign in as them. So changing the email of someone who works here, resetting their factors, blocking them or joining records into theirs needs a strong sign-in, and the right to give *every* role that person holds, at every studio. The owner of the Harbor studio can help a Harbor instructor, but not one who also manages Main Street. Nobody with `team.hire` can touch another person with `team.hire`. Only an administrator can.

### The desk tablet

**Built on 2027-01-01** ([#284](https://github.com/lame/openmind/issues/284)), for any browser, so a computer does as well as a tablet. The app calls it a desk computer.

- Whoever has `team.edit` at a studio makes the browser they sit at one of its computers, from a strong sign-in. It gets a name, one studio, and a secret in a cookie that scripts cannot read. It ends after 90 days without use, after 400 days because browsers keep no cookie for longer, or when someone ends it in the settings. Then whoever is at it is signed out with the next request.
- Each person sets a 6-digit PIN from their own strong sign-in, and is told by email. A PIN works only on such computers. It is stored with Argon2id, over a mark made with the key of the instance, so a copy of the database alone does not give it away. The first ones anyone would try are refused.
- Five wrong PINs in a row make that name wait 5 minutes, then longer each time, up to an hour. The right PIN sets it back. Twenty wrong PINs in an hour close the whole computer for PINs until someone opens it in the settings. The whole sign-in still works there. So a stranger can annoy, but not lock everyone out of their accounts.
- The lock screen shows only those who set a PIN and work at the desk of that studio, by first name. The PIN is sent with its last digit.
- After 15 minutes without a touch it locks. The studio chooses from 5 to 60. The server counts, and reads that the page makes by itself do not. A person's turn ends after 12 hours in any case. One computer has one turn, so coming in ends the turn of whoever was there.
- With a PIN a person has the overlap of their own roles and the desk's work: schedule, check-in, bookings, sales and client contact details, at that studio. Their own account and bookings stay closed. So do their own calendar, work hours and emails about tasks, and sending a week of hours. What a PIN opens stands action by action in `crates/app/src/tests/at_desk.txt`, so nothing new opens by accident. Adding or changing an email address or a guardian needs the second factor, because it can decide who signs in.
- A turn with a PIN never counts as fresh or strong. **Open everything** asks for the second factor, and opens all that the person's roles allow for 10 minutes. Then the turn is as it was before.
- Someone who signs in there with everything, such as without a PIN, has a turn too. It locks and ends like the others, and all that they may do is open in it.
- Ending the computer, the PIN, or a person's role counts from the next request. A new PIN ends what began with the old one, and the PIN goes with the last role. So does taking away their second factor, which takes the PIN as well. After a restore every computer and PIN has to be set up again.

**Different from the plan,** which said 5 minutes, and a confirmation on the person's own phone. Five minutes lock a desk between two clients, so the studio chooses. A confirmation on a phone needs a way from one device to another that does not exist yet, and it comes with the approvals of step 6. Until then the second factor is shown at the desk itself. Whoever wants it safest uses a passkey there, which no one can read over a shoulder.

## Sessions and tokens

Everything is a row, looked up at each request. No token carries rights inside it.

| What | For | Lasts | Ends when |
| --- | --- | --- | --- |
| App session (cookie) | People in the app | 30 days without use. New: at most 90 days for staff | Signed out, new password, blocked, archived |
| Desk turn | A person at a desk computer | 15 minutes without a touch, or what the studio chose, and at most 12 hours | Lock, computer ended, role ended |
| Website session | A client on a studio's website | 1 hour in the tab, renewed for up to 30 days | Signed out there or in the account |
| OpenID Connect refresh token | A website with its own server | As long as it is used, as today | Signed out, website removed |
| `oma.` access token | One sign-in of an agent | 1 hour | Its sign-in, agent, owner or program ends |
| `omr.` refresh token | The same | One use. Using an old one ends the sign-in | The same |
| `omk.` API key | An agent without a browser | A date, at most 365 days | The same |
| Emailed code | Signing in | 10 minutes, 5 tries | Used |
| Website key | Counting visitors fairly | Until ended | Opens nothing alone |

The planned phone apps use the same app session, kept in the phone's protected storage. They get it with OAuth and PKCE through the system's browser.

## Relationships

A relationship is a fact in a table that the studio already keeps. The server reads it at the moment of the decision.

| Relationship | Where it comes from | Begins | Ends |
| --- | --- | --- | --- |
| **is** (own record) | The session | Sign-in | Sign-out |
| **works at** (role at a studio or for the company) | `role_grants`, `custom_roles` | Role given | Role taken away |
| **leads** (a class or private session) | `session_staff` with the duty *lead*, **and** a role at that studio that may see the schedule. A substitute who accepts becomes the lead. An assistant does not see who comes, as today | Put on the class | Taken off, cancelled, given to a substitute, or the role ends |
| **teaches** (a client) | leads and the client has a place there, or *asked by* | The client books or asks | One day after the class |
| **guardian of** | `guardianships`, with "may book" and "may pay" | Added | Removed, or the child is an adult |
| **holder of, payer of** (pass, order) | `passes`, `orders` | Bought | Erased |
| **asked by** (a request for a private session) | The request and the instructor it is for | The client asks | Answered or withdrawn |
| **sold by** (the merchant of an order, in a franchise) | `merchants`, `orders` | Sold | Never. It decides whose money it is, and who may see and refund it |
| **client of** (a studio) | Home studio, a booking, a standing time, a request, a pass or an order there | First contact | Record joined or erased |
| **assigned to** (a task) | The board | Given | Taken away |
| **made by** (a draft, a proposal) | The row itself | Made | Closed |
| **owns** (an agent) | `agents.owner_id` | Made or accepted | Ended or handed over |
| **signed in as** (an agent) | `api_grants.agent_id` | Allowed | Ended |
| **let in** (support) | `support_access` | The owner allows it | Its end date, or the owner |

Being on a class never gives power by itself, as today. An instructor whose role ends sees nothing of next week's class, even while their name is still on it. The app then gives the manager the list of those classes, to find someone else.

Each one is defined once in the code, with its SQL and its tests. Today "teaches" and "works here" have more than one definition.

**Clients in a franchise.** A company setting says "all studios share clients" or "each studio sees its own". Shared is the start for a company with one owner. Separate uses the relationship *client of*. With "separate", a studio that enters a known email address is told only that this person has an account, and the client confirms by email before their record becomes visible there. This is the one exception to the principle that hidden records stay hidden. Without it the same person would get two accounts. A staff member can try 20 unknown addresses an hour, and each try is in the access record.

What a studio sees of a shared client when studios are separate:

| Part | Seen by |
| --- | --- |
| Name, contact details | Each studio that the client is a client of |
| Bookings, orders, notes | The studio where they were made |
| Passes and memberships | The studio that sold it. Another where it is valid sees only "valid here", visits left and the end |
| Health forms | A studio where the client agreed to it, asked at the first booking there |
| A block | The studio that made it. Only an administrator blocks for the whole company |

*Client of* does not end with time, because the studio keeps its own orders and bookings. *Teaches* works for each class as always, and shows an instructor only notes of that class's studio.

## Permissions

### Roles

The seven roles and 25 permissions stay. A role counts at one studio or for the whole company.

| May | Owner, Admin | Manager | Front desk | Instructor | Bookkeeper | Marketer |
| --- | --- | --- | --- | --- | --- | --- |
| Company, connections, roles, backups | Yes | | | | | |
| See the schedule | Yes | Yes | Yes | Yes | | Yes |
| Change schedule and offer | Yes | Yes | | | | |
| Clients: see, change, book, sell | Yes | Yes | Yes | Own classes only | | |
| Health notes | Yes | Yes | | Own classes only | | |
| Give or change passes | Yes | Yes | | | | |
| See money, refund, reports | Yes | Yes | | | Yes | |
| Marketing: write | Yes | Yes | | | | Yes |
| Marketing: approve and send | Yes | Yes | | | | |
| Team and time cards: change | Yes | Yes | | Own | Own | Own |
| Pay: see | Yes | Yes | Own | Own | Yes | Own |
| Pay: set and release | Yes | | | | Yes | |
| Board: own tasks | Yes | Yes | Yes | Yes | Yes | Yes |

New:

- **Studio owner,** a ready-made role for a franchise: everything a manager and a bookkeeper may do at one studio, and hiring there.
- **`team.hire`,** a new permission at one studio: give and take away roles there, never above one's own and never `team.hire` itself. So two owners of one studio cannot remove each other.
- **Allowances.** When a role is given to someone, it can carry an allowance for refunds, credit or free passes: an amount for each act and for 24 hours. If the role has the permission, the allowance caps it. If the role lacks it, as the front desk lacks refunds, the allowance opens only the acts in this table, not the permission behind them.

| Allowance | Opens | Counted |
| --- | --- | --- |
| Refund | Refund an order, and see the orders of a client at that studio | The amount paid back |
| Credit | Give a client credit | The amount given |
| Free passes | Give a pass, add visits to a pass | The value at the list price |

Everything else behind the same permissions stays as the role says. For someone whose role lacks it, that means closed, and they can ask. For someone whose role has it but who has a cap, acts that also give value away must be asked for: moving a pass's end, ending a pass with money back, waiving a period, letting a bill go, ending a membership, noting money returned. Freezing and similar acts stay open. Otherwise a cap on passes could be walked around by extending one for a year.

The rules for allowances:

- **Giving.** Nobody gives a higher allowance than their own. Someone with a cap cannot give a role that has the same permission without one. "No cap" counts as the highest.
- **For oneself.** Money, credit, passes and forgiven fees for one's own record, or for one's own child or guardian, always need another person to agree. Only an owner is free of this, and it is marked in the record. Until allowances are built, refunds, credit and settled disputes are refused for oneself to everyone but an owner or an admin (`money.others`).
- **Several roles.** At one studio the highest allowance counts among the roles that allow the act there. A role without a cap means no cap there.
- **Counting.** Use is counted for each person and kind (refund, credit, pass) over the whole company, and compared with the allowance at the studio of the act. So $200 at two studios is not $400.

### The decision

Each action has two things to declare instead of today's `needs()`:

```rust
trait Command {
    /// Name, risk, agent scope and strength. Known when the server is built.
    const FACTS: Facts;
    /// What it is about. Loaded in the same transaction, before anything is changed.
    fn about(&self, read: &dyn Read, now: Timestamp) -> Result<Vec<About>, Fault>;
}

struct About {
    places: Set<Place>,          // the studios it belongs to
    owner: Option<Person>,       // whose record, order or booking it is
    leads: Set<Person>,          // who teaches it
    guardians: Set<(Person, Can)>,
    made_by: Option<Caller>,
    audience: Audience,          // who a note is for
    money: Cents, people: u32,   // what it moves, whom it reaches
}
```

Once the move is finished, an action does not compile without `about`, so none can forget it. The order of work at the end says how the move is done. **The caller is read inside too.** Before the transaction the server only finds out *which* session or token this is. Inside it, the server reads whether it still counts, and the roles, relationships and agent that go with it.

The engine sits behind one interface, `Decider`, in `ports`, and only `api` will join it with the actions. Rules live in `core` elsewhere. This is an exception, so that `core` does not depend on Cedar. What a role holds, who may give what, and the sums for limits stay in `core`. The tests of `app` use the real `policy` crate, not a stand-in.

**Reads too.** 174 of the 516 actions only read. They get `about` as well: for one thing, the same facts as for a change; for a list, the filter that comes from the caller's reach (below). The amount carries its currency, which the short form above leaves out.

**Places are written out.** A role for the whole company is given to the rules as the company itself, for what belongs to no studio, and each studio in question. So a rule only compares two sets of places, and needs no tree.

The rules can give six answers:

| Answer | Shown to a person | Shown to an agent |
| --- | --- | --- |
| Yes | It happens | It happens |
| Sign in, second factor, fresh or strong | The sign-in opens, then it goes on | "A person has to do this", with a link |
| A person must agree | "Sent to Dana to approve" | A proposal number to follow |
| Not allowed | What is missing, who can do it, and "Ask" where staff can ask | The scope or limit that is missing |
| Not found | The same as for something that does not exist | The same |
| Error in a rule | "Something went wrong", and an alert for the owner | The same |

**The order of the answers** is fixed, and tested:

1. Nobody signed in, and the action is not public: *sign in*.
2. The caller may not even see it, also with the best sign-in they could give: *not found*. So a staff member who has used only one factor is asked for the second one, and not told that a client does not exist.
3. The caller would not be allowed even with the best sign-in and nothing used of any limit: *not allowed*, or for an agent *people only*. If a staff member can ask for it, the answer says so.
4. Above a limit, or an agent set to "ask first": *a person must agree*.
5. The sign-in is too weak: *second factor*, *fresh* or *strong*.
6. *Yes*.

So nobody is asked for a passkey and then refused. The server asks the rules once. Only after a no does it ask again "with the best sign-in and nothing used", to know which answer to give.

**Not found** is the answer when the caller may not even see the thing. Otherwise the refusal would tell that it exists. Each kind of thing has one read that decides this: a person by the name part of their card, a booking or order by reading it, a class by the schedule, a note by reading it, a task by its board, a proposal by its own rule. Every action on that thing asks this read first.

**When amounts are only known later.** A refund's share or the size of a mailing is computed by the same function that later carries it out. After the action has run, the server compares what it did with what was decided. If it did more, everything is undone.

**Several things at once** (at most 50) are each decided. One no stops all of them.

**Moving something** from one studio to another asks at both.

**What the rules do not decide.** The rules answer who may act on what: role, place, relationship, strength, limit. Whether the act is possible now stays in the action and has its own message: the class is full, the pass has expired, the booking window is closed. Client levels, which open booking earlier or give another price, are such conditions of the offer. They stay in the action too. A time belongs to the rules only when it decides *who* may act, such as an instructor whose roll is open.

### How rules look

Three that come with later steps, with facts that the types do not have yet:

```
// The desk of a studio checks people in.
permit (principal is Person, action == Action::"check_in", resource)
when { principal.holds["bookings.edit"].containsAny(resource.places) };

// So does whoever leads the class and still works there, while its roll is open.
permit (principal is Person, action == Action::"check_in", resource)
when { resource.leads.contains(principal)
    && principal.holds["schedule.view"].containsAny(resource.places)
    && context.roll_open };

// Above the limit of the role, someone else has to say yes.
@answer("person_agrees")
forbid (principal is Person, action == Action::"refund_order", resource)
when { context has limit
    && (context.amount > context.limit.each || context.used_after > context.limit.day) };
```

### Lists and fields

- **Lists.** The server works out the caller's *reach*: which studios, whose records, which classes. The SQL uses it as a filter. A test makes random companies and proves that each list holds exactly the rows for which the rule says yes.
- **Fields.** A client's card has four parts, each its own permission question: name, contact details, money, health. A part that is refused is left out and marked as hidden. On a list the four questions are answered once for each studio in the caller's reach, not once for each row. An instructor sees the name and the notes meant for instructors, but no phone number.

### Asking someone who may

One mechanism serves agents and people: a proposal, as agents have today. There are two reasons to ask.

| Who asks | When they can ask | Who can agree |
| --- | --- | --- |
| Staff | The act is above their allowance, **or** they lack the permission for it. They must hold a role at that studio and may see the thing it is about | Anyone who holds the permission there, within their own allowance, except the one who asks |
| An agent | It has the ability, and its owner could do the act, but it is above a limit or set to "ask first" | Its owner, or anyone else who holds the permission there. Never an agent |
| A client | Never this way. Clients have their own requests, such as for a private session, or a guardian who sends another guardian a link to pay | |

- **What staff can ask for** without the permission is a fixed list: refunds, credit, changes to passes and memberships, changes to the schedule, sending a campaign, publishing a post, a discount. Not on it: roles, sign-in, connections, exports, pay and agents. For those the answer only names who can do it.
- **An owner agrees to their own agent's request** when they hold the permission themself. This is how it works today, and it is no self-approval: the program asked, the person decides. If it is above the owner's own allowance, someone else has to agree.
- It shows what will change, computed by a trial run. If the facts have changed since, it must be looked at again.
- It is carried out with the rights and the sign-in strength of the person who agrees. It counts against the allowance of that person, not of the one who asked, and not against the agent's limits. So approvals are no way around a cap.
- One person has at most 10 open requests, one agent 50. They end after 14 days.
- Agents' proposals are seen by the owner and by those who may agree to them. The agent sees only its own.

## Agents

An agent is a program with a name, one owner, and written limits. It is never an owner's double.

### What an agent has

| Part | Meaning |
| --- | --- |
| Name and purpose | "Desk helper", shown in every record of what it did |
| One owner | A person. If the owner leaves, it stops |
| Abilities | Any of the 15 scopes that remain. Each with studios, amount per act, amount, people and acts per 24 hours, and "alone" or "ask first" |
| End date | Optional for the agent, required for a key |
| Sign-ins | One or more: programs connected by OAuth, or keys. Each can have fewer abilities than the agent |
| State | Active, paused, or ended. Ended is for good |

### How its power is worked out

An act by an agent is allowed when all of these say yes:

1. its owner may do it, today, at that studio;
2. the agent has the ability there;
3. this sign-in has it too;
4. the company's policy lets this person have agents;
5. for a serious act: it may act alone, by its own setting and by the company's policy, and the act and the last 24 hours stay within the limits of the agent, of its owner's allowance, and of the company.

The owner's sign-in strength is not asked at step 1, because the owner is not there. That is why serious acts are either limited in advance with a strong sign-in, or go to a person. Any of the first four missing means no. If only the fifth is missing, it means *ask a person*. What an agent uses also counts against its owner's own allowance.

### Three groups of actions

Each action already declares its risk and the scope an agent needs. That gives a first group. Then each action open to agents is looked at once for its effect, because the declared risk is not always enough. The group is part of the action's facts, so none is without one. Where it depends on what is changed, as with a birth date, the action works it out from what the act is about. It can only become stricter that way.

| Group | Rule for membership | What happens |
| --- | --- | --- |
| Everyday | Open to agents, and only reads, drafts, or changes something without telling clients or moving money. Also a client's own bookings | Done, within its abilities |
| Serious | Open to agents, and reaches people or moves money. 77 actions today, and two more below | Goes to a person, as today. Alone only for the actions in the next table |
| People only | All others. Roles, sign-in, connections, exports, erasing, joining records, pay, tax and books, agents and their limits, agreeing to proposals | Never by an agent |

**What can be allowed alone.** Only these 20 actions. For each one the count is fixed in the code.

| Ability (scope) | Actions | Counted |
| --- | --- | --- |
| Move money | Refund an order, change a client's credit (both new for agents) | The amount |
| Change clients | Give a pass, change the visits left on a pass | The value of what is given or taken, at the list price |
| Book for clients | Book, cancel, use a pass, forgive a late cancel, book or move a private session, answer a request | Clients told, and the fee that is forgiven |
| Change the schedule | Make, open, change or cancel one class, ask for or decide a substitute | Clients and staff told |
| Send messages | Send a campaign | People who get it |
| Publish | Approve or move a post | Number of posts |

All other serious actions always go to a person: prices, discounts, services, forms, flags, whole series and courses. One change there touches every client or every later sale, so an amount for each act would say nothing.

**Acts that decide who can sign in** always go to a person, for clients too: adding, removing or choosing an address, bringing back an archived person, linking or ending a guardian, and setting or changing the birth date of a child or of anyone who has a guardian. An address that is not proven yet, as after an import, opens a sign-in to whoever reads it, and a birth date decides when a child becomes an adult. When a person changes a child's birth date, the guardians are told, and the link does not end in the 7 days after such a change. An address that staff wrote down opens a sign-in only after a person wrote or agreed to it.

Changes to today's list: joining records loses its scope for agents, which never worked, because it needs a fresh sign-in. The scope for sensitive data goes away, so 15 scopes remain. Agreeing means a proposal that needs a person. An agent may still carry out its own set of everyday changes after its trial run, as today. Health notes stay closed to programs, as today.

### Limits

- Each use is one row in `limit_uses`: the act, its kind, the person it counts for, the agent, who agreed, studio, amount and currency, people, time, and state (held, done, given back). It is written in the transaction that does the act. Limits of people use the same table.
- The last 24 hours count, not the calendar day. So nobody gets two days' worth at midnight, and time zones do not matter.
- An act that fails for certain gives its amount back. While its result is unknown, it counts.
- The same request sent twice counts once.
- An amount in another currency than the limit asks a person.
- **More agents do not mean more room.** The company's policy has a total for all agents of one person together, and a total for all agents of the company. Both count over the same 24 hours.
- Reading has a limit too: at most 1,000 different clients in 24 hours to start with, for all agents of one person together. This caps what a misled program can carry away.

### The company's policy for agents

An owner or admin sets, in one screen: who may have agents (administrators, staff, clients), how many each may have, the highest limits for one agent, for all agents of one person and for the company, which programs staff may connect (any, or only those on a list), whether any agent may act alone, the longest life of a key, and one switch that stops all agents. To start: staff and clients may have agents, and none may act alone.

### Signing an agent in

- **With a browser:** OAuth 2.1 with PKCE, as today. One owner cannot have two active agents with the same name, and others see the owner's name beside it. The consent page asks "Which of your agents is this?" and shows the abilities in plain words. A staff member needs two factors to allow it.
- **Without a browser:** a key, shown once. It has an end date.
- **Each new sign-in of an agent** is told to its owner by email, with a link to end it. Otherwise someone who was in the mailbox for a minute could leave an agent behind.
- **Only the owner** gives an agent abilities or sign-ins, with a strong sign-in when something is added. Taking away needs only the usual one. Administrators can pause, narrow or end any agent, but not widen it.
- **Older versions of a form** cannot give back what was removed, because each change names the version it saw.
- **Handing over:** the owner offers the agent to another person. If the owner has left or is blocked, an administrator offers it. The new owner accepts with a strong sign-in. All sign-ins end, abilities the new owner does not have fall away, and every "alone" becomes "ask first" until the new owner sets it again.
- **Later:** the OAuth client credentials extension of MCP, when programs support it, and tokens bound to their program, when that works with post-quantum keys.

**Agents that start other agents.** An agent cannot create an agent or pass on its token with less power. A program with helpers uses its one sign-in for all, or the owner makes an agent for each. There is no settled standard for this yet.

**A client's agent** has the two client scopes: see my schedule, and book for me. It can also act for the client's children, within what the guardian may do. It pays with a pass. Anything that costs money goes to the client for a tap.

### Text that tries to give orders

A client can write "refund me $500" in a message, and a program may believe it. No permission system can stop a program from being fooled. The limits, the approvals and the records cap what follows. Text from outside keeps its marked field, as today.

## Websites

This part exists since step 0, with two additions.

- A person on a studio's website is a client there, whatever their role. Staff work only happens in Openmind itself.
- Our own form gives the page a session of 1 hour. A website with its own server can use OpenID Connect instead.
- A website learns who the person is, and their email and name if they agree. It never learns roles, health or money.
- **New: identifiers that last,** as described under Identity.
- **New, later: sign-out that travels.** When someone signs out or is blocked, we tell the websites with a signed message (OpenID Connect back-channel logout). Until then a website with its own session keeps it until its own end, and the settings say so.

- **The planned assistant on a studio's website** is not an agent of anyone. It works inside the visitor's own website session, with a client's two scopes, and only after the visitor has signed in. It ends with that session.
- **The payment box and calls out to a studio's server** keep their own narrow tickets, as built. They open one payment, or carry only numbers of records.

## Openmind's own work and support

- **Own work** is a caller with a short list of what each job may do. A job that charges renewals cannot read health notes.
- **An act that waits,** such as a mailing for tomorrow, remembers who ordered it. If that person has left or the agent was ended, it is held and shown to a manager. Memberships and confirmations go on.
- **Support** gets in only when an owner allows it, with a reason and an end: 24 hours to start with, 7 days at most. "Look" shows settings, jobs and errors. "Look and fix" can also restart jobs and repair. Neither can read notes, health, messages or card data, move money, or sign in as someone. Each step is recorded where the owner sees it.

## Records and explanations

| Record | Holds | Kept |
| --- | --- | --- |
| Changes (`events`, as today) | What, when, by whom, through which agent or device | As today |
| Access record (new) | Refusals, strong steps, changes of rights, sign-ins of agents and tablets, with the rule that decided | 13 months |
| Reads by agents (new) | Which agent read which clients, counted by the hour | 90 days |
| Uses of limits (new) | Amounts and people | 13 months |

**How they are written.** A refused act is undone, so its refusal is written right after, in a small transaction of its own. The same refusal by the same caller within an hour is one row with a count, and a caller makes at most 100 such rows an hour. After that only the total goes up. Refusals of visitors who are not signed in are not written, only counted at the edge, or anyone could fill the database. A read by an agent becomes a transaction with one write: it adds to the count for that hour. Reads by people stay without writes.

They hold numbers of records, never names, amounts of text or contact details. After someone is erased, only a number without a person remains.

Three questions get an answer in the app:

- **What can this person or agent do?** In plain words, by studio, with the role or limit it comes from.
- **Who can do this?** For example, everyone who can refund at the Main Street studio.
- **Why was this refused?** The rule, and what would change it. Administrators can ask this about anyone, others about themselves and their agents.

The answers are worked out by asking the same rules, not by a second set. For "who can do this", the server asks the rules for each staff member at that studio. For "what is missing", it asks again with each role, scope or limit added, and names the first that changes the answer.

## When access ends

| What happens | What ends | When |
| --- | --- | --- |
| Someone signs out elsewhere | Their other sessions, also on websites and tablets. Their agents are listed with the question to end them too | Next request |
| Someone sets a new password | The same, and their agents' sign-ins through a browser. Keys are listed with the question to keep or end each | Next request |
| A role is taken away | That power, also for their agents and on the tablet | Next request |
| Staff leave | All roles, and with them what they saw of their classes. They stay a client. Agents without power are listed for an administrator | Next request |
| Someone is blocked or archived | All sessions, agents and tablets | Next request |
| An agent is ended | All its sign-ins, open proposals and held sendings | Next request |
| One sign-in or key is ended | Only that one | Next request |
| A program is not trusted any more | All sign-ins through it, for all agents | Next request |
| A tablet is lost | That tablet | Next request |
| A substitute gives a class back | Leading it, and seeing its clients | Next request |

**What cannot be ended at once:** a signed link to a video or file (up to its few minutes), a website's own session, a payment already at the bank, and an email already sent. Live updates to an open screen are checked again whenever access changes.

**After restoring a backup,** old rights could come back. So everyone is signed out. Blocks, people who left, ended agents and ended tablets are carried over from the present, and all agents start paused until an administrator has looked at them.

**Other events in the life of a studio**

| What happens | What the design does |
| --- | --- |
| The app moves to another address | Passkeys belong to one address and stop working there. The old address stays for 60 days as a bridge: people sign in there once and add a passkey for the new one. Owners see who has not done so. An authenticator app is not affected |
| A studio is closed | Roles, allowances, tablets and agents' abilities for it end. Those for the company or other studios stay |
| A custom role is changed | Adding a permission gives it to everyone with that role. So it needs a strong sign-in and the right to give it at each studio where the role is held. The screen lists the people |
| A role for a short time | A role can have an end date. A substitute from another studio gets the role there until the day after the class |

## Data, interfaces and screens

**New or changed tables**

| Table | Holds |
| --- | --- |
| `agents` | Owner, name, purpose, state, version |
| `agent_abilities` | Agent, scope, studios, amount for each act, amount, people and acts for 24 hours, alone or ask first, who set it and when |
| `limit_uses` | What was used, for limits of agents and of people |
| `agent_policy` | One row: the company's policy |
| `api_grants.agent_id` | Which agent signs in |
| `role_grants.allowances`, `role_grants.ends_at` | Refund, credit and pass: each act, 24 hours. An optional end date |
| `invitations` | Address, role, inviter, end. The code as a hash |
| `desk_computers`, `desk_pins`, `desk_turns` | Desk computers, PINs, who is at one. **Built** |
| `openid_subjects` | Lasting identifiers for each website |
| `support_access` | Who was let in, why, how far and until when. Designed before, not built |
| `access_record`, `agent_reads` | Records |
| Company settings | Clients shared or separate, age of an adult |

**Interfaces.** Every new action is in the one list, so the app, the command line tool, the API and MCP get it together: agents (list, make, change, pause, end, hand over, what it did), limits, invitations, tablets, explanations. Refusals get fixed codes with what is missing. An agent whose sign-in lacks a scope gets the standard answer of OAuth, "insufficient scope", so that its program can ask the person for more.

**Screens**

- *People and roles:* roles with limits, invitations, "what can this person do".
- *Settings, Agents:* everyone's agents, the policy, the switch for all.
- *My account, My agents:* mine, their limits, what they did, their sign-ins.
- *Settings, Tablets:* register and end.
- *Desk:* the lock screen with names and PIN.
- *Approvals:* one list for agents and for people, also as a notice on the phone.
- *Settings, Access record:* with filters by person, agent and refusal.

## Order of work

Each step can be merged alone. Nobody's access changes before step 3, where the lists begin to use the caller's reach. Each change is listed there. Single acts are decided by today's check until step 4.

| Step | What | State |
|---|---|---|
| 0 | Website sign-in with OpenID Connect, and accounts of staff | In its own pull request |
| 1 | `policy` with the engine, behind `Decider`. Only tests use it, beside today's check | **Built** |
| 2 | Each action says what it is about, area by area. First a list of every check that depends on data. Each becomes a rule too, is compared with a real subject, and stays in place | **Built** for 153 actions |
| 3 | Relationships, each defined once. Lists use the caller's reach | |
| 4 | The engine decides. Today's check goes, and each further check that step 2 compared | |
| 5 | Two factors for staff, invitations, who may help whom | Two factors: **built**. The rest is open |
| 6 | Limits: uses, allowances, asking another person, Studio owner and `team.hire` | |
| 7 | Agents with names, owners and their own sign-ins. Serious acts still go to a person | |
| 8 | Agents alone within limits, and the company's policy for them | |
| 9 | The desk tablet | **Built**, without the confirmation on a phone |
| 10 | The access record, and explanations | |
| 11 | Clients in a franchise, children who grow up, identifiers that last, sign-out that travels, support | |

Changed on 2026-12-30: the [finish line of v0.1](../plan.md#the-finish-line-for-v01) puts most steps after the first studio. Before that, the plan was: before the first studio, all but step 8, and of step 11 children, support and lasting identifiers. Before the first franchise: the rest of step 11.

The two never decide side by side in a running server. If the switch in step 4 goes wrong, the way back is the release before it.
