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
| `GOOGLE_APP_ID` | no | The app registered with Google, to connect apps of Google (section 23) |
| `GOOGLE_APP_SECRET` | yes | The same |
| `MAILCHIMP_APP_ID` | no | The app registered with Mailchimp. A pasted key works without it |
| `MAILCHIMP_APP_SECRET` | yes | The same |
| `MINDBODY_APP_KEY` | yes | Given by Mindbody to a developer, to read a studio that moves here ([section 8](08-import.md)) |
| `RESEND_NEWS_KEY` | yes | Shows that news of what became of an email is from Resend |
| `CLOUDFLARE_ACCOUNT_ID` | no | The account at Cloudflare with the videos and the live rooms ([section 26](26-video-live.md)) |
| `TURNSTILE_SITE_KEY` | no | Names the check for robots of Cloudflare Turnstile to the browser |
| `TURNSTILE_SECRET_KEY` | yes | Asks Cloudflare whether an answer of the check is a person's |
| `STREAM_TOKEN` | yes | Keeps and plays the videos |
| `REALTIME_TOKEN` | yes | Makes the rooms of webinars and meetings, and lets people in |
| `SES_KEY_ID`, `SES_SECRET_KEY` | yes | Open the account at Amazon that sends news and offers |
| `SES_REGION` | no | Where that account sends from, such as `us-east-1` |
| `SES_NEWS_KEY` | yes | Shows that news of what became of an email is from Amazon. The studio makes it up: 32 letters or more |

With `MARKETING_FROM` and the first three of Amazon, news and offers go through Amazon SES, also when `RESEND_KEY` is set. Without one of those three they go through Resend, with `MARKETING_FROM` and `RESEND_KEY`. What is given at Cloudflare has to look right too. Otherwise it does not count, and the log says which one.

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

**Live** reads its own database when it wakes, and again after each change, so a change counts at once. Emails that are going out at that moment, up to a few batches of a campaign, finish with the value before.

**A test deployment** has a database of its own, so it asks the live one:

1. It sends the key for tests and its name to `/api/v1/variables/for-test`, over a service binding. That is a call from one Worker to another inside Cloudflare, not over the internet.
2. The live one compares the key with the hash it keeps, notes that this deployment asked, and answers with the values for tests.
3. The test deployment keeps them in memory only, and asks again after five minutes. If there is no answer, it goes on with what it has and asks again a minute later. After it slept it has nothing, so until the first answer it sends nothing, and what waits goes out later. If its key is refused, it goes on with what Cloudflare gave it.

`DEPLOYMENT` says its name. Without that, the name comes from the first address it is opened at: `pr-12-openmind-api.studio.workers.dev` and `pr-12.app.example.com` are both `pr-12`. That can go wrong, because each upload has an address too, and at `workers.dev` that one holds only an id: `a1b2c3-openmind-api.studio.workers.dev`. So give the name, as below.

**The key for tests** opens the values for tests and nothing else. There is one for all test deployments, and each says its own name. So whoever has the key, or can change the code of one test deployment, can read what is set for every one of them. Put only accounts for tests there. The key is shown once, a new one stops the one before, and it can be taken back.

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

They also need an address, or a Preview has none. Either `"preview_urls": true` in `crates/api/wrangler.jsonc`, which also opens an address for each upload of the live one, or a domain for them in `routes`, with `"custom_domain": true`, `"previews_enabled": true` and `"enabled": false`. Then `npx wrangler deploy` once. Anyone can open these addresses, unless Cloudflare Access stands before them.

This makes one, and tells it its name:

```sh
npx wrangler preview --name pr-12 --var DEPLOYMENT:pr-12
```

A new key reaches only Previews that are made afterwards. One that is there gets it with `npx wrangler preview secret put TEST_KEY --name pr-12`.

The part `previews` of `crates/api/wrangler.jsonc` says what each has: `TEST_OF`, which makes it a test deployment, and `LIVE`, the way to the live one. An installation whose Worker has another name writes that name in both.

## Not tried yet

`tests/worker/variables.test.ts` runs a live and a test Worker in Cloudflare's own runtime on our machine, joined as they would be there. Previews themselves need an account at Cloudflare. What is open stands in [13](13-open-points.md).
