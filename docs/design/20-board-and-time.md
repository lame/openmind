# 20. The board, projects and time cards

A studio is more than its classes. Someone writes the newsletter, orders mats, plans the spring workshop and answers mail. This section is where that work is planned, and where the hours spent on it are written down, so that they can be paid.

It is brought over from an earlier project. Kept: the columns, the rows, kinds of task with their usual hours, reviews, and a time card for each week that a person sends and a manager approves. Left out on purpose: a solver that works out dates, blocks in outside calendars, stand-ups by email and shortcuts. Tasks that start by a rule come with playbooks (M7).

## The board

There is one board for each studio, with four columns and a backlog.

| From | To | Who |
|---|---|---|
| any state | backlog, todo, in_progress, in_review, cancelled | everyone who works with tasks |
| any state | done | the same, but where a review is needed only who may approve tasks |

- **Each column can be reached from each other one,** because people drag cards back as well. A finished task can be opened again.
- **A review is a promise.** Where a task needs one, only a person with `tasks.approve` finishes it, and only they can take the need away again.
- **Rows** split the board by area of work, and **kinds** say what a task of that sort usually takes. Both are data, the same in all studios, and may be empty. One that is put away leaves nothing broken: open tasks lose the row, and keep the minutes the kind gave them.
- **Planned hours** are the task's own, or else those of its kind.
- **A project** holds several tasks, has a leader, a first and a last day, and shows how many of its tasks are done.
- **The log** of a task keeps each change with who made it, and the comments. It is one table. It stores ids, and names are read when it is shown. It says when a program did it for the person. Putting a row or a kind away is in the log of each open task it changes.
- Finished tasks stay on the board for 14 days. All of them are in a list, 50 at a time.
- **Only people who work in the studio** can get a task there. Someone who leaves keeps theirs, by name, until a person gives the open ones to someone else.

Everyone on the team may work with tasks (`tasks.edit`). Owner, admin and manager may approve them and set up the board (`tasks.approve`), the last one only for the whole company. Clients see nothing of it. An agent with the scope to draft can do the same as the person it works for, and each of its changes is in the log.

Dragging is one way to move a card. The other is a form in the task, for a keyboard, a screen reader or a phone.

Later: tasks about a person, a class or an order; playbooks; pictures and files.

## Time cards

For work outside of teaching and the front desk. Classes and shifts are known already, so nobody writes them down twice.

- **A line** is a person, a studio, a day, what it was for, and minutes in steps of 15. It is for a task, a class that was taught, or something else, which needs a note. One line is at most 24 hours, and so are all lines of one day together. No line is for a day to come.
- **A week** runs from Monday to Sunday, for one person in one studio.

| From | Event | To |
|---|---|---|
| open | the person sends it | sent |
| sent | the person changes a line, or takes it back | open |
| sent | a manager approves it | approved |
| sent, approved | a manager gives it back, with a reason | open |

- **An approved week is locked.** Only giving it back opens it.
- **A limit** can be set for each person: the hours of a normal week, and the most. Above the most, a week can still be sent, but it needs a reason, which the manager sees. Hours that were worked are never refused.
- **What is still to come counts too:** the card shows the hours written down, plus what is left of open tasks due that week, plus the classes still to teach. So a person sees on Tuesday that the week will be too full.
- **Suggestions:** tasks that were finished and classes that were taught in that week, with no time yet.
- The first time on a task that is still to do moves it to "in progress". Writing down time never finishes a task. A task shows what it took beside what was planned.
- **A person writes only their own lines.** Who has `team.edit` sees the cards of the studio, approves them, and can correct a line; the log says who did.
- A line is never deleted. It is marked as taken away, and stays in the log.

There is no clock to start and stop. It invites to forget it, and the earlier project did well without one.

## How hours reach pay

Instructor pay is in [section 2](02-domain.md), built in M7. Hours fit into it like this:

1. **A pay period** is a setting of the studio: its first Monday and how many weeks it has.
2. **Approved lines for tasks and other work** are what the term `Hourly` counts. A week that is not approved gives a named gap (`PayGap`), never a guess.
3. **Lines for classes count for the limit only.** The class is paid by its own terms, so nothing is paid twice.
4. **Front desk hours** come from `shifts` and `time_entries`, also with `Hourly`. A time card has no line for them.
5. A released statement keeps the lines it paid. If a week is given back later, the difference is a line on the next statement.

Until M7, a manager downloads the lines of a pay period as a file for whoever runs the payroll. Weeks that were not approved are marked in it. Openmind holds no pay rate before then.
