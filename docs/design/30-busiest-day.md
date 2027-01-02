# 30. A large studio's busiest day

Booking for the next week opens at noon, and hundreds of people want the same few evening classes. At the desk, people are checked in and passes are sold. Someone reads a long report, and a backup is made. This section says what happens then. It was measured for [#211](https://github.com/lame/openmind/issues/211) on 2026-12-31 and 2027-01-01.

> **Status:** measured on one computer with 4 cores, with the release build in Cloudflare's own runtime. A new, nearly empty studio was also tried [at Cloudflare](#at-cloudflare) on 2027-01-01. What is open is [below](#what-these-numbers-do-not-show).

## In short

1. **No class was ever oversold,** in any of the rushes. Also not with double presses, two open tabs, cancellations and a waitlist, and with 1,000 people at the same moment.
2. **Nobody paid twice,** among 240 who bought a pass online and 240 at the desk in each run, though each step of paying was sent twice at once. Our own list and that of the made-up provider of cards agree.
3. **Up to 1,000 people who come within a minute are served quickly:** 95 of 100 bookings take less than a fifth of a second. At 1,200 it is at the edge, and from 1,500 on people wait seconds. Nothing is lost then.
4. **How much is stored makes hardly any difference to a booking.** With 4.5 times the bookings it was as fast.
5. **Long reports and backups are what hurts.** Nobody got an answer meanwhile: for 4 to 11 seconds in a large studio, and up to 13 in a company of 20 studios. Since then reports are read in short parts, and nobody waits for them any more ([section 32](32-slow-work.md#what-it-is-now)).
6. **Backups ended far too early,** after about 110,000 bookings, which is nine months for a large studio. That is mended ([#108](https://github.com/lame/openmind/issues/108)): see [below](#backups-since-they-are-made-in-steps).

**So is SQLite fast enough in the long run?** For booking, yes, and a PostgreSQL elsewhere would be slower ([section 29](29-data-store.md)). Long reports and backups were not good enough for a large studio. Both were mended without another database. What cannot be mended that way is the room: a company of 20 studios fills its 10 GB in less than three years.

## The limit that we accept

**1,000 people within a minute, half of them in the first 12 seconds, for one company.** In the test, that is about four people for each of 240 places. A company that expects more needs something in front, such as a waiting room, or classes that open at different hours.

Long reports and backups did not keep to that limit, and were mended after this measurement: [section 32](32-slow-work.md#what-it-is-now) has the new times of reports, and [below](#backups-since-they-are-made-in-steps) are those of backups.

## Who is made up

No real studio stands behind these numbers. They are a guess with a reason, in `tests/load/rush/size.ts`.

| | A large studio | A company of 20 studios |
|---|---|---|
| Classes a day | 40, as with four rooms | 9 in each studio |
| Years open | 2 | 2 |
| Bookings | 295,000 | 1,327,000, as in section 29 |
| People on file | 30,000 | 100,000 |
| The database | 1.6 GB | 7.3 GB |

Openmind itself adds a client, sells them a pass, books a class and checks them in. What that leaves in the database is the pattern for all others: the visit, the books, the history, the emails, and the answers that are kept in case a request comes again. Together that is about 5.4 kB for a booking, so the 10 GB of an object are enough for about 1.8 million: less than three years for the 20 studios, and twelve for the large one.

Each rush is for 12 classes of 20 places. Everyone looks at the week, opens a class and books. Half of those who find it full wait in line. One in 20 presses twice, one in 30 has two tabs open, and one in 20 of those who got a place cancels. Meanwhile, each second someone is checked in, and every two seconds one pass is sold at the desk and one online. Those who all press at the same moment do it alone.

Since 2027-01-01, after these measurements, more goes on. One in 20 of those who got a place changes to another class. Every two seconds somebody leaves a class of the same day, too late to get the visit back. The desk is paid in five ways in turn: cash, with a discount code, partly with a gift card, for nothing with a code, and only after the class was booked and the client came. Every second buyer online has a code. Afterwards the visits of each, what each card paid, and the cash, the cards, the credit and the gift cards in the books have to be what they should be, to the cent.

With that, a large studio on one computer, each line one run. Nothing was wrong in any, and no request broke:

| Everyone comes within a minute | Half of the bookings | 95 of 100 | The last |
|---|---|---|---|
| 200 | 14 ms | 44 ms | 86 ms |
| 600 | 9 ms | 49 ms | 76 ms |
| 1,000 | 99 ms | 641 ms | 711 ms |
| 1,000, another run | 509 ms | 2,151 ms | 2,365 ms |
| 1,000, without what was added | 55 ms | 388 ms | 460 ms |

So **600 is quick with room to spare, and 1,000 is now the edge itself,** where a little more work makes a line. What asks the limits on requests first is slowest there, as before: starting to pay online took up to 18 seconds, and turning a gift card into credit up to 14. At Cloudflare gift cards were [as quick as the rest](#at-cloudflare). Whether paying online is, too, is open ([#259](https://github.com/lame/openmind/issues/259)).

## How long a booking takes

Milliseconds. "Standstill" is the longest time in which nobody at all got an answer.

| A large studio | People | Half | 95 of 100 | The last | Standstill |
|---|---|---|---|---|---|
| All press at the same moment, for one class | 50 | 232 | 248 | 249 | 214 |
| | 200 | 927 | 947 | 948 | 424 |
| | 1,000 | 2,757 | 2,802 | 2,806 | 2,143 |
| Booking opens, all come within a minute | 200 | 7 | 14 | 42 | 113 |
| | 600 | 7 | 21 | 61 | 125 |
| | **1,000** | **8** | **179** | **888** | **679** |
| | 1,200 | 25 | 249 | 314 | 108 |
| | 1,200, another run | 59 | 436 | 550 | 83 |
| | 1,500 | 515 | 2,274 | 2,423 | 103 |
| | 2,400 | 5,170 | 7,143 | 7,194 | 166 |
| The same with three long reports | 600 | 11 | 1,035 | 1,472 | 4,322 |
| The same with a backup, which failed | 600 | 14 | 1,165 | 2,021 | 9,556 |
| The same with both | 600 | 13 | 951 | 1,553 | 4,684 |

| 20 studios | People | Half | 95 of 100 | The last | Standstill |
|---|---|---|---|---|---|
| All press at the same moment, for one class | 50 | 328 | 348 | 349 | 1,261 |
| | 200 | 782 | 810 | 811 | 331 |
| | 1,000 | 3,255 | 3,303 | 3,311 | 2,382 |
| Booking opens, all come within a minute | 200 | 7 | 16 | 44 | 128 |
| | 600 | 7 | 23 | 53 | 77 |
| | 1,200 | 14 | 188 | 303 | 82 |
| | 1,500 | 123 | 1,172 | 1,327 | 78 |
| | 2,400 | 2,818 | 5,675 | 5,831 | 116 |
| The same with three long reports | 600 | 20 | 1,332 | 4,729 | 13,290 |
| The same with a backup, which failed | 600 | 10 | 1,139 | 7,277 | 7,092 |
| The same with both | 600 | 79 | 1,321 | 5,779 | 10,422 |

Each line is one run, unless it says otherwise. Near the edge, the same rush takes up to twice as long in one run as in another. The [target](07-frontend.md#speed-targets) for a booking is 250 ms for 95 of 100.

**With a PostgreSQL** at 1 ms distance, the last of 50 people at the same moment waits 2.3 seconds, and 6.4 at 3 ms. That was a smaller trial with only the bookings (section 29). Here it is about 0.3 seconds.

## Where the time goes

**Everything of a company is done by one object, one after the other.** While it does one thing, all others wait. Each person asks for five or six things. When people keep coming, it answers about 400 requests in its best second. Once more come than that, a line forms.

**Under full load, SQLite takes about 40% of the time,** by a profile of the processor with 2,400 people at the large studio. The rest is our own code around it: reading a request, asking who it is, the rules, and writing the answer. So a faster database would help little. Fewer statements for each request, and less to read for the week's schedule, would help more.

**When all press at the same moment, all wait for the last.** An answer goes out only once its booking is safely stored, and the object stores what it did in one go at the end. That is why 50 people all wait 0.3 seconds though each booking takes about 5 ms.

**Long reports about a year,** each with the wait for its turn:

| | A large studio | 20 studios, first time | Again |
|---|---|---|---|
| Attendance | 0.8 s | 1.5 s | 1.3 s |
| Clients who stay | 5.3 s | 14.3 s | 11.4 s |
| Sales | 1.4 s | 4.6 s | 4.2 s |

The report about clients who stay looks at every pass ever sold, also for a short time. In an earlier run it took 22 seconds.

**A backup** was refused above 64 MiB packed, which is 67.1 MB. Everyone waits until that much is packed, and then there is no backup:

| A large studio, open for | Bookings | The database | Packed | Standstill |
|---|---|---|---|---|
| 6 months | 75,000 | 420 MB | 46.2 MB | 3.8 s |
| 8 months | 99,000 | 521 MB | 58.6 MB | 4.8 s |
| 9 months | 111,000 | 581 MB | 65.6 MB, just below the limit | 11.0 s |
| 10 months | 123,000 | 638 MB | **none is made** | 4.7 s |
| 1 year | 149,000 | 765 MB | **none is made** | 5.4 s |
| 2 years | 295,000 | 1,491 MB | **none is made** | 4.0 to 9.6 s |

These are rushes of 100 people, and the last line also has the one of 600. How long everyone waits differs from run to run by more than the size explains.

One that fails is tried again after 1, 2, 4, 8 and 16 minutes, then once a day, and everyone waits each time. The settings page says that it failed. Cloudflare's own recovery of 30 days still works then.

### Backups, since they are made in steps

Measured on 2027-01-01 with the same test, on the same kind of machine. A large studio with two years and 295,000 bookings, 1.5 GB, while 600 people book within a minute:

| | Before | Now |
|---|---|---|
| The backup | none was made | made and read back after 95 seconds, 179 MB packed |
| A booking, half and 95 of 100 | 14 and 1,165 ms | 14 and 55 ms |
| Nobody gets an answer for | 9.6 s | 0.2 s |

How it is made is in [section 31](31-ledger.md#how-it-is-sent). How large a database can be restored is in [section 9](09-hosting.md#restore).

## At Cloudflare

Measured on 2027-01-01 in a real account, with release 0.1.1 and `--near enam`. Each run had a new try-out studio, with no past and no long
reports or backup beside it. All the made-up people asked from one computer at home, so the way over the network is in these times.
Milliseconds, for everyone who comes within a minute:

| People | Half of the bookings | 95 of 100 | The last | Slowest request of any kind | Most answers in a second | Places taken | On the waitlist | Requests |
|---|---|---|---|---|---|---|---|---|
| 200 | 43 | 110 | 223 | 334 | 47 | 142 | 21 | 2,965 |
| 600 | 44 | 111 | 268 | 480 | 90 | 237 | 111 | 5,967 |
| 1,000 | 40 | 124 | 234 | 325 | 138 | 240 | 185 | 9,001 |

- **No class was oversold, and no request broke.** In each run the desk also took cash 30 times, each payment sent twice at once, and nobody paid twice.
- **With 1,000 people a booking is as quick as with 200.** Where that ends was not looked for.
- **It is less than the rush above.** In these runs nobody could sign in as a made-up client, so the desk booked for everyone with one sign-in. Nobody paid
  online, opened a class, looked at their own bookings or was checked in. The last run below has a few who do.
- A request took 2 to 3 ms of computing by Cloudflare's count, which did not show all requests. How many rows were written is not known.
- **Where the database is matters more than the crowd.** Before `--near`, it was made on another continent, and half of the simplest requests took
  more than 853 ms. Then it was 80. In the same region Cloudflare chose one city for two of these runs and another for a different installation.

**With changes, late cancels and five ways to pay** at the desk beside it, on the same day with release 0.1.3, all three rushes in one studio and nothing wrong or broken:

| People | Half of the bookings | 95 of 100 | The last | Gift card at the desk, the last | Most answers in a second | Places taken | On the waitlist |
|---|---|---|---|---|---|---|---|
| 200 | 47 | 129 | 269 | 251 | 50 | 148 | 27 |
| 600 | 46 | 167 | 337 | 198 | 101 | 236 | 109 |
| 1,000 | 42 | 120 | 375 | 261 | 153 | 240 | 184 |

That was 18,810 requests. The database computed for 63 seconds of about 16 minutes. So the line that forms at 1,000 people [on one computer](#who-is-made-up) was not seen there, and gift cards, which ask the limits on requests first, were as quick as the rest.

**With clients who sign in and pay online** ([#259](https://github.com/lame/openmind/issues/259)), on the same day with the same release. In each rush 20 people signed in
with a code and booked for themselves, and 10 bought online, each with a second press. The cards were made up. 19,588 requests, and nothing wrong or broken:

| People | Starting to pay, half | The last | Card taken and paid, half | The last | Half of the bookings | 95 of 100 | The last |
|---|---|---|---|---|---|---|---|
| 200 | 131 | 273 | 126 | 221 | 85 | 164 | 206 |
| 600 | 123 | 193 | 141 | 187 | 84 | 154 | 259 |
| 1,000 | 152 | 195 | 138 | 181 | 81 | 155 | 226 |

- **Starting to pay is not slow there,** also while 1,000 people book. The seconds on one computer come from the line in which everything stands there.
- All was about 40 ms slower than in the runs before, also the simplest request, because Cloudflare made this database in a city further away. `--near enam` has led to three different cities.
- **Not shown:** many who pay at the same moment. All came from one network, which may ask 30 times a minute for what has a limit. And what a real card provider adds.

## What these numbers do not show

They show the order of things, and what is right or wrong: that nothing is oversold does not depend on the machine. But **none of the times may be promised** yet. At Cloudflare only [a new studio, mostly with bookings through the desk](#at-cloudflare), was tried ([#131](https://github.com/lame/openmind/issues/131)).

| Here | There |
|---|---|
| No way over the network | It comes on top of every request, and a place booked is also stored on other machines before the answer |
| One thread for the Worker, its object, the made-up cards and the limits on requests | The Worker and the limits run beside the object, so the object has less to do. Its processor is another |
| Starting to pay online is slow in a rush: up to 7 seconds with 1,200 people, 18 with 1,500 and 48 with 2,400 | Only here. It is the one step that asks the limits on requests first, and here they stand in the same line. At Cloudflare the last took 0.2 seconds with 1,000 people, of whom 10 paid |
| Requests wait as long as it takes | Cloudflare refuses some once too many wait, or for too long (["overloaded"](https://developers.cloudflare.com/durable-objects/observability/troubleshooting/)). Where that begins is not published. Above our limit, people may be told to try again |
| A report takes as long as it takes | One request has [30 seconds of processor time](https://developers.cloudflare.com/durable-objects/platform/limits/), unless we ask for more. The 14 to 22 seconds of the longest are near |
| Memory is not limited | 128 MB, which a backup near 64 MB packed may pass |
| The database is on this disk | A large one may first have to be read from further away |

Cloudflare names 1,000 requests a second as a soft limit for one object. We reach ours before.

## To run it again

```bash
cd crates/api && worker-build --release && cd ../..
npm run load:rush                                    # a large studio, about 12 minutes
npm run load:rush -- --company                       # 20 studios, about 20, and 15 GB of disk
npm run load:rush -- --only backup --days 365        # one rush, and a studio that is open for a year
SETUP_CODE=… npm run load:rush -- --at https://…     # an empty try-out studio that runs elsewhere
```

Somebody pays for what runs elsewhere. So with `--at` the test ends at once, with the code 2, after 60,000 requests or 30 minutes, whichever comes first. `--requests` and `--minutes` change that. It says first about how often it will ask, and does not begin if that is more. All the rushes together are more, so choose some with `--people` and `--only`. Each run needs a new, empty studio. A try-out studio keeps its emails and sends none.

It ends with a fault when a class is oversold, when someone is told something that is not so, pays twice or loses a visit, or when a request breaks. That a backup was not made is said, and is no fault of the rush. It says which rushes were slow, and does not fail for it, because that depends on the machine.

**When:** by hand, before a release that changes booking, the database, reports or backups, and at Cloudflare with a studio that has a past, which was not done yet. **Not in CI:** it would hold a machine for 12 minutes, and its times there would say little. That nothing is oversold is also tested in small on every commit, in `tests/worker/booking.test.ts`.

**Elsewhere** it refuses everything but a try-out studio, so it can never load a real one. It fills the studio through the API, so the studio has no past, and the desk books for nearly everyone. In each rush that lasts a minute, 20 clients who book and 10 who buy sign in with a code from the emails that the studio keeps, and do it themselves. More would have to wait, because all ask from one network, and one network may try to sign in, to pay or to use a gift card only 30 times a minute. To try one with a past, restore a backup of a made-up one first. That part was not tried. After the filling, the test speaks only HTTP. So it will run unchanged against an installation with a PostgreSQL ([#193](https://github.com/lame/openmind/issues/193)).
