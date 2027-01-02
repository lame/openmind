# 11. Quality gates

Requested: strict types, a cap on function complexity, linting, and unit and integration tests, all as pre-commit hooks. Every gate below runs before a commit, and again in CI with the same commands once a pull request is ready for review, because a hook can be skipped on one computer. How a change is reviewed, merged and released: [docs/ci-and-releases.md](../ci-and-releases.md).

## Hooks

`lefthook` (one binary from npm, runs steps in parallel). `npm install` sets it up. `npm run gate` runs all of it by hand.

| # | Gate | Command | Runs when |
|---|---|---|---|
| 1 | Format | `cargo fmt --check`, `biome format` (not Markdown) | always |
| 2 | Rust types and lints | `cargo clippy --workspace --all-targets --locked -- -D warnings`, and once more for wasm | Rust changed |
| 3 | TypeScript types | `tsc -b` | TypeScript changed |
| 4 | TypeScript lints, complexity | `eslint --max-warnings 0` | TypeScript changed |
| 5 | Rust complexity; borders between modules | `tools/complexity`; `check-layers` (Rust); `dependency-cruiser` (web) | Rust, a `Cargo.toml` or web code changed |
| 6 | Generated files are current | `tools/gates/generate.ts --check`: OpenAPI, TypeScript types, what the forms check, agent tools, permissions, the groups of actions for the rules of access | always |
| 7 | Unit and integration tests, native | `cargo test`, `vitest run --project unit --project web` | always |
| 8 | Integration tests, in the Workers runtime | `vitest run --project worker` | Rust, SQL or the Worker's settings changed |
| 9 | No secrets, no private data, no large files | `secretlint`, `check-private` | always |
| 10 | Exceptions to a rule are listed | `check-exceptions` | always |
| 11 | No usual name of, or package for, a kind of key that a quantum computer can break, no usual name of an old or short kind (SHA-1, MD5, 128-bit keys), and no setting that weakens a connection, outside a short list | `check-cryptography` | always |
| 12 | Money stays exact: in Rust no number with parts outside a short list of statistics, and no bare number for an amount (an `amount` without a sign counts units of use); in SQL whole amounts, strict tables, and no calculation with parts. The rule `openmind/exact-money` of ESLint (gate 4) does the same for TypeScript | `check-exact-money` | always |
| 13 | Every field of a request says what fits in it, and every form tells people while they type, or it is listed | `check-fields` | always |
| 14 | Each step and each statement of the store is understood by PostgreSQL too, or has a second text, or is on the list of older ones, which only gets shorter ([section 29](29-data-store.md#the-check-of-new-sql)) | `check-sql` | Rust or SQL changed |
| 15 | No step of a database, and no setting of a Worker that keeps one, that could lose data, hold everyone up or make an upgrade fail, unless it is listed with the reason. A step that went out with a release stays as it was | `check-steps` ([the list and the safe ways](../risky-steps.md)) | always |

`cargo test` is used instead of `cargo nextest`, and `secretlint` instead of `gitleaks`, so `npm install` and rustup are all a new computer needs. If the time budget below is passed, `nextest` is the first thing to try.

**Time budget:** 90 seconds for a usual commit on a laptop with a warm cache, 5 seconds for text only. CI reports the times. Measured in M0: 17 seconds warm and 102 with an empty cache, on 4 cores (section 13). If the budget is passed, the hook first runs only the tests of changed crates and those that depend on them (`cargo nextest -E 'rdeps(...)'`, `vitest --changed`), and CI runs all. Unit and integration tests both stay in the commit hook. Moving any gate out of it is Ryan's decision.

`tools/hooks` tests the hooks: it makes real commits in a copy of the repository and checks that a good one passes every gate, and that each kind of bad commit is refused, by the gate meant for it and for the right reason. For a bad commit only that gate runs. The gates that run tests get one crate and one test file to run there: running all the tests inside a test of the hooks proved nothing more, and took most of an hour. A new gate needs a bad commit here too. Only `clippy for wasm` has none, because it is `clippy` once more for another machine.

**In CI only,** because they take minutes: the tests of the hooks, browser tests on three engines with accessibility (below), speed budgets, coverage, mutation tests on `core` (weekly), release build and its size, and the self-hosted and managed install tests. Known vulnerabilities in packages are checked there too, because the lists are on the network and change by themselves; a merge does not wait for that check.

`--no-verify` is not used. CI is required to merge, and it checks everything again.

## Browsers and accessibility

`npm run test:browser` plays the journeys of `tests/browser` in Chromium, WebKit and Firefox, each in the size of a computer and of a phone. The studio is a try-out one, in the real Worker on this machine, so cards and mail are made up. It is served over https, because Safari's engine keeps no secure cookie otherwise.

The standard is the accessibility guide of `modern-web-guidance`, as Ryan asked. Where it names no level, it is **WCAG 2.2 AA**. Each screen on the way is checked, and one that breaks a rule fails the run:

| What | How | Where |
|---|---|---|
| Names, labels, contrast, headings, landmarks, language, size of what one clicks (24 pixels) | `axe-core`, its rules for A, AA and best practice, and contrast and links within text again with dark colours | everywhere. Screens of staff only in Chromium |
| The keyboard alone | One journey with nothing but Tab (there and back), letters and Enter: each control it uses is reached by Tab, gets a mark that was not there before, and is on the screen with nothing over it. Escape closes a dialog, and the focus goes back | computer |
| What is read aloud for a button holds what stands on it, so that whoever speaks to their device can press it | `web/src/testing/names.ts` looks at whatever any test of the front end draws | unit tests |
| What a finger touches is 44 pixels high and wide, but for a link within a sentence | Measured | phone |
| Neither the page nor a dialog is wider than 320 pixels | Measured | phone |

| File | What it plays |
|---|---|
| `journeys.test.ts` | Clients book, pay, cancel and sign in, and the owner signs in with a second step |
| `staff.test.ts` | Someone new in the team adds a second step. The desk takes in a client, sells, checks in and counts the cash. An instructor finds a substitute. A manager calls a class off and pays back. A marketer writes, and a manager approves. Each menu has what that role uses, and nothing else, takes one line, and folds down for a mouse, a finger and the keyboard |
| `screens.test.ts` | Opens each screen that only the staff have, as the owner, and checks it. The name of the window and the open tab have to be the right ones. `screens.ts` lists them, and **a new screen gets a line there**: the gate `tools/gates/screens.test.ts` fails without it. `furnished.ts` puts something in them. Only in Chromium, in both sizes, because names and colours are alike in all engines and this takes longest |

**What it can't show:** what is cut off inside a box that hides the rest, how a screen reader sounds, whether the words are clear, and a real phone. WebKit on Linux is Safari's engine, and not Safari. Apple Pay, passkeys and the form of Stripe are not in it. Dialogs are checked only where a journey opens them. The videos have none in them, because those need an account at Cloudflare, and moving to another host is left out, because a try-out studio cannot move.

Write a test with what a person reads, such as `getByRole('button', { name: 'Book' })`. Then it also proves that the name is there.

`@playwright/test` is pinned. A new version brings new browsers, so it is a change of its own.

## Rust settings

```toml
# Cargo.toml
[workspace.lints.rust]
unsafe_code = "forbid"
missing_debug_implementations = "deny"
unused_must_use = "deny"

[workspace.lints.clippy]
all = { level = "deny", priority = -1 }
pedantic = { level = "warn", priority = -1 }
must_use_candidate = "allow"        # these two ask for text, not for safer code
missing_errors_doc = "allow"
unused_async_trait_impl = "allow"   # the trait decides what is async
cognitive_complexity = "deny"
too_many_lines = "deny"
too_many_arguments = "deny"
excessive_nesting = "deny"
type_complexity = "deny"
fn_params_excessive_bools = "deny"
unwrap_used = "deny"
expect_used = "deny"
panic = "deny"
todo = "deny"
indexing_slicing = "deny"
as_conversions = "deny"
float_arithmetic = "deny"
arithmetic_side_effects = "deny"
wildcard_enum_match_arm = "deny"
let_underscore_must_use = "deny"
disallowed_methods = "deny"
disallowed_types = "deny"
allow_attributes = "deny"
allow_attributes_without_reason = "deny"
```
```toml
# clippy.toml
cognitive-complexity-threshold = 10
too-many-lines-threshold = 60
too-many-arguments-threshold = 5
excessive-nesting-threshold = 4
type-complexity-threshold = 200
allow-unwrap-in-tests = true
allow-expect-in-tests = true
allow-panic-in-tests = true
allow-indexing-slicing-in-tests = true
disallowed-methods = [
  { path = "jiff::Timestamp::now", reason = "take the time from Ask or Clock" },
  { path = "jiff::Zoned::now", reason = "take the time from Ask or Clock" },
  { path = "ports::Http::send", reason = "use ServiceClient" }, # with the ports
]
disallowed-types = [
  { path = "std::time::SystemTime", reason = "use Clock" },
  { path = "std::collections::HashMap", reason = "use BTreeMap, so order is the same each time" },
]
```

**The cap is 10.** Older code often allows 15. New code can start lower, and 10 is the level where a function still fits in one reading. I checked that clippy 1.100 stops a commit on this lint. It is in clippy's experimental group, and it lets a long `match` or a chain of `?` pass. So `tools/complexity` also counts on its own, for Rust, the way ESLint does for TypeScript: 1, plus 1 for each `if`, `else if`, `let ... else`, loop, `&&`, `||`, match guard and match arm with logic in it. An arm that is only a value or one call does not count, so a full state table stays allowed. More than 10 stops the commit.

An exception needs `#[expect(..., reason = "...")]` on one item, never a file or crate. Gate 10 compares all of them with `docs/lint-exceptions.md`, in both directions. Gate 13 does the same with `docs/untyped-fields.md`. The composition root and wasm glue are the expected places.

## TypeScript settings

`strict`, `noUncheckedIndexedAccess`, `exactOptionalPropertyTypes`, `noImplicitOverride`, `noPropertyAccessFromIndexSignature`, `noFallthroughCasesInSwitch`, `noImplicitReturns`, `useUnknownInCatchVariables`, `verbatimModuleSyntax`, `isolatedModules`, `erasableSyntaxOnly`.

ESLint with `typescript-eslint` `strictTypeChecked` and `stylisticTypeChecked`, plus:

```js
complexity: ['error', 10], 'max-depth': ['error', 3], 'max-params': ['error', 4],
'max-lines-per-function': ['error', { max: 60, skipBlankLines: true, skipComments: true }], // 120 for .tsx
'@typescript-eslint/no-explicit-any': 'error',
'@typescript-eslint/consistent-type-assertions': ['error', { assertionStyle: 'never' }],
'@typescript-eslint/switch-exhaustiveness-check': 'error',
'@typescript-eslint/ban-ts-comment': 'error',
'no-restricted-globals': ['error', 'fetch', 'localStorage'],     // api/ and platform/ only
'no-restricted-syntax': [/* new Date() without an argument, Date.now, Math.random */],
```

Type assertions are banned, with one exempt file for brands. `eslint-disable` needs a reason and is counted like the Rust exceptions. TypeScript stays on 6.0: `typescript-eslint` 8.77 accepts no version from 6.1 on (checked 2026-12-25).

## Tests

| Level | What | How |
|---|---|---|
| **Rules** | `core` | Example tables from the studio's point of view. Property tests (`proptest`) for money, splitting, passes, recurrence, segments, billing periods. Every state and event pair |
| **Contracts** | Each port | One suite, run on the fake and on the adapter against recorded, made-up answers: success, sign-in refused, rate limit, lost answer, changed format, short list. Asserts that `Never` writes are sent once |
| **Store and app** | Commands, jobs, effects | Real SQLite through `rusqlite`, the same SQL as in production, fake outside. A small scheduler stops at each await point and "crashes" there, then checks nothing is lost or doubled |
| **Worker** | `api` | The compiled wasm in `workerd` through Miniflare: sign-in, booking, checkout with a fake Stripe, alarm, WebSocket, migration, backup and restore |
| **Web** | `web` | Vitest and Testing Library for features with a fake `Api`. Playwright for the journeys of section 17 against the real Worker (`tests/browser`) |
| **Sites** | `packages` | Each example of the guide: sign in, book, buy, cancel, from a same-site and a cross-site address, in the engines of Chrome, Safari and Firefox. Every route is called with a site session, and only those on a checked-in list answer. A made-up bad script on the page tries what section 16 says it cannot do |
| **Agents** | `/mcp` | The official MCP conformance tests; each tool's example; a scripted agent that tries what it may not do, and reads a client message with orders in it |
| **Compile-fail** | Types | `trybuild`: mixing ids, waiting inside a transaction, or building an unbalanced entry must not compile |

**Must-have scenarios,** each a named test: 50 people want the last seat; the same key is sent twice at once; payment succeeds after the hold ran out; a crash after Stripe took the money; a class on the night the clocks change; a membership on the 31st; an import run twice; a restore with old effects waiting; a refund of a partly used pack; a pass used at another franchise studio; the client pays in the same second as the hold ends; two tries to charge one membership; a week of every job over a `shadow` merchant; a change set that fails at its last command; an A/B test when the instance is down; an agent whose person loses a role.

Coverage is reported, and `core` must stay above 95% of branches. It is a warning light, not a goal.

Test data is made up by builders in `testkit`. `check-private` refuses addresses, phone numbers and known names from outside the made-up lists.
