# The receiver of reports

Janitor can send a problem report by itself, so that nobody needs a GitHub account for it. This folder receives the
reports and shows them to one person, behind a password. It needs web space with PHP 8.1 or newer and HTTPS, and no
database.

A Janitor that was built without an address knows nothing about this and offers GitHub and copying, as before.

## Set it up

1. Make a folder on your web space, for example `reports`, and upload these files into it: `send.php`, `inbox.php`,
   `shared.php`, `config.example.php` and `.htaccess`. The folder `tests` stays at home.
2. Rename `config.example.php` to `config.php`.
3. Look at the line `'data'` in it. This is where the reports are kept, and it must be a folder that no browser can open,
   so outside of `public_html`. The line as it stands fits if `reports` lies directly in `public_html`. Otherwise write the
   whole path, beginning with `/`. The file manager of your hosting shows it. The folder itself is made for you. If the
   place is wrong, `inbox.php` says so and nothing is received.
4. Open `https://your-domain/reports/inbox.php`. It asks for a new password and turns it into one line. Put that line into
   `config.php` in place of the one that begins with `'password'`. The password cannot be read from it.
5. Open `inbox.php` again and sign in. Until then no report is taken.
6. Build Janitor with the address of `send.php`. In Git Bash, in the folder `ui`:

   ```sh
   JANITOR_REPORTS=https://your-domain/reports/send.php npm run setup
   ```

   Only an address that begins with `https://` counts. It must be the final one, because Janitor follows no redirect: if
   your domain leads to the same with `www`, take that one.
7. Send a report from that Janitor and look for it in the inbox.

A forgotten password: put `'password' => '',` back into `config.php` and go on with step 4. All reports stay.

## The inbox

"Open as GitHub issue" opens GitHub in your own browser with the words and the technical details filled in. Nothing is
published before you press the button there. The contact and the picture never go along: if the picture may be public, drag
it into the issue. "Done" moves a report to the archive, and "Delete" removes it for good.

## What is kept

- The words, the technical details, the picture and the contact, if the person gave one, with a number and the time.
- After 180 days a report is deleted, read or not. This happens whenever a report arrives or somebody opens the inbox. If
  neither happens for a long time, old reports stay until then.
- The address of the sender is not written down. For the limits a code is made from it, with a key that changes every day.
- Your hosting has its own logs, which usually contain addresses, and its own backups, in which a deleted report may live
  on for a while. Neither can be changed from here.

## Limits

A report may have 6 MB. By default 10 reports are taken from one sender in an hour, 200 from everybody in a day, and 300 MB
are kept in all. The last three are in `config.php`. After three wrong passwords the next try has to wait, longer each time.

If your web space sits behind a service such as Cloudflare or the CDN of your hosting, all senders may look like one to it,
and then the 10 in an hour count for everybody together. Switch that service off for this address, or set `'per_hour'`
higher.

## Move it or switch it off

To move it, copy this folder and the data folder, and change `'data'` in `config.php`. The address is built into Janitor, so
a new one needs a new version. Until everybody has that, leave the old one running.

To switch it off, delete `send.php`. Janitor then says that nothing is taken right now and still offers GitHub.

## Tests

`bash reports/tests/run.sh` tries every rule against a PHP server that only this machine can reach. It needs Linux, PHP and
curl. `tests/from-app.json` holds exactly the bytes that Janitor sends. After a change to that format, write it anew with
`JANITOR_WRITE=1 cargo test -p janitor-core receiver`.
