# Privacy policy

Janitor needs no account. It sends no statistics, no crash reports and no list of your programs to its maker. This page says what leaves your PC, when, and who gets it.

## Without a click

When Janitor opens, and after it has installed, updated or removed something, it looks for updates:

- It asks winget, which connects to its own sources at Microsoft.
- It asks the other package managers it has found on your PC, unless you switched them off under "Package managers". To compare versions, they send the names of the packages you got with them to their registries, for example npmjs.com or pypi.org. For some of them, Janitor asks the registry itself. Switch one off, and it is not asked.

As with every connection, whoever is asked also sees your address on the internet.

## When you click

- **Check drivers** asks Windows Update. For graphics cards and mainboards with AMD parts, it also reads the public page of that model on amd.com.
- **Install apps** sends what you type into the search to the package managers that are switched on. The search in the Microsoft Store also tells Microsoft the region of your PC.
- **Installing and updating** loads files from the makers of the apps, or from where their package manager keeps them. A few things come straight from GitHub, npmjs.com or the page of their maker.
- **Your own AI** is off until you set one up, and is asked only when you click. Claude (Anthropic) and ChatGPT (OpenAI) then get the name of the program and, for each unclear find, its kind, place, size and at most 50 file names. What is in your files is never sent, and your user name is replaced first. With Ollama all of it stays on your PC.
- **Report a problem** sends what you see on the page before, and only when you press "Send".

## Reports about problems

A report without an account goes to `issues.duneify.com`, a web space of the maker of Janitor. It holds your words, the picture if you added one, the technical details if you left them ticked, and how to reach you if you wrote it down.

- It lies behind a password and is deleted after 180 days.
- A bot copies your words and the technical details into the public [issues](https://github.com/AbbadonTRD/Janitor/issues), without your name. The picture and how to reach you are never made public. An issue stays until it is deleted there.
- Your address on the internet is not kept with the report. The hosting company writes its usual logs.

To have a report deleted sooner, send another one that says which it was.

With "Use my GitHub account", nothing goes to that web space. Your browser opens GitHub, and you send it there yourself.

A Janitor you build yourself does not know the address of that web space and offers GitHub instead. The code that takes the reports is in [`reports`](reports).

## What stays on your PC

The list of your programs, the history, the backups and your settings. The key for an AI lies in the credential store of Windows.

## Others

These have their own rules: [Microsoft](https://privacy.microsoft.com/privacystatement) for winget, the Store and Windows Update, [GitHub](https://docs.github.com/site-policy/privacy-policies/github-general-privacy-statement), [Anthropic](https://www.anthropic.com/legal/privacy), [OpenAI](https://openai.com/policies/privacy-policy/), and every package manager and app maker you use.
