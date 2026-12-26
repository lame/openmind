# 22. Variables and secrets

An installation needs a few values from outside: the address its emails come from, the key of the service that sends offers. They used to be set at Cloudflare only, with a command. Now an owner or admin sees and sets them in the app, under **Settings, Variables and secrets**, separately for what is live, for all tests, and for one test deployment.

## Two environments, and many deployments

| Word | What it is |
|---|---|
| **live** | What visitors see. There is one live deployment |
| **test** | Every other deployment. At Cloudflare each is a Worker Preview, such as one for each pull request, with an address and a database of its own |
| **a test deployment** | One of these, by the name in its address: `pr-12` |

Feature flags use the same two words.

**Which value counts:**

| Asked for by | First | Then | Last |
|---|---|---|---|
| live | its own | | what it was given at Cloudflare |
| a test deployment | its own | that of all tests | what it was given at Cloudflare |

**A test deployment never gets a value that is live.** Otherwise someone who tries something out would write to real clients. Where nothing is set for tests, the test deployment goes without, and the screen says what then does not work.

This is the same for a self-hosted and a managed instance. A managed one has `live` only, unless we run a test deployment for it.

## Which variables there are

The list is closed: `Variable` in `core::variable`. A value that nothing reads would only look as if it did something. A new one is a line there, with the form its value must have, and its words in the web app. No migration is needed.

| Name | Secret | What for |
|---|---|---|
| `EMAIL_FROM` | no | Codes, bookings and receipts come from it |
| `MARKETING_FROM` | no | News and offers come from it |
| `RESEND_KEY` | yes | Opens the account that sends news and offers |

**Not here, on purpose:**

- `ROOT_SECRET` seals everything on this page, so it can't be kept behind itself. `SETUP_CODE` is needed before anyone can sign in. Both stay at Cloudflare.
- The keys of Stripe belong to a merchant, not to the installation. They stay under Payments.
- What a studio's own website reads. That site has its own server and its own settings.

## How they are kept

- **All of them are sealed**, also those that are no secret, with a key made from `ROOT_SECRET`. Each is sealed for its name and its place, so a row that is copied from live to test does not open there.
- **A secret is never shown again.** The page says that it is set, by whom and when. Events say which one changed, never the value.
- **With another `ROOT_SECRET`** the values do not open. The page says "Set it again", what was given at Cloudflare counts, and everything else goes on.
- Seeing the page needs `connections.edit`. Changing anything also needs a recent sign-in with all factors. No assistant and no API key can do either.
- A name from another release, after an upgrade was taken back, is left alone and not shown.

## How a value reaches a deployment

**Live** reads its own database when it wakes, and again after each change, so a change counts at once.

**A test deployment** has a database of its own, so it asks the live one:

1. It sends the key for tests and its name to `/api/v1/variables/for-test`, over a service binding. That is a call from one Worker to another inside Cloudflare, not over the internet.
2. The live one compares the key with the hash it keeps, notes that this deployment asked, and answers with the values for tests.
3. The test deployment keeps them in memory only, and asks again after five minutes. If there is no answer, it goes on with what it has and asks again a minute later.

Its name comes from its address. `pr-12-openmind-api.studio.workers.dev` and `pr-12.app.example.com` are both `pr-12`. Each upload has an address too, with an id in front, and counts as the same deployment. `DEPLOYMENT` can say the name where the address does not.

**The key for tests** opens the values for tests and nothing else. There is one for all test deployments. It is shown once, a new one stops the one before, and it can be taken back. Whoever can change the code of a test deployment can read what it gets, so put only accounts for tests there.

Cloudflare gives a changed setting only to Previews that are made afterwards. This way, those that run get it too.

The list keeps at most 500 test deployments, which is as many as Cloudflare allows. When it is full, the one that asked longest ago leaves, but never one with a value of its own.

## Setting up test deployments

Once for each installation:

```sh
npx wrangler r2 bucket create openmind-files-test
npx wrangler preview base-config secret put ROOT_SECRET   # another one than the live one has
npx wrangler preview base-config secret put SETUP_CODE
npx wrangler preview base-config secret put TEST_KEY      # from the page, under "All tests"
```

Then `npx wrangler preview --name pr-12` makes one. The part `previews` of `crates/api/wrangler.jsonc` says what each has: `TEST_OF`, which makes it a test deployment, and `LIVE`, the way to the live one. An installation whose Worker has another name writes that name in both.

## Not tried yet

`tests/worker/variables.test.ts` runs a live and a test Worker in Cloudflare's own runtime on our machine, joined as they would be there. Previews themselves need an account at Cloudflare. What is open stands in [13](13-open-points.md).
