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
| `ff compress <input> [-c CODEC] [-q QUALITY] [-p PRESET]` | Re-encode smaller. Codecs: `h264` (default), `h265`, `av1`. Quality: `low`, `medium` (default), `high`. Preset: `fast`, `medium` (default), `slow`; slower means smaller. |
| `ff gif <input> [--fps N] [-W WIDTH] [-s START] [-d DURATION]` | Make a GIF with a palette generated from the clip itself. Never upscales past the source width. |
| `ff thumbnail <input> [-a TIMESTAMP]` | Grab one frame as an image (PNG by default). |
| `ff probe <input> [-a] [--json]` | Summarize the container, every stream, metadata and chapters (see [below](#probe)). `--all` shows everything; `--json` dumps raw ffprobe output. |
| `ff config <path\|show\|init>` | Inspect or create the config file. `show` also reports which ffmpeg/ffprobe versions it found. |
| `ff completions <shell>` | Print a completion script (`bash`, `zsh`, `fish`, `nushell`, `elvish`, `powershell`). |

Timestamps accept anything ffmpeg does: `90`, `1:30`, `00:01:30.5`. Typos and backwards ranges (`-s 4 -e 2`) are caught before ffmpeg runs.

Every command takes `-o/--output`; without it, output goes next to the input as
`name.<tag>.<ext>` (for example `clip.trim.mp4`). Missing output directories are
created, and if ffmpeg fails, the half-written output file is removed.

### Probe

```
ff probe movie.mkv
```

```
  ╭─ movie.mkv ──────────────────────────────╮
  │ title     Big Demo                       │
  │ format    Matroska / WebM                │
  │ duration  00:00:05.06                    │
  │ size      584 KB                         │
  │ bitrate   923 kb/s                       │
  │ streams   1 video · 2 audio · 1 subtitle │
  │ chapters  2                              │
  ╰──────────────────────────────────────────╯

  streams
  ├─ #0 video · h264
  │  ├─ resolution   640x360  (16:9)
  │  ├─ frame rate   30 fps
  │  ├─ pixel fmt    yuv420p  8-bit
  │  └─ profile      High @ L3.0
  ├─ #1 audio · aac  eng [default]
  │  ├─ sample rate  44.1 kHz
  │  ├─ channels     mono  (1 ch)
  │  └─ ...
  └─ #3 subtitle · subrip  eng  "English" [forced]
```

Per stream you get resolution and aspect ratio, frame rate (flagging variable
frame rate), pixel format and bit depth, color info, HDR / Dolby Vision, rotation,
interlacing, profile and level, channel layout, sample format, bitrate, plus
language, title and flags (`default`, `forced`, `SDH`, ...). Container metadata
and chapters follow. `--all` adds codec names, every tag, all chapters and
attachments (fonts, usually) instead of folding them.

### Global flags

| Flag | Effect |
| --- | --- |
| `-n`, `--dry-run` | Print the ffmpeg command instead of running it |
| `-f`, `--force` | Overwrite the output if it exists |
| `-v`, `--verbose` | Show ffmpeg's full log output |
| `--config <PATH>` | Use a different config file (also `$FF_CONFIG`) |

By default `ff` refuses to overwrite an existing file, and refuses to write
over its own input. `--dry-run` prints a clean command you can paste into a shell.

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
    enableNushellIntegration = true; # optional
  };
}
```

| Option | Description |
| --- | --- |
| `enable` | Install ff and manage its config |
| `package` | The ff package (defaults to this flake's) |
| `ffmpegPackage` | Package providing `ffmpeg` and `ffprobe`, written to the config as store paths |
| `ffmpeg`, `ffprobe` | Explicit paths; these win over `ffmpegPackage` |
| `enableBashIntegration`, `enableFishIntegration`, `enableZshIntegration`, `enableNushellIntegration` | Load completions in that shell (default `false`). The shell itself must be managed by Home Manager (`programs.<shell>.enable`). |

If none of the path options are set, no config file is written and the ffmpeg
bundled with the package is used.

## Layout

```
src/
  main.rs          dispatch and error reporting
  cli.rs           clap definitions and global flags
  config.rs        config loading and platform paths
  runner/          building and running ffmpeg (job, progress parsing, summary)
  ui/              colors, number formatting, panels, trees, progress bars
  commands/        one module per subcommand (probe/ is split into model, rows, render)
nix/
  package.nix      buildRustPackage
  hm-module.nix    Home Manager module
```
