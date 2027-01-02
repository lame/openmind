# Checks, review and releases

How a change gets from a branch to a release. The checks themselves, and why each is there, are in
[docs/design/11-quality-gates.md](design/11-quality-gates.md).

## Batches

The checks cost minutes, so they run once for many changes. Finished pull requests are joined into one large
batch, by feature where that is possible, and only the batch is marked ready.

- **Each pull request stays a draft.** Its author runs the commit hooks, gets the fresh review and says that it
  is final. It never starts the checks by itself.
- **The batch is one branch from `main`.** The branches are merged into it one after the other, each and the
  pull request of the batch lists them in order. Because the hooks take long, one merge commit with all of them
  as parents is enough: GitHub still sees each as merged.
- **Join by hand what git can't see:** the order of the migrations (those on `main` stay first), lists that count
  their lines, and rules that one branch added and another does not know. Generated files are never joined by
  hand: take either side, then `npm run gen`.
- **What has bitten us:** the steps in `crates/store/src/migrations.rs` are only added to, at the end. Lists with a count, or
  that need a line for each new thing: `repos/jobs.rs`, `Variable::ALL`, `CARRIES` in `replace/today.rs` and its two parts, `LATER` in
  `tools/gen/src/policy.rs` with its count in `crates/app/src/tests/rules.rs`, `MOVES` and `STAY` in `repos/joining.rs`, and `ERASES`
  in `repos/erasing.rs`: a new table that names a person needs a line there. In `after_accident` in `replace.rs`, erasing comes last, after all that
  a restore carries over.
  An effect that sends is named Send…, Tell… or Remind…. What works without a session has to ask `sign_in::may_sign_in`,
  because someone who is kept out keeps their role. The limit for the size of the Worker is in `tools/gates/check-size.ts`.
- **The fresh review of the batch** covers how the parts were joined. The parts had theirs.
- **Run everything locally first.** If a check fails on GitHub, find all that is wrong locally before the next run.
- **Bring [plan.md](plan.md) up to date** in the batch: what is done now, and its issues closed.
- When the batch is merged, GitHub closes the pull requests in it as merged by itself.

A change that can't wait may still go alone. The steps below hold for a batch, and for such a change.

## The way of a change

1. **Open a draft.** Every pull request starts as a draft. A draft runs no checks, so push to it as often
   as you like. The commit hooks still run on each commit.
2. **Get a fresh review** once the work is whole. See below.
3. **Bring in `main`,** then mark the pull request ready for review. That starts all six checks.
4. **Wait for that run.** For a few seconds after the click GitHub still shows the skipped checks of the
   draft, and a skipped check counts as passed. Never merge before the new run is there and green.
   Do not click right after a push: the draft's empty run can then start last and cancel the real one. If it
   did, make it a draft again and wait half a minute before the next click.
5. **Merge,** with a merge commit, when the six checks are green on the newest commit, the branch is up to
   date with `main`, and no finding is open. The thread that built the change, or that joined the batch, merges it.
   A pull request from outside waits for Ryan.

More than a small fix to do after it was marked ready? Turn it back into a draft first. If `main` moved,
bring it in and let the checks run again: only a branch that is up to date may merge.

With GitHub's API, a pull request is made with `draft: true`.

## Fresh review

Someone who did not write the change reads all of it before it is marked ready. For work by an agent, that is
one new agent that gets the branch and what the change is for, and not the author's opinion of it.

- **Needed** for every change to how the product or its checks behave. **Not needed** for words in documents,
  a version, or bringing in `main` without conflicts.
- The reviewer looks for what is wrong, says how serious each finding is, and runs the code where reading is
  not enough.
- The pull request gets a section **Fresh review**: each finding, and whether it was fixed or kept, with the
  reason. "Nothing found" is said too.
- A serious finding is fixed before the merge. If the fix is large, the reviewer looks once more.

## The six checks

