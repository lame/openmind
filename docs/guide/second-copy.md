# Keep a second copy outside Cloudflare

Openmind makes a backup each night, in your Cloudflare account. With this it also copies **every change to another company, usually within seconds**. So if somebody deletes the database or the backups, or the Cloudflare account is lost, everything can come back, up to the last moments before. It can also come back as it was at any moment of about the last three months.

Only sealed files go there. The other company can't read them, and neither can whoever finds the key: they open only with the root secret on your [recovery sheet](host-it-yourself.md#the-recovery-sheet).

> This was tried against a copy of Amazon on our own computers so far, and **not yet at Amazon itself**. Until it was, keep downloading a backup now and then, too.

## What you need

- An installation that you look after in a terminal (`npx openmind-host`).
- Your recovery sheet.
- An account at Amazon Web Services. Amazon charges for what is kept there and for each file that arrives.

**Use another email address and another password than for Cloudflare, and another second factor.** Whoever gets into one account must not get into the other. Give the account to somebody who would notice a message from Amazon.

## Set it up

1. Make the account at [aws.amazon.com](https://aws.amazon.com). If it asks for a plan, choose the **paid** one: an account on the free plan closes after some months, and then everything in it is gone. Turn on a second factor for it at once.
2. Save the file [`deploy/storage/amazon.yaml`](../../deploy/storage/amazon.yaml) of this repository on your computer, with the button **Download raw file** above its text. It describes everything that is needed.
3. At Amazon, choose the region in the corner at the top, such as **US East (N. Virginia)**. Open **CloudFormation**, then **Create stack**, **With new resources**. Choose **Upload a template file**, and the file.
4. Give it a name, such as `openmind-copy`, and the address that gets the warnings. Go on to the end. Say yes when it asks whether it may make a user. Wait until it says `CREATE_COMPLETE`.
5. Amazon sends an email to that address. Press **Confirm subscription** in it, or no warning ever comes.
6. Open the tab **Outputs**. It has the name of the bucket, the region and the name of the user.
7. Open **IAM**, then **Users**, and that user. Under **Security credentials**, press **Create access key**, and **Download .csv file**. If it asks what the key is for, choose **Application running outside AWS**.
8. Turn it on, with the two values from **Outputs**:

   ```
   npx openmind-host ledger-on --bucket <name> --region <region> --key-file <the .csv file>
   ```

   It asks for the root secret on your recovery sheet, to be sure that you have the right one. Then it tries each rule of the bucket. **Each line has to say `ok`.**
9. Delete the .csv file.
10. After a quarter of an hour, run `npx openmind-host doctor`. It says whether the first full copy is there.

Until the first hour is over, Amazon may send a warning that nothing arrives. It sends another email when it is well.

## What happens then

- Each file is locked for 90 days. Nobody can delete it before that, also you can't. Only closing the whole account at Amazon removes everything, some months later. So look after its sign-in, and keep its bills paid.
- Each week Openmind rebuilds the database from the files there and compares it. It also looks whether somebody marked a file that is still needed. If something is wrong, **System health** says so, and each owner gets an email.
- What a newer, proven copy has replaced is deleted there 90 days later. So a deleted client is gone from there after about 15 weeks, and after a restore up to 20.
- Amazon writes to you when nothing has arrived for four hours, and when more than one full copy was marked as replaced within a day.
- Pictures, clips and files of an import arrive there within about an hour after someone added them. Videos do not, so keep the originals.
- If a file is missing in your bucket at Cloudflare, it comes back from there by itself. If one is there but damaged, delete it in the bucket: then the good one comes back.

**Once a year,** and after each change of the bucket, try the rules again: `npx openmind-host ledger-on`.

If you move to another bucket, run step 8 again with the new one. Openmind notices it and sends a new full copy there. Keep the old bucket until the new one has passed its first weekly check. After that Openmind clears nothing there any more, so delete what is in it as soon as its locks are over, 90 days later: clients who were deleted can still be in it.

## Get everything back

**As it was at some moment,** while Openmind still runs:

```
npx openmind-host rebuild --at "2027-03-04 14:05"
```

It makes a backup of that moment and shows what it would bring back. Nothing of today changes until you restore it, with the command that it names.

**When Cloudflare is lost,** in a new account there:

1. Write the root secret from the recovery sheet to a file, such as `root.txt`, with nothing else in it.
2. Run:

   ```
   npx openmind-host create --near enam --root-secret root.txt
   npx openmind-host ledger-on --bucket <name> --region <region> --key-file <the .csv file>
   npx openmind-host rebuild
   ```

   For `--near`, take the region where most of the studio's people are, as in [Host it yourself](host-it-yourself.md). It can't be changed later. For the key, make a new one as in step 7 above, and delete the old one there.
3. Restore the backup, with the command that `rebuild` names. Then delete `root.txt`.
4. Pictures, clips and files of an import come back by themselves. That begins within an hour or so after the restore, and many large clips take longer. **System health** says so after three days if one is missing.

## Turn it off

Take `LEDGER_BUCKET`, `LEDGER_REGION`, `LEDGER_KEY_ID` and `LEDGER_KEY` away from the Worker at Cloudflare, under **Settings**, **Variables and Secrets**. Then delete the key at Amazon. **The files stay until their locks end, and the bucket until you empty it then.** Deleting the stack at Amazon does not delete the bucket.
