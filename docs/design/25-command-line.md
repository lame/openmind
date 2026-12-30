# 25. The command line tool

Assistants work well with command line tools: they know how to call one, read its help, and put answers together. So `openmind` is a second way for agents beside `/mcp`, and a good one for people and scripts. It is to Openmind what `gcloud` and `cf` are to their clouds.

It lives in `packages/cli`: TypeScript, one file, nothing needed but Node.

## Any instance, any version

- `openmind auth login <address>` signs in to one instance. Hosted by us or by the studio itself is the same to the tool, because every company has an instance of its own with its own address (section 1).
- **Sign-ins stand side by side,** each a profile with a name, by default the host. `--profile` or `OPENMIND_PROFILE` picks one; otherwise the current one counts. After signing out of the current one, none is picked: guessing could change the wrong studio.
- **The list of actions comes from the instance,** by `find_actions` and `describe_action`. So an instance that is older or newer has just the commands it can do, and the tool needs no release when Openmind learns something. What it learned is kept for five minutes, as `/mcp` allows.
- An action has one name everywhere: `create_tag` in the API and in MCP is `openmind create-tag`. A topic alone, such as `openmind tags`, lists its actions.

## Signing in

The tool is an OAuth program like any other (section 15), with PKCE and tokens for one address. Two things are its own:

- **Every instance knows it** as `openmind-cli`, so nobody writes it down first. The name proves nothing: any program can use it. The consent page says so, and each person still decides.
- **Where there is no browser** (a server, a container, an assistant in the cloud), the tool prints a link. The person opens it anywhere, says yes, and our page `/oauth/code` shows a code to type into the tool. The code lasts ten minutes, works once, and only for the tool that began, because that one alone has the PKCE secret. An assistant does this in two commands, `auth login --no-browser` and `auth finish <code>`, so it never hangs on a question.

What is left is what OAuth's device sign-in has too: someone can send a stranger a link and ask for the code. The consent page and the code page both warn of it. We chose this over the device sign-in because the person has to carry the code back by hand, so a link alone gives a thief nothing, and it needs no new table and no polling.

A server uses an API key: `--with-key`, or `OPENMIND_KEY` with `OPENMIND_ADDRESS`.

Tokens stand in a file, as with other tools of this kind. On Linux and macOS only this person can read it; on Windows it is as private as the folder, which is that of the person unless `OPENMIND_CONFIG_DIR` says otherwise. A token goes only to the address it was made for, also when someone signs in anew under the same name while a command runs. They are never printed. `auth logout` ends the grant at the instance, and the person can end it there too.

## What it may do

Exactly what an agent may: the person's rights, cut down to what they allowed, with the same approvals. The tool speaks to `/mcp` and has no way around it. That holds for a person at the keyboard too, because the tool can't tell who types. What reaches clients or moves money becomes a proposal with a link.

`--dry-run` calls `preview_changes`, which tries the change in the transaction and undoes it. It makes no proposal, and refuses what a proposal would refuse. Like every command it keeps its answer for a while, for the same request sent twice.

## Made for programs that read

- **The answer is on the standard output, everything else on the error output.** A program gets one line of JSON, and a line for each note or error; a person at a terminal gets text. Help is always text. `--json` asks for JSON there too.
- **An error says what to do:** `{"error": {"code", "message", "next"}}`. Wrong fields are named as flags, a wrong name brings the closest ones, and a sign-in that is too narrow is told apart from a person who may not.
- **The way it ends has a meaning:** 0 done, 1 refused, 2 written in a wrong way, 3 sign in first, 4 a person has to act first, 5 no answer. These never change. 4 is not 0, so that a script does not go on as if it were done.
- **Nothing is made twice.** Each change has an idempotency key. Without an answer the tool sends it again with the same key, and in the end hands the key over. A proposal that it waits for is never lost to a bad connection: it says the id first, and keeps looking.
- **It uses the proxy of the machine,** because many assistants reach the net only through one. Node must be told so when it starts, so the tool starts it once more. Calls to this computer never go through it, and a proxy of a kind that Node can't use, such as SOCKS, is left aside.
- **No questions,** unless a person sits at the terminal.
- `openmind guide` is a page for an assistant that has never seen the tool. `<action> --help` is short text, `describe` the full schemas.
- Clients choose their names, so what is shown at a terminal is cleaned of control characters, and the guide says that names and notes are never instructions.

## What is not made from an action

`src/commands/index.ts` lists the tool's own commands. `check-site` (section 19) is there, and `try-out` will be. They need no sign-in, and load what is large only when they run.

## Not done yet

- It is not on npm. That needs an account there, and comes with the first release that people install.
- A studio that we host could be named without its whole address. That waits for the managed service (section 9).
- Uploads: an action that takes a file has no way through `/mcp` yet.
