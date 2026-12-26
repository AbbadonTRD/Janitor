# Security

Please do not write about a security hole in the issues or the discussions, where everybody can read it. [Report it privately](https://github.com/AbbadonTRD/Janitor/security/advisories/new) instead. Only the maintainer sees it, and you can talk about it there until it is fixed.

Write down the version of Janitor, what somebody could do with the hole, and the steps to see it.

Only the newest version gets fixes.

These parts matter most:

- `helper`, which runs with administrator rights and does what the window asks for
- `removal` and `safety`, which decide what is deleted and keep the backup
- `setup`, the installer
- `reports`, the code behind `issues.duneify.com`. Please try things on your own copy and not on the live server, other people send their reports there.
