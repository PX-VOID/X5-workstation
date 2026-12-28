# X5 minimal command set

This is the first command set for Phase 2. The X5 shell and these commands
are native Rust programs for Android arm64 (bionic).

## Shell built-ins

| Command | Purpose |
|---|---|
| `cd [DIR]` | Change the current directory |
| `pwd` | Print the current directory |
| `export NAME=VALUE` | Set an environment variable for child processes |
| `unset NAME` | Remove an environment variable |
| `exit [CODE]` | End the shell |
| `echo TEXT` | Print text (built-in, also as a command) |
| `true`, `false` | Return success / failure |
| `test EXPR`, `[ EXPR ]` | Basic file, string and number tests |
| `jobs`, `fg`, `bg`, `wait` | Background job control |
| `. FILE`, `source FILE` | Run a script in the current shell |
| `set`, `shift`, `read`, `:`, `type` | Shell utilities (Phase 2 shell) |
| `x5 COMMAND` | Control the app (panes, splits, focus, workspaces) over loopback (Phase 3) |

Status: all built-ins above are implemented in `rust/x5-shell` (Phase 2/3).
No functions, `case`, or heredocs yet.

## `x5` app control commands (Phase 3)

Sent by the Rust builtin to the app's loopback `ControlServer` with the token
from `X5_CTL_TOKEN`; responses print `ok: ...` or `err: ...`.

| Command | Purpose |
|---|---|
| `term [DIR]`, `terminal` | Open a terminal pane in the focused pane |
| `browser [URL]`, `web` | Open a browser pane at URL (or home page) |
| `open terminal\|browser [URL]` | Same as above by pane kind |
| `split left\|right\|up\|down [term\|web] [URL]` | Split focused pane and open a pane |
| `focus left\|right\|up\|down` | Focus pane in direction |
| `resize left\|right\|up\|down` | Resize nearest matching split by 5% |
| `move [left\|right\|up\|down\|next]` | Swap/move focused pane |
| `close` | Close focused pane |
| `workspace N\|new`, `new-ws`, `ws ...` | Switch/create workspace |
| `save` | Save layout now |
| `help` | List commands |

## Core file and text commands (Phase 2)

| Command | Purpose | Priority |
|---|---|---|
| `ls` | List directory entries | P0 |
| `cat` | Print file contents | P0 |
| `echo` | Print text | P0 |
| `mkdir` | Create directories | P0 |
| `rm` | Remove files and directories | P0 |
| `cp` | Copy files | P0 |
| `mv` | Move and rename files | P0 |
| `touch` | Create files and update times | P0 |
| `chmod` | Change file modes | P0 |
| `grep` | Match text lines | P0 |
| `head` | Print the first lines | P0 |
| `tail` | Print the last lines | P0 |
| `wc` | Count lines, words and bytes | P0 |
| `find` | Walk a directory tree | P1 |
| `sleep` | Wait for seconds | P1 |
| `env` | Print the environment | P1 |

P0 means Phase 2 exit criteria need it (`ls | grep x > file` and a POSIX sh
script with loops, tests and pipes). P1 follows in Phase 2 if time permits.

Status: all P0 and P1 commands are implemented in `rust/x5-coreutils`
(Phase 2, shipped as `libx5core.so`).

## Commands from the Phase 6 tool runtime

These come from the proot Alpine userland, not from the Rust core set:

- `git`
- `nano`
- `python3`
- `node` (for agent CLIs)

The core commands above do not depend on the Alpine userland.

See also the comprehensive [X5 project report](docs/project-report.md) for full architecture, phase history, measurements, and future plans (Phases 7–12).
