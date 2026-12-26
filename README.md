# Pangolin

> Curl up before you run

Pangolin runs programs you do not fully trust in a lightweight Windows sandbox. There are no
containers, no virtual machines and no background services: it is a single binary with a command
line and a terminal interface.

By default a program cannot see your files, your secrets or the network. You choose what to share
before it starts, and everything is withdrawn when it ends.

- [Features](#features)
- [Requirements](#requirements)
- [Installation](#installation)
- [Quick start](#quick-start)
- [Use cases](#use-cases)
- [Commands](#commands)
- [Terminal interface and keybinds](#terminal-interface-and-keybinds)
- [Project configuration](#project-configuration)
- [Profiles](#profiles)
- [What a program can and cannot do](#what-a-program-can-and-cannot-do)
- [Limitations](#limitations)
- [Troubleshooting](#troubleshooting)
- [How it works](#how-it-works)
- [License](#license)

## Features

- **Closed by default:** no network, no personal files and no environment variables that may hold secrets.
- **Shared folders:** one folder to modify and any number of read-only ones.
- **Project configuration:** a `pangolin.toml` file with the permissions of a project, which only apply once you approve them.
- **Encrypted profiles:** homes that are kept between runs and protected with a password.
- **Interactive programs:** shells and other terminal programs run in a private terminal.
- **Terminal interface:** a form to launch programs, with their permissions always in sight.
- **Limits:** 2 GiB of memory and 64 processes for each command, including its children.
- **Automatic cleanup:** processes, permissions and temporary files are removed at the end, also after an interruption.

## Requirements

- Windows. Pangolin refuses to run commands on other systems, because there is no sandbox for them yet.
- A recent stable version of Rust, to build it.

## Installation

```powershell
git clone https://github.com/nullbyte6/pangolin.git
cd pangolin
cargo install --path .
```

To update an existing installation, get the new code and run `cargo install --path . --force`.

## Quick start

Open the terminal interface:

```powershell
pangolin
```

Or run a command directly. This one has no network and no access to your files:

```powershell
pangolin run cmd /c echo hello
```

Share the current folder and allow internet connections:

```powershell
pangolin run --net --workspace . cmd /c npm install
```

Tools installed as scripts, such as `npm`, are `.cmd` files on Windows and need `cmd /c` in front.

## Use cases

### Install dependencies

Installation scripts of packages run with all your permissions. Inside the sandbox they only reach
the project:

```powershell
pangolin run --net --workspace . cmd /c npm install
```

### Build and test without network

Once the dependencies are there, the network is no longer needed. Without it, a malicious package
cannot send your code anywhere:

```powershell
pangolin run --workspace . cmd /c npm test
```

### Try someone else's code

Useful for a repository you just found, a technical exercise or the pull request of a stranger. Use
`--no-config` to ignore the permissions that the repository asks for:

```powershell
pangolin run --no-config --workspace . cmd
```

This opens a shell inside the sandbox, where you can explore and run things.

### Inspect files without risk of changing them

Share a folder as read-only to run a tool over it:

```powershell
pangolin run --read C:\data cmd /c type C:\data\report.txt
```

### Contain AI agents and their scripts

An agent can work on a project without reaching the rest of the disk. It usually needs the network,
a profile to keep its session and read access to its own runtime:

```powershell
pangolin run --net --workspace . --profile agent <agent>
```

### Keep accounts apart

Each profile is a different home, so a tool can have one session for work and another for personal
use. This works with tools that keep their session in files inside the home:

```powershell
pangolin run --net --profile work <tool>
```

### Run a tool once and leave no trace

Without a profile, the home of the program is deleted at the end:

```powershell
pangolin run --net <tool>
```

## Commands

| Command | Description |
| --- | --- |
| `pangolin` | Opens the terminal interface |
| `pangolin run [options] [--] <program> [args...]` | Runs a program in the sandbox |
| `pangolin passwd <name>` | Changes the password of a profile |

### Options of `run`

| Option | Description |
| --- | --- |
| `--net` | Allows internet connections |
| `--workspace <folder>` | Shares a folder that the program can read and modify. The program starts in it |
| `--read <folder>` | Shares a folder that the program can only read. It can be repeated |
| `--profile <name>` | Uses a persistent encrypted home and asks for its password |
| `--no-config` | Ignores the `pangolin.toml` file of the current folder |
| `--` | Ends the options of Pangolin |

Options go before the program. Everything after it is passed to the program unchanged.

### Input, output and exit codes

- In a terminal the program is interactive and receives every key, including `Ctrl+C`. Press
  `Ctrl+Break` to interrupt Pangolin itself.
- If the input or the output is redirected, the program has no input and its output is plain text,
  so it can be used in scripts.
- Pangolin returns the exit code of the program, or `125` if Pangolin itself fails.

## Terminal interface and keybinds

`Ctrl+C` quits from any screen, except while a program is running.

### Home

| Key | Action |
| --- | --- |
| `Enter` | New sandbox |
| `K` | Command palette |
| `P` | Change the password of a profile |
| `?` | Help |
| `Q` | Quit |

These letters are lowercase: do not hold `Shift`.

### Command palette

| Key | Action |
| --- | --- |
| Any text | Search by name or description |
| `Up` / `Down`, `Shift+Tab` / `Tab` | Select |
| `Enter` | Open the selected command |
| `Esc` | Back |

### New sandbox

The form has the command, the workspace, the read-only folders separated by `;`, the profile and the
network. With an approved `pangolin.toml` it starts filled in, and you can change it before running.

| Key | Action |
| --- | --- |
| `Tab` / `Down` | Next field |
| `Shift+Tab` / `Up` | Previous field |
| `Space` | Allow or deny the network, on its field |
| `Left` / `Right`, `Home` / `End` | Move the cursor |
| `Enter` | Run |
| `Esc` | Back |

### Review permissions

Appears when the `pangolin.toml` file is new or has changed.

| Key | Action |
| --- | --- |
| `Y` | Allow and fill the form |
| `N` | Ignore the file and open an empty form |
| `Up` / `Down` | Scroll |
| `Esc` | Back |

### Password screens

| Key | Action |
| --- | --- |
| `Tab` / `Shift+Tab`, `Up` / `Down` | Move between fields |
| `Enter` | Next field or continue |
| `Esc` | Back |

### Running program

While a program runs, it receives every key except these:

| Key | Action |
| --- | --- |
| `Ctrl+Q` | Kill the program |
| `Shift+PageUp` / `Shift+PageDown` | Scroll |

Once it ends:

| Key | Action |
| --- | --- |
| `PageUp` / `PageDown` | Scroll |
| `Esc` | Back to the form |

## Project configuration

Create a `pangolin.toml` file in the folder of a project to avoid typing the same options every time.
Pangolin only looks for it in the current folder, not in the parent ones.

```toml
network = true
workspace = "."
read = ["../shared"]
profile = "work"

[env]
RUST_LOG = "debug"
PATH = 'C:\tools\bin;%PATH%'
```

Then the options are no longer needed:

```powershell
pangolin run cmd /c npm test
```

| Setting | Default | Description |
| --- | --- | --- |
| `network` | `false` | Allows internet connections |
| `workspace` | None | Folder that the program can modify |
| `read` | `[]` | Folders that the program can only read |
| `profile` | None | Name of a persistent profile |
| `[env]` | Empty | Environment variables for the program |

Folders are relative to the file. Use single quotes for Windows paths, so that `\` is not special.
Unknown settings are rejected, so a typing mistake never goes unnoticed.

### Combining it with options

- `--net` and `--read` add to the permissions of the file.
- `--workspace` and `--profile` replace the ones in the file.
- `--no-config` ignores the file completely.

### Environment variables

`%NAME%` is replaced with the value of your own variable, and `%%` is a literal `%`. The values are
always text. A program only sees a few system variables plus the ones declared here, so this is also
the way to give it one of yours:

```toml
[env]
API_KEY = "%API_KEY%"
```

### Approval

The file may come from a stranger, or be changed by a program that can modify the workspace. So it is
only a request: Pangolin shows the permissions and waits for your answer. It asks again whenever they
change, and variables are shown as they are written, before replacing any reference.

Without a terminal nobody can answer, so Pangolin fails instead of accepting. Approvals are stored in
`%USERPROFILE%\.pangolin\approved.toml`.

### Example: a Rust project

`rustup` keeps the toolchains inside your home, and Rust cannot find Visual Studio from the sandbox,
so both have to be declared. Adapt the user, the versions and the paths to your system:

```toml
network = true
workspace = "."
read = ['C:\Users\me\.rustup\toolchains\stable-x86_64-pc-windows-msvc']

[env]
PATH = 'C:\Users\me\.rustup\toolchains\stable-x86_64-pc-windows-msvc\bin;<msvc>\bin\Hostx64\x64;%PATH%'
LIB = '<msvc>\lib\x64;<sdk>\Lib\<version>\ucrt\x64;<sdk>\Lib\<version>\um\x64'
INCLUDE = '<msvc>\include;<sdk>\Include\<version>\ucrt;<sdk>\Include\<version>\shared;<sdk>\Include\<version>\um'
CARGO_TARGET_DIR = 'target\pangolin'
```

- `<msvc>` is a folder such as `...\VC\Tools\MSVC\14.52.37025`.
- `<sdk>` is a folder such as `...\Windows Kits\10`, and `<version>` one such as `10.0.26100.0`.
- `CARGO_TARGET_DIR` avoids conflicts with rust-analyzer, which keeps files of the usual one open.

```powershell
pangolin run cmd /c cargo check
```

`cmd /c` is needed here because Pangolin looks for the program in your own `PATH`, not in the one of
the file.

## Profiles

A profile is a home that is kept between runs. The first time you use a name, Pangolin asks for a new
password:

```powershell
pangolin run --profile work cmd
```

- Names can have letters, numbers, `-` and `_`, up to 64 characters.
- Passwords need at least 8 characters.
- **A forgotten password cannot be recovered**, and neither can the content of the profile.
- The content is encrypted when the program ends. While it runs, it is readable on the disk.
- A profile can only be used by one program at a time.
- Links inside a profile are not kept.
- Profiles also depend on your Windows account, so copying the file to another computer is not a backup.

They are stored in `%USERPROFILE%\.pangolin`.

## What a program can and cannot do

| Resource | Default | With permission |
| --- | --- | --- |
| Your files | Hidden | Only the shared folders |
| System files and `Program Files` | Usually readable | Same |
| Internet | Blocked | `--net` |
| Environment variables | A few system ones | The ones in `[env]` |
| Clipboard and desktop settings | Blocked | Cannot be allowed |
| Home | Temporary and deleted at the end | Persistent with a profile |
| Memory | 2 GiB in total | Fixed |
| Processes | 64 at once | Fixed |

A whole drive, your home, any folder that contains it and network drives can never be shared.

## Limitations

Pangolin greatly reduces the damage that a program can do, but **it is not a virtual machine**. Do not
use it to analyze malware.

- **The workspace is exposed.** The program can read secrets such as `.env`, and change files that you
  may run later outside the sandbox, such as `.git/hooks` or `package.json`. Review the changes.
- **The network is all or nothing.** With `--net` a program can send anything it can read. There is no
  way to allow only some sites.
- **Limits cannot be changed**, so a large build may run out of memory.
- **`del` and `dir` of `cmd` fail** with "Access is denied", and so do scripts that depend on them, such
  as `vcvars64.bat`. Other programs can delete and list files normally.
- **Tools installed in your home are hidden** until you share their folder with `--read`.
- **If Pangolin itself is killed**, for example from the Task Manager, it cannot clean up. The permission
  left on a folder belongs to an identity that is never used again. A profile stays readable on the disk
  until its next run.

## Troubleshooting

### Windows does not let you share this folder

The folder belongs to another account, such as Administrators. The error includes the command that
makes you its owner, to run in a terminal opened as administrator.

### The program is not found, or is not recognized

- If it is a script, such as `npm`, put `cmd /c` in front.
- If it is installed in your home, share its folder with `--read`.
- If you use `pangolin.toml`, check that you are in its folder. In the terminal interface, the border of
  the form shows the name of the file when it is in use.

### `pangolin.toml` is new or has changed

There is no terminal to ask for your approval. Run the command once in a terminal, or use `--no-config`.

### A tool cannot read a folder that you cannot share

Some folders, such as the Windows SDK on a secondary drive, belong to the system. An administrator can
let every sandboxed application of the computer read them, not only Pangolin:

```powershell
icacls "D:\Windows Kits\10" /grant "*S-1-15-2-1:(OI)(CI)RX"
```

## How it works

- Each command runs in its own **AppContainer**, the isolation of Windows for store applications, with a
  random identity that is never reused.
- Shared folders receive a temporary permission for that identity, which is removed at the end.
- A **job object** limits the memory, the processes and the access to the desktop, and kills every child
  process when the command ends.
- Interactive programs use a private **pseudo console**, separate from your terminal.
- Profiles are encrypted with **AES-256-GCM**. The key derives from the password with **Argon2id** and is
  also protected with **DPAPI**, which ties it to your Windows account.

| Path | Content |
| --- | --- |
| `src/cli.rs` | Command line arguments |
| `src/runner.rs` | Connection between a sandboxed command and your terminal |
| `src/project/` | `pangolin.toml`, its variables and the approvals |
| `src/sandbox/` | Permissions and the Windows sandbox |
| `src/terminal/` | Your terminal and its questions |
| `src/tui/` | Terminal interface |

See the [changelog](CHANGELOG.md) for the history of changes.

## License

Pangolin is distributed under the [GNU General Public License v3](LICENSE).
