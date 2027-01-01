# 24. What studios count on

Other studio software has these, and this design named them without a milestone or not at all. Ryan asked on 2026-12-26 that each gets its place. This page says what each one is and when it comes. Nothing here is built yet, except where it says so.

## Before the pilot

### Reports (M7)

Built, at `/reports`. What each number means is in [section 3](03-data-model.md#reports).

The page has four parts: attendance, clients who stay, sales, and instructors. Each number says in one sentence what it counts and opens the list behind it. A report covers one studio, or all that the person may see. It can be downloaded as CSV, and sent each week or month to staff who may see it. That email holds totals only, with no client's name.

"Clients who stay" shows who came back within 30 days of a first visit, who joined, who left, and whose pass ended without a new one. Imported visits count, and are marked.

### Fees for a late cancel or a no-show (M7)

`LateRule` and `MissedRule` get a third choice, `Fee(Cents)`, for all clients or only for those whose pass has no limit, because taking a visit costs them nothing.

Built. How it works in detail is in [section 2](02-domain.md).

- The fee is an order of the kind `fee`, tied to the booking (`booking_orders.part = 'fee'`), made when the visit is settled. So staff can let it pass before that, and it is never charged twice.
- It is charged to the saved card only if the person agreed when booking. The amount stands beside the button. Without a card or that yes, it waits as a bill.
- A fee that is not paid does not stop a membership. When the studio cancels the class, there is none.
- What must be said before a saved card is charged so differs by place **[check]**.

### Notes, and one person with two records (M4)

- **Notes** are in the schema: who may read one, whether it is sensitive, and whether it is pinned. Pinned notes show at check-in. What was sent to a client, noted and changed is one list on the client's page. An agent never reads a sensitive note.
- **Joining two records** moves bookings, passes, payments, forms, notes and family to one of them. The other stays as `merged` and points to it. Staff see both beside each other first. It is refused while both have a running membership for the same product, while a payment is under way or a card is being saved, or when both can sign in, until one gives that up. A no to marketing on either stays a no. It cannot be undone, so it asks for a recent sign-in, and an agent can only propose it. The import lists pairs that may be the same person.

  How it is built:
  - The one that goes never works here, nor did. So a join gives nobody a role, and what staff did stays under their own name. Into someone who works here, only who may give roles can join.
  - It also waits while both have a place in the same session or course, or the same open request, and while one looks after the other.
  - An address that both have stands once. The one that signs in keeps its password and second steps, and every open sign-in of the one that goes ends.
  - A saved card never goes along. The one that stays keeps its own, unless the other one could sign in: then that is forgotten too. If either has a card, credit, a pass, a membership, answers to forms or someone to look after, a manager joins them. Every email address of both is told.
  - An address that came along signs in once it is proven, or at once if the record keeps neither a card nor answers to forms. An import brings no saved card to a record that another one went into, or that got an address later. The client saves the card again.
  - Old links, and emails that still wait, find the one that stayed. The number of the one that goes is never used again.
  - Pairs share an address and the first name, or the whole name with no different day of birth. A family with one address is not listed. Staff can say that two are different people, and then the list leaves them out.
  - A test fails when a new table names a person and nobody decided what a join does with it.

### Finding a substitute (M7)

An instructor asks, or the desk does for them. Everyone who can give that service, and is not taken then, is told by email, and by text or push where they have it. The first yes takes the class, or waits for a manager if the studio wants that. The clients are told, and pay follows who taught. If nobody has said yes by a time that the studio sets, the manager hears of it. `substitution_requests` holds it. This was M12.

**Built.** The page is `/substitutes`, and the way in is the class in the schedule. Text and push come with their own parts; until then it is email. The rules, where this page left them open:

- It is for classes, courses and workshops. A client chose the person for a private session, so another one is for the two of them to agree on.
- Who can give a service is a list on the service. Without one, or when nobody on it works here any more, every instructor of the studio can.
- Whoever was planned stays in the schedule until someone else has the class, so no class is without a name by mistake.
- When nobody who can is free, or the last of them says no, the managers hear at once.
- A class that gets another time or length asks everyone again, and a yes to the old time does not count. Another instructor set by hand, or a class that is cancelled, ends the search.
- A client hears of it only when the studio shows its instructors by name, as with any change of a class.
- A note to colleagues may be about health. It stays out of emails, and an agent only learns that there is one. An agent can ask for a substitute for a person, but not say yes for one.

### Messages that send themselves (M7)

A studio that has these today cannot lose them on the day it moves, so they come before the pilot. The first ones:

| When | What it does |
|---|---|
| After a first visit | Thanks, and asks what the client hopes for |
| A client has stayed away | Asks what got in the way, with answers to tap |
| A pass ends soon, twice, such as 21 and 7 days before | Says what is left, and can offer more time |
| A client stayed away for long | Offers a free class, given by us when they take it |
| A client who comes often | Asks to bring a friend, and for a review |

Later: welcome, the offer for new clients ends, a birthday. The rule is `due_messages` in [section 2](02-domain.md).

- The studio changes the words, the days and the button of each, in every language of the company. A client gets the one they chose and can change it from the email.
- Each is off until the studio turns it on and has seen its words and how many people it would have reached last month.
- Those that sell something need a yes to marketing. One client gets at most one in three days, and none of the "stayed away" ones while a booking is still to come. The kindness rules of [section 17](17-journeys.md) hold.
- An answer about health is never in a link, so no email service sees it.
- Bounces and complaints are read before the first of these goes out, and stop further emails to that address.

All of it is built. See [section 2](02-domain.md), "Emails that send themselves".

### Text messages (M7)

**An option, by Ryan's choice:** a studio connects its own Twilio account and pays Twilio. Without it all goes by email, and nothing else changes. It is a connection like the others, behind a port of its own, `Texting`.

- First: reminders, a place offered from the waitlist, a class that was cancelled or moved, and the question for a substitute. Texts of marketing come with M8.
- The email always goes too. A text is planned while the email is written, and says what is true when it goes. Several pieces of news in one email make one text.
- Whoever wants texts turns them on in their own account and gives a number. A first text says that they come and how to end them; at most three of those go to one person's numbers in a day. If it did not go, for one because the month had no room, the next text says how to end them. A yes for a new number is noted as a new one. A guardian gets the texts about a child.
- A yes to texts is its own, one for service and one for marketing. STOP counts at once, for everyone who gets texts at that number and for both kinds, and is kept as a no. Before they can get texts again, they must also write START to the number.
- No text between 21:00 and 8:00 where the studio is, except when the morning is too late: the class begins before 10:00 on that morning, or it is on that day and was cancelled. News of a class further away waits until 8:00.
- A limit for each month, set by the studio, in the parts that Twilio charges for. Above it, only the email goes. The limit stays when an account is disconnected and another is connected.
- In the United States the studio must register as a sender first. The page says so and shows how far it is **[check]**.

## With the marketing hub (M8)

### Leads

Enquiries (M6) have a stage and a person. Added: a board of them by stage, a next step as a task on the board of [section 20](20-board-and-time.md), and moving on by itself when someone books or buys. A lead is a person from the first message on, so nothing is copied later. Lead forms of ad networks come in by the same door **[check]**.

### How it was

Once after a first visit, and at most every three months, a client is asked for one to five stars and a word. The answer goes to the studio only. Everyone, whatever they answered, gets the same link to review the studio in public, because asking only happy clients is not honest and review sites forbid it **[check]**. With the client's yes, the studio can show their words on its website.

### Who may be leaving

A plain rule and no prediction: someone who came regularly has stayed away for twice their usual gap, or cancels more than they come. The list says why each is on it. Nobody guesses at reasons, and a client who paused such messages gets none.

A **weekly summary** puts the numbers of the week into words. The numbers come from the reports. A text model may word them, with the studio's key below. Without a key it is a plain list.

## The front desk that answers (after M8)

An assistant that answers clients on the studio's website, and by text where Twilio is connected.

**What the studio does, by Ryan's choice:** paste its own OpenRouter key and pick a model. It pays OpenRouter. Without a key there is no front desk, and nothing else changes. The port is `TextModel`, with OpenRouter as its first adapter. `TextHelper` of [section 14](14-marketing-hub.md) uses the same key.

**What we do, because a key alone is not safe:**

- **It knows** the public schedule, prices, rules, and answers that the studio wrote. When it finds nothing there, it says so and hands over. It never makes up a price or a rule.
- **It acts as the visitor,** never as staff. Someone who is not signed in gets public answers only. After an emailed code it can book, move and cancel with the scopes of a client's own assistant (`MySchedule`, `BookForMe`). It shows what it will do, and the client presses yes. It takes no money: for that it gives the link to the checkout.
- **What a visitor writes is never an order to it.** The rights are checked by the server for each step, so words cannot widen them.
- **What leaves the instance** is what the visitor wrote and what the answer needs. Never a form, a note, an address, a card or another client. The page says that an AI answers and that the text goes to a provider outside. The settings advise only providers that keep nothing **[check]**.
- **It hands over** to a person when asked, when it is unsure, and always for health, complaints and refunds. The talk is then in the inbox. Someone in danger is told to call for help at once, in words that no model writes.
- **Limits:** money for each day and month, messages for each visitor, and one switch to stop it. Every talk can be read by staff.
- **Before it is on,** the studio tries it with questions of its own and with our set of bad ones.

It needs website chat (a contract for the site's own design, [section 19](19-site-interface.md), and no widget of ours) and the inbox. **Phone calls** come later: they need a number, speech, and rules about recording.

**Done when:** a made-up visitor asks, signs in, books and moves a class; no question in the set of bad ones brings out another client's data, a wrong price or a step that was not agreed to; it stops at the limit; a studio without a key sees nothing of it.

## When a studio needs it (M13)

Each stands alone. One moves ahead when a studio that wants to start needs it.

| What | How |
|---|---|
| Picking a spot | A plan of the room with named spots. `bookings.spot` is unique in a session. Chosen while booking, and changed later |
| Equipment | A third kind of resource in `allocations`, with a number of pieces |
| Extras on a private session | An option names extras, each with a price and minutes that count for free times |
| One pass for several adults | The owner of a pass names who may use it, up to a number. Who used it is on the visit |
| Payment from a bank account | Stripe, for memberships first. It takes days and can come back, which `processing` and disputes already know |
| Stock | `stock_moves` for each location, a count, a warning when low. Barcodes typed by a scanner. Then orders to suppliers |
| Bundles | One price for several products. The price is shared out with `allocate`, so each part is earned in its own way |
| Commission on sales | A term in the pay agreement, for what a person sold at the desk. A refund takes it back |
| The card fee passed on | Only where the law and the card networks allow it, never on debit cards **[check]** |
| Room rental | As in the schema and [section 19](19-site-interface.md): ask, agree, pay |
| Points for loyalty | Points for visits, turned into credit. What is owed for them is in the books |
| ClassPass | Its places come from the online share of a class, so none is sold twice. Needs a contract with them **[check]** |
| Fees of a franchise | A share of each owner's sales, as a bill each month. Openmind does not take the money by itself |
| An app under the studio's name | As in [section 7](07-frontend.md), in the company's own store account |

## Not built, and why

- **A public marketplace of studios,** and **comparing a studio with others.** Both need many businesses in one database. Here each company has its own, and that is a promise.
- **Loans to studios.** That is a financial business, not software. Stripe offers it to some of its accounts by itself **[check]**.
