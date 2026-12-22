<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/hero-dark.webp">
    <img src="docs/images/hero-light.webp" width="100%" alt="Janitor. Remove programs thoroughly and keep the rest up to date, in one window. For Windows 11.">
  </picture>
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Windows-11-0078D4?style=flat-square" alt="Windows 11">
  <img src="https://img.shields.io/badge/status-stage_1_in_progress-15233F?style=flat-square" alt="Status: stage 1 in progress">
  <img src="https://img.shields.io/badge/Rust_and_Tauri_2-15233F?style=flat-square" alt="Rust and Tauri 2">
  <img src="https://img.shields.io/badge/English,_Deutsch,_Français,_Italiano-15233F?style=flat-square" alt="English, German, French and Italian">
</p>

<p align="center">
  <a href="#why">Why</a> &nbsp;·&nbsp;
  <a href="#how-removal-works">Removal</a> &nbsp;·&nbsp;
  <a href="#leftovers-with-evidence">Leftovers</a> &nbsp;·&nbsp;
  <a href="#updates-and-new-apps">Updates</a> &nbsp;·&nbsp;
  <a href="#your-data">Your data</a> &nbsp;·&nbsp;
  <a href="#roadmap">Roadmap</a>
</p>

> [!IMPORTANT]
> **There is nothing to download yet.** The design is done and the first stage is being built. This page describes what version 1 is meant to do. The pictures come from the clickable prototype, and the installed programs in them are invented.

Janitor is meant to be the one app that keeps your PC in order. You see every program, throw out what you no longer need and bring the rest up to date.

## Why

[Bulk Crap Uninstaller](https://github.com/Klocman/Bulk-Crap-Uninstaller) removes many programs in one go and finds what they leave behind. [UniGetUI](https://github.com/Devolutions/UniGetUI) keeps programs up to date and installs new ones. Both are good at what they do. Janitor brings the two jobs together in one window.

It also takes on a problem of its own. Some uninstallers open their own window, then another one, and nobody tells you whether you are clicking the right thing. Janitor does.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/origins-dark.webp">
  <img src="docs/images/origins-light.webp" width="100%" alt="From Bulk Crap Uninstaller: many programs in one go, leftovers after removal, entries without an uninstaller. From UniGetUI: all updates in one list, new apps through winget, search the whole catalog. New in Janitor: Windows asks once at the start, guidance for foreign windows, a backup before every deletion.">
</picture>

## The list

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/programs-dark.webp">
  <img src="docs/images/programs-light.webp" width="100%" alt="Program list with six programs selected. The right side shows step by step what will happen during removal.">
</picture>

Everything that is installed sits in one list: regular programs, Steam games and Store apps. The column "On removal" tells you before you click whether a program goes away by itself or opens its own window.

Janitor is a normal window. Drag its areas and columns as wide as you need them.

## How removal works

1. **You select and click once.** The right side shows the whole plan before anything happens.
2. **Windows asks once.** After that, one program after the other is removed.
3. **The backup comes first.** If the settings of a program cannot be backed up, that program stays and you are told why.
4. **When a vendor opens its own window, Janitor tells you what to click there.** For windows it knows, it names the button.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/foreign-window-dark.webp">
  <img src="docs/images/foreign-window-light.webp" width="100%" alt="A vendor opens its own window. The right side says in large type: Click Uninstall in the Voltra window.">
</picture>

> [!NOTE]
> A few programs ask for admin rights a second time on their own. Janitor cannot prevent that. Where it can be known in advance, the plan says so.

Changed your mind? Bring a program back under "History". Janitor installs it again through winget and puts your settings back. If winget does not have it, you install it yourself and the settings are waiting for you. The folders of programs and games are not part of the backup, they would be too large.

## Leftovers with evidence

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/leftovers-dark.webp">
  <img src="docs/images/leftovers-light.webp" width="100%" alt="Leftovers in groups: definitely belongs to it, settings and logins, unclear. Every find comes with a reason.">
</picture>

Removing a program often leaves folders and entries behind. For every find, Janitor shows why it should belong to the program. Only finds with clear evidence are ticked. The app never cleans up in your pictures and documents.

Whatever you clear away goes into the backup first and can be brought back.

## Updates and new apps

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/updates-dark.webp">
  <img src="docs/images/updates-light.webp" width="100%" alt="Nine updates in one list with their current and new version.">
</picture>

All winget updates are in one list, and one click installs them together. What you deselect stays deselected.

The page "Install" offers 40 popular apps, sorted into groups. That helps most on a new PC. If something is missing, search the whole winget catalog.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/install-dark.webp">
  <img src="docs/images/install-light.webp" width="100%" alt="The page Install with popular apps, grouped into browsers, communication and media. Three are selected.">
</picture>

## What else belongs to it

- **Drivers:** version and date for graphics, chipset, network and sound. If a newer version can be looked up, it is shown. Installing happens in the vendor's own program.
- **Your own AI, if you want one:** you connect your own account, and the AI explains unclear leftovers. It selects nothing and deletes nothing.
- **Four languages:** English, German, French and Italian.
- **Your look:** light or dark, with any highlight color you like. The default is dark blue.
- **Introduction:** on the first start, the app briefly shows you where everything is.

Scheduled updates, package managers other than winget and installing drivers are not part of version 1.

## Your data

- Janitor needs no account and sends neither statistics nor crash reports.
- The app is meant to connect only to winget and its sources, to Windows Update, to the product pages of driver vendors, and to the AI if you set one up.
- Backups stay on your PC. Only your own account and admins can read them.

## Roadmap

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/roadmap-dark.webp">
  <img src="docs/images/roadmap-light.webp" width="100%" alt="Roadmap: the design is done, stage 1 is in progress, stages 2 to 6 follow.">
</picture>

Janitor is built in six stages. Each one ends with something you can use.

| Stage | What works afterwards | Done when |
|---|---|---|
| **1. List** (in progress) | See and search all programs, settings, four languages | the list appears within one second and all settings survive a restart |
| **2. Updates and install** | Updates and new apps with a single question from Windows, plus the history | mixed updates run through with one question and the history is correct |
| **3. Removal** | Remove with a backup, verify the result, bring programs back | no program disappears without a verified backup, and one comes back with its settings |
| **4. Drivers** | The driver page | its versions match those of the vendor |
| **5. Leftovers** | Look at leftovers, then clear them away | tests show that nothing unrelated disappears |
| **6. AI and release** | Your own AI, the introduction, the finished installer | the installer works on a fresh Windows 11 |

Clearing leftovers comes late on purpose. The backup and the way back have to work first. There are no dates.

## Technology

Janitor is written from scratch in Rust, with [Tauri 2](https://tauri.app) for the window and Svelte for the interface. The app itself runs without admin rights. When a task needs more, a small helper starts, and that is what Windows asks about.

Version 1 is meant for Windows 11, 64 bit, and an account with admin rights.

## Ideas and questions

Put them in the [discussions](https://github.com/AbbadonTRD/Janitor/discussions). Especially useful: which program is hard to remove on your PC, and which window did it open?

## Credits

- [Bulk Crap Uninstaller](https://github.com/Klocman/Bulk-Crap-Uninstaller) by Marcin Szeniak, Apache License 2.0. Its rules for detecting and removing programs are the model for Janitor. Where code follows them, the file names its origin.
- [UniGetUI](https://github.com/Devolutions/UniGetUI) by Martí Climent, now maintained by Devolutions, MIT License. It is the model for handling updates.

<sub>Janitor is an independent project and not affiliated with Bulk Crap Uninstaller, UniGetUI, Devolutions or Microsoft. All names and trademarks belong to their owners.</sub>
