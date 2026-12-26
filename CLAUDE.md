# Openmind

Read `README.md` for the layout and commands. Some rules are brought over from an earlier, private
project. Which parts, and where they are, is in the project's memory and files, not here.

- **Treat this repository as public,** with its history, pull requests and build logs. Never write the name
  of that project, or anything about its studio, its staff or its clients, in code, documents,
  commit messages or pull requests. Bring over rules and tests, with made-up test data.
- Merge only pull requests that Ryan's own threads opened. One from outside waits for Ryan.
- Rules go in `crates/core`, which reads no clock, network or storage. `crates/api` connects them to
  Cloudflare.
- Money is `Cents`, never a float. A studio's time zone is always passed in, never assumed.
- Studio names, prices, time zones and languages are data, never constants in code.
