self:
{
  config,
  lib,
  pkgs,
  ...
}:

let
  cfg = config.services.stehauf;
  minutes = lib.types.addCheck lib.types.number (x: x > 0);
in
{
  options.services.stehauf = {
    enable = lib.mkEnableOption "stehauf, den Steh-Timer im Tray";

    package = lib.mkOption {
      type = lib.types.package;
      default = self.packages.${pkgs.stdenv.hostPlatform.system}.default;
      defaultText = lib.literalExpression "stehauf.packages.\${system}.default";
    };

    sitMinutes = lib.mkOption {
      type = minutes;
      default = 40;
      description = "Minuten sitzen, bevor die Aufsteh-Meldung kommt.";
    };

    standMinutes = lib.mkOption {
      type = minutes;
      default = 15;
      description = "Minuten stehen, bevor die Geh-Meldung kommt.";
    };

    walkMinutes = lib.mkOption {
      type = minutes;
      default = 5;
      description = "Minuten gehen, danach ist die Runde fertig.";
    };
  };

  config = lib.mkIf cfg.enable {
    home.packages = [ cfg.package ];

    systemd.user.services.stehauf = {
      Unit = {
        Description = "stehauf Steh-Timer";
        PartOf = [ "graphical-session.target" ];
        After = [
          "graphical-session.target"
          "tray.target"
        ];
        Requires = [ "tray.target" ];
      };
      Service = {
        ExecStart = lib.escapeShellArgs [
          (lib.getExe cfg.package)
          "--sit"
          (toString cfg.sitMinutes)
          "--stand"
          (toString cfg.standMinutes)
          "--walk"
          (toString cfg.walkMinutes)
        ];
        Restart = "on-failure";
        RestartSec = 3;
      };
      Install.WantedBy = [ "graphical-session.target" ];
    };
  };
}
