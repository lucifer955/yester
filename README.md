<img src="docs/icon.svg" alt="" width="72" height="72">

# yester

**A work log for developers.** Jot down what you do as you work, and get your standup for free.
[Try it in your browser](https://lucifer955.github.io/yester/).

[![CI](https://github.com/lucifer955/yester/actions/workflows/ci.yml/badge.svg)](https://github.com/lucifer955/yester/actions/workflows/ci.yml)
[![Latest release](https://img.shields.io/github/v/release/lucifer955/yester)](https://github.com/lucifer955/yester/releases/latest)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

```console
$ yester add found why logins time out: the token cache
$ yester todo review the billing PR
$ yester done release notes
```

The next morning:

```console
$ yester standup
Yesterday
  - found why logins time out: the token cache (api)
  - Finished: write release notes (api)
  - Retry failed webhooks (api 9d3b532)

Open todos
  1  review the billing PR @api  2026-12-27
```

- **It knows where you are.** Notes written inside a Git repo remember that project, and your standup
  includes your commits there.
- **Your notes are plain Markdown,** one file per day. Read and edit them with anything.
- **They are yours.** Notes stay on your computer, or sync to a private Git repo that you own. There is
  no account and no server.

## Install

**Linux and macOS**

```sh
curl -fsSL https://raw.githubusercontent.com/lucifer955/yester/main/install.sh | sh
```

**Windows** (PowerShell)

```powershell
irm https://raw.githubusercontent.com/lucifer955/yester/main/install.ps1 | iex
```

Both download the latest release and verify its checksum. Then choose where your notes live:

```sh
yester setup
```

You need [Git](https://git-scm.com/downloads). [GitHub CLI](https://cli.github.com) is optional and
makes syncing easier to set up.

<details>
<summary>Other ways to install, update and uninstall</summary>

```sh
# With Rust
cargo install --git https://github.com/lucifer955/yester

# Without sudo, or a specific version
curl -fsSL https://raw.githubusercontent.com/lucifer955/yester/main/install.sh | YESTER_INSTALL_DIR=~/.local/bin sh
curl -fsSL https://raw.githubusercontent.com/lucifer955/yester/main/install.sh | YESTER_VERSION=v0.5.0 sh

# From a clone, with shell completions
make && sudo make install
```

To update, run the install command again. To uninstall, delete the program: `/usr/local/bin/yester`, or
`%LOCALAPPDATA%\Programs\yester` on Windows. Your notes are kept.

For shell completions, run `yester completions bash` (or `zsh`, `fish`, `powershell`) and save the output
where your shell looks for them.
</details>

## Everyday use

| Command | What it does |
| --- | --- |
| `yester` | Show today |
| `yester add fixed the login bug` | Write a note |
| `yester add` | Write a longer note in your editor |
| `yester add --on yesterday ...` | Write down what you forgot |
| `yester add -k decision use SQLite` | Record a `decision`, an `idea` or something you learned (`til`) |
| `yester todo review the PR` | Add a todo |
| `yester todo` | List open todos |
| `yester done 2` or `yester done review` | Finish one, by number or by words |
| `yester standup` | What you did since you last worked, and what is open |

Finding things again:

```sh
yester show yesterday                # also -3 or 2026-12-01
yester list --week                   # also --month or --days 30
yester list --project api --tag bug  # filters can be combined
yester search token cache
yester export --month > december.md
yester edit                          # open today's file in your editor
```

Add tags with `-t`: `yester add -t bug login fails on Safari`. Pipes work too:
`pbpaste | yester add -t meeting`.

Use quotes when a note contains characters that your shell treats specially, such as `'`, `*`, `&` or
`$`.

## Syncing

`yester setup` can create a private GitHub repo for your notes, and sync after every note or when you run
`yester sync`. On another computer, run `yester setup` with the same repo name to download them. Both can add
notes to the same day.

It uses the Git and GitHub login you already have, and never asks for a token. Before using a GitHub
repo, yester checks that it is private and stops if it isn't.

<details>
<summary>Limited tokens, SSH keys, GitLab and scripts</summary>

| You have | What happens |
| --- | --- |
| `gh`, logged in through the browser | yester creates the private repo for you. |
| A fine-grained token | It only works for repos you chose, so it needs access to the notes repo too. Setup shows the steps, opens the right page and waits. |
| An SSH key on GitHub | Syncing goes over SSH, with or without `gh`. |
| None of these | Run `gh auth login` first. Or type `skip` during setup, and connect later with `yester setup`. |

To skip the questions:

```sh
yester setup --github yester-notes                    # create or reuse a private GitHub repo
yester setup --github my-org/team-notes             # under another owner
yester setup --remote git@gitlab.com:you/notes.git  # any other Git remote; check that it is private
yester setup --local --path ~/notes                 # this computer only, in your own folder
```
</details>

## Your notes

```markdown
# 2026-12-15 Tuesday

## 09:14 @api #bug

Found why logins time out: the token cache.

## 10:02 [todo] @api

Review the billing PR.
```

They live in `~/.local/share/yester/notes` on Linux, as `2026/12/2026-12-15.md`. Run `yester config show` to
see where yours are. yester adds to these files and marks todos as done. It never rewrites your text, so
edit them however you like.

## Settings

```sh
yester config show
yester config set --auto-push true          # sync after every note
yester config set --track-project false     # don't label notes with the project
yester config set --editor "code --wait"
```

Project names are part of your notes, so they are synced along with them. Use `--no-project` to leave one
out.

## Contributing

Bug reports and ideas are welcome. Start with [CONTRIBUTING.md](CONTRIBUTING.md) and
[how the code is organised](docs/ARCHITECTURE.md). Changes are listed in the [changelog](CHANGELOG.md).

## License

[MIT](LICENSE)
