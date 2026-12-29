# 18. Updates

`lib/update` bringt neue Versionen deiner App zu ihren Benutzern. Es lädt ein signiertes Update herunter, spielt
es beim nächsten Start ein und kehrt zur alten Version zurück, wenn die neue nicht funktioniert.
[UPDATES.md](../../UPDATES.md) beschreibt alle Einzelheiten.

## Eine App mit Updates versehen

Beschreibe zuerst, woher Updates kommen und wer sie signieren darf:

```rust
fn update_config() -> update::Config {
    update::Config::new("Kritzel", rt::app_version!(), "https://example.org/kritzel/stable/update.json", UPDATE_KEYS)
}
```

| Argument | Bedeutung |
|---|---|
| Id | die Id deiner App |
| Version | die laufende Version. `rt::app_version!()` nimmt das `version=` aus deinem `PACKAGE`. |
| Adresse | wo `update.json` liegt |
| Schlüssel | die öffentlichen Ed25519-Schlüssel des Herausgebers, als Hex-Konstanten im Code |

Rufe dann `startup` als Erstes in `ui::main!` auf:

```rust
ui::main!({
    if let update::Startup::RolledBack(v) = update::startup(&update_config()) {
        // Version v ist nicht gestartet und wurde zurückgenommen: sag es dem Benutzer
    }
    ui::launch(&DESC, App::default(), &style::STYLE)
});
```

Rufe zuletzt `update::healthy(&cfg)` auf, sobald deine App funktioniert, zum Beispiel nach dem ersten Frame.

> **Achtung:** Ohne den Aufruf von `healthy` gilt jede neue Version als gescheitert, und der nächste Start kehrt
> zur alten zurück.

So läuft ein Update ab:

1. Die App lädt es herunter.
2. Das nächste `startup()` spielt es ein und startet damit neu.
3. Die neue Version läuft auf Probe, bis sie `healthy()` aufruft.
4. Findet ein Start die Probe noch offen, stellt er die alten Dateien wieder her und startet die alte Version
   neu. Diese erfährt davon durch `Startup::RolledBack`.

## Im Hintergrund prüfen und herunterladen

`update::Updater::new(cfg)` erledigt die Arbeit in einem Thread und weckt die Oberfläche mit `UIC_WAKE`:

| Funktion | Bedeutung |
|---|---|
| `start_check()` | sucht nach einer neueren Version |
| `start_download()` | lädt sie herunter |
| `status()` | wie weit es ist, für einen Dialog oder eine Statuszeile |
| `cancel()` | bricht ab |
| `apply()` | spielt das Update jetzt ein und startet das Programm neu |

Die Phase in `status()` sagt, was du zeigen kannst:

| Phase | Bedeutung |
|---|---|
| `Available` | es gibt eine neuere Version |
| `Downloading` | der Download läuft, `done` und `total` geben den Fortschritt an |
| `Ready` | heruntergeladen, wartet auf den nächsten Start |
| `Failed` | es ist gescheitert, mit dem Fehler |

## Ein Update veröffentlichen

Ein Kanal ist der Ordner auf deinem Server mit `update.json` und den Dateien. Diese Werkzeuge schreiben ihn:

| Werkzeug | Was es tut |
|---|---|
| `tools/update_manifest.py` | schreibt den Kanal und signiert ihn |
| `tools/package.py --update DIR` | macht dasselbe für jeden Style, während es die App verpackt |

Windows und Linux auf ARM64 sind eigene Ziele, `windows-aarch64` und `linux-aarch64`. `update::target()` nennt
das Ziel des laufenden Programms. Dieser Befehl fügt ihre Dateien dem Kanal hinzu, den der Lauf für x86-64 für
dieselbe Version geschrieben hat:

```sh
tools/package.py APP --arch aarch64 --update DIR
```

Eine `update.json` versorgt dann beide Prozessoren, und jedes Programm nimmt seinen eigenen Eintrag. Siehe
[ARM64.md](../../ARM64.md).

## Berechtigungen und Sicherheit

Alles wird gegen die Signatur geprüft. Eine App mit einer Datei `PERMISSIONS` braucht diese Regeln:

| Regel | Wofür |
|---|---|
| `net.connect` | die Downloads |
| `fs.write $EXE/**` | Dateien in den Ordner des Programms schreiben, der beschreibbar sein muss |
| `fs.write $APPIMAGE/**` | dasselbe bei einem AppImage |

Programme in Ordnern des Systems benutzen Updates der Art `package`.

## Wie jede Art der Installation aktualisiert wird

Dieselben Aufrufe funktionieren bei jeder Art der Installation. `update::install(&cfg)` sagt, welche es ist, als
`plat::pkg::Packaged`.

| Installation | Was ein Update tut |
|---|---|
| AppImage | ersetzt die Datei `.AppImage` durch den Eintrag `appimage` des Kanals, mit Probe und Rückkehr wie oben. In einem Ordner, den der Benutzer nicht beschreiben darf, bekommst du `Error::ReadOnly`. |
| signiertes AppImage | dasselbe, nimmt aber nur ein Update an, das mit demselben Schlüssel signiert ist |
| Flatpak | prüft und installiert über das Flatpak-Portal (`Kind::Flatpak`). `apply()` startet die neue Version. |
| MSIX, Snap | die Prüfung antwortet mit `Check::Managed(..)`: Der App Installer, der Store oder snapd aktualisiert es |
| App-Bundle unter macOS | nimmt den Eintrag `app` des Kanals und ersetzt das ganze `NAME.app` in einem Schritt. Vorher wird seine Signatur gegen die installierte geprüft. |

Mehr steht in [UPDATES.md](../../UPDATES.md) in den Abschnitten „Packages“ und „macOS app bundles“.
