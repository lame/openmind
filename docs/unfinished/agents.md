# Agents with their own sign-ins: a first version, not finished

Written on 2026-12-30, reviewed once, then paused for the [design of access](../design/27-access.md). It is for
whoever takes up [issue 123](https://github.com/lame/openmind/issues/123). It was never merged or released. Where it
differs from the design, the design counts.

The code is in [agents.patch](agents.patch) and not in place, because two of its tests fail and the commit hook
refuses that. **This branch is not for merging.** Take what helps, and leave this folder behind.

## Bring the code in

On the commit it was written for, everything applies:

```bash
git switch -c my-branch ca48943f
git apply --index agents.patch   # a copy from this branch: git show <branch>:docs/unfinished/agents.patch > agents.patch
```

On `main`, `git apply --3way --index` left conflicts in five files on 2026-12-31 (at `a27705dd`):
`crates/ports/src/repos.rs`, `crates/store/src/migrations.rs`, `web/src/testing/screen.tsx`, `generated/openapi.json`
and `web/src/api/generated.ts`. For the last two, take either side and run `npm run gen`.

Rename the migration `0152_agents.sql` to a number from the range of the permissions work in [the plan](../plan.md).

## How it works

- Table `agents`: id `agt_…`, owner, name, scopes, whether it came by itself, when it was made and ended.
  `api_grants.agent_id` points to it. Each grant from before becomes an agent of its own.
- A grant (OAuth) or an API key is one sign-in of an agent. Its power is what the owner may do now, cut by the
  agent's scopes and by those of this sign-in. It is read again at each call, so a change counts from the next one.
- Only the owner gives an agent sign-ins or more power. Who runs the company sees every agent and can end it.
- Actions: `list_agents` (in place of `list_grants`), `get_agent_deeds`, `create_agent`, `change_agent`, `end_agent`.
  `allow_agent` and `create_api_key` take an optional `agent_id`. Everyone who works here can make keys, with a second
  factor; before, only who runs the company.
- Screens: "Your agents" in the account, "Everyone's agents" in the settings, and "Which of your agents is it?" when a
  program asks for access.

Start reading at `crates/app/src/agents/identity.rs`, `crates/store/src/repos/agents.rs` and `web/src/parts/agents.tsx`.

**Not built, and in the design:** limits to a studio, limits by amount and by day, "alone" or "ask first", a purpose, an
end date, pausing.

## Tests

The tests of store, ports, core and contract passed, and those of its screens. Of 64 tests run in `crates/app`, two
failed, both because of finding 1. The whole suite was never run.

## What the review found

None of it is corrected.

1. **High.** `create_api_key` reads the roles from the database. It must read them from `ask.actor`. Then write
   `who_may.txt` anew.
2. **Medium.** `change_agent` asks only for a fresh sign-in, so a key made with all factors can get more power with an
   emailed code. Ask for a strong one when something is added.
3. **Medium.** An agent has no version, so an old open form gives back a scope that was removed.
4. **Medium.** What an agent did can't be seen once it ended or its program signed out, which is when it is needed.
5. **Medium.** Restoring a backup revives ended agents, without sign-ins, and undoes narrowing. It needs a `Carry` in
   `crates/store/src/replace/today.rs`.
6. **Medium.** Agents of one name can't be told apart, neither when a program asks nor among everyone's.
7. **Low.** `preview_changes` shows among the deeds. Leave it out.
8. **Low.** Proposals belong to a sign-in: a new key can't see the agent's open ones, and the page names the program
   and not the agent.
9. **Low.** The limit of 50 also counts agents that came by themselves, and its message does not say so.
10. **Low.** `packages/cli/src/commands/auth.ts` names the old section of the settings.
11. **Low.** The spoken name of a button should begin with the words one sees.
12. **Low.** Tests are missing for joining, restoring, archiving, a removed program, and the migration with rows.
