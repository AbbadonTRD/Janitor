<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/hero-dark.webp">
    <img src="docs/images/hero-light.webp" width="100%" alt="Janitor. Remove programs thoroughly and keep the rest up to date, in one window. For Windows 11.">
  </picture>
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Windows-11-0078D4?style=flat-square" alt="Windows 11">
  <a href="#download"><img src="https://img.shields.io/badge/download-test_version_0.5.1-15233F?style=flat-square" alt="Download the test version 0.5.1"></a>
  <img src="https://img.shields.io/badge/Rust_and_Tauri_2-15233F?style=flat-square" alt="Rust and Tauri 2">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-Apache_2.0-15233F?style=flat-square" alt="Apache License 2.0"></a>
  <img src="https://img.shields.io/badge/English,_Deutsch,_Français,_Italiano-15233F?style=flat-square" alt="English, German, French and Italian">
</p>

<p align="center">
  <a href="#download">Download</a> &nbsp;·&nbsp;
  <a href="#what-janitor-is">What it is</a> &nbsp;·&nbsp;
  <a href="#know-what-will-happen">How it works</a> &nbsp;·&nbsp;
  <a href="#removing-programs">Removal</a> &nbsp;·&nbsp;
  <a href="#leftovers">Leftovers</a> &nbsp;·&nbsp;
  <a href="#updates">Updates</a> &nbsp;·&nbsp;
  <a href="#new-apps">New apps</a> &nbsp;·&nbsp;
  <a href="#package-managers">Package managers</a> &nbsp;·&nbsp;
  <a href="#one-question-from-windows">Admin rights</a> &nbsp;·&nbsp;
  <a href="#where-it-stands">Status</a> &nbsp;·&nbsp;
  <a href="#something-went-wrong">Report&nbsp;a&nbsp;problem</a> &nbsp;·&nbsp;
  <a href="#build-it-yourself">Build</a>
</p>

Janitor keeps a Windows PC in order. You see every program, throw out what you no longer need, bring the rest up to date and get new apps. winget is always there, and 15 more package managers join in if you want them, from Scoop and Chocolatey to npm, pip and Homebrew.

