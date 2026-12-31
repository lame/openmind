# 26. Videos, webinars and online meetings

A studio puts its own videos online and says who may watch each of them. It holds webinars and online meetings in a live room on its own pages. What was learned from both in an earlier project is taken over here.

**Built:** adding videos, deciding who sees them, watching; planning webinars and meetings, signing up, the emails, the live room, a pass as a thank-you, the numbers afterwards. **Not built yet:** see the end.

## What it needs

An account at Cloudflare with Stream (videos) and Realtime (live rooms), and three values under **Settings, Variables and secrets** ([section 22](22-variables.md)):

| Name | What for |
|---|---|
| `CLOUDFLARE_ACCOUNT_ID` | Both |
| `STREAM_TOKEN` | Videos. A key that may edit Stream and nothing else |
| `REALTIME_TOKEN` | Live rooms. A key that may edit Realtime and nothing else |

Without them the pages say what is missing, and nothing else changes. `GET /api/v1/instance` lists `videos` and `webinars` under `features` when they are set up. A webinar can also take place in a room at another address, such as Zoom, and then needs no `REALTIME_TOKEN`. A try-out studio reaches neither service, whatever its values are.

## Videos

**Adding one.** The browser sends the file straight to Stream with tus, in parts of 20 MiB.

1. `POST /videos/start` asks Stream for a place for one file, and only then writes the row. The answer holds the address that takes this file, once, to whoever asked. It is never stored here.
2. The page sends the parts and shows how far it is. A lost connection is tried again by itself. After the page was closed, choosing the same file goes on where it stopped, within 5 hours.
3. `FollowVideo` asks Stream how it is doing, more seldom each time, until it is ready, has failed, or a day is over. While the page is open, `POST /videos/check` asks at once.

A file can have 30 GB, the most that Stream takes. Room is set aside at Stream for the length of the film and a little more, or for what is left if the browser can't tell the length.

**Who sees it.** `VideoAccess` in `core::video`: everyone, or whoever has one of the chosen passes or memberships now, and people chosen by name. With nobody chosen, nobody sees it.

- A pass counts while it has a visit left and is not over; a membership while it is paid.
- Someone signed in without the right pass sees the title, and what would open it. Whoever is not signed in sees only what is for everyone.
- A video that is only for people by name says to nobody else that it exists, because its title can hold what is private.
- What a new video begins with is a setting of its own (`video_usual`).

**Watching.** Every video plays only with a signed pass from Stream, also one for everyone. The Worker asks for it when someone presses play, after it has checked who they are. It lasts as long as the video and one hour more. Someone who passes it on shares the video for that time; there is no protection against copying a film.

**Videos that are in the account already** come in with one button (`BringInVideos`). It locks each of them first, so an address that someone has from before stops working. Several companies can be in one account: each video names its company as its creator, and only videos of this company, or of none, are taken in.

**Taking one away** hides it at once. The file goes at Stream by an effect.

## Webinars and meetings

| | Webinar | Meeting |
|---|---|---|
| Who comes | Each guest signs up at `/webinars`, up to 500, and gets a link of their own | Whoever has the one link, and says their name. At most 100 entries in an hour |
| Names | Letters only, and not that of the studio, because the name stands in an email that anyone can have sent | Not that of the studio |
| Emails to guests | Link with a calendar file, a day before, an hour before, moved, called off, thank you, missed you | Only to those whom the host invites from the room, at most 50 |
| Starts | At a time | At a time, or now |

Guests come in with the microphone and the camera off, in both, and turn them on themselves. The host and the helpers can turn them off again, and send someone out.

Both are planned at `/online`, by whoever makes the schedule of that studio. All rules on time are in `core::online`, without a clock.

**The links.** `/live#<token>`. The token names the event and the person, and carries a mark made with our root key. It stands after the `#`, which no browser sends to a server, so it is in no log. The host and each helper have a link of their own, which stops working when they leave the team. A link says goodbye until 30 days after the end, then nothing.

**The room** is made when the event is planned. If that fails, it is tried again 90 and 15 minutes before the start, and when someone is at the door. The email to the host before the start says so if there is none.

**The doors** open 10 minutes before the start, or as soon as the host is in the room. A host who tries the room out days before begins nothing: it can still be moved or called off. It began once guests were let in. The page of the host says every half minute that they are there. Half an hour after the planned end everyone is sent home.

