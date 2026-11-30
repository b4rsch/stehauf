{
  lib,
  rustPlatform,
  makeWrapper,
  pipewire,
}:

let
  cargoToml = lib.importTOML ../Cargo.toml;
in
rustPlatform.buildRustPackage {
  pname = "stehauf";
  inherit (cargoToml.package) version;

  src = lib.fileset.toSource {
    root = ../.;
    fileset = lib.fileset.unions [
      ../Cargo.toml
      ../Cargo.lock
      ../src
      ../stehauf.desktop
    ];
  };

  cargoLock.lockFile = ../Cargo.lock;

  nativeBuildInputs = [ makeWrapper ];

  postInstall = ''
    install -Dm644 stehauf.desktop $out/share/applications/stehauf.desktop
    wrapProgram $out/bin/stehauf \
      --suffix PATH : ${lib.makeBinPath [ pipewire ]}
  '';

  meta = {
    description = cargoToml.package.description;
    license = lib.licenses.mit;
    platforms = lib.platforms.linux;
    mainProgram = "stehauf";
  };
}
