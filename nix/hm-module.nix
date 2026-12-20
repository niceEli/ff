self:
{
  config,
  lib,
  pkgs,
  ...
}:
let
  inherit (lib)
    mkEnableOption
    mkIf
    mkOption
    types
    ;

  cfg = config.programs.ff;
  toml = pkgs.formats.toml { };

  # explicit path > derived from a package > unset (ff falls back to PATH)
  pick =
    explicit: pkg: name:
    if explicit != null then
      explicit
    else if pkg != null then
      lib.getExe' pkg name
    else
      null;

  settings = lib.filterAttrs (_: v: v != null) {
    ffmpeg = pick cfg.ffmpeg cfg.ffmpegPackage "ffmpeg";
    ffprobe = pick cfg.ffprobe cfg.ffmpegPackage "ffprobe";
  };

  configFile = toml.generate "ff-config.toml" settings;
  hasSettings = settings != { };
in
{
  options.programs.ff = {
    enable = mkEnableOption "ff, a sane front-end for ffmpeg";

    package = mkOption {
      type = types.package;
      default = self.packages.${pkgs.stdenv.hostPlatform.system}.default;
      defaultText = lib.literalExpression "ff.packages.\${system}.default";
      description = "The ff package to install.";
    };

    ffmpegPackage = mkOption {
      type = types.nullOr types.package;
      default = null;
      example = lib.literalExpression "pkgs.ffmpeg-full";
      description = ''
        Package providing `ffmpeg` and `ffprobe`. Written to the config file
        as store paths. Leave unset to use the ffmpeg bundled with `package`.
      '';
    };

    ffmpeg = mkOption {
      type = types.nullOr types.str;
      default = null;
      example = "~/bin/ffmpeg";
      description = "Explicit path to ffmpeg. Wins over `ffmpegPackage`.";
    };

    ffprobe = mkOption {
      type = types.nullOr types.str;
      default = null;
      example = "~/bin/ffprobe";
      description = "Explicit path to ffprobe. Wins over `ffmpegPackage`.";
    };
  };

  config = mkIf cfg.enable {
    home.packages = [ cfg.package ];

    # ff uses the platform config dir: XDG on Linux, Application Support on macOS.
    xdg.configFile."ff/config.toml" = mkIf (hasSettings && !pkgs.stdenv.hostPlatform.isDarwin) {
      source = configFile;
    };
    home.file."Library/Application Support/tech.niceEli.ff/config.toml" =
      mkIf (hasSettings && pkgs.stdenv.hostPlatform.isDarwin)
        {
          source = configFile;
        };
  };
}