**Signing up** never shows the link on the page, only in the email, because anyone can type an address. It never says either whether an address signed up before, also when all seats are taken: someone who did gets the link again, at most every 10 minutes and five times in all. A guest can say with one press in the email that they can't come, and the seat is free. News by email needs a yes of its own, and the words of that yes are kept with it.

These emails go out before the studio is live too: only people who signed up here, or were invited by the host, get them.

**A thank-you.** A studio can promise a pass to guests who stay for some minutes, counted from the planned start. Two devices at once count once. It can ask for a yes to news, and be only for people who never booked or bought anything. Whoever gets none hears the same words for every reason, so the answer never says who is a client. One person gets one such pass, ever (`live_gifts`), also with several addresses of one mailbox, which a keyed hash tells.

**Who was there** comes from Cloudflare's record of the room, read 5 minutes after it closed. A record without any guest, where the door opened for some, is not believed: it is read again every 10 minutes, for an hour. If it stays so, nobody hears a no, and nobody who was let in hears that they were missed. The host's email says how many asked for the pass, another one goes out for each who asks later, and staff give it by hand.

**The list of guests** needs the permission to see people, not only that to make the schedule.

**What stays.** The guests are forgotten 90 days after the end: here all of it, at Cloudflare the list of the people of the room. What Cloudflare keeps in its own record of a past session (the name that was shown, our number for the guest, and the times) can't be deleted by us, so a guest of a webinar is shown there with the first name only. With them go the words of their yes in that list; the consent itself stays with the person who became a client. Only numbers remain, for a webinar: signed up, came, stayed, passes given, troubles by kind. What is said in the room is never kept: there is no recording, and captions are only shown.

### What happens by itself

Each step is an effect, planned when the event is made or changed. A step looks at the event again when its time comes, and does nothing if it is not true any more. So moving an event needs no list of what to undo.

**After a restore of a backup,** a webinar that was moved or called off since stays so, whoever said that they can't come hears no more, and guests who were forgotten are forgotten again. A video that was deleted since stays so, and who may watch each is as it was before the restore. Videos added since the backup come back with the button that takes over what is in the account, for nobody until staff say who may watch.

## The live room

`/live` is a page of its own (`web/live.html`, `web/src/live`), apart from the app: it is quick to load, and only it may use the camera and the microphone.

- **The meeting itself** is Cloudflare's kit (`@cloudflare/realtimekit`, with its `-ui` and its `-virtual-background`). It comes from our own address, under a path with its version, and only when someone goes in. The page asks no other site for anything but Cloudflare Realtime.
- **Around it is ours:** the screens before and after in React; the parts inside the room as small custom elements, because the kit draws in shadow roots. Raised hands, captions, inviting, backgrounds and what is on the stage are classes without React, tested against a stand-in kit (`web/src/testing/live-kit.ts`).
- **Hands:** a guest raises one, and everyone sees whose turn it is, in order. It comes down when they speak, or when the host takes it down.
- **Captions** are written by Cloudflare in the language that the host speaks. They can be wrong, and the page says so.
- **Backgrounds:** none, blurred, or one of four pictures that we made.
- **If something fails,** the page says it in plain words with a button to try again, and counts it by kind (`POST /live/trouble`), without a name.

### Rules of its page

`web/public/_headers` gives `/live` rules of its own: camera, microphone and sharing the screen for this page; programs only from our address; connections only to us and to `*.realtime.cloudflare.com`; no address of ours told to others. Two things are looser than elsewhere, because the kit needs them: styles in the page, and WebAssembly. A test compares all rules.

Cloudflare can put a tag of its own into pages of a zone, such as Google's through its tag gateway, and serves it from our address. The rule `'self'` would let it run. **Leave that off for the address of the instance.** Whoever has a link is let in with it.

## Not built yet

- **Classes of the schedule that take place online,** booked with a pass like any other.
- **Recordings,** and a broadcast to more people than a room takes.
- **How far someone watched,** collections of videos, clips for posts.
- **A copy of the original file in our own bucket.** Today Stream has the only one, so changing the video service means asking Stream for each file.
- **A studio's own background pictures.**
- **The managed service:** there the keys must not be in the hands of an instance. The relay ([section 9](09-hosting.md)) stands between, with a meter.
