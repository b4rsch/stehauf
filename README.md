# stehauf

Steh-Timer fürs System-Tray. Eine Runde:

1. **40 min sitzen**, dann klingelt es: *Aufstehen!*
2. **15 min stehen**, dann klingelt es: *Los, gehen!* (5 Minuten)
3. **5 min gehen**, dann ist die Runde fertig und der Timer lässt sich neu starten.

Das Tray-Icon zeigt die Restminuten in der Phasenfarbe (blau sitzen, orange stehen,
grün gehen). Linksklick startet eine neue Runde, wenn keine läuft. Im Rechtsklick-Menü
gibt es *Start*/*Neu starten*, *Stopp* und *Beenden*.

Geschrieben in Rust. Das Tray-Icon läuft über StatusNotifierItem (ksni), Meldungen
gehen direkt per D-Bus an den Notification-Daemon (mako, dunst, …).

Bei *Aufstehen!* und *Los, gehen!* ertönt ein Hornstoß: ein tiefer, langer
Blechbläserton mit Echo und Hall. Vor dem Aufsteh-Horn singt außerdem ein kleiner
Mönchschor eine kurze Phrase im Stil eines gregorianischen Chorals, mit paralleler
Quinte darunter und Kirchenhall. Beide Klänge synthetisiert stehauf selbst (keine
Aufnahmen, keine Sounddateien im Repo). Abgespielt wird über `pw-play` bzw. `paplay`.

| Sound | Probehören | Eigene Datei |
|---|---|---|
| Hornstoß | `stehauf horn` | `STEHAUF_SOUND=/pfad/datei.wav` |
| Mönchsgesang (vor dem Aufsteh-Horn) | `stehauf chant` | `STEHAUF_STAND_INTRO=/pfad/datei.wav` |

## Nutzung

```sh
nix run .                       # Tray-App starten
stehauf --sit 45 --stand 10     # eigene Phasenlängen (Minuten, Kommazahlen erlaubt)
stehauf start                   # laufende App (neu) starten lassen
stehauf stop                    # Runde abbrechen
stehauf status                  # Status als JSON
stehauf waybar                  # Status jede Sekunde als JSON für Waybar
stehauf horn                    # Hornstoß einmal abspielen
stehauf chant                   # Mönchsgesang einmal abspielen
```

Zum Ausprobieren: `nix run . -- --sit 0.1 --stand 0.1 --walk 0.1` (je 6 Sekunden).

## Einbinden per Flake

```nix
# flake.nix
inputs.stehauf.url = "git+file:///home/barsch/code/barsch/stehauf"; # oder später die Git-URL
inputs.stehauf.inputs.nixpkgs.follows = "nixpkgs";
```

### Home Manager (empfohlen)

Startet stehauf als systemd-User-Service mit der grafischen Session:

```nix
imports = [ inputs.stehauf.homeManagerModules.default ];

services.stehauf = {
  enable = true;
  # sitMinutes = 40;
  # standMinutes = 15;
  # walkMinutes = 5;
  # sound = ./mein-horn.wav;             # statt des Hornstoßes
  # standIntroSound = ./mein-intro.wav;  # statt des Mönchsgesangs
};
```

### Nur das Paket

```nix
home.packages = [ inputs.stehauf.packages.${pkgs.stdenv.hostPlatform.system}.default ];
# oder über das Overlay: nixpkgs.overlays = [ inputs.stehauf.overlays.default ]; → pkgs.stehauf
```

## Waybar

Das Tray-Icon erscheint im `tray`-Modul. Wer den Timer zusätzlich als Text in der Leiste
will, nimmt ein Custom-Modul (die Tray-App muss laufen):

```jsonc
"custom/stehauf": {
  "exec": "stehauf waybar",
  "return-type": "json",
  "format": "{}",
  "on-click": "stehauf start",
  "on-click-right": "stehauf stop"
}
```

CSS-Klassen: `idle`, `sit`, `stand`, `walk`, `done`, `stopped`.

## Entwicklung

```sh
nix develop
cargo test
cargo run -- --sit 0.1 --stand 0.1 --walk 0.1
nix flake check
```