`.github/workflows/ci.yml` runs on pull requests and on nothing else. Beside it there are two more checks that `main` does not
require: for [known vulnerabilities in packages](#known-vulnerabilities-in-packages), and the [tests in browsers](#tests-in-browsers).

| Check | What it runs |
|---|---|
| `lint` | `npm run gate` without the tests: format, types, lints, complexity, borders, secrets, private data, cryptography, exact money, generated files |
| `js-tests` | `npm test` |
| `rust-tests` | `cargo test --locked` |
| `worker-tests` | `npm run test:worker`: the Worker inside Cloudflare's runtime, also against a local copy of Amazon |
| `hook-tests` | `npm run test:hooks`: a good commit passes every gate, and bad ones are refused. The gates that run tests get one test each here, because the checks above run them all |
| `worker-bundle` | Builds the Worker for release with `wrangler deploy --dry-run` and checks its size. It uploads nothing |

`main` has no run of these six of its own. It does not need one while only branches that are up to date may merge: what
merges is then exactly what was tested. The price is time: GitHub shares no build cache between pull requests,
so the first full run of each compiles everything.

**The repository is public, so anyone can send code to these jobs.** They can read the repository and nothing
else, they use no secret, and every action is pinned to a commit. Never add a secret, a write permission or
`pull_request_target`. `tools/gates/ci-workflow.test.ts` fails if one appears, or if a check is renamed.
Nothing updates the pinned actions, or the pinned `cargo-audit` with its sum, by itself.

A pull request runs the workflow as it is in that pull request, so it can also change what the checks do. Green
checks alone prove nothing about code from outside. Read changes to `.github`, `lefthook.yml`, `package.json`
and `tools/gates` first.

### Known vulnerabilities in packages

`.github/workflows/packages.yml` compares both lock files with the public lists: `cargo audit` for Rust, `npm audit` for
npm. A crate that was taken back or is unsound counts too. One that nobody looks after any more does not.

- **When:** on a pull request that changes a package, once it is ready for review, and every Monday for `main`, because
  a list can change while our packages do not. It installs and compiles nothing of ours, so it is meant to stay within
  one minute. From the first studio with real data on, make it daily: that is the line with `cron`.
- **It is not one of the six,** and `main` does not wait for it. So an entry that is new overnight holds up nobody. But
  whoever joins a batch looks at it before the merge: if the batch brought the package in, it is solved first.
- **It does not say what it found,** only how many, because everybody can read the log. `npm run check:packages` on your
  own computer names them.
- **Someone hears it when Monday's run is red:** the monitoring of whoever looks after Openmind asks GitHub every hour
  how the last one ended (`deploy/monitoring/compose.repository.yaml`). So the workflow needs no right to write anything.
  A run that never started is not noticed.
- **What to do:** take the version that is mended. If there is none, or the package that needs it asks for the old one, use
  `overrides` in `package.json` and run the tests. If it can't reach us, write an exception.
- **An exception** is a row in [package-exceptions.md](package-exceptions.md), with a reason and a last day, at most 180
  days ahead. After that day the check is red again, and somebody has to look again. A row that is no longer needed makes it red too.
- **A hole that does reach us** is never described here, in an issue or in a pull request before it is mended. Tell Ryan
  privately.
- A row excuses the entry for that package wherever it is used. So whoever starts to use an excused package in another
  place reads its reason again.
- An override stays until somebody takes it out. Look at it when the package that needs it is updated.
- GitHub writes about a red weekly run only to whoever last changed its `cron` line, and stops the weekly run when
  nothing happened in the repository for 60 days.
- The tools run in an empty folder with only the lock files, so no settings in the repository can silence them.

It can't see what a package carries inside its own files. The meeting kit is such a package.

### Tests in browsers

`.github/workflows/browsers.yml` runs `npm run test:browser`: booking, paying, signing in and the work of staff, in three engines, with the
[checks for accessibility](design/11-quality-gates.md#browsers-and-accessibility).

- **When:** with the six checks, so once for each batch. For a draft that changes a screen, the label `browser tests` starts
  it alone, without the six. To start it again, take the label off and put it on. Any other label leaves a skipped run
  on the page, so open the last one that ran.
- **It is not one of the six,** and `main` does not wait for it. Whoever joins a batch looks at it before the merge, and mends
  what it found first.
- **Measured on 2027-01-01** with two processors: 17 minutes with an empty cache. 10 of them are the tests, and 6 compile
  the Worker and the tool that builds it. The cache is kept only after a run that passed.

### Where they run

Every job runs at Ubicloud, on `ubicloud-standard-2-ubuntu-2404`, also for pull requests from forks. Each gets a new
machine that is deleted after it. The repository variable `CI_RUNNER` (Settings, Secrets and variables, Actions,
Variables) names another one, such as `ubicloud-standard-4-ubuntu-2404` with twice the processors. It counts from the
next run.

- Ubicloud's GitHub app needs access to this repository. A job that waits and never starts means that it has none, that
  a spending limit was reached, or that Ubicloud or GitHub has too few machines or is down.
- These machines cost money, and anyone may open a pull request. So require approval before workflows of anyone from
  outside run (Settings, Actions, General), and set a spending limit at Ubicloud.

## The rules for `main`

`.github/main-ruleset.json` holds them: only through a pull request, all six checks green, up to date, no force
push, no deletion, and nobody may go around it, owners included. No approval is asked for, because GitHub does
not let the author approve.

The file does nothing by itself. An owner of the repository imports it once, and again when it changes:
Settings, Rules, Rulesets, New ruleset, Import a ruleset. A new check goes into the workflow, this file, the
test and the setting. Until the rules are on, the checks only report, and the steps above are kept by hand. The merge commit and
the open findings are always kept by hand.

## Releases

**A merge to `main` is the release.** There is no release branch, no tag and no button. So whatever is merged
must be fit to run: what is not finished stays off or out of reach.

Nothing is deployed yet, because there is no Cloudflare account for Openmind. When there is one:

1. Connect the repository to the Worker in Cloudflare (Workers Builds), with `main` as its only branch to
   deploy and builds of other branches off. Cloudflare then builds and deploys each merge. GitHub holds no key
   to the account.
2. It does not wait for the checks. The rules for `main` are what stands before it, so turn them on first.
3. If a build fails, the version before it stays up. To go back, use Cloudflare's rollback, or revert the merge
   with a pull request.

### The signed package

For people who host Openmind themselves ([section 9](design/09-hosting.md)). It is made by hand from `main`,
because CI may hold no key:

```bash
npm run load:upgrade -- 1 99              # how long do the steps after the 99th hold the largest database? 10 seconds at most
npm run release:steps                      # writes down the steps that go out; commit that first
rm -rf target/release-worker               # an older build leaves files that packing refuses
npm ci && npm run release:build            # compiles the Worker and the web app; uploads nothing
npm run release:pack -- 1.2.0 docs/releases/1.2.0.md   # add --security, or --upgrades-from 1.0.0
npm run release:sign -- target/releases/openmind-1.2.0 op://<vault id>/<item id>/seed
```

The first number of `load:upgrade` is the share of the largest database. All of it takes some minutes and 10 GB of
disk, and only that can be held against the 10 seconds: some steps take a hundred times as long for ten times as many
rows. The second number is how many steps the oldest release had that may still upgrade directly.

`release:steps` adds to `released.txt` beside the steps of each database. From then on, a changed, moved or removed one
is refused. When merges to `main` are deployed somewhere, run it in each batch with new steps too.

The notes are for the owner of a studio, in plain words. They are in the package, on GitHub and in the pull request that
the button's repository gets.

The steps were first written down on 2027-01-01, and `READABLE_FROM` in `crates/store/src/migrations.rs` is their number
then, 103. From now on a new step leaves it alone. It is raised only when a step takes away or changes something
that an older release reads.

The result is `target/releases/openmind-1.2.0.tar.gz`. Whoever has the key can make a package that every installer
accepts.

#### The installer

`openmind-host` on npm is what people run. It is separate from the release, and has to go out again only when something
in `deploy/src` changed, a trusted key included. Raise `version` in `deploy/package.json` first.

```bash
npm run release:installer -- target/releases/openmind-0.1.4.tar.gz   # one file, ready for npm
npx --yes --package ./target/releases/openmind-host-0.1.4.tgz openmind-host --help   # does it start?
npm publish ./target/releases/openmind-host-0.1.4.tgz --access public                # only its owner, signed in
```

It opens the signed release that you name with the keys it trusts, and stops if it can't. So a wrong or damaged key is found
before anyone installs it. It also stops while something in `deploy` is not committed. With `--trial` in place of the release it
packs one that npm refuses to publish.

The account at npm needs two-factor sign-in. After the first time, set the package to
["Require two-factor authentication and disallow tokens"](https://docs.npmjs.com/requiring-2fa-for-package-publishing-and-settings-modification/):
whoever can publish it can change what every installer does.

#### The first release, in order

It is 0.1.4. The numbers before it were trials in one studio, signed with a throwaway key that no installer trusts.

| | Step | Who |
|---|---|---|
| 1 | [Make the key](#the-key), and give its public half. **Done on 2027-01-01** | Its owner |
| 2 | Open an account at [npm](https://www.npmjs.com/signup) with two-factor sign-in | Its owner |
| 3 | The public half into `deploy/src/trusted-keys.ts`, merged to `main`. **Done** | Anyone |
| 4 | On that `main`: `npm ci`, `rm -rf target/release-worker`, `release:steps` (it must change nothing), `release:build`, and `release:pack -- 0.1.4 docs/releases/0.1.4.md --upgrades-from 0.1.3` | Anyone |
| 5 | `release:sign`. It refuses a key that is not in `trusted-keys.ts` | The key's owner |
| 6 | `release:installer` with the signed release, and the look whether it starts | Anyone |
| 7 | `npm publish`, and the setting for two-factor sign-in. **Before the release:** the guide names `openmind-host`, and until it is ours anyone could take that name. Without a release it only says that it finds none | The owner of the npm account |
| 8 | The release on GitHub, below | With the owner's yes |
| 9 | In an empty folder: `npx openmind-host create …` in a test account | Anyone |
| 10 | The studio of the trial moves over: `npx openmind-host upgrade`, without `--trust`. An installation is not tied to a key: the installer checks each release anew | Whoever runs it |

```bash
gh release create v0.1.4 target/releases/openmind-0.1.4.tar.gz --repo lame/openmind \
  --target <commit of main> --title "Openmind 0.1.4" --notes-file docs/releases/0.1.4.md --latest
```

Never mark it as a pre-release: the installer takes what GitHub calls the latest, and that is never one. The file and the
tag keep these names, because the installer looks for them.

**The order was rehearsed on 2027-01-01** on a Mac, with a throwaway key that is deleted and two packages numbered 0.0.8 and
0.0.9. Packing, signing and the installer as npm runs it all worked. The installer refused a package signed with another key
and one with a changed file. The signed release, run locally with `wrangler dev` from the folder for the button, set up a new
studio. Not rehearsed: a release fetched from GitHub, `npm publish`, and `npx openmind-host` by its name alone. Those need the
real thing. Trial packages keep to numbers below 0.1.0, so that none is ever taken for a release.

To rehearse again: `make-key.ts` with the path of a file outside the repository, `release:pack -- 0.0.9 <notes>`,
`release:sign -- <folder> <that file> --trial`, `release:installer -- --trial`, and then `create`, `upgrade`, `doctor`, `move-in` or `propose` with
`--trust <public key file>`. Never put a throwaway key into `trusted-keys.ts`. Then delete the key, `target/releases` and `target/trial`.

#### The key

The private half is kept in 1Password. The tools hand it to 1Password's command line tool, `op`, and get it back from
there, through pipes only. So it is never in a file, in the arguments of a command, in the history of the shell or in
anything printed. While a tool runs, it is in the memory of that program.

**The key in use is `openmind-2027`.** Its public half is in `deploy/src/trusted-keys.ts`. The SHA-256 of that text, without a
line break, is `8f6ffb6c3d3604722ec6562256d08f98a5d1e7796dcb9479e384cdf507a774eb`, and a test checks it. The key's owner
compares it with their own file:

```bash
tr -d '\n' < ~/openmind-public-half.txt | shasum -a 256
```

Its owner made it by hand, on a Mac. No agent and no CI job does this or reads the key. These were the steps. For a second key, read [what is different](#another-key-later) first:

1. Install [`op`](https://www.1password.dev/cli/get-started/). In the 1Password app, under Settings, Developer, turn on
   "Integrate with 1Password CLI". [Linux](https://www.1password.dev/cli/app-integration/) needs a little more, and Windows does not work.
2. In 1Password, choose or make a vault that nobody else can open.
3. Open a new terminal window that no other program or agent uses. In an up-to-date `main`, after `npm ci`:

   ```bash
   node tools/release/make-key.ts "op://<vault>/<title>" > ~/openmind-public-half.txt
   ```

   With more than one 1Password account, first run `export OP_ACCOUNT=<sign-in address>`, here and before signing.
   1Password asks for permission and names the account: check that it is the right one. The tool makes the item,
   reads it back to be sure, writes the public half to the file and shows the reference to sign with,
   `op://<vault id>/<item id>/seed`. The reference is not secret, but it stays out of this repository.
4. Lock 1Password. That ends the permission. Otherwise everything started from that terminal window may read what
   your account can, until 10 minutes pass without use, or 12 hours in all.
5. The public half goes into `deploy/src/trusted-keys.ts` and its SHA-256 into the test beside it, with a pull request, and for the managed
   service into [`RELEASE_KEY`](managed-service.md). The repository for the button, below, takes the same file with `--trust`.
6. Keep 1Password's Emergency Kit in a safe place outside 1Password. Whoever loses the account loses the key, and
   installers then refuse new releases until people name a new key by hand.

To sign, use such a terminal window again, and lock 1Password afterwards. Approve a request from 1Password only when
you have just started one of these commands yourself: the request names the program that asks, not the item.

If `make-key` ends with an error after the item was made, delete that item and start again. Both tools also take the
path of a file outside the repository in place of the reference. That is for trials with throwaway keys; `release:sign` then also takes `--trial`.

#### Another key, later

Not needed until the key is lost, its owner changes, or someone else may have seen it. Nothing of this was tried yet.

1. Make it with the steps above, under another title in 1Password, and write its public half to **another file**. The
   command would overwrite the first one.
2. Put it into `deploy/src/trusted-keys.ts` **beside** the first, not in its place: an installer without the first key
   refuses every release that was signed with it. In the managed service it goes into `RELEASE_KEY_NEXT`.
3. Publish the installer with both keys at npm **before** the first release that is signed with the new one. An older installer
   refuses that release.
4. Take the old key out when no release that it signed is installed any more.

If someone else may have the old key, take it out at once, and say so where people look for releases: an installer on
somebody's computer trusts it until they use a newer one. Each copy made with the button keeps the key it was made with in
`openmind/release-key.json` and goes on accepting it, so its owner has to exchange that file by hand.

### The repository for the button

The small public repository that the "Deploy to Cloudflare" button copies is made from a signed package:

```bash
npm run release:button -- target/releases/openmind-1.2.0.tar.gz /path/to/new/folder \
  --trust /path/to/public-key.txt \
  --repository https://github.com/…/openmind-button \
  --keys-page https://…/keys.html
```

The folder must be new and empty. The command checks the signature, writes the release, its settings, the
workflow that proposes each new release, the README and `keys.html` for the keys page. Publish that folder as a
public repository, and publish `keys.html` beside it as a web page. The repository address goes in the button link
and in the README, and the keys page address goes in the two secret descriptions. Both must be plain `https://`
addresses. `openmind-host propose` later writes new releases into a copy of that repository, and its workflow opens
a pull request, or an issue where GitHub lets it open none. It never touches the workflow or the key: GitHub lets no
workflow change workflows, and a release must not exchange the key that it is checked with. On GitLab a person runs the
same command by hand.
