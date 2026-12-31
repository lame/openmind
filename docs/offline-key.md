# The offline key

For whoever runs Openmind for other companies. Each company's backups open only with that company's root key. The control plane keeps a copy of every root key, sealed so that only one other key opens it: the offline key. **Whoever has the offline key and the sealed copies can open every company's backups. If the offline key is lost and a company's Worker is lost too, that company's backups are lost.**

It has two halves. The public half only seals. It goes into the control plane's settings, and anyone may see it. The private half opens. It is one line of 86 characters. It never goes on a server, into this repository, into a cloud folder, an email or a chat, and that includes a chat with an AI assistant. Type the commands below yourself, in a terminal window of your own.

The commands are for a Mac. They say `KEY1` and `KEY2` for two USB sticks: give yours these names in Finder first.

## 1. Make it

You need the two sticks, empty, paper, a pen, and about half an hour.

1. In this repository, with the network still on:

   ```bash
   cargo build --locked -p openmind-offline-key -p openmind-open-backup
   ```

2. Turn off Wi-Fi and unplug the network cable. Put both sticks in.
3. Make the key, straight onto the first stick:

   ```bash
   ./target/debug/openmind-offline-key make /Volumes/KEY1/openmind-offline-key.txt
   ```

   It prints a `name`, and a line that begins with `OFFLINE_KEY:`. Both are public. Copy them into a note. It does not show the private half.

## 2. Store it

1. Copy the file to the second stick, and check that copy. It must say `works`:

   ```bash
   cp /Volumes/KEY1/openmind-offline-key.txt /Volumes/KEY2/
   ./target/debug/openmind-offline-key check /Volumes/KEY2/openmind-offline-key.txt
   ```

2. Write the `name` line and the `key` line on paper, by hand: sticks fail after some years and paper does not. Do not print them, because the Mac keeps what it printed for a while. This shows the file and leaves nothing in the window when you press `q`:

   ```bash
   less /Volumes/KEY1/openmind-offline-key.txt
   ```

3. Check the paper. Type both lines from it into a new file **on the stick**, save with Ctrl-O and Enter, and leave with Ctrl-X. The check says so when a character is wrong. Then delete that file:

   ```bash
   nano /Volumes/KEY2/paper.txt
   ./target/debug/openmind-offline-key check /Volumes/KEY2/paper.txt
   rm /Volumes/KEY2/paper.txt
   ```

   Do not use TextEdit: it may save what you type on the Mac itself.
4. Close the terminal window, take both sticks out, and only then turn the network on again.
5. Keep them in two buildings. For example, one stick with the paper in a safe at home, and the other stick in a bank's safe or with a person you trust. Tell one person where they are, in case something happens to you.

If the private half was ever in a file on the Mac's own disk, on paper that you threw away, or on a screen that others saw, make a new key. Deleting a file does not surely remove it from such a disk or from Time Machine.

## 3. Put the public half in the settings

Paste all that stands after `OFFLINE_KEY:`, the name and the long text, as the value of `OFFLINE_KEY` in `crates/control/wrangler.jsonc`, and deploy the control plane. Without it, or with a wrong character in it, the control plane answers nothing, so no company can be made without a sealed copy.

## 4. Test opening a copy

Do this once with a made-up company before the first real one, again after every change of the offline key, and then once a year.

1. Make the company as in [Running the managed service](managed-service.md). When it runs, set it up, add something to it and let it make a backup.
2. Make a folder outside this repository and outside any cloud folder, because a company's data will lie in it for a moment:

   ```bash
   mkdir ~/openmind-key-test
   ```

3. Fetch the sealed copies with an operator's key. This file opens nothing by itself. It does name every company:

   ```bash
   curl -fsS -H "Authorization: Bearer $KEY" https://CONTROL-ADDRESS/v1/sealed-keys > ~/openmind-key-test/sealed-keys.json
   ```

4. Download one of the company's backups into that folder: the whole folder `backups/bak_...` of its bucket.
5. Build the two programs again, as in step 1 of part 1. Then turn the network off, put a stick in, and check:

   ```bash
   ./target/debug/openmind-offline-key check /Volumes/KEY1/openmind-offline-key.txt ~/openmind-key-test/sealed-keys.json
   ```

   Every company in `GET /v1/instances` that runs must have a line that ends with `opens (in use)`. A company may have other lines too, for keys that never arrived or were replaced at once.
6. Open the backup. Replace `harbour-yoga` with the company's name and `bak_...` with the folder's:

   ```bash
   ROOT_SECRET="$(./target/debug/openmind-offline-key open /Volumes/KEY1/openmind-offline-key.txt ~/openmind-key-test/sealed-keys.json harbour-yoga)" \
     ./target/debug/openmind-open-backup ~/openmind-key-test/bak_... > ~/openmind-key-test/everything.jsonl
   ```

7. Look into `everything.jsonl`: it is the company's data, readable. Then take the stick out, delete the whole folder, and turn the network on:

   ```bash
   rm -r ~/openmind-key-test
   ```

**After every new company,** fetch `sealed-keys.json` again and keep it outside this Cloudflare account and outside this repository. It is needed if the account itself is lost, together with a copy of the backups. When a company was deleted, delete the older files too: they still hold its copy.

## When something changes

- **A new offline key.** Make another one in the same way, change `OFFLINE_KEY`, and test it as in part 4. New companies are sealed to the new one. The copies made before still need the old one, so keep it. `check` says which copy needs which.
- **Someone saw the private half, or a stick is gone.** Make a new one at once. That protects new companies only. Whoever also has the sealed copies and a backup can open the older ones. So change the operators' keys and the Cloudflare token, and look who read the copies: `GET /v1/audit` lists each `sealed_keys.read`. Giving a company a new root key is not built yet.
- **The private half is lost everywhere.** The companies go on, because each has its own root key. Their sealed copies are worth nothing, and Openmind cannot make new ones for them yet. Take an export of each company.

## How a copy is sealed

With ML-KEM-1024 (FIPS 203), HKDF-SHA-256 and AES-256-GCM, so that a large quantum computer does not open it either. The exact form is written at the top of `crates/core/src/offline.rs`, so another program can open it too. A test opens a copy that OpenSSL sealed. A copy opens only under the name of its own company.
