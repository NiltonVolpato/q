# q (`kew`)

An inline terminal editor, prompt input, syntax-highlighted pager, and interactive structured-data query explorer built on [karet](https://github.com/getkono/karet), [ratatui](https://ratatui.rs), and [jaq](https://github.com/01mf02/jaq).

`q` renders in an **inline viewport** directly in your terminal rather than taking over the full screen, making it quick to compose multi-line prompts, make fast edits, inspect piped output, or explore JSON/YAML/TOML/XML streams.

![Editing README.md inline with qe](https://raw.githubusercontent.com/NiltonVolpato/q/main/assets/screenshot.png)

## Installation

Install from [crates.io](https://crates.io/crates/kew) (package name `kew`, binary name `q`):

```sh
cargo install kew
```

Optionally create the `qe`, `qp`, `qv`, and `qq` alias symlinks alongside the installed `q` binary:

```sh
q --install-symlinks
```

(`--install-symlinks` refuses to overwrite any existing unrelated file or symlink.)

To build with all supported tree-sitter grammars instead of the default set:

```sh
cargo install kew --features all-languages
```

## Usage

| Subcommand | Alias | Description |
| --- | --- | --- |
| `q edit <FILE>` | `qe <FILE>` | Edit a file in place |
| `q prompt [FILE]` | `qp [FILE]` | Prompt mode (`⏎` accepts to stdout or file, `⇧⏎` newline, `⎋` aborts) |
| `q view [FILE] [-l LANG]` | `qv [FILE] [-l LANG]` | Read-only syntax-highlighted pager with search and folding |
| `q query [QUERY] [FILE] [-f FMT]` | `qq [QUERY] [FILE] [-f FMT]` | Interactive `jaq` query explorer (JSON, YAML, TOML, CBOR, XML, CSV, TSV) |
| `q version` | — | Print version info and check GitHub Releases for updates |
| `q --version` / `-V` | `qe`/`qp`/`qv`/`qq -V` | Print local version info |
| `q --install-symlinks` | — | Create `qe`, `qp`, `qv`, `qq` symlinks next to `q` |

### Examples

```sh
# Edit a file inline
qe src/main.rs

# Compose a multi-line prompt and capture it in a command
git commit -m "$(qp)"

# View piped output with syntax highlighting
curl -s https://api.github.com/repos/NiltonVolpato/q | qv -l json

# Interactively filter a JSON/YAML/TOML file and print the result (or query) to stdout
qq Cargo.toml
cat data.yaml | qq '.items[]' -f yaml
```

## Keybindings

### Edit (`qe`) & Prompt (`qp`)

| Key | Action |
| --- | --- |
| `Enter` | Insert newline (`qe`) / Accept and output (`qp`) |
| `Shift+Enter`, `Alt+Enter`, `Ctrl+J` | Insert newline (`qp`) |
| `Ctrl+S` | Save (`qe`) / Accept (`qp`) |
| `Ctrl+Q` | Quit (`qe`) |
| `Esc` | Abort (prompts to confirm if modified) |
| `Ctrl+Z` / `Ctrl+Y`, `Ctrl+Shift+Z` | Undo / Redo |
| `Ctrl+A` | Select all |
| `Ctrl+F` | Search |
| `Ctrl+/` | Toggle line comment |
| `Tab` / `Shift+Tab` | Indent / Dedent |
| Arrows, `Alt+Left/Right`, `Home`, `End`, `PageUp`, `PageDown` | Navigate (hold `Shift` to extend selection) |

Mouse click/drag selection (single, double, and triple click) and clickable gutter fold markers are also supported.

### View (`qv`)

| Key | Action |
| --- | --- |
| `q`, `Esc` | Quit |
| `j`/`k`, `Down`/`Up`, `Enter` | Scroll down/up 1 line |
| `d`/`u`, `Ctrl+D`/`Ctrl+U` | Scroll down/up 10 lines |
| `Space`, `f`, `PageDown` / `b`, `PageUp` | Page down / up |
| `g`, `Home` / `G`, `End` | Jump to top / bottom |
| `/`, `Ctrl+F` | Search |
| `n` / `N` | Next / previous search match |

### Query (`qq`)

| Key | Action |
| --- | --- |
| `Tab` | Switch focus between Query input and Output preview |
| `Enter` | Print the focused pane (Query expression or Output) to stdout |
| `Esc`, `Ctrl+C`, `Ctrl+Q` | Abort |

## Update Checks

Release builds check GitHub Releases at most once every 24 hours in a background thread and print a one-line notice to `stderr` after exit if a newer version is available.

- Checks are skipped when `stderr` is not a terminal or in debug builds.
- Set `Q_NO_UPDATE_CHECK=1` to disable update checks completely.
- Run `q version` at any time to check live.

## License

Dual-licensed under either:

- [MIT License](LICENSE-MIT)
- [Apache License, Version 2.0](LICENSE-APACHE)

at your option.
