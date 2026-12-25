# The receiver of reports

Janitor can send a problem report by itself, so that nobody needs a GitHub account for it. This folder receives the
reports and shows them to one person, behind a password. It needs web space with PHP 8.1 or newer and HTTPS, and no
database.

A Janitor that was built without an address knows nothing about this and offers GitHub and copying, as before.

## Set it up

1. Make a folder on your web space, for example `reports`, and upload these files into it: `send.php`, `inbox.php`,
   `shared.php`, `github.php`, `config.example.php` and `.htaccess`. The folder `tests` stays at home.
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

Every report says where it stands on its way to GitHub. If GitHub did not take one from the bot, or never answered, "Write the
issue yourself" opens GitHub in your own browser with the words and the technical details filled in. Nothing is published
before you press the button there. The contact and the picture never go along: if the picture may be public, drag it into the
issue. "Done" moves a report to the archive, and "Delete" removes it for good. Both also keep one that is still waiting from
becoming an issue.

## A bot that writes the issues

On the page "GitHub" of the inbox you can make a bot of your own. From then on every new report becomes a public issue by
itself, with the words and the technical details. The bot stands there as the author, so neither the person needs an account
nor does your name stand above the words of a stranger. The contact and the picture stay in the inbox, and the issue does
not say where that is.

1. Sign in to GitHub in the same browser, then click "Make the bot on GitHub". GitHub shows its name, which you can change,
   and you agree.
2. GitHub asks where the bot may write. Choose "Only select repositories" and only the one from `config.php`.

That is all. The bot is a GitHub App that only you can use and that can do nothing but issues. GitHub hands its key straight
to your server, where it lies in the data folder and is never shown. For every report the server asks for a second key that
works for one hour and only in this repository.

A report only becomes public if the Janitor that sent it told the person so. Reports from a Janitor without that sentence
stay in the inbox. The words are shown as plain text, so nobody can call people, set links or load pictures with them. By
default 30 issues are made in a day. What comes in after that waits until the next one, and the inbox says so.

A report never waits for GitHub: it is kept first, and the issue follows. If something is wrong, the inbox says what, and the
reports that are waiting follow as soon as it works again. While GitHub is out of order it is asked at most every five
minutes, or when you open the inbox. If it goes silent in the middle of an issue, the bot does not send that one again: one
too few is better than two of the same.

"Disconnect" throws the key away. Delete the bot on GitHub too, in the developer settings of your account. If a report should
not be public, delete its issue on GitHub.

## What is kept

- The words, the technical details, the picture and the contact, if the person gave one, with a number and the time.
- After 180 days a report is deleted, read or not. This happens whenever a report arrives or somebody opens the inbox. If
  neither happens for a long time, old reports stay until then. An issue on GitHub stays until you delete it there.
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
