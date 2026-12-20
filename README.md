# ff

![Twitter Chat](images/twitter.png)

This is pure slop, mainly for me :)

DO NOT USE TS!!!!

A sane front-end for ffmpeg. Verbs instead of flag soup, readable `--help`,
and no silent overwrites.

```
ff convert in.mkv out.mp4
ff trim in.mp4 -s 1:30 -e 2:45
ff gif in.mp4 -s 10 -d 3
```

`ff` builds an ffmpeg command, runs it, and gets out of the way. If you want to
see exactly what it would run, add `--dry-run`.

## Install

### Nix (flake)

```sh
nix run .# -- --help
nix profile install .#
```

The package wraps `ff` with ffmpeg on `PATH`, so it works with nothing else
installed. `nix develop` drops you into the package's build environment
(cargo, rustc, ffmpeg); there is no separate dev shell.

Flakes only see git-tracked files, so make sure `Cargo.lock` is committed.

### Cargo

```sh
cargo install --path .
```

You'll need `ffmpeg` and `ffprobe` on your `PATH`, or set their locations in
the [config file](#config).

## Usage

| Command | What it does |
| --- | --- |
| `ff convert <input> <output> [--copy]` | Convert formats; the output extension decides. `--copy` repackages without re-encoding. |
| `ff audio <input> [-t FORMAT] [-b BITRATE]` | Extract audio. Formats: `mp3` (default), `aac`, `opus`, `flac`, `wav`. |
| `ff trim <input> [-s START] [-e END \| -d DURATION] [--precise]` | Cut a section. Instant stream copy by default, which snaps to keyframes; `--precise` re-encodes for exact cuts. |
| `ff resize <input> [-W WIDTH] [-H HEIGHT]` | Rescale video, keeping the aspect ratio when only one side is given. |
| `ff compress <input> [-c CODEC] [-q QUALITY]` | Re-encode smaller. Codecs: `h264` (default), `h265`, `av1`. Quality: `low`, `medium` (default), `high`. |
| `ff gif <input> [--fps N] [-W WIDTH] [-s START] [-d DURATION]` | Make a GIF with a palette generated from the clip itself. |
| `ff thumbnail <input> [-a TIMESTAMP]` | Grab one frame as an image (PNG by default). |
| `ff probe <input> [--json]` | Summarize streams, codecs, resolution and bitrate. `--json` dumps raw ffprobe output. |
| `ff config <path\|show\|init>` | Inspect or create the config file. |

Timestamps accept anything ffmpeg does: `90`, `1:30`, `00:01:30.5`.

Every command takes `-o/--output`; without it, output goes next to the input as
`name.<tag>.<ext>` (for example `clip.trim.mp4`).

### Global flags

| Flag | Effect |
| --- | --- |
| `-n`, `--dry-run` | Print the ffmpeg command instead of running it |
| `-f`, `--force` | Overwrite the output if it exists |
| `-v`, `--verbose` | Show ffmpeg's full log output |
| `--config <PATH>` | Use a different config file (also `$FF_CONFIG`) |

By default `ff` refuses to overwrite an existing file, and refuses to write
over its own input.

Output is terminal-aware: on a TTY you get colored panels, progress bars,
spinners, and tree summaries. Piped output stays plain, and `NO_COLOR`,
`CLICOLOR=0`, or `TERM=dumb` disable colors. `--verbose` shows ffmpeg's raw
logs instead of the progress bar.

## Config

Optional, in TOML:

```toml
ffmpeg = "/opt/ffmpeg/bin/ffmpeg"
ffprobe = "/opt/ffmpeg/bin/ffprobe"
```

- Unset values fall back to `ffmpeg` / `ffprobe` from `PATH`.
- If only `ffmpeg` is set, `ffprobe` is looked up next to it first.
- A leading `~` expands to your home directory (`~/bin/ffmpeg`).
- Unknown keys are an error, so typos don't pass silently.

Location:

| Platform | Path |
| --- | --- |
| Linux | `~/.config/ff/config.toml` (respects `$XDG_CONFIG_HOME`) |
| macOS | `~/Library/Application Support/tech.niceEli.ff/config.toml` |
| Windows | `%APPDATA%\niceEli\ff\config\config.toml` |

On Windows, use single quotes for paths (`'C:\tools\ffmpeg.exe'`) so
backslashes stay literal.

```sh
ff config path    # where the file lives
ff config show    # the settings ff will actually use
ff config init    # write a commented starter file
```

## Home Manager

The flake exports a module:

```nix
{
  imports = [ inputs.ff.homeManagerModules.default ];

  programs.ff = {
    enable = true;
    ffmpegPackage = pkgs.ffmpeg-full; # optional
  };
}
```

| Option | Description |
| --- | --- |
| `enable` | Install ff and manage its config |
| `package` | The ff package (defaults to this flake's) |
| `ffmpegPackage` | Package providing `ffmpeg` and `ffprobe`, written to the config as store paths |
| `ffmpeg`, `ffprobe` | Explicit paths; these win over `ffmpegPackage` |

If none of the path options are set, no config file is written and the ffmpeg
bundled with the package is used.

## Layout

```
src/
  main.rs          dispatch and error reporting
  cli.rs           clap definitions and global flags
  config.rs        config loading and platform paths
  runner.rs        building and running ffmpeg, progress parsing
  ui.rs            colors, panels, trees, spinners, progress bars
  commands/        one module per subcommand
nix/
  package.nix      buildRustPackage
  hm-module.nix    Home Manager module
```
