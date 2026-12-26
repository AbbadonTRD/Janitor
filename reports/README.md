# The receiver of reports

Janitor can send a problem report by itself, so that nobody needs a GitHub account for it. This folder receives the
reports and shows them to one person, behind a password. It takes the reports of several apps and keeps them apart. It needs
web space with PHP 8.1 or newer and HTTPS, and no database.

A Janitor that was built without an address knows nothing about this and offers GitHub and copying, as before.

## Set it up

1. Make a folder on your web space, for example `reports`, and upload these files into it: `send.php`, `inbox.php`,
   `nothing.php`, `shared.php`, `github.php`, `apps.php`, `config.example.php`, `.htaccess` and `.user.ini`. The folder `tests` stays at home.
2. Rename `config.example.php` to `config.php`.
3. Look at the line `'data'` in it. This is where the reports are kept, and it must be a folder that no browser can open,
   so outside of `public_html`. The line as it stands fits if `reports` lies directly in `public_html`. If you give the receiver
   an address of its own, for example `issues.your-domain`, and put the files right into its `public_html`, change `2` in it to `1`.
   Otherwise write the whole path, beginning with `/`. The file manager of your hosting shows it. The folder itself is made for you. If the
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

## Several apps

`apps.php` is the list of the apps, each with a short name, the name to show and its repository on GitHub. Change it if you
run a receiver of your own. An app sends its short name along with every report, for example `"app": "viebbook"`, and the
issue goes into the repository that stands behind it in the list. A report from an app that is not in the list is refused, so
nobody can send something into another repository from outside. A report without a short name counts as one from the first app.

To add an app: write it into `apps.php`, let the bot into its repository, and have the app send this with a POST as JSON to
`send.php`. Everything except `text` can be left out.

| Field | What it is |
| --- | --- |
| `app` | The short name from `apps.php` |
| `title`, `text` | What the person wrote |
| `rest` | Technical details |
| `contact` | How to reach the person. Only the inbox shows it |
| `picture` | A PNG in Base64. Only the inbox shows it |
| `public` | `true` if the app has told the person that the words and the details become public. Otherwise no issue is made |

Upload a new `apps.php` before an app with a new short name goes out. Until then its reports are refused.

## The inbox

Every report says where it stands on its way to GitHub. If GitHub did not take one from the bot, or never answered, "Write the
issue yourself" opens GitHub in your own browser with the words and the technical details filled in. Nothing is published
before you press the button there. The contact and the picture never go along: if the picture may be public, drag it into the
issue. "Done" moves a report to the archive, and "Delete" removes it for good. Both also keep one that is still waiting from
becoming an issue.

## A bot that writes the issues

On the page "GitHub" of the inbox you can make a bot of your own, one for all apps. From then on every new report becomes a
public issue in the repository of its app, with the words and the technical details. The bot stands there as the author, so neither the person needs an account
nor does your name stand above the words of a stranger. The contact and the picture stay in the inbox, and the issue does
not say where that is.

1. Sign in to GitHub in the same browser, then click "Make the bot on GitHub". GitHub shows its name, which you can change,
   and you agree.
2. GitHub asks where the bot may write. Choose "Only select repositories" and the ones from `apps.php`. You can add
   more later in the settings of the bot.

That is all. The bot is a GitHub App that only you can use and that can do nothing but issues. GitHub hands its key straight
to your server, where it lies in the data folder and is never shown. For every report the server asks for a second key that
works for one hour and only in the repository of that app. If the bot may not write in one of them, the inbox names the app,
and the reports of the others go on.

A report only becomes public if the app that sent it told the person so. All others stay in the inbox. The words are shown as plain text, so nobody can call people, set links or load pictures with them. By
default 30 issues are made in a day, for all apps together. What comes in after that waits until the next one, and the inbox says so.
Of one sender, three reports in a day become issues by themselves. The others wait in the inbox until you let them through.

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
are kept in all. The last three are in `config.php`. Once half of the 300 MB is used, only the words of a report are kept and
not its picture. After three wrong passwords the next try has to wait, longer each time.

If your web space sits behind a service such as Cloudflare or the CDN of your hosting, all senders may look like one to it,
and then the 10 in an hour count for everybody together, and so do the wrong passwords: a stranger could keep you out of
your own inbox. Switch that service off for this address.

## Safety

- Only `send.php` and `inbox.php` answer. Every other file is refused, and nothing says which programs run on the server.
- Every answer has the headers that browsers know for this: HTTPS only (HSTS), nothing loaded from anywhere (CSP), no frames, no
  referrer, no camera or the like, and closed to other pages.
- A report is read as JSON and never run. A picture has to be a whole PNG, and it is not opened or changed on the server.
- Signing in does not use the sessions of PHP. In November 2026 those had a hole through which strangers could run code
  (CVE-2026-126714). A session here is a line of JSON, and its cookie only counts for this address.
- PHP itself has to be up to date, and that is up to your hosting. In December 2026 this meant 8.3.38, 8.4.29 or 8.5.14.
- Give the receiver an address of its own that no other site shares.
- Most hostings run all sites of one account as the same user. Whoever breaks into one of them can then read the data of the
  others, this one included. So put nothing next to it that runs programs of its own, such as WordPress. Plain pages are fine.

`bash reports/tests/live.sh https://your-domain/reports` looks at your receiver from outside and says what is missing. It changes
nothing there.

## Move it or switch it off

To move it, copy this folder and the data folder, and change `'data'` in `config.php`. The address is built into Janitor, so
a new one needs a new version. Until everybody has that, leave the old one running.

To switch it off, delete `send.php`. Janitor then says that nothing is taken right now and still offers GitHub.

## Tests

`bash reports/tests/run.sh` tries every rule against a PHP server that only this machine can reach. It needs Linux, PHP and
curl. `tests/live.sh` looks at one that is really running. `tests/from-app.json` holds exactly the bytes that Janitor sends. After a change to that format, write it anew with
`JANITOR_WRITE=1 cargo test -p janitor-core receiver`.
