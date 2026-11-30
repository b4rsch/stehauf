{
  lib,
  python3Packages,
  qt6,
  libnotify,
  pipewire,
  sound-theme-freedesktop,
}:

python3Packages.buildPythonApplication {
  pname = "stehauf";
  version = "0.1.0";
  pyproject = true;

  src = lib.fileset.toSource {
    root = ../.;
    fileset = lib.fileset.unions [
      ../pyproject.toml
      ../src
      ../tests
      ../stehauf.desktop
    ];
  };

  build-system = [ python3Packages.setuptools ];
  dependencies = [ python3Packages.pyqt6 ];

  nativeBuildInputs = [ qt6.wrapQtAppsHook ];
  buildInputs = [
    qt6.qtbase
    qt6.qtwayland
  ];

  # Merge Qt's wrapper args into the Python wrapper instead of wrapping twice.
  dontWrapQtApps = true;
  preFixup = ''
    makeWrapperArgs+=("''${qtWrapperArgs[@]}")
  '';

  makeWrapperArgs = [
    "--suffix"
    "PATH"
    ":"
    (lib.makeBinPath [
      libnotify
      pipewire
    ])
    "--set-default"
    "STEHAUF_SOUND"
    "${sound-theme-freedesktop}/share/sounds/freedesktop/stereo/bell.oga"
  ];

  postInstall = ''
    install -Dm644 stehauf.desktop $out/share/applications/stehauf.desktop
  '';

  nativeCheckInputs = [ python3Packages.pytestCheckHook ];
  pythonImportsCheck = [ "stehauf.core" ];

  meta = {
    description = "Steh-Timer fürs Tray: 40 min sitzen, 15 min stehen, 5 min gehen";
    license = lib.licenses.mit;
    platforms = lib.platforms.linux;
    mainProgram = "stehauf";
  };
}
