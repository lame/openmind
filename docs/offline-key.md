# The offline key

For whoever runs Openmind for other companies. Each company's backups open only with that company's root key. The control plane keeps a copy of every root key, sealed so that only one other key opens it: the offline key. **Whoever has the offline key and the sealed copies can open every company's backups. If all copies of it are lost, a company whose Worker is lost too has lost its backups.**

It has two halves. The public half only seals. It goes into the control plane's settings and may be seen by anyone. The private half opens. It is one line of 86 characters, and it never goes on a server, into this repository, into a cloud folder, an email or a chat, and that includes a chat with an AI assistant. Type the commands below yourself, in a terminal of your own.

## 1. Make it

You need two empty USB sticks, a printer without a cloud service or a pen, and about 20 minutes.

1. In this repository, with the network still on:

   ```bash
   cargo build --locked -p openmind-offline-key
   ```

2. Turn off Wi-Fi and unplug the network cable. Put in the first stick. In what follows it is called `KEY1`; use the name of yours.
3. Make the key, straight onto the stick:

   ```bash
   ./target/debug/openmind-offline-key make /Volumes/KEY1/openmind-offline-key.txt
   ```

   It prints a `name` and a line that begins with `OFFLINE_KEY`. Both are public. Copy them into a note. It does not show the private half.

## 2. Store it

1. Copy the file to the second stick:

   ```bash
   cp /Volumes/KEY1/openmind-offline-key.txt /Volumes/KEY2/
   ```

2. Write the `name` and `key` lines on paper, or print the file. Sticks fail after some years and paper does not.
3. Check each stick, and the paper by typing it into a new file on a stick. It answers with the name and `works`, or says that a character is wrong:

   ```bash
   ./target/debug/openmind-offline-key check /Volumes/KEY2/openmind-offline-key.txt
   ```

4. Take both sticks out **before** you turn the network on again. If the text was ever in a file on the computer, delete that file and empty the trash.
5. Keep them in two buildings, for example one stick with the paper in a safe at home, and the other in a bank's safe or with a person you trust. Tell one person where they are, in case something happens to you.

## 3. Put the public half in the settings

Paste what stands after `OFFLINE_KEY:` as the value of `OFFLINE_KEY` in `crates/control/wrangler.jsonc`, and deploy the control plane. Without it the control plane answers nothing, so no company can be made without a sealed copy.

## 4. Test opening a copy

Do this once with a made-up company, before the first real one, and then once a year.

1. Make the company as in [Running the managed service](managed-service.md). When it runs, set it up, add something to it and let it make a backup.
2. Fetch the sealed copies. This needs an operator's key. The file holds nothing readable, so it may lie on the computer:

   ```bash
   curl -fsS -H "Authorization: Bearer $KEY" https://CONTROL-ADDRESS/v1/sealed-keys > sealed-keys.json
   ```

3. Download one of the company's backups, the whole folder `backups/bak_...` of its bucket.
4. Turn the network off, put in a stick, and check:

   ```bash
   ./target/debug/openmind-offline-key check /Volumes/KEY1/openmind-offline-key.txt sealed-keys.json
   ```

   Every company must have a line that ends with `opens (in use)`. Other lines of the same company are keys that were made for it and did not arrive.
5. Open the backup with it. Replace `harbour-yoga` with the company's name:

   ```bash
   ROOT_SECRET="$(./target/debug/openmind-offline-key open /Volumes/KEY1/openmind-offline-key.txt sealed-keys.json harbour-yoga)" \
     cargo run --offline -p openmind-open-backup -- ./bak_... > everything.jsonl
   ```

6. Look into `everything.jsonl`: it is the company's data, readable. Delete it, take the stick out, and turn the network on.

**After every new company,** fetch `sealed-keys.json` again and keep it in a place outside this Cloudflare account. It is needed if the account itself is lost, together with a copy of the backups.

## When something changes

- **A new offline key.** Make another one in the same way and change `OFFLINE_KEY`. New companies are sealed to the new one. The copies made before still need the old one, so keep it. `check` says which copy needs which.
- **The private half was seen by someone, or a stick is gone.** Make a new one at once. That protects new companies only. Whoever also has the sealed copies and a backup can open the older ones, so change the operators' keys and the Cloudflare token, and look who read the copies: `GET /v1/audit` lists each `sealed_keys.read`. Giving a company a new root key is not built yet.
- **All copies of the private half are lost.** Running companies go on, because each has its own root key. Their sealed copies are worth nothing, and Openmind cannot make new ones for them yet. Take an export of each company.

## How a copy is sealed

With ML-KEM-1024 (FIPS 203) and AES-256-GCM, so that a large quantum computer does not open it either. The exact form is written at the top of `crates/core/src/offline.rs`, and any program that knows both standards can open it. A copy opens only under the name of its own company.
