# How the code is organised

```
src/
  main.rs          starts the program and prints errors
  cli.rs           every command, flag and help text
  commands/        what each command does
    mod.rs         sends each command to its function; saving and syncing
    add.rs         add
    todo.rs        todo, done
    standup.rs     standup
    read.rs        home screen, show, edit, list, search, export
    setup.rs       setup
    config.rs      config
    view.rs        how notes look in the terminal
  journal/         the notes on disk
    mod.rs         day files: finding, appending, finishing todos
    entry.rs       one note and its heading
    markdown.rs    reading and changing the Markdown of a day
  project.rs       the Git repo you are in: its name and your commits
  git.rs           running Git, syncing the notes repo
  github.rs        finding or creating the private GitHub repo
  config.rs        settings
  dates.rs  editor.rs  prompt.rs  spinner.rs
docs/              this file, and the website (index.html, style.css, demo.js)
tests/             run the real program against throwaway folders
```

## Rules that keep it simple

- **Commands know the journal. The journal doesn't know the commands.** Nothing in `journal/` prints,
  asks questions or runs Git.
- **The Markdown files are the only data.** There is no index or cache, so editing files by hand is
  always safe.
- **yester appends, and marks todos as done.** It never rewrites text you already wrote.
- **Git and GitHub are the programs you already have.** yester runs `git` and `gh` and never sees a
  password or token.
- **One writer at a time.** Commands that change notes hold a lock (`git::lock`), so two terminals can't
  overwrite each other.
- **The notes repo holds only notes.** Every change commits the whole folder, so setup refuses a repo
  with other files in it.
- **Saving comes first.** When a sync fails, the note is already committed on your computer.

## How `yester add` travels

```
cli.rs  ->  commands/add.rs  ->  journal: append to 2026/12/2026-12-15.md
                 |
                 |-- project.rs: which repo are you in?
                 '-- App::save  ->  git.rs: commit, then sync if auto_push is on
```

## The note format

```markdown
## 09:14 [todo] @api #billing

Review the retry logic.
```

Everything in the heading is optional. `entry.rs` reads it in this order: time, `[kind]`, `@project`,
`#tags`, and any other words as a title. A finished todo becomes `[done:2026-12-16]`, which is how
`standup` knows when it was finished.

A line starting with `## ` begins a new entry unless it is inside a code block. When you save text
that has its own large headings, they become `### ` so that it stays one note.

## Two computers, one day

The notes repo has `*.md merge=union` in `.gitattributes`. When both computers add to the same day, Git
keeps both sides. If both change the *same line*, for example by finishing one todo on two different
days, both versions of that line are kept and you can delete one by hand.
