{
  lib,
  rustPlatform,
  makeWrapper,
  ffmpeg,
}:

rustPlatform.buildRustPackage {
  pname = "ff";
  version = (lib.importTOML ../Cargo.toml).package.version;

  src = lib.fileset.toSource {
    root = ../.;
    fileset = lib.fileset.unions [
      ../Cargo.toml
      ../Cargo.lock
      ../src
    ];
  };

  cargoLock.lockFile = ../Cargo.lock;

  nativeBuildInputs = [ makeWrapper ];

  # Also puts ffmpeg on PATH inside `nix develop`.
  buildInputs = [ ffmpeg ];

  # Works out of the box; the config file's `ffmpeg`/`ffprobe` still win.
  postInstall = ''
    wrapProgram $out/bin/ff --prefix PATH : ${lib.makeBinPath [ ffmpeg ]}
  '';

  meta = {
    description = "A sane, modern front-end for ffmpeg";
    license = lib.licenses.mit;
    mainProgram = "ff";
  };
}