> [!IMPORTANT]
> **This is a test version.** Janitor really removes programs. [Where it stands](#where-it-stands) says what has been tried and what has not. The pictures show the real interface. The installed programs, devices and versions in them are invented.

## Download

<table align="center">
  <tr>
    <td align="center">
      <br>
      <a href="https://github.com/AbbadonTRD/Janitor/releases/download/v0.5.1/Janitor-Setup-0.5.1.exe"><img src="docs/images/windows.svg" width="92" height="92" alt="Janitor for Windows"></a>
      <br><br>
      <strong>Windows 11</strong>
      <br>
      <sub>64 bit · Setup · 17 MB</sub>
      <br><br>
      <a href="https://github.com/AbbadonTRD/Janitor/releases/download/v0.5.1/Janitor-Setup-0.5.1.exe"><img src="docs/images/download.webp" width="356" alt="Download Janitor 0.5.1 for Windows 11"></a>
      <br><br>
      <a href="https://github.com/AbbadonTRD/Janitor/releases/tag/v0.5.1">Janitor 0.5.1</a> &nbsp;·&nbsp;
      <a href="CHANGELOG.md">What is new</a> &nbsp;·&nbsp;
      <a href="https://github.com/AbbadonTRD/Janitor/releases">All versions</a>
      <br><br>
    </td>
  </tr>
</table>

The button gets you `Janitor-Setup-0.5.1.exe`. You need Windows 11, 64 bit, and an account with admin rights. Windows asks for permission once while installing.

The file is [not signed yet](#code-signing-policy), so Windows may warn you about an unknown publisher. The [release page](https://github.com/AbbadonTRD/Janitor/releases/tag/v0.5.1) shows the SHA256 of the file, so you can check that you have the same one. If you would rather not trust a finished file, [build it yourself](#build-it-yourself).

## What Janitor is

Janitor is one app for a job that used to take three. Each of them gave it an idea:

- [Bulk Crap Uninstaller](https://github.com/Klocman/Bulk-Crap-Uninstaller) removes many programs in one go and finds what they leave behind.
- [UniGetUI](https://github.com/Devolutions/UniGetUI) keeps installed programs up to date, and has many package managers in one window.
- [winstall](https://winstall.app) is a website where you pick apps from the winget catalog. It gives you a command that installs all of them.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/origins-dark.webp">
  <img src="docs/images/origins-light.webp" width="100%" alt="From Bulk Crap Uninstaller: many programs in one go, entries without an uninstaller, and leftovers, each with a reason. From UniGetUI: all updates in one list, one click for all of them, Scoop, npm, pip and many more. From winstall: popular apps sorted by purpose, pick several and get them in one go, the whole winget catalog.">
</picture>

From winstall Janitor took only the basic idea: a page where you pick apps instead of hunting for installers. The rest happens inside Janitor. There is no command to copy, it installs what you picked and shows how far it is. Afterwards the same apps are in your list, with their updates and with a way to remove them again.

## Know what will happen

Removing a program is often a guess. Some go quietly, some open a window and wait for you behind another one, and some say they are gone when they are not. Janitor answers three questions, always in the same place.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/moments-dark.webp">
  <img src="docs/images/moments-light.webp" width="100%" alt="The right side of Janitor at three moments of the same removal. Before you click: Windows asks once, settings are saved, Windows makes a restore point, Voltra Hub opens a window, Janitor removes the other three. While it runs: Click Uninstall in the Voltra window, with a button that shows that window. When it is done: three programs are gone, Reel Room stayed because it was still open.">
</picture>

**What will happen?** Janitor looks at every program you picked before it touches one. You read whether Windows will ask, how much space the backup takes, and which programs open a window of their own. Until you click, nothing has changed.

**Does it need me now?** While it runs, the large line says what to do. If a vendor opens a window, Janitor names the button to click there, for the windows it knows. If that window or the question from Windows is hidden behind something else, Janitor says so and can bring it to the front.

**Did it work?** Janitor checks for itself and does not take the word of the uninstaller. Every program gets its own line. What stayed has a reason you can understand, and all of it is still in the history tomorrow.

Updates and new apps work the same way. You see first how often Windows will ask, and for new apps you can read the exact commands before you start.

## Removing programs

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/programs-dark.webp">
  <img src="docs/images/programs-light.webp" width="100%" alt="The program list with four programs selected. The right side shows step by step what will happen, with the button Remove 4 programs below.">
</picture>

Regular programs, Steam games and Store apps sit in one list. The column "On removal" tells you before you click whether a program goes away by itself or opens its own window.

- **The settings are saved first.** If the settings of a program cannot be saved, that program stays and you are told why.
- **Windows makes a restore point,** if system protection is on. It is a second way back, next to the backup of Janitor.
- **One program goes after the other.** You can stop after the current one at any time.
- **One failed try is not the end.** Janitor first lets a program go quietly. If that fails, it makes room where others hold its files and tries again, and then opens the window of the maker.
- **Nothing extra goes along unnoticed.** Before you click, Janitor names the programs that need the one you picked. If another one disappears with it, the result says so.
- **Dead entries go too.** Some programs are long gone and only their entry in the list is left. Janitor saves that entry and removes it. If only the uninstaller is missing, it does the same and then shows you the folder.

Everything is written down under "History". Once a program is installed again, its saved settings can be put back from there. Programs under Program Files are not saved themselves, they would be too large. A few apps live in the same folder as their settings, Telegram for example. Those are saved whole. A program that is still open is named before you click, and Janitor closes it first. If it does not close, for example because it asks about unsaved work, nothing starts and you read which one it is.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/history-dark.webp">
  <img src="docs/images/history-light.webp" width="100%" alt="The history with a removal, an update and an installation. The right side shows the programs of the removal and its backup.">
</picture>

## Leftovers

Many uninstallers leave something behind: a folder, a shortcut that leads nowhere, an entry that still wants to start with Windows. After a removal Janitor shows you what is still there.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/leftovers-dark.webp">
  <img src="docs/images/leftovers-light.webp" width="100%" alt="After the removal of Voltra Hub the right side shows what is still there. Its folder, a shortcut and a startup entry are surely part of it and ticked. The settings are listed below and not ticked. The button says Clear away 3 leftovers.">
</picture>

Each find comes with a reason you can check, and Janitor sorts them by how sure it is:

- **Surely part of it.** The folder of the program, or a shortcut to something that is gone. Only these are ticked for you.
- **Settings and sign-ins.** Leave them if you may want the program again.
- **Unclear.** The name fits, but something speaks against it. The folder may be named after the maker, and other programs use it too.
- **Stays untouched.** Something else still needs it, or it may hold files of your own. You cannot tick these at all.

What you clear away is not deleted. It moves into the backup, and the history brings it back to where it was, with the same permissions. Janitor never moves a program that is still running, and never overwrites something that has taken the place since.

If you cannot tell what an unclear find is, Janitor can ask your own AI: [Ollama](https://ollama.com) on your PC, or Claude or ChatGPT with your own key. It explains the find in a sentence or two. It ticks nothing and deletes nothing, and without an AI everything works the same.

## Updates

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/updates-dark.webp">
  <img src="docs/images/updates-light.webp" width="100%" alt="Updates from winget, npm, Scoop and uv in one list, each with its source, its current and its new version. A bar at the bottom shows the update that is running and how much of it is downloaded.">
</picture>

All updates are in one list, those of winget and those of every package manager you use. Each line says where it comes from, and one click installs them together. What you untick stays unticked next time. Packages of pip have a part of their own and are not ticked, because other packages may need exactly the old version. The bar at the bottom shows what is happening right now, also while you do something else in Janitor.

An update can fail for reasons that have nothing to do with you, so Janitor does not give up at the first one. It loads a download that broke off again, gets a fresh list when the maker has just swapped the file, and makes room when another program has files of the app loaded. If the app itself is still open, one click closes it and tries again. And if an installer takes the old version away and then fails, Janitor installs the new one. A file that is not the one winget promised is never installed. If none of that helps, you read why, and can open the installer itself or let Janitor remove the old version and install the new one.

When something goes wrong, you read the reason in plain words and get a button that helps.

## New apps

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/install-dark.webp">
  <img src="docs/images/install-light.webp" width="100%" alt="The page Install apps with six collections, and popular apps in groups below them. The collection Coding with AI is selected, and its five apps stand on the right.">
</picture>

The page opens with 217 well known apps, sorted into groups, and six collections that pick five apps with one click. These were chosen by hand. The rest is there too: "Whole catalog" has everything that winget has, about 17,700 apps in December 2026, and the search also asks every package manager that is switched on.

Not every one of them can be installed, and no tool can change that. Of 1,000 apps picked at random in December 2026, the file was missing at the address winget knows for 23, and 21 more did not answer as they should. Another 24 in the whole catalog have no version for Intel and AMD processors. When a file is gone, Janitor says so and opens the page of the maker, if winget knows one.

"Developer's Choice" is what the maker of Janitor picked: Zed, Claude and Claude Code, and some things that winget does not have. [Raylight](https://www.raylight.app), a design tool, runs in the browser, so a click opens it there. From GitHub come two apps, [Rustify](https://github.com/Davidonchik/rustify) and [Americas Launcher](https://github.com/isaac-btw/AmericasLauncher), and 14 packs of skills for Claude Code, such as [Superpowers](https://github.com/obra/superpowers), [GSD Core](https://github.com/open-gsd/gsd-core), the [Elephant Goldfish Model](https://github.com/google/elephant-goldfish-model) by Google and the [Security Audit](https://github.com/cloudflare/security-audit-skill) by Cloudflare. One click takes all of them, or you open the collection and choose. One more, Claude Mem, needs the setup of its maker, so a click opens its page. The list is fixed in [`rules/extras.json`](rules/extras.json).

> [!NOTE]
> Nobody checks what comes from GitHub, neither Microsoft nor Janitor. For the two apps Janitor only makes sure that the file is the one GitHub has. [Paper](https://paper.design), a design tool under Design, comes from the page of its maker and is installed only if the file has a valid signature of Lost Coast Labs, the company behind it. A skill can do whatever Claude Code can do on your PC. Look at the project first, every entry has a link to it.

One click installs everything you picked, without a PowerShell window. From then on Janitor also finds the updates for what came from winget or another package manager.

### Take your apps along

"App list" next to the search writes all your apps into one file. Open it on another PC, and Janitor shows what is missing there and installs it in one go. If a package manager is missing too, it comes first.

The file has the format of UniGetUI, so lists go both ways. Such a file can hold commands that run along with an installation. Janitor reads only names, sources and versions, never runs the commands, and tells you that there were some. Programs that no package manager knows cannot be in the list, and Janitor names them.

## Package managers

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/managers-dark.webp">
  <img src="docs/images/managers-light.webp" width="100%" alt="The page Package managers. Each one has a line with its logo, what it is for, how many packages it has here, and a switch. The right side says how Janitor gets Scoop.">
</picture>

Every package manager has a line and a switch. If one is missing, switching it on installs it. If you switch it off, its packages stay on your PC, and Janitor just leaves them alone.

| What for | Package managers |
|---|---|
| Apps | winget, Microsoft Store, Scoop, Chocolatey |
| Tools for developers | npm, pnpm, Bun, pip, uv, .NET Tool, Cargo, PowerShell Gallery, vcpkg |
| Linux on Windows | Homebrew, Snap, APT |

What they have installed stands under "Packages", and can be removed there. The same package from two of them is two lines, and each click changes only the one you meant.

- **The search asks all of them.** Every source has its own part of the results. If Scoop or Chocolatey has the same app as winget, it is one entry, and you choose on the right where it comes from.
- **Open registries are named as such.** Anybody may upload something to npm, PyPI, crates.io and some others, and nobody checks it first. Janitor says so before you install, and shows who made it and how often it was loaded.
- **Two wait for your yes.** Packages of Chocolatey may change everything on the PC, and asking Linux starts it. Those are off until you switch them on.
- **Some limits.** vcpkg has to be set up by hand, there is no installer for it. If you have no Linux yet, Janitor asks Windows to set up Ubuntu, and Windows may want a restart. Homebrew has to be in that Linux already. Scoop has no button to remove it, because it takes all its apps along.

## Free up space

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/space-dark.webp">
  <img src="docs/images/space-light.webp" width="100%" alt="The page Free up space with temporary files, browser caches, old installers and crash reports selected. Shaders of games and the recycle bin are not selected.">
</picture>

Temporary files, browser caches, old installers and crash reports can go. Each entry says what it is and what you will notice afterwards. Your documents, pictures and saved games are not touched. What you clear here is gone for good, so nothing happens without a second click.

## Drivers

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/drivers-dark.webp">
  <img src="docs/images/drivers-light.webp" width="100%" alt="The page Check drivers with graphics card, chipset, network and sound. A newer version is available for the graphics card.">
</picture>

Version and date for graphics, chipset, network and sound. If a newer version can be looked up, it is shown. Janitor does not install drivers itself, the button opens the program or the page of the vendor.

## One question from Windows

Windows asks for permission whenever a program changes something for the whole PC. With ten programs that can mean ten questions, and some of them hide behind other windows.

### The Janitor Helper

<img src="docs/images/helper.svg" width="72" height="72" alt="A key, the icon of the Janitor Helper">

Janitor itself runs without admin rights. When a removal, an update or a new app needs them, it calls the Janitor Helper, the one with the key. Windows asks once for the whole run, and in that window the helper is called `janitor-helper.exe`. Janitor shows the same key while Windows waits for your yes, and explains the helper in its settings.

The helper is kept narrow on purpose:

- It removes, updates and installs programs, puts leftovers into the backup and back, moves a file of a program aside when another one has it loaded and an update or a removal needs its place, and asks Windows for a restore point. That is all. For a new app it takes only the name of a package, in the official winget catalog or in Chocolatey. It never takes a command, a path or an argument from the app, it looks those up itself.
- It only starts uninstallers that no ordinary program on your PC could have replaced. For all others, Windows asks as usual.
- It clears away leftovers of the whole PC only if it noted before the removal that they belong to the program. Their backup lies in a folder that ordinary programs cannot change.
- It talks only to the Janitor it was installed with, opens no network port and ends by itself.

> [!NOTE]
> A few programs ask a second time on their own. Janitor cannot prevent that. When Windows is waiting for an answer in the background, Janitor says so, and brings the question to the front as soon as you come back to Janitor. Apps that install only for your own account do not need the helper.

## Where it stands

As of 27 December 2026 and version 0.5.1, everything planned for version 1 is built. Built does not mean proven, so here is the difference. "Tried" means it ran for real, on the PC of the developer or on a fresh Windows 11 that was thrown away afterwards.

| Part | Tried | Not yet |
|---|---|---|
| Program list, search, settings | on both | |
| Installing, updating and removing | on both, up to five programs in one run. 83 well known apps with builds of 0.4.0 on a fresh Windows Server 2025. What failed there was fixed, and most of it was tried again | very large programs, dozens at once, and removing Logitech G HUB and Windows Terminal to the end |
| Package managers | all of them through the installed Janitor on a fresh Windows Server 2025. It found a package, installed it, removed it and brought an old one up to date, and then the manager itself was asked. Some steps are missing by design or were not part of this: vcpkg has no updates here, apps of the Microsoft Store are only installed this way, and winget did not remove anything in this run. Janitor also set up pnpm, Bun, uv, Scoop and Ubuntu there, and took pnpm, Bun and uv away again. This was the file of version 0.5.1. **If you have 0.5.0, get the new one:** it still has the faults that came to light there, with Scoop, the Microsoft Store and Bun, see the [changelog](CHANGELOG.md). On the PC of the developer, 0.5.0 updated six packages of npm and uv | the same on Windows 11 with an ordinary account: on that server Janitor had the rights of an administrator from the start, and Windows never asked. Many packages at once, managers that have been in use for years, and a PC that has to restart before it can have Linux |
| App list | written and read again in tests | a real move to another PC, and a file from a real UniGetUI |
| Searching the whole catalog | 21 names on a fresh Windows Server 2025, the right app came first every time | |
| Apps from outside winget | Paper, Rustify and Americas Launcher installed, opened and removed on a fresh Windows Server 2025. All 14 collections of skills installed there by the code of Janitor, each at the first try, and Claude Code lists them | working with the skills. In an earlier run, fetching two collections from GitHub got stuck. Janitor tries again by itself now, but the last run did not need it. On a PC with an ARM processor, Janitor took the uninstaller of Americas Launcher for a broken one, and removing Paper left its program file behind. The first is fixed and not tried again, the second has no known cause yet. For ECC and Understand Anything, Claude Code says that it left out extra packages |
| Entries whose uninstaller is missing | removed, also those of the whole PC | |
| Backup and settings | Notepad++ removed, installed again, and its settings put back as they were | programs with many gigabytes of settings |
| Leftovers | found, cleared away and brought back with the same permissions | |
| Restore point | made by Windows before a removal | going back to one |
| Drivers | versions of AMD graphics and chipset match the AMD website | NVIDIA and Intel cards, and the buttons that open the program of a vendor |
| Freeing up space | cleared a few files | many gigabytes |
| Your own AI | a model on the same PC through Ollama | Claude and ChatGPT with a real key |
| Reporting a problem | a whole report with a picture, sent from the finished app without an account, also after a try without a connection | the bot writing an issue on the real GitHub, and sending a report with your own account |
| Installer | installs, updates an older version while it is open, removes, keeps or deletes your data | |

The fresh Windows 11 was tried in English and in German. It ran on an ARM processor, which runs Janitor through its built in translation. There winget may install the ARM version of an app next to the old one instead of replacing it, and the old one stays in the list of updates. On Intel and AMD, Janitor has run on the PC of the developer and on a fresh Windows Server 2025, which is close to Windows 11 but not the same. The French and Italian texts have not been read by a native speaker.

## Something went wrong

Please say so, this is what the test version is for. Click "Report a problem" at the bottom left in Janitor. You need no account for it.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/report-dark.webp">
  <img src="docs/images/report-light.webp" width="100%" alt="The page Report a problem with a short description and a picture of the program list. The right side says what becomes public and has the button Send, which needs no account. Below it are Use my GitHub account and Copy the report.">
</picture>

1. Write what happened.
2. Add a picture if it helps. Janitor takes it of its own window only, and you can cut it down to the part that matters.
3. Read the technical details that go along, word for word, or leave them out. They hold the versions of Janitor, Windows and winget, how the window looks, how the last run went, and recent errors. The names of programs and folders are left out.
4. Click "Send", and you get a number for the report. Until then nothing has left your PC.

A bot then puts your words and the technical details into the [issues](https://github.com/AbbadonTRD/Janitor/issues), without your name. Anyone can read them there. The picture and how to reach you go only to the maker of Janitor.

After a removal, an update or an installation that failed, "Report this" stands right beside the result. If you would like an answer, write down how you can be reached. That is up to you.

If you would rather write under your own name, "Use my GitHub account" opens the same report on GitHub with everything filled in. You paste the picture and send it yourself. If Janitor does not open at all, [write it here](https://github.com/AbbadonTRD/Janitor/issues/new/choose).

Ideas and questions belong in the [discussions](https://github.com/AbbadonTRD/Janitor/discussions). Especially useful: which program is hard to remove on your PC, and which window did it open?

## Roadmap

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/roadmap-dark.webp">
  <img src="docs/images/roadmap-light.webp" width="100%" alt="Roadmap: the list, updates, removal and leftovers work. Drivers work with AMD. AI, release and more sources are in testing.">
</picture>

| Stage | What belongs to it | Done when | State |
|---|---|---|---|
| **1. List** | All programs, search, settings, four languages | the list appears within one second and all settings survive a restart | done |
| **2. Updates and new apps** | Updates and new apps, the history | mixed updates run through with one question from Windows | done |
| **3. Removal** | Remove with a backup, check the result, put settings back | no program disappears without a verified backup, and one comes back with its settings | done |
| **4. Drivers** | The driver page | its versions match those of the vendor | done for AMD, NVIDIA and Intel need a PC that has them |
| **5. Leftovers** | Show leftovers with a reason for each, then clear them away | tests show that nothing unrelated disappears | done |
| **6. AI and release** | Your own AI, the finished installer | the installer works on a fresh Windows 11 | the installer does, Claude and ChatGPT have not been asked for real yet |
| **7. More sources** | Scoop, Chocolatey, npm, pip and others next to winget, and a list of apps to take along | each of them installs, updates and removes a package through Janitor on a fresh Windows | built, not tried through Janitor yet |

What comes next is people who try it. Their reports decide when version 1 is ready.

Scheduled updates and installing drivers are not part of version 1. There are no dates.

## Your data

The [privacy policy](PRIVACY.md) says what leaves your PC, when, and who gets it. In short:

- Janitor needs no account and sends neither statistics nor crash reports. A report about a problem goes out only when you send it yourself.
- It connects to winget and its sources, to Windows Update and to the driver pages of the vendors. It connects to GitHub, npmjs.com or the page of Paper only when you install something that comes from there.
- The package managers that are switched on ask their own registries, for example npmjs.com or pypi.org, also when Janitor opens and looks for updates. What you type into the search goes to all of them. The search in the Microsoft Store also tells Microsoft the region of your PC. Switch one off, and it is not asked.
- An AI joins only if you set one up, and is asked only when you click. Claude and ChatGPT then get the name of the program and, for each unclear find, its kind, place, size and at most 50 file names. What is in your files is never sent, and your user name is replaced first. With Ollama all of it stays on your PC.
- A report you send without an account goes to `issues.duneify.com`, a web space of the maker of Janitor. It holds what you see on the page before: your words, the picture, the technical details, and how to reach you if you wrote it down. It lies behind a password, and after 180 days it is deleted. A bot copies your words and the technical details, but never the picture or how to reach you, into the public issues on GitHub, without your name. An issue stays until it is deleted there. Your address on the internet is not kept with it, though the hosting company writes its usual logs. The code that takes the reports is in [`reports`](reports).
- A Janitor you build yourself knows no such address and offers GitHub instead.
- Backups stay on your PC.

## Technology

Written from scratch in Rust, with [Tauri 2](https://tauri.app) for the window and Svelte for the interface. Version 1 is meant for Windows 11, 64 bit, and an account with admin rights.

| Folder | What is in it |
|---|---|
| `core` | reads the list of programs, their icons and the settings |
| `removal` | plans a removal, follows it and notices foreign windows |
| `packages` | updates and new apps through winget and the other package managers |
| `safety` | backups, and the rules for what may never be touched |
| `devices` | graphics card, chipset, network and sound |
| `ai` | asks your own AI, if you set one up |
| `helper` | the part with admin rights |
| `app`, `ui` | the window and the interface in it |
| `setup` | installs and removes Janitor |
| `reports` | takes problem reports on a web space, for people without a GitHub account |
| `cli` | compares the list with the one of Bulk Crap Uninstaller |

The look is yours: light or dark brushed metal, any highlight color, and every area and column as wide as you need it.

## Build it yourself

You need Windows 11, [Rust](https://rustup.rs) with the Visual Studio C++ build tools, and [Node.js](https://nodejs.org) 24.

```powershell
cd ui
npm ci
npm run app
```

This checks the interface and builds `target\release\janitor.exe`. `npm run setup` builds the installer, `target\release\Janitor Setup.exe`. Without an installation the helper stays off, because any ordinary program could replace its file. Windows then asks for each program.

The installer of each release is built on GitHub with the [same commands](.github/workflows/build.yml). Before a release, it is installed on a fresh Windows Server 2025 there, and every page of Janitor is opened once. [Another run](.github/workflows/managers.yml) works with every package manager through the installed Janitor.

The tests in `removal` build a pretend uninstaller, `fake-uninstaller.exe`. Windows Defender may take it for malware and delete it, and those tests then fail.

> [!WARNING]
> Janitor really removes programs. Until version 1, try it on a PC or a virtual machine you can restore.

## Code signing policy

The files of Janitor are not signed yet. The project is applying for free code signing provided by [SignPath.io](https://signpath.io), certificate by [SignPath Foundation](https://signpath.org). Once that is granted, Windows shows SignPath Foundation as the publisher, and this will hold for every signed release:

- It is built on GitHub from the source in this repository, by [this workflow](.github/workflows/build.yml), and never on a private PC.
- Only the programs and the installer of Janitor are signed, nothing from others.
- The maintainer approves the signing of each release by hand.

Committer, reviewer and approver: [AbbadonTRD](https://github.com/AbbadonTRD). Changes from others come in as pull requests and are reviewed first.

[Privacy policy](PRIVACY.md)

## License

Janitor is free software under the [Apache License 2.0](LICENSE). You may use it, change it and pass it on, also in products you sell. Keep the license and the [notices](NOTICE), and mark what you changed.

Bulk Crap Uninstaller uses the same license, so the part that builds on it fits in without extra rules. The licenses of everything else that is built in are in [`licenses`](licenses).

## Credits

- [Bulk Crap Uninstaller](https://github.com/Klocman/Bulk-Crap-Uninstaller) by Marcin Szeniak, Apache License 2.0. Its rules for detecting and removing programs are the model for Janitor. Where code follows them, the file names its origin.
- [UniGetUI](https://github.com/Devolutions/UniGetUI) by Martí Climent, now maintained by Devolutions, MIT License. It is the model for handling updates and package managers, and the lists of apps have its format.
- [Scoop](https://scoop.sh). Its [installer](https://github.com/ScoopInstaller/Install), in the public domain, comes along unchanged in [`rules/scoop-install.ps1`](rules/scoop-install.ps1).
- [winstall](https://github.com/SplashtopInc/winstall), started by Mehedi Hassan and now maintained by Splashtop. The idea of picking apps on a page comes from there. Janitor contains none of its code.
- The logos on the install page belong to their owners. Many come from the makers themselves, others through [Dashboard Icons](https://github.com/homarr-labs/dashboard-icons) (Apache License 2.0), [svgl](https://github.com/pheralb/svgl) (MIT License), [selfh.st/icons](https://github.com/selfhst/icons) (CC BY 4.0), [Lobe Icons](https://github.com/lobehub/lobe-icons) (MIT License), [Simple Icons](https://simpleicons.org) (CC0 1.0) and the links in the database of UniGetUI. [The full list](ui/src/logos/README.md) names the source of each.

<sub>Janitor is an independent project and not affiliated with Bulk Crap Uninstaller, UniGetUI, Devolutions, winstall, Splashtop, Microsoft or the makers of the apps it lists. All names, logos and trademarks belong to their owners.</sub>
