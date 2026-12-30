# 20. The board, projects and time cards

A studio is more than its classes. Someone writes the newsletter, orders mats, plans the spring workshop and answers mail. This section is where that work is planned, and where the hours spent on it are written down, so that they can be paid.

It is brought over from an earlier project. Kept: the columns, the rows, kinds of task with their usual hours, reviews, and a time card for each week that a person sends and a manager approves. Brought over later: planning the week with suggested days, emails, and times in each person's own calendar. Left out on purpose: moving days without being asked, which was turned off there too, and a page of tips. Epics that begin with a set of tasks come with playbooks too. Tasks that start by a rule come with playbooks (M7).

## The board

There is one board for each studio, with four columns and a backlog.

| From | To | Who |
|---|---|---|
| any state | backlog, todo, in_progress, in_review, cancelled | everyone who works with tasks |
| in_review | backlog, todo, in_progress | the same, and only with a comment that says why |
| any state | done | the same, but where a review is needed only who may approve tasks |

- **Each column can be reached from each other one,** because people drag cards back as well. A finished task can be opened again.
- **A review is a promise.** Where a task needs one, only a person with `tasks.approve` finishes it, and only they can take the need away again.
- **Rows** split the board by area of work, and **kinds** say what a task of that sort usually takes. Both are data, the same in all studios, and may be empty. One that is put away leaves nothing broken: open tasks lose the row, and keep the minutes the kind gave them.
- **A task in the backlog has no days.** It gets one when it is planned, and loses it when it goes back.
- **What does not fit its week is postponed** (`postpone_task`): to the same day of the next week, or to the top of the backlog. What is left from an earlier week can also go to this one. The task keeps the Monday it was put off from (`carried_from`) until someone gives it a day, a priority or a place on the board, so it is marked as carried over. A task that waits for a look, or waits in the backlog, can't be postponed, and one that is planned for a later week can only go to the backlog. To take it back, it is moved with the days it had.
- **The backlog is one order for the studio.** The screen shows it for each person, and within that by priority, with what was carried over first. A move can change the priority too, so one step brings a task to the group above.
- **Planned time** is the task's own, or else that of its kind.
- **A project** holds several tasks, has a leader, a first and a last day, and shows how many of its tasks are done.
- **The log** of a task keeps each change with who made it, and the comments. It is one table. It stores ids, and names are read when it is shown. It says when a program did it for the person. Putting a row or a kind away is in the log of each open task it changes.
- Finished tasks stay on the board for 14 days. All of them are in a list, 50 at a time.
- **Only people who work in the studio** can get a task there. Someone who leaves keeps theirs, by name, until a person gives the open ones to someone else.

Everyone on the team may work with tasks (`tasks.edit`). Owner, admin and manager may approve them and set up the board (`tasks.approve`), the last one only for the whole company. Clients see nothing of it. An agent with the scope to draft can do the same as the person it works for, and each of its changes is in the log.

Dragging is one way to move a card. The other is a form in the task, for a keyboard, a screen reader or a phone.

What the screen adds, with no rule of its own on the server:

- It begins with the reader's own tasks, where they have any. Filters say whose tasks, which row, which project and when: late, due today, due this week, or waiting for a look. What was chosen is in the address, so it can be sent to someone.
- Rows fold, with the number of tasks and of late ones beside the name. The device remembers it. While someone looks for something, only rows that have it are there, and they are open. A search of the browser opens a closed row.
- A card has the step that usually comes next as a button, so most moves need neither dragging nor the form.
- At the beginning of a week the board says what is left from before, and one form decides about all of it.
- **The timeline** shows open projects and their tasks on twelve weeks. A project is marked where a task in it is late, or due after the project is.

## The week

"This week" is a page of the board for one person: their own, or for who may see the team (`team.view`) that of anyone.

- **How full the next four weeks are** (`get_week_plan`): classes, hours on the time card, and what is left of the tasks due, beside the hours of a normal week. What is late counts for this week. Without a limit nothing is too much, and the page says who sets it.
- **Suggested days.** Where a week is too full, tasks that nobody has begun could go to a later week with room, the least urgent first. A task never goes past the last day of its project. Where six weeks have no room, it can wait in the backlog. The rules are in `core::week_plan`. Nothing moves by itself: a person ticks what to follow, and each is the same step as by hand.
- Their tasks of the week in the order in which they want to do them, the first three of their backlog, and for who may approve, what waits for a look.

**Emails** (`app::board::emails`). Each person can turn off either kind (`board_emails`). They need no yes to news, because only who may work on tasks gets them.

