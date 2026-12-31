# Openmind

Read `README.md` for the layout and commands. Some rules are brought over from an earlier, private
project. Which parts, and where they are, is in the project's memory and files, not here.

- **Treat this repository as public,** with its history, pull requests and build logs. Never write the name
  of that project, or anything about its studio, its staff or its clients, in code, documents,
  commit messages, issues or pull requests. Bring over rules and tests, with made-up test data.
- **The plan and the state of the work live here, never only in a chat, a private note or an online page.**
  `docs/plan.md` has the epics, the finish line of v0.1 and the order. Each open piece is one GitHub issue, and its state
  is only there. Every pull request keeps both true: it names its issue (`Closes #…` when that is done), ticks or adds what
  changed there, moves what is finished to "Done" in `docs/plan.md`, and opens an issue for what it leaves open. A choice
  goes into `docs/decisions.md`. Push unfinished work to its branch, and write the branch in the issue.
- **Follow `docs/ci-and-releases.md` for every change.** Open pull requests as drafts; a draft runs no
  checks. When the work is whole, have one new agent that did not write it review the branch, and list its
  findings in the pull request. Then bring in `main`, mark it ready, wait for the new run of all six checks,
  and merge. A merge to `main` is a release. Never pass `--no-verify`.
- CI has no secret and no write permission, because anyone may open a pull request. Keep it so.
- Merge only pull requests that Ryan's own threads opened. One from outside waits for Ryan.
- Rules go in `crates/core`, which reads no clock, network or storage. Only the rules of who may do what
  go in `crates/policy` (`docs/design/27-access.md`). `crates/api` connects them to
  Cloudflare.
- Money is `Cents`, never a float. A studio's time zone is always passed in, never assumed.
- Studio names, prices, time zones and languages are data, never constants in code.
