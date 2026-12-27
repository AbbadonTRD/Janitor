# Changelog

What changed in each version of Janitor, the newest first. What has been tried and what has not is in the [README](README.md#where-it-stands).

## 0.5.1, 27 December 2026

Every package manager has now been worked with for real, through the installed Janitor on a fresh Windows Server 2025. This version fixes what came to light there. It is still a test version.

- Skills for Claude Code: gstack and Skills for Real Engineers are gone.
- A [privacy policy](PRIVACY.md) and a [code signing policy](README.md#code-signing-policy).
- Every file says that it belongs to Janitor, also the installer.
- **Scoop:** apps that a new Scoop installed were missing from the list, and installing one ended with "nothing has changed" although it was there. Scoop gave two of its files other names in September 2026, and Janitor now knows both.
- **Bun:** without any packages it no longer shows "Does not answer".
- **Microsoft Store:** installing an app ended with "nothing has changed" although it had arrived, its description stayed empty, and a list of apps did not notice that you have it already. Janitor asked for it in a way that the Store does not answer. An app that brings several programs has its own name in the list, not that of the first one.
- **PowerShell Gallery:** if somebody else has signed the new version of a package, Windows PowerShell refuses the update. Janitor now says so in plain words.

## 0.5.0, 27 December 2026

The first version you can download. It is still a test version. The new package managers have passed their tests, but nobody has used them through Janitor on a real PC yet.

### New

- **15 more package managers next to winget:** Microsoft Store, Scoop, Chocolatey, npm, pnpm, Bun, pip, uv, .NET Tool, Cargo, PowerShell Gallery, vcpkg, and Homebrew, Snap and APT in the Linux that Windows can have. Each has a switch. If one is missing, switching it on installs it. Homebrew and vcpkg have to be there already.
- **One search for all of them.** Every source has its own part of the results. If Scoop or Chocolatey has the same app as winget, you choose where it comes from.
- **One list of updates**, whichever package manager they come from. What a package manager has installed stands under "Packages" and can be removed there.
- **App lists.** Write the apps of a PC into a file, open it on another PC and install what is missing there. The file has the format of UniGetUI.
- **The whole catalog of winget**, about 17,700 apps, and 217 well known ones sorted into groups, each with its real logo.
- **Developer's Choice:** Zed, Claude, Claude Code, Raylight, Rustify, Americas Launcher, and the skills for Claude Code as one collection.
- **Reports without an account become public issues here.** A bot writes them, without your name. The picture and how to reach you go only to the maker of Janitor.

### Better

- **Updates find their way when the first try fails.** Janitor moves files aside that other programs have open, loads a download that broke off again, gets a fresh list of winget when a file has changed, and fetches what an app needs for the whole PC.
- **Removing closes what is still open first**, and names it before.
- **When the maker has taken a file away**, Janitor says so and opens the page of the maker, if winget knows one.
- **Programs that do not name their version** get their updates too.

### Fixed

- 39 apps with unusual names in the catalog of winget could not be started at all.
- 5 apps that want to be told a folder, such as Battle.net, failed. Janitor names one now.
- An app that winget does not recognize after the installation was reported as "had no effect".
- An uninstaller that hands over to a copy of itself was taken for finished too early.

### Changed

- The reports go to `issues.duneify.com`.
- Skills for Claude Code: I have ADHD, Elephant Goldfish Model, Security Audit and Emil Kowalski Motion are new. Caveman and Last 30 Days are gone.

## 0.4.0, 25 December 2026

Only as source code, without a download.

- Leftovers: what a removed program leaves behind, with a reason for each find. What you clear away moves into the backup.
- Restore points before a removal, and entries whose uninstaller is missing.
- Your own AI explains unclear finds: Ollama, Claude or ChatGPT.
- Reports about problems from inside Janitor, also without an account.
- An installer of its own.

## 0.3.0 and earlier, December 2026

Only as source code: the list of programs, updates and new apps through winget, removing with a backup, the driver page, the helper with one question from Windows, and four languages.