| Email | To | When |
|---|---|---|
| Your week: what is due, what is late, whether it fits, hours not sent | each person | Monday morning |
| Due today; on Friday also a word about hours that are still to be sent | each person with something to read | other mornings |
| The week of the team: how full each is, what waits for a look, what was put off or finished | who may approve tasks and see the team | Monday morning |
| A task did not fit its week, with the reason | the same | 3 minutes later, unless it was taken back |
| A week has more hours than the most | the same | 3 minutes after it gets there, if it still has |

Mornings are from 7 to noon on the studio's clock. What an email says is read when it is sent, so one that has nothing to say any more is not sent. Who leads and puts off a task themselves is not told of it.

**Times in their own calendar.** Each person can connect their Google account ([section 23](23-connections.md)). Then times for their tasks stand in a calendar of their own there, to the end of the next week. The rules are in `core::day_blocks`:

- Within the hours they set, or 9 to 17 from Monday to Friday, on the clock of the company. At most seven tenths of what is free in a day, because something always comes up.
- In pieces of 30 to 90 minutes, or 15 where no more is left, 15 minutes apart from anything else and 30 from a class. The first that is due comes first, then by priority. One without a planned time gets half an hour.
- What stands stays, so a calendar does not change all day. It moves when something else came in its way, when its task was finished or changed, or when all could be done in better time otherwise.
- **What the person moves is theirs** and stays. **What they delete does not come back** until the week after.
- A time that is over counts for its task as if it was worked, until more is written on the time card. What they deleted counts beside that.

Later: tasks about a person, a class or an order; playbooks; pictures and files.

## Time cards

For work outside of teaching and the front desk. Classes and shifts are known already, so nobody writes them down twice.

- **A line** is a person, a studio, a day, what it was for, and whole minutes. It is for a task, or for something else, which needs a note. One line is at most 24 hours, and so are all lines of one day together, in all studios. No line is for a day to come, or for one more than half a year ago, because no pay statement looks back further.
- **A week** runs from Monday to Sunday, for one person in one studio.

| From | Event | To |
|---|---|---|
| open | the person sends it, or a manager for them | sent |
| sent | a line is added, changed or taken away | open |
| sent | a manager approves it | approved |
| sent, approved | a manager gives it back, with a reason | open |

- **An approved week is locked.** Only giving it back opens it. Who approved it stays with it. A manager can approve their own week, because a small studio may have only one.
- **Classes have no lines.** Those that a person gives that week are read from the schedule and shown beside the lines, so nobody has to write down that they taught.
- **An empty week is not sent,** and nobody approves a week that has changed since they saw it.
- **A limit** can be set for each person: the hours of a normal week, and the most. Above the most, a week can still be sent, but it needs a reason, which the manager sees. Hours that were worked are never refused.
- **What is still to come counts too:** the card shows the hours written down, all classes of the week, also those still to teach, and what is left of the person's open tasks due by its Sunday. So a person sees on Tuesday that the week will be too full.
- **The weeks before** are listed on the card with their state, so that one that was never sent is found.
- **Suggestions:** the person's tasks that were finished in that week, with no time yet.
- The first time on a task that is still to do moves it to "in progress". Writing down time never finishes a task. A task shows what it took beside what was planned. Time can be written for a task that is open or was finished in the last 14 days.
- **A person writes only their own lines.** Who has `team.edit` (owner, admin, manager) can also write for others, approves weeks and sets limits, and a line says who wrote it if that was someone else. Who has `team.view` (the bookkeeper too) sees the cards and the hours to pay.
- **A line is never changed or deleted.** Another one takes its place, or it is marked as taken away. So all that was ever written is still in `time_lines`.
- **An agent** can write lines and send the week of the person it works for. Only a person approves, gives back and sets limits.
- **Someone who has left** sees no card any more. Theirs stay, and a manager adds what is missing, sends the last week for them and approves it, so that they are paid.
- **A line and a week that is sent always name the person.** When they were proposed, someone else may apply them, and the hours still go to the right card.

There is no clock to start and stop. It invites to forget it, and the earlier project did well without one.

## How hours reach pay

Pay is in [section 2](02-domain.md). Hours fit into it like this:

1. **A pay period** is a setting of the studio: its first Monday and how many weeks it has.
2. **Approved lines for tasks and other work** are what the term `Hourly` counts. A week that is not approved gives a named gap (`PayGap`), never a guess.
3. **Classes count for the limit only.** They are paid by their own terms, so nothing is paid twice.
4. **Front desk hours** will come from `shifts` and `time_entries`, also with `Hourly`. Until those are built, who works at the desk by the hour writes the time down like other work.
5. A released statement keeps the lines it paid. If a week is given back later, the difference is a line on the next statement.

A manager can also download the lines of a pay period as a file, for a payroll service that has its own rates. Lines of weeks that were not approved are marked in it. The browser makes the file, and guards it against text that a spreadsheet would run.
