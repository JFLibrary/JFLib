# Bestandsaufnahme 2026: Was JFLib zur vollwertigen GUI-Library fehlte

**Archiv.** Bis zum 2026-12-28 war dies die Roadmap; seitdem steht in [ROADMAP.md](ROADMAP.md), wie es weitergeht. Diese Datei
bleibt, weil Kommentare im Code, Tests und der Changelog auf ihre Abschnitte (§1 bis §13) und Nummern (U1 bis U28) verweisen, und
weil unter „Es fehlen“ und „Offen“ kleinere Reste stehen. Sie wird nicht mehr gepflegt: Manches hier ist überholt, etwa die
Veröffentlichung als Crates (§12, seit dem 2026-11-08 da), Safari (§9) oder VoiceOver (§11, von Hand geprüft).

Bestandsaufnahme vom 2026-10-16, erstellt anhand von `lib/ui`, `lib/plat`, `lib/text`,
[`Todo.md`](../Todo.md) und der internen Aufgabenliste der Arbeitspakete. Wo schon etwas
existiert, steht es unter „Vorhanden“, damit klar ist, worauf aufgebaut werden kann.

**Priorität:** **P1** = ohne das ist eine GUI-Library nicht vollwertig · **P2** = wird
erwartet · **P3** = optional / später
**Status:** *fehlt* · *teilweise* (Basis vorhanden) · *in Arbeit* · *erledigt*

Bekannte Grundgrenzen (Entscheidung „kein libc“): kein GPU-Rendering, kein fontconfig. Sie
stehen unten mit in der Liste, damit die Liste vollständig ist. (Die Barrierefreiheit läuft
inzwischen ohne libc über eigene D-Bus- und COM-Anbindungen, siehe Abschnitt 11.)

Abschnitt 13 (seit 2026-11-21) gilt den Crates außerhalb der GUI: was ihnen für eine universelle
Library fehlt und wo sie noch Sicherheitsfragen offen haben.

---

## 1. Berechtigungen und Sicherheit (wie bei Tauri)

Vorhanden: [`plat/capabilities.rs`](../lib/plat/capabilities.rs) meldet, welche Dienste der
Host bietet (13 `CAP_*`-Bits). Seit Paket 1 und 2 (2026-10-16) gibt es das Manifest
`apps/NAME/PERMISSIONS` ([PERMISSIONS.md](PERMISSIONS.md),
[`plat/policy.rs`](../lib/plat/policy.rs), [`ui/perm.rs`](../lib/ui/perm.rs)).

- **P1** · *erledigt* · Berechtigungs-Manifest pro App (`apps/NAME/PERMISSIONS` neben
  `TARGETS` / `STYLE`); `build_rs.py` prüft es, `ui::main!` und `rt::main!` installieren es,
  `plat` setzt es durch. Ohne Datei bleibt alles erlaubt.
- **P1** · *erledigt* · Scopes: Dateien unter Mustern mit `$CONFIG` / `$TEMP` / `$HOME` /
  `$EXE` / `$FONTS`, vom Nutzer gewählte Dateien (`fs.user`: Dialog, Drop, Kommandozeile),
  Prozesse, `open_url`-Schemes, Plugins, Drucken, Klangausgabe (`audio.output`, seit
  2026-10-22) und Netz (`net.connect` / `net.listen`:
  Namen, `*.domain`, IPs, Adressblöcke, `localhost`, Port-Bereiche; Namen werden beim
  Auflösen geprüft, ihre Adressen dann vorgemerkt).
- **P1** · *erledigt* · Zentrale Durchsetzung in `plat` (Dateien, `fs.rs`, Prozesse, Shell,
  Plugins, Drucken, Sockets und Namensauflösung inkl. `netio::dns`) statt in jeder App;
  Verweigerungen als `PERMDENY` auf stderr und in `plat::policy::denials()`,
  `capabilities()` blendet verweigerte Dienste aus. Seit 2026-10-18 in jedem Programm der App
  ([PERMISSIONS.md](PERMISSIONS.md) „Every program of the app“): `rt::main!` übergibt Name,
  Manifest und Assets über `rt::boot` an `plat::boot` (der Prozess-Einstieg von `plat`
  registriert sich, `rt` bleibt ohne `plat`), Konsolenprogramme behalten den Schlüssel nicht;
  Programme aus `BINS` (`cli` und `gui`) bekommen Manifest, App-Namen und `app://`, auf Wunsch
  ein eigenes `apps/NAME/PERMISSIONS.<bin>`; die Android-APK baut Manifest und Assets ein
  (`tools/android.py`). Getestet mit `apps/permcli` (Konsolen-Hauptprogramm, BINS mit eigenem
  und geteiltem Manifest, `gui`-Programm; je ein verbotener Systempfad) unter Windows und
  Linux. Unter Android gelten die Regeln für die virtuellen Dateien des Host-Adapters
  (`/config`, `/data`, `/tmp`, `/documents` …; `$EXE` ohne Wert, keine Prozesse/Sockets in
  `plat`); seit 2026-10-20 liegen sie als echte Dateien im internen Speicher, und die vom
  Nutzer gewählten Dokumente (`content://`, §9) brauchen bei einem Manifest `fs.user`. Auf
  einem Gerät läuft der Test nicht in der Suite.
- **P2** · *erledigt* (2026-10-19) · Laufzeit-Rückfragen („App möchte auf … zugreifen“) mit
  gespeicherter Entscheidung und Widerruf in den Einstellungen ([PERMISSIONS.md](PERMISSIONS.md)
  „Asking the user“): `ask KEY ARGS "Grund"` im Manifest (jeder Schlüssel außer `fs.user`), eine
  Entscheidung pro Zeile, eine schlichte Regel gewinnt. Die Prüfung bleibt in `plat` (jeder
  Thread): der UI-Thread zeigt den Bibliotheksdialog (was, Pfad/Host/Programm, Plugin, Grund,
  Regel; „Einmal erlauben“ / „Immer erlauben“ / „Ablehnen“ / „Nie erlauben“), sein eigener
  Zugriff wird solange abgelehnt und die App bekommt danach `UIC_PERMISSION`; andere Threads
  warten (60 s, `jfgui_PERM_TIMEOUT`) und werden dann abgelehnt; headless und
  Konsolenprogramme fragen nie (Skripte: `perm answer …`, Env `jfgui_PERM_ANSWER`). „Immer“ /
  „Nie“ liegen in `config://permission-decisions.txt` (die App selbst darf die Datei nicht
  schreiben), `ui.permissions_page(id)` listet alle Antworten mit Zurücksetzen. Getestet mit
  `apps/permprompt` (fünf `.uis`: Dialog und jede Antwort, Hintergrund-Thread mit Timeout,
  headless, gespeicherte Antworten, Agent) und `plattest --test permask` unter Windows und
  Linux. Es fehlen: Fragen pro Datei/Host statt pro Zeile, ein blockierender Dialog für den
  UI-Thread (die App muss auf `UIC_PERMISSION` erneut zugreifen), Schutz der Antwortdatei
  gegen nativen Code (nur `plat` verweigert sie), Browser/Android nur gebaut, nicht im Gerät
  getestet.
- **P2** · *erledigt* (2026-10-21) · Sicherer Speicher für Geheimnisse (seit 2026-10-17, [SECRETS.md](SECRETS.md)):
  `plat::secret` (`secret_set` / `secret_get` / `secret_delete` / `secret_available`), Namen mit
  dem App-Präfix (`vfs::app_id()`), Manifest-Recht `secrets`. Windows: Credential Manager
  (generische Einträge, `CRED_PERSIST_LOCAL_MACHINE`), Werte über 2560 Bytes per DPAPI als
  Datei unter `data://secrets/`, im Eintrag per SHA-256 gebunden. Linux: Secret Service über
  den eigenen D-Bus-Client, Transport verschlüsselt (`dh-ietf1024-sha256-aes128-cbc-pkcs7`,
  dafür AES-Entschlüsselung und `pow_ct` in `lib/crypto`), Entsperr-Prompts, fehlende
  Standardsammlung; ohne Dienst `Unavailable`, kein Klartext-Fallback. Getestet mit dem echten
  Credential Manager (`plattest --test secret`) und einem Fake-Secret-Service
  (`tools/platshared/secret_bus.py`). Android (2026-10-21): ein AES-256-GCM-Schlüssel pro App
  im Android Keystore (Alias `jfgui-secrets`, beim ersten `secret_set` erzeugt, nicht
  exportierbar, ohne Nutzerauthentifizierung, auch bei gesperrtem Gerät nutzbar), die Werte
  damit verschlüsselt (Name als zusätzliche Daten) in `noBackupFilesDir/jfgui-secrets/<SHA-256
  des Namens>.bin`, geschrieben über `AtomicFile` (`android/GallerySecrets.java`, synchron über
  `GalleryHost.call`). Browser (2026-10-21): Speicher des Web-Hosts (`web/secrets.js`), ein
  nicht extrahierbarer WebCrypto-AES-GCM-Schlüssel pro App und die verschlüsselten Werte in
  IndexedDB (`jfgui-secrets-v1`); der Host entschlüsselt die Einträge vor dem Start, `set` und
  `delete` ändern die Kopie sofort und werden der Reihe nach asynchron festgeschrieben
  (scheitert das, meldet der Eintrag `Failed`); ohne sicheren Kontext `Unavailable`. Getestet
  auf einem x86_64-Emulator mit Android 15 / API 35 (`apps/androidGallery/tests/android_secrets.py`:
  Selbsttest 33 + 9 Prüfungen, Schlüssel und Dateien von außen, eine beschädigte Datei,
  Neustart, Shell-Nutzer ohne Zugriff) und in Chromium und Firefox
  (`apps/androidGallery/tests/secrets_web.mjs`, auch die Threads-Variante). Es fehlt (bewusst):
  Trennung der Programme eines Nutzers durch das OS auf dem Desktop, Schutz vor Skripten
  desselben Origins im Browser, an Nutzerauthentifizierung gebundene Schlüssel. Nicht geprüft:
  ein echtes Android-Gerät mit TEE oder StrongBox.
- **P2** · *erledigt* (2026-10-19) · Rechte für native Plugins und Module und Rechte pro
  Aktion für die Agent-/MCP-Steuerung ([PERMISSIONS.md](PERMISSIONS.md) „Plugins“, „Agent
  control“). Plugins: `<name>.permissions` neben der Bibliothek (Manifest-Syntax ohne `ask` /
  Agent-Zeilen, `$PLUGIN`), `plat::policy::plugin_rights` / `on_behalf`: Aufrufe im Auftrag des
  Plugins brauchen seine Rechte **und** die der App (Dateien, Netz, Namen, Prozesse, URLs,
  Plugins, Drucken, Geheimnisse, Autostart), Pool-Jobs und `parallel_for` behalten den
  Scope, verschachtelte Scopes schneiden sich; App mit Manifest + Plugin ohne = nichts.
  PaintCraft lädt die Rechte vor der Bibliothek und ruft Plugin-Code darin auf. Module
  (`modules/`) haben in ihrer Host-Tabelle gar keine Datei-/Netz-/Prozessfunktionen. Agent:
  `agent_core::Access` (`ActionSpec::confirm()` / `local_only()`) und `agent.confirm` /
  `agent.deny` im Manifest; Bestätigung pro Aktion über denselben Dialog, Fehler `forbidden`
  / `confirmation_required` an den Agenten; `ui.command` einer Domänenaktion hat deren Recht,
  `ui.*`-Eingaben sind gesperrt, solange eine Rückfrage offen ist. Getestet mit
  `plattest --test plugperm` und `apps/permprompt/tests/agent.uis`. Es fehlt (bewusst): ein
  echter Sandkasten für In-Process-Plugins (Plugin-Code kann `plat` umgehen, siehe
  PERMISSIONS.md; dafür ein eigener Prozess oder die OS-Sandbox, P3); `ui.click` auf einen
  Knopf einer gesperrten Aktion läuft als Nutzereingabe (Apps sperren dafür `ui.*`).
- **P3** · *erledigt* (2026-10-22) · OS-Sandbox nutzen ([PERMISSIONS.md](PERMISSIONS.md)
  „OS sandbox", [`plat/sandbox.rs`](../lib/plat/sandbox.rs)): opt-in pro App über eine Zeile
  `sandbox` (bestmöglich) oder `sandbox strict` (startet nicht ohne OS-Durchsetzung) im
  Manifest; `plat::boot` wendet sie nach dem Installieren des Manifests an, bevor App-Code oder
  Threads laufen, Apps ohne die Zeile bleiben unverändert. **Linux** (`linux_sandbox.rs`, rohe
  Syscalls, ABI-Erkennung): Landlock beschränkt das Dateisystem auf die Ordner des Manifests
  plus die Systempfade, die die Bibliothek liest (`/usr`, `/etc`, Schriften, `/proc` … nur
  lesen; `/tmp`, `$XDG_RUNTIME_DIR`, `/dev` schreibbar), und TCP-bind/connect auf die Ports von
  `net.listen`/`net.connect` (Landlock-ABI 4+); seccomp-bpf verbietet eine Liste gefährlicher
  Syscalls (ptrace, process_vm_\*, kexec, Modul-Laden, mount, bpf, perf_event_open,
  userfaultfd, keyctl …) mit EPERM und `execve`, wenn das Manifest kein Programm erlaubt (auch
  `spawn_self`). Die Anzeige-Sockets (X11/Wayland, auch D-Bus, PulseAudio) sind Unix-Sockets:
  Verbinden wird von Landlock nicht gefiltert. Vom Nutzer zur Laufzeit gewählte Dateien
  (`fs.user`) kann Landlock nicht nachträglich freigeben – in einer Flatpak laufen sie über das
  Dokumente-Portal, nativ bleibt der Dialogpfad außerhalb der Freigaben (dokumentiert).
  **Windows** (`win_sandbox.rs`): Prozess-Mitigation-Policies (`SetProcessMitigationPolicy`):
  Image-Load (keine Remote-/Low-Label-Images), Extension-Points aus,   dynamischer Code verboten
    (außer das Manifest erlaubt Plugins; `VirtualAlloc(PAGE_EXECUTE_READWRITE)` scheitert dann); `strict`
  sperrt zusätzlich die Erzeugung von Kindprozessen, wenn weder `process` noch `url`/`print`
  im Manifest stehen (geprüft: `CreateProcess` scheitert). AppContainer per Re-exec ist bewusst nicht
  umgesetzt (bräuchte ACL-Änderungen an den echten Nutzerordnern und Tests pro App; die
  MSIX-Capabilities in `tools/pkg_msix.py` folgen schon dem Manifest, docs). **Flatpak**: die
  finish-args aus `tools/pkg_linux.py` sind bereits so eng wie das Manifest (Portale statt
  Löcher), der In-Process-Sandkasten greift darin zusätzlich. Getestet mit `apps/sandboxtest`
  (`sandbox strict`, versucht per rohen Syscalls Verbotenes und Erlaubtes) unter Windows und
  Linux (WSL, Landlock-ABI 7) und `plattest --test permask`.
- **P3** · *teilweise* (2026-11-01) · OS-Berechtigungen für Kamera, Mikrofon und Standort
  (Android-Laufzeitrechte, Portale). Standort erledigt auf Android und im Browser: die Rechte
  `location` und `sensors` im Manifest (auch mit `ask`, `PERMDENY`), `plat::sensors`
  ([GUIDE §36](GUIDE.md)), Androids `ACCESS_FINE_LOCATION` / `ACCESS_COARSE_LOCATION` aus einer
  Nutzeraktion gefragt, abgelehnt und zurückgenommen behandelt, `tools/android.py` verweigert ein
  Manifest ohne sie. Das Mikrofon ist für alle Systeme gebaut (2026-12-17): das Recht `audio.input` (auch mit
  `ask`), `plat::audio::Capture` ([GUIDE §33](guide/33-sound.md#the-microphone)), Androids `RECORD_AUDIO`, die Fragen von
  Browser, macOS und iOS, MSIX- und Flatpak-Rechte; an einem echten Mikrofon gehört ist es bisher nur auf dem iPhone. Darauf der
  Sprachchat `lib/voice` ([VOICECHAT.md](VOICECHAT.md)): Codec, Jitterpuffer, Client und Relay, `apps/voicechat`. Es fehlt:
  die Kamera; beim Standort melden Windows und Linux „nicht verfügbar“.
  Eine native Version nähme unter Windows `Windows.Devices.Sensors` und
  `Windows.Devices.Geolocation` (über `win_winrt.rs`; MSIX: `DeviceCapability location`), unter
  Linux iio-sensor-proxy (`net.hadess.SensorProxy` auf dem Systembus) und GeoClue
  (`org.freedesktop.GeoClue2`, in Flatpak das Location-Portal), beides über `linux_dbus.rs`.

## 2. Virtuelles Dateisystem und Ressourcen

Vorhanden: [`plat/vfs.rs`](../lib/plat/vfs.rs) ([VFS.md](VFS.md)) seit 2026-10-16,
[`plat/web_files.rs`](../lib/plat/web_files.rs) (virtuelle Dateien im Browser),
[`plat/fs.rs`](../lib/plat/fs.rs), [`plat/watch.rs`](../lib/plat/watch.rs),
[`plat/dirs.rs`](../lib/plat/dirs.rs) (Standardordner), [`plat/trash.rs`](../lib/plat/trash.rs)
(Papierkorb), [`lib/archive`](../lib/archive/lib.rs).

- **P1** · *erledigt* (2026-10-22) · Einheitliche VFS-Schicht für nativ, Web und Android: Alle
  Datei-Funktionen von `plat` verstehen `schema://pfad`. Fertig sind:
  - `app://` mit den eingebetteten Assets
  - `config://`, `data://`, `cache://` als App-Ordner, durch die Berechtigungen immer erlaubt
  - `mem://` im Speicher
  - eigene Mounts: `DirFs`, `Overlay` für Themes und Mods, `Sub`, `Bundle`, ZIP über
    `archive::ZipFs`
  - seit 2026-10-18 ([VFS.md](VFS.md)): `File`-Streams (`open`, `create_new`, `open_temp`) und
    `FileLock` auf jedem Mount – `MemFs` mit geteilten Bytes (Schreiben sofort sichtbar),
    `Bundle` (gespeicherte Dateien ohne Kopie, LZ4 einmal entpackt), `ZipFs` (nur lesen),
    `Overlay`/`Sub` über ihre Schichten, eigene Provider über `Provider::open` (`Opened`) oder
    ganz gelesen und beim `sync`/Drop zurückgeschrieben; `FileLock` ohne OS-Datei gilt im
    Prozess
  - `plat::fs` auf Mounts: Ordner-Mounts als OS-Pfad (geprüft), sonst `stat` (Art, Größe,
    Zeiten), `read_dir`, `set_times` (`MemFs`; ZIP: DOS-Zeit als UTC; Bundles ohne Zeit),
    keine Links
  - Whiteouts im Overlay: `.wh.NAME` in der oberen Schicht verbirgt Dateien und Ordner der
    unteren, ein neu angelegter Ordner wird mit `.wh..wh..opq` undurchsichtig; `rename` kopiert
    nach oben; ein `DirFs` oben behält die Marker auf der Platte
  - seit 2026-10-20 ([VFS.md](VFS.md) „Android“): Android SAF als `content://`
    (`plat::content::ContentFs` über den `ContentResolver`, Host-Aufruf über JNI): einzelne
    Dokumente und gewählte Ordner, darunter Namen nach Anzeigenamen; `read_file`,
    `write_file`, `File`-Streams auf dem Dateideskriptor, `AtomicFile` (an Ort und Stelle),
    `mkdir`, `delete`, `rename`, `dir_list`, `vfs::stat`, `plat::display_name`; dauerhafte
    Freigaben. Getestet auf dem Desktop gegen einen SAF-Anbieter im Speicher (`plattest --test
    content`) und auf dem Emulator gegen Androids Speicher-Anbieter (§9)
  - seit 2026-10-22 ([VFS.md](VFS.md) „Android“, „The browser“, „Flatpak“): Datei-Handles aus
    Portalen und Dokumenten
    - Browser (Chromium, File System Access API, `web/handles.js`): `ui.filedlg` /
      `plat::file_dialog` mit `FD_OPEN` / `FD_SAVE` und `pick_file` zeigen die Picker des
      Systems; die gewählte Datei ist `/handles/ID/NAME`, an ihr Handle gebunden, und jede
      Änderung (`write_file`, `AtomicFile`, `rename`, `File`-`sync`/Drop) wird per
      `createWritable` zurückgeschrieben (Swap-Datei des Browsers: ein Fehler lässt die Datei
      unverändert; `persist` liefert die Anfrage, `Durable`). Handles bleiben in IndexedDB
      (`jfgui-handles-v1`); nach dem Neuladen liest der Host Dateien mit weiter gewährter
      Berechtigung vor dem Start ein, sonst `plat::web::reopen(path)` aus der Geste des Nutzers
      (fragt nach der Berechtigung). Firefox/Safari: wie bisher eigener Dialog, `/imports`,
      Download
    - Android `content://`: Schreiben über ein Journal (`data://.content-journal`, erst die
      Kopie, dann „rwt“ an Ort und Stelle, Zurücklesen und Vergleichen, Kopie weg;
      unterbrochene Schreibvorgänge vollendet `ContentFs::recover` beim nächsten Start), die
      Dokument-ID bleibt; Namens-Cache in gewählten Bäumen (Dokument-URI je Pfad, jedes
      Dokument vor Gebrauch einmal gefragt, vergessen bei create/delete/rename, geleert bei
      gemeldeten Änderungen über einen `ContentObserver`, höchstens 60 s)
    - Flatpak: Dokumente des Dokumenten-Portals (`$XDG_RUNTIME_DIR/doc/ID/NAME`) sind im
      Sandkasten mit `fs.user` ohne neue Freigabe erlaubt; der Dateidialog des Portals liefert
      dauerhafte Dokumente (geprüft mit xdg-desktop-portal 1.18), sie öffnen nach einem Neustart
      aus `ui.recent_add` ohne Dialog. `plat::persistent_name` fragt `Documents.Add` (persistent,
      eigener D-Bus-Client mit Deskriptor-Übergabe) nach der dauerhaften ID
    - getestet: `files_web.mjs` (Chromium mit OPFS-Handles statt der echten Picker, Firefox),
      `android_files.py` auf dem Emulator (überschreiben, Cache, gemeldete Änderung, nach sechs
      Bytes unterbrochener Schreibvorgang), `plattest --test content`, `docs_bus.py` (falsches
      Portal; `--real` xdg-document-portal und der Dateidialog von xdg-desktop-portal für eine
      App in einer `bwrap`-Sandbox)

  Grenzen: Dokumente aus „Öffnen mit“ und Datei-Transfer gelten im Flatpak nur für die Sitzung
  (das Portal liefert für Deskriptoren auf seinem Mount die eigene ID, eine App kann sie nicht
  dauerhaft machen); im Browser nur Chromium, keine Ordner-Handles, keine Handles für
  gezogene Dateien; `content://` zeigt anderen Apps während des Schreibens einen Teil
- **P1** · *erledigt* · Assets beim Build bündeln: `apps/NAME/assets/` wird von
  `tools/assetpack.py` als JFA1 gepackt (LZ4 wie `lib/compress`, „stored“, wenn LZ4 nicht
  mindestens ein Zehntel spart) und per `include_bytes!` eingebettet. Der Inhalts-Hash steuert
  den Rebuild, `ui::main!` und `rt::main!` mounten das Bundle als `app://`, seit 2026-10-18
  auch in Programmen aus `BINS` und in Android-Builds.
- **P1** · *erledigt* · Pfade normalisieren und `..`-Ausbrüche verhindern
  (`plat::policy::normalize`: Windows-Präfixe, UNC, Laufwerke, Geräte- und Stream-Namen;
  unter Linux wird `..` abgelehnt, weil der Kernel es erst nach Symlinks anwendet). Die
  Prüfung ist lexikalisch: Symlinks in erlaubten Ordnern können noch hinausführen.
- **P2** · *erledigt* · Alle Standardordner ([`plat/dirs.rs`](../lib/plat/dirs.rs), seit
  2026-10-17): neben `config_dir`, `data_dir`, `cache_dir`, `temp_dir`, `home` jetzt
  `log_dir` (Linux `$XDG_STATE_HOME`, Windows `%LOCALAPPDATA%`) und
  `user_dir(DIR_DESKTOP | DIR_DOCUMENTS | DIR_DOWNLOADS | DIR_PICTURES | DIR_MUSIC |
  DIR_VIDEOS)`: Windows über `SHGetKnownFolderPath` (auch verschobene Ordner, OneDrive; der
  Installer nutzt dieselbe Funktion), Linux aus `~/.config/user-dirs.dirs` (`$HOME`-Ersetzung,
  Escapes, sonst `$HOME/Documents` …), Browser/Android nur `/documents`. Als VFS-Schemes
  `logs://` (immer erlaubt, `vfs::app_dir(APP_LOG)`) und `desktop://`, `documents://`,
  `downloads://`, `pictures://`, `music://`, `videos://` (nur mit Regeln); im Manifest
  `$APPLOG`, `$DESKTOP`, `$DOCUMENTS`, `$DOWNLOADS`, `$PICTURES`, `$MUSIC`, `$VIDEOS`. Das
  Logging schreibt jetzt nach `logs://APP.log` statt `data://logs/APP.log`.
- **P2** · *erledigt* · In den Papierkorb verschieben statt löschen: `plat::trash(path)`
  ([`plat/trash.rs`](../lib/plat/trash.rs), seit 2026-10-17). Windows `IFileOperation` mit
  `FOFX_RECYCLEONDELETE` auf eigenem STA-Thread; ein Progress-Sink lehnt ab, wo die Shell
  endgültig löschen würde (Laufwerk ohne Papierkorb, Netzfreigabe) – dann bleibt die Datei
  und `trash` liefert `false`. Linux nach der freedesktop-Spezifikation
  (`$XDG_DATA_HOME/Trash`, auf anderen Dateisystemen `.Trash/$uid` bzw. `.Trash-$uid` im
  Mountpunkt, `.trashinfo` exklusiv zuerst, Namenskollisionen als `a.2.txt`). Zählt als
  Schreiben auf den Pfad (`fs.write`). Es fehlen: Ortszeit im `DeletionDate` (heute UTC),
  `directorysizes`, Papierkorb im Browser und unter Android.
- **P2** · *erledigt* · Asynchrone bzw. streamende Datei-API mit Fortschritt und Abbruch
  ([`plat/aio.rs`](../lib/plat/aio.rs), seit 2026-10-18): `aio::read_file`, `write_file`,
  `copy_file` laufen stückweise (Vorgabe 256 KiB) auf dem Blocking-Pool von `plat::task`, mit
  `Ctl` (Fortschritt in Bytes, `CancelToken`, Stückgröße); `Reader` / `Writer` lesen bzw.
  schreiben Stück für Stück, jedes Stück ein Pool-Job. Geschrieben wird atomar wie
  `write_file` über das neue `plat::AtomicFile` (Geschwisterdatei, Commit per Rename, Linux
  behält die Zugriffsrechte; auf Mounts eine `NAME.tmp-..`-Datei des Providers): Abbruch,
  Fehler oder Drop entfernen die Geschwisterdatei, das Ziel bleibt unverändert. VFS-Routing und
  Berechtigungen gelten unverändert (dieselben Aufrufe auf dem Pool-Thread, ein
  `Key::trusted`-Aufrufer bleibt dort vertrauenswürdig). `netio::Client::download` schreibt
  HTTP-Antworten genauso. Getestet mit `plattest --test async` (u. a. Abbruch zwischen zwei
  Stücken über einen „gated“ Mount, Rechte, Policy im Kindprozess) und `apps/asynctest`. Es
  fehlen: echte asynchrone OS-E/A (IOCP / io_uring; heute belegt jede laufende Operation einen
  Pool-Thread), ein asynchrones `dir_list` / `stat`; unter Android und im Browser ohne Shared
  Memory laufen die Jobs ohne Threads zwischen den Frames.
- **P3** · *teilweise* · „Zuletzt verwendet“ auf OS-Ebene ([`plat/recent.rs`](../lib/plat/recent.rs),
  seit 2026-10-19, erweitert 2026-10-30, GUIDE §21): `plat::recent_add(path)`, `recent_list(max)`,
  `recent_remove`, `recent_clear`; in der UI `ui.recent_add(path)` mit der eigenen Liste der App
  (`ui.recent_files()`, `config://recent.list`, höchstens `RECENT_KEEP`) und `ui.recent_open(path)`
  (`Ready`, `Asking` mit `UIC_RECENT` / `ui.recent_reopened()`, `Missing`). Windows:
  `SHAddToRecentDocs` (Explorer: Start/Schnellzugriff, Recent-Ordner; mit expliziter
  AppUserModelID `SHARD_APPIDINFO`), Rücklesen über `IApplicationDocumentLists`, Entfernen über
  `IApplicationDestinations` (beide mit `SetAppID`); `ui.taskbar_tasks` behält die Kategorie
  „Zuletzt verwendet“ (`AppendKnownCategory`). Explizite AppUserModelID (seit 2026-10-30): die
  `app_id` aus `PACKAGE`, gesetzt von `ui::main!` vor dem ersten Fenster, sobald das Setup das
  Programm installiert hat (`app_id=` in `install.ini`) oder `--register` es registriert hat
  (`config://assoc.list`); das Setup schreibt sie in seine Verknüpfungen
  (`System.AppUserModel.ID`), in die ProgIDs (`AppUserModelID`) und in Taskleisten-Pins älterer
  Versionen (`plat::inst::pins_set_app_id`), `package.py` trägt sie ins Setup-Manifest ein;
  Builds aus `build/`, Apps ohne `PACKAGE` und MSIX bleiben bei der abgeleiteten ID,
  `jfgui_AUMID` für Tests. Linux: `~/.local/share/recently-used.xbel` im freedesktop-Format
  (GTK/KDE: MIME-Typ, Eintrag der App mit `exec` und `count`), unter Sperre geändert und atomar
  ersetzt, fremde Lesezeichen bleiben Byte für Byte; Flatpak: die Zeile `recent` in
  `PERMISSIONS` gibt dem Paket `--filesystem=xdg-data/recently-used.xbel` (`tools/pkg_linux.py`).
  Browser: die Liste der App übersteht Neuladen (auch geleert: eine leere Datei, der Speicher
  kennt kein Löschen); Chromium öffnet Einträge über die Handles wieder (beim Start eingelesen
  oder `recent_open` fragt aus der Geste nach der Berechtigung), Firefox/Safari nur die Liste.
  Android: die Liste übersteht Neustarts, die Freigaben der gewählten Dokumente bleiben
  (`takePersistableUriPermission`) und werden zurückgegeben, wenn ein Dokument die Liste
  verlässt (verdrängt, entfernt, geleert; Ordner-Freigaben bleiben). Nur Dateien, die die App
  lesen darf (`fs.read` / `fs.user`); Headless-Läufe schreiben nichts ins System;
  `jfgui_RECENT=DATEI` lenkt auf eine xbel-Datei um (alle OS, Tests). Getestet mit
  `plattest --test recent` (xbel, GLib-Datei, Manifest; Windows: die ID, Verknüpfungen und Pins
  in einem Testordner, ProgID), von Hand `--test recent-win` (ohne Fenster), `files_web.mjs`
  (Chromium, Firefox) und `android_files.py` (Emulator, API 35). Befund Windows 11 25H2 (26200):
  `SHAddToRecentDocs` legt die Jump List der ID an (abgeleitete wie explizite ID: die Datei in
  `AutomaticDestinations` entsteht), lässt sie aber leer – auch mit registriertem Typ samt
  `AppUserModelID` im ProgID, Standard der Endung, Startmenü-Verknüpfung mit der ID und COM auf
  dem Thread; die Datei landet in Explorers eigenen Listen. Es fehlen: Einträge in der Jump List
  der App (eine eigene Kategorie aus der Liste der App über `ICustomDestinationList::AppendCategory`
  mit `IShellLink`-Einträgen hinge nicht an Windows' Zuordnung); Explorer behält entfernte
  Einträge (Start/Schnellzugriff, der Nutzer entfernt sie dort); Toasts mit expliziter ID
  ohne Startmenü-Verknüpfung (`--register`) nicht am Bildschirm geprüft; Firefox öffnet nur, was
  die App selbst gespeichert hat.

## 3. Desktop-Integration

- **P1** · *erledigt* · Nur eine Instanz (`AF_SINGLE_INSTANCE`, `plat::instance`): Spätere
  Starts geben Ordner und Kommandozeile an die laufende Instanz (Windows: Named Pipe pro
  Nutzer-SID; Linux: abstrakter Socket pro UID; beide Seiten prüfen den Nutzer). Das Fenster
  kommt nach vorn, die App bekommt `UIC_OPEN`. PaintCraft öffnet so Dateien als Tabs.
- **P1** · *erledigt* · Dateizuordnungen und URL-Schemes: `PACKAGE` `filetypes=` / `schemes=`.
  Das Windows-Setup registriert ProgIDs, „Öffnen mit“ und Schemes unter HKCU (das Deinstallieren
  entfernt sie wieder), das .deb trägt `MimeType=` und `%U` / `%F` ein, eigene Typen bekommen
  ein shared-mime-info-Paket; MSIX (`windows.fileTypeAssociation`, `windows.protocol`, jede
  Endung nur einmal) und Flatpak (exportierte .desktop-Datei und MIME-Paket) deklarieren sie
  selbst. Seit 2026-10-19 ohne Setup ([`plat/assoc.rs`](../lib/plat/assoc.rs), GUIDE §21):
  jede App mit `ui::main!` versteht `--register`, `--register-replace` und `--unregister`
  (API `plat::assoc::assoc_register` / `assoc_conflicts` / `assoc_unregister`; `build_rs.py`
  baut PACKAGE als `JFGUI_PACKAGE` ein). Windows schreibt die Schlüssel des Setups unter
  `HKCU\Software\Classes` (gemeinsame Definition `reg_entries`, auch für das Setup) und meldet
  `SHChangeNotify`; Linux `~/.local/share/applications/<app_id>.desktop`, eigene Typen als
  `~/.local/share/mime/packages/<app_id>.xml` und Standards direkt in `mimeapps.list` (ohne
  `xdg-mime`; `update-mime-database` / `update-desktop-database` nur, wenn vorhanden).
  Standards anderer Programme (Standard-ProgID einer Endung, gleichnamiger Schlüssel mit
  anderem Befehl, `mimeapps.list`-Eintrag, andere .desktop-Datei mit dem Typ) werden nur nach
  Rückfrage übernommen; `UserChoice` bleibt immer. Ein Protokoll (`config://assoc.list`)
  erlaubt exaktes Entfernen samt Wiederherstellen des Ersetzten. Linux-Dateimanager und
  Flatpaks Dokument-Portal übergeben `file://`-URIs: `Request::paths()`, der `fs.user`-Grant
  und `plat::assoc::file_uri_path` machen Pfade daraus. Getestet mit `plattest --test assoc`
  (Windows: Testnamen im echten HKCU, wieder entfernt; Linux: XDG-Ordner im Scratch,
  `desktop-file-validate`, `update-mime-database`) und `tools/pkg_check.py` (MakeAppx,
  desktop-file-validate, appstreamcli). Es fehlen: macOS; eine Abfrage-UI in der App (die API
  liefert die Konflikte, die App fragt selbst); in MSIX und Flatpak ist `--register`
  `Unavailable`; ein Symbol für die selbst registrierte .desktop-Datei (Entwickler-Builds haben
  kein installiertes Icon).
- **P1** · *erledigt* · OS-Benachrichtigungen (`plat::tray::notify`, `ui.notify`; Klick →
  `UIC_NOTE`): Windows als Balloon des Infobereich-Symbols, den Windows 10/11 als Toast zeigt;
  Linux über `org.freedesktop.Notifications` mit Bild und Standard-Aktion. Browser (seit
  2026-11-01, `web/notify.js`): die Notification-API, die Erlaubnis aus der Geste des Klicks
  erfragt, Klick holt den Tab nach vorn; Android: NotificationManager mit Kanal,
  `POST_NOTIFICATIONS` zur Laufzeit (API 33+), Tippen öffnet die Activity, Wegwischen meldet
  `UIC_NOTE_GONE` (`android/GalleryNotify.java`). Getestet mit
  `apps/androidGallery/tests/system_web.mjs` (Chromium, Firefox) und `android_system.py`
  (Emulator API 35). Es fehlen noch: echte WinRT-Toasts mit Buttons; Benachrichtigungen im
  Browser auf Android (nur über einen Service Worker).
- **P1** · *erledigt* · Symbol im Infobereich (`ui.tray_set` mit Menü aus der Befehlstabelle,
  `UIC_TRAY`): Windows `Shell_NotifyIconW` mit nativem Menü; Linux StatusNotifierItem mit
  dbusmenu auf einer eigenen D-Bus-Verbindung (getestet gegen einen Fake-Bus). GNOME zeigt
  StatusNotifierItems nur mit AppIndicator-Erweiterung.
- **P2** · *erledigt* · Systemeinstellungen live übernehmen
  ([`plat/settings.rs`](../lib/plat/settings.rs)): Hell / Dunkel, Akzentfarbe, hoher Kontrast
  mit Farben, „Animationen reduzieren“, Textskalierung, Doppelklickzeit, Blinkrate des Cursors –
  beim Start und live über `UIC_SETTINGS`. Windows aus Registry und Systemaufrufen
  (`SPI_GETHIGHCONTRAST`, `GetSysColor`, `SPI_GETCLIENTAREAANIMATION`, `TextScaleFactor`,
  `GetDoubleClickTime`, `GetCaretBlinkTime`), Linux aus dem Settings-Portal
  (`org.freedesktop.appearance`, GNOME-Schlüssel; getestet gegen ein Fake-Portal); die
  Systemsprache seit §5. Seit 2026-10-31 ohne Portal (oder für das, was es nicht sagt) aus den
  Dateien: GTKs `gtk-4.0` / `gtk-3.0/settings.ini` (`gtk-application-prefer-dark-theme`,
  `gtk-theme-name` auf `-dark`), dann KDEs `kdeglobals` (Helligkeit von `[Colors:Window]
  BackgroundNormal`, sonst `ColorScheme`; `AccentColor` unter KDE oder ohne Portal), live über
  inotify; dazu GNOMEs Titelleisten-Einstellungen (`button-layout`, `action-*-titlebar`) für die
  eigene Titelleiste (siehe „Eigene Titelleiste unter Linux“). Getestet mit `plattest --test
  settings` (Dateien in einem Scratch-`XDG_CONFIG_HOME`), `settings_bus.py` (zweiter Lauf mit
  einem Portal ohne Erscheinungsbild-Schlüssel) und `life_bus.py` (`SettingChanged` von
  `button-layout`, eine umbenannte `kdeglobals`). Browser (seit 2026-11-01, `web/system.js`):
  `prefers-color-scheme`, `prefers-contrast`, `forced-colors` mit den Systemfarben,
  `prefers-reduced-motion`, die Standard-Schriftgröße als Textskalierung, live über
  Media-Query-Listener; Android: Nachtmodus und Schriftgröße der Konfiguration
  (`onConfigurationChanged`), `ANIMATOR_DURATION_SCALE` 0, kontrastreicher Text, Kontraststufe
  (API 34), Akzent aus den dynamischen Farben (API 31+; `android/GallerySystem.java`).
  `jfgui_*`-Variablen überschreiben, headless gelten nur sie. Es fehlen noch: Akzentfarbe im
  Browser (`AccentColor` ist nicht überall die des Systems); die systemweiten Dateien
  (`/etc/xdg/kdeglobals`, `/etc/gtk-3.0`) und KDEs Farbschema-Dateien selbst werden nicht
  gelesen.
- **P2** · *erledigt* (2026-10-31) · Eigene Titelleiste unter Linux wie GTK
  ([`ui/chrome.rs`](../lib/ui/chrome.rs)): Ohne serverseitige Dekorationen (mutter, WSLg) und
  mit `AF_CUSTOM_TITLEBAR` folgen die Knöpfe GNOMEs `button-layout` (links / rechts, fehlende
  ausgeblendet, RTL gespiegelt wie GTK), Doppel-, Mittel- und Rechtsklick auf die Leiste
  `action-double-click-titlebar` usw. (`toggle-maximize`, `minimize`, `lower` (nur X11),
  `menu`, `none`), live über `SettingChanged`; Nebenfenster legen ihren Schließen-Knopf auf die
  Seite von `close`. Die Knöpfe gewinnen gegen den Resize-Rand (oberste Zeile, Ecke von
  „Schließen“), der Rand bleibt daneben nutzbar und fehlt an gekachelten Kanten
  (`WST_TILED_*`), maximiert und im Vollbild; `jfgui_CSD=1` fordert unter Linux auch keinen
  Systemrahmen mehr an (X11 ohne Fensterrahmen, Wayland clientseitig). Getestet mit
  `gallery/tests/csd_titlebar.uis` und `csd_titlebar_rtl.uis` (Layouts, Klicks, Trefferprüfung
  an den Knopfkanten gegen den Rand über `expect wm`) und `tools/x11check.py csd` mit echten
  Fenstern unter WSLg (Wayland und X11). Es fehlen: ein Resize-Rand außerhalb des sichtbaren
  Rahmens (GTK legt ihn in den Schatten; die Fenster der Library haben keinen
  Schattenrand), die Knöpfe `appmenu` / `icon` / `menu` des Layouts, Tests unter mutter selbst
  (Fedora, [LINUX_TESTPLAN.md](LINUX_TESTPLAN.md)).
- **P2** · *erledigt* · Drag & Drop ([`ui/dnd.rs`](../lib/ui/dnd.rs),
  [`plat/dnd.rs`](../lib/plat/dnd.rs)): Widgets sind Quellen (`drag_source` / `drag_set` mit
  `DragData`: Dateien, Text, URLs, HTML, PNG, eigene Art + Bytes) und Ziele (`drop_target` mit
  `DT_*`-Arten): Hervorhebung, Etikett am Zeiger, Esc bricht ab, RTL-verträglich. Verlässt der
  Zeiger das Fenster, übernimmt die Plattform (Windows `DoDragDrop` mit eigenem `IDataObject` /
  `IDropSource`, X11 Xdnd als Quelle, Wayland `wl_data_device.start_drag`); zurück in der App
  kommt die eigene Art wieder an. Herein kommen Dateien, Text, URLs, HTML und Bilder (Windows
  `IDropTarget` mit `DROPEFFECT`, X11 Xdnd 5 mit `XdndTypeList` und INCR, Wayland
  `wl_data_device`), mit Hover (`DS_HOVER`, `drag_over`) und synchroner Antwort an die Quelle;
  außerhalb der Ziele wie bisher `UIC_DROP`. Dateien werden nie verschoben. Getestet mit
  `apps/dndtest`, `plattest --test dnd` (OLE-Objekte ohne Benutzer) und
  `tools/platshared/dnd_x11.py` (Xdnd in beide Richtungen unter WSLg). Es fehlen noch: Web und
  Android, Drag-Bilder (`IDragSourceHelper`, Xdnd-/Wayland-Icon), virtuelle Dateien
  (`FileGroupDescriptor`, XDS), verzögerte Daten, automatische Tests unter Wayland und mit
  echter Maus (von Hand).
- **P2** · *erledigt* · Strom und Sitzung ([`plat/power.rs`](../lib/plat/power.rs), seit
  2026-10-18): `plat::inhibit(grund, INHIBIT_SUSPEND | INHIBIT_IDLE)` gibt einen Guard, der
  beim Drop wieder freigibt; `INHIBIT_IDLE` hält zusätzlich den Bildschirm an (kein
  Bildschirmschoner, keine Sperre), `plat::inhibited()` sagt, was gerade gehalten wird.
  Windows: ein Power-Request mit dem Grund als Text (`PowerCreateRequest`,
  `PowerRequestSystemRequired` / `DisplayRequired`; `powercfg /requests` zeigt ihn). Linux:
  das Inhibit-Portal (auch in Flatpak; es antwortet vor seinem Backend, eine spätere Ablehnung
  wird 300 ms abgewartet, `INHIBIT_IDLE` fällt bei Backends, die nur „idle“ können, auf
  Flag 8 zurück), ohne Portal `org.freedesktop.ScreenSaver` bzw.
  `org.freedesktop.PowerManagement.Inhibit`; alles auf einer eigenen Session-Bus-Verbindung,
  die mit dem letzten Guard schließt. logind wird nicht benutzt: sein `Inhibit` liefert einen
  Dateideskriptor, den der eigene D-Bus-Client nicht empfängt. Die Ereignisse gab es schon
  (§7): Ruhezustand / Aufwachen als `UIC_SUSPEND` (`WM_POWERBROADCAST`, logind
  `PrepareForSleep`), Abmelden / Herunterfahren als `UIC_SESSION_END` (`WM_QUERYENDSESSION`,
  SIGTERM). Getestet mit echten Power-Requests (`plattest --test power`), einem Fake-Bus
  (`tools/platshared/desktop_bus.py`) und dem echten xdg-desktop-portal (GTK-Backend) in WSL.
  Browser (seit 2026-11-01): `INHIBIT_IDLE` als Screen Wake Lock, nach `visibilitychange` neu
  geholt; Android: `FLAG_KEEP_SCREEN_ON` und ein partieller WakeLock für `INHIBIT_SUSPEND`
  (`web_power.rs`). Es fehlen: Abmelden aufhalten (`ShutdownBlockReasonCreate`, Portal-Flag 1).
- **P2** · *erledigt* · Autostart ([`plat/autostart.rs`](../lib/plat/autostart.rs), seit
  2026-10-18): `plat::autostart_set(an, args)`, `autostart_get()`, `autostart_entry()`;
  Ändern braucht das Manifest-Recht `autostart`. Windows: der Wert `<app id>` unter
  `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` mit zitierten Argumenten; der Schalter
  des Task-Managers (`Explorer\StartupApproved\Run`) zählt für `autostart_get` und wird beim
  Einschalten zurückgesetzt. Linux: `$XDG_CONFIG_HOME/autostart/<desktop-id>.desktop` mit
  Exec-Quoting nach der Desktop-Entry-Spezifikation (`$APPIMAGE` statt der Programmdatei, wenn
  gesetzt); in Flatpak das Background-Portal (`RequestBackground` mit `autostart` und
  `commandline`, wartet auf die Antwort des Nutzers, gemerkt in `config://autostart`).
  Getestet mit dem echten Run-Schlüssel (wieder entfernt), XDG in einem Scratch-Ordner und
  einem Fake-Portal. Es fehlen: MSIX (`StartupTask`), Web und Android.
- **P2** · *erledigt* · Taskleiste ([`plat/taskbar.rs`](../lib/plat/taskbar.rs),
  [`ui/taskbar.rs`](../lib/ui/taskbar.rs), seit 2026-10-18): `ui.taskbar_progress(..)` mit
  `TaskbarProgress::Normal(f)` / `Paused(f)` / `Error(f)` / `Indeterminate` / `None`,
  `ui.taskbar_badge(n)` (ein roter Punkt mit der Zahl, über 99 „99+“), `ui.taskbar_tasks(..)`
  (Aufgaben der Sprungliste). Windows: `ITaskbarList3` (`SetProgressState`,
  `SetProgressValue`, `SetOverlayIcon`), nach „TaskbarButtonCreated“ erneut angewendet (auch
  vor dem ersten Zeigen gesetzt, nach einem Explorer-Neustart); Sprunglisten über
  `ICustomDestinationList` mit `IShellLinkW`-Aufgaben (dieses Programm mit Argumenten; mit
  `AF_SINGLE_INSTANCE` kommen sie als `UIC_OPEN` an). Linux: das Signal
  `com.canonical.Unity.LauncherEntry.Update` (Fortschritt, Zähler) für KDE Plasma, Ubuntu-Dock
  / Dash to Dock und Plank; dort kein eigenes Aussehen für pausiert / Fehler / unbestimmt und
  keine Sprungliste zur Laufzeit (die kommt aus den `Actions` der .desktop-Datei). Getestet:
  Probelauf (`plattest --test taskbar`, `apps/traydemo`), ein echtes Fenster mit allen
  Zuständen, Badge und Sprungliste (`plattest --test taskbar-win`, von Hand), die Signale
  gegen einen Fake-Bus und einen echten dbus-daemon. Seit 2026-10-19 behält die Sprungliste die
  Kategorie „Zuletzt verwendet“ (§2); seit 2026-10-30 gehören Knopf, Sprungliste und Pins eines
  installierten oder registrierten Programms zur expliziten AppUserModelID aus `PACKAGE` (§2,
  GUIDE §21). Es fehlen: eigene Kategorien in der Sprungliste
  (`AppendCategory`), Vorschau-Schaltflächen
  (`ThumbBarAddButtons`), Quicklists über dbusmenu unter Linux.
- **P3** · *erledigt* · Monitore, globale Tastenkürzel, Farbe vom Bildschirm, Bildschirmfotos
  ([`plat/screen.rs`](../lib/plat/screen.rs), [`plat/hotkey.rs`](../lib/plat/hotkey.rs),
  [`ui/screen.rs`](../lib/ui/screen.rs), seit 2026-10-22; GUIDE.md, Abschnitt 21):
  `ui.monitors()` / `plat::monitors()` mit Name, Rechteck, Arbeitsbereich, DPI,
  Bildwiederholrate, primär und einer stabilen ID; Änderungen kommen als `UIC_SETTINGS` mit
  `SET_MONITORS`. Windows: `EnumDisplayMonitors`, `GetMonitorInfoW`, `GetDpiForMonitor`,
  `EnumDisplaySettingsW`, `WM_DISPLAYCHANGE` und geänderter Arbeitsbereich; X11: RandR 1.5
  (`GetMonitors`, die Wiederholrate aus dem Modus der CRTC), `_NET_WORKAREA`, RandR-Ereignisse;
  Wayland: `wl_output` mit `xdg-output` (logische Lage und Größe, DPI auch bei gebrochener
  Skalierung); Browser: `window.screen`, alle Bildschirme über `getScreenDetails`, wenn die
  Seite es schon darf (fragt nie selbst); Android: die Anzeigen des `DisplayManager`. Globale
  Tastenkürzel `ui.hotkey_register(id, "Ctrl+Alt+K", Beschreibung)` → `UIC_HOTKEY` (Recht
  `input.global`): Windows `RegisterHotKey` (`MOD_NOREPEAT`, belegte Kürzel als `Conflict`),
  X11 `XGrabKey` am Root-Fenster für jede Taste und jede Kombination aus Feststell- und
  Num-Taste (`BadAccess` als `Conflict`), Wayland und Flatpak das GlobalShortcuts-Portal
  (Sitzung, `BindShortcuts` mit Beschreibung und bevorzugtem Kürzel, `Activated`; was der
  Desktop nicht bindet, kommt als `UIC_HOTKEY_LOST`); Browser und Android `Unavailable`. Eine
  Farbe von irgendwo auf dem Bildschirm: `ui.pick_color()` → `UIC_PICK`, im Farbwähler
  `CP_PIPETTE` (der Pipetten-Knopf erscheint nur, wo es geht; kein Recht nötig, der Nutzer
  wählt das Pixel): Windows ein eingefrorenes Bild aller Monitore mit Lupe und Hex-Wert
  (Pfeiltasten pixelweise, Esc bricht ab), X11 ein Zeigergriff mit Fadenkreuz (bei rootlosem
  Xwayland das Pixel aus dem Fenster unter dem Zeiger), Wayland / Flatpak
  `Screenshot.PickColor`, Chromium der `EyeDropper`. Bildschirmfotos `ui.screenshot(rect)` →
  `UIC_SCREENSHOT`, `ui.screenshot_take()` als `Surface` (Recht `screen.capture`): Windows
  `BitBlt` mit `CAPTUREBLT`, X11 `GetImage` des Root-Fensters in Streifen, Wayland / Flatpak
  `Screenshot.Screenshot` (die PNG-Datei des Portals). Getestet: `plattest --test screen`
  (Windows: Monitore gegen `GetSystemMetrics`, ein Musterfenster aufgenommen und gepickt, das
  Overlay mit Klick und Esc, `RegisterHotKey` über `SendInput` einer freien F13–F24-Taste,
  belegtes Kürzel eines zweiten Prozesses; Linux mit dem X-Server von WSLg: RandR, `GetImage`,
  der Pick nach dem Klick-Ereignis, Esc über XTEST, `XGrabKey` mit XTEST-Tasten und den
  Lock-Kombinationen, `BadAccess` eines zweiten Prozesses), `--test screen-wl` (die
  Wayland-Ausgaben von WSLg), `--test screen-policy`, `tools/platshared/screen_bus.py`
  (Fake-Portale: PickColor, Screenshot, GlobalShortcuts mit nicht gebundenem Kürzel,
  `Activated`, neue Sitzung nach dem Abmelden, Ablehnung, kein Portal), `apps/screentest`
  (Skripte für Monitore, Kürzel und Pipette; `tests/screen_web.mjs` in Chromium und Firefox;
  `tests/android_screen.py` im Emulator: Größe, DPI, Bildwiederholrate und Name gegen `wm size`,
  `wm density` und `dumpsys display`, Änderungen über `wm size`).
  Es fehlen: ein echtes Bildschirmfoto über X11 auf einem rootlosen Server (WSLg verweigert
  `GetImage` am Root-Fenster; dort ist nur dieser Fehler geprüft), die echten Dialoge der
  Portale (nur gegen Fake-Busse getestet), unter X11 eine Lupe beim Pick und eine DPI je
  Monitor, der Arbeitsbereich unter Wayland (kein Protokoll), Bildschirmfotos im Browser
  (`getDisplayMedia` mit Auswahldialog), der Arbeitsbereich unter Android (ohne
  Systemleisten) und DXGI Desktop Duplication statt `BitBlt` (schneller bei großen
  Bildschirmen).
- **P3** · *erledigt* · Audio-Ausgabe ([`plat/audio.rs`](../lib/plat/audio.rs),
  [`ui/sound.rs`](../lib/ui/sound.rs), seit 2026-10-22; GUIDE.md, Abschnitt 33): Streams mit
  Rate, Kanälen und Latenzziel (Standard 40 ms), gefüllt über einen Ring, den die Plattform
  leert (`Stream::open` + `write` / `write_i16`), oder per Callback auf dem Audio-Thread
  (`open_fill`); Start / Pause / Stopp / Ende, Lautstärke, Latenz, gespielte Frames, Aussetzer,
  Gerätename und Gerätewechsel; `play` / `play_file` mischt kurze Klänge (WAV PCM 8–32 Bit und
  Float, Ogg Vorbis mit eigenem Decoder) in einen gemeinsamen 48-kHz-Stream; `sound(SOUND_*)`
  spielt die Systemklänge, `ui.beep(kind)` und `ui.dialog_sound(kind)` (nur wo Meldungsdialoge
  klingen) mit dem App-Schalter `ui.set_sounds`. Windows: WASAPI Shared Mode ereignisgesteuert
  auf eigenem Thread, `IMMNotificationClient` folgt dem Standardgerät, Systemklänge über
  `PlaySound`-Aliase. Linux: eigener Client des PulseAudio-Protokolls über den Unix-Socket
  (pipewire-pulse, PulseAudio, WSLg) mit Cookie, der Server verschiebt Streams zum neuen
  Standardgerät; Systemklänge aus dem freedesktop-Soundtheme (Theme und `event-sounds` über das
  Settings-Portal). Browser: AudioWorklet aus einem SharedArrayBuffer-Ring (bei
  Cross-Origin-Isolation) oder geposteten Puffern, Pumpe im Worker, `Blocked` bis zur ersten
  Nutzergeste ([`web/audio.js`](../web/audio.js)); Systemklänge als erzeugte Töne. Android:
  AAudio über den Host ([`android/audio.c`](../android/audio.c)), getrenntes Gerät öffnet neu;
  Benachrichtigungston und `ToneGenerator`. Getestet: WASAPI-Loopback hört die Töne,
  WSLg-PulseServer listet den Stream samt Latenz, Playwright (Chromium, Firefox) misst den Ton
  mit einem AnalyserNode, im Emulator spielt audioserver die AAudio-Spur
  (`apps/audiotest`, `plattest --test audio`). Seit 2026-10-22 braucht Klang bei einem
  Manifest das Recht `audio.output` (Entscheidung: nur Apps, die Klang brauchen, bekommen es;
  [PERMISSIONS.md](PERMISSIONS.md)): ohne es verweigert `plat` Streams, `play`, `play_file`
  und Systemklänge (`AudioError::Denied`, `ui.beep` liefert `false`, einmal
  `PERMDENY audio.output`), Dialogklänge bleiben ohne Rückfrage still; `ask audio.output`
  fragt beim ersten eigenen Klang. Das Flatpak-Paket bekommt `--socket=pulseaudio` (der auch
  Aufnahmen erlaubt) nur mit dem Recht (`tools/package.py`, geprüft in `tools/pkg_check.py`),
  MSIX und die übrigen Pakete brauchen nichts. Getestet: `permtest` (verweigert),
  `permprompt/tests/sound.uis` (Rückfrage, stiller Dialog), `audiotest` (mit Recht),
  `plattest --test policy` / `permask`. Es fehlen: Ausgabe ohne Soundserver unter
  Linux (ALSA direkt), Wahl des Ausgabegeräts, der Stream-Name im Windows-Lautstärkemixer,
  Floor 0 von Vorbis, Wahl des Mikrofons; später Video, Kamera. Das Mikrofon (`Capture`) kam 2026-12-17 dazu.
- **P3** · *fehlt* · WebView einbetten (WebView2, WebKitGTK); ohne libc schwierig, bewusst
  zu entscheiden.

## 4. Text und Schrift

Vorhanden: [`text/fontdb.rs`](../lib/text/fontdb.rs) (durchsucht die Font-Ordner selbst),
HarfRust-Shaping, Bidi beim Shaping (seit 2026-11-22 auch ohne: Zeilen mit Zeichen von rechts
nach links, [`text/bidi.rs`](../lib/text/bidi.rs)), IME unter Wayland (text-input-v3), Windows und
Android.
Seit 2026-10-17 auch Glyph-Fallback und IME unter X11.

- **P1** · *erledigt* · Glyph-Fallback ([`text/fallback.rs`](../lib/text/fallback.rs)): Fehlt
  einer Schrift ein Zeichen, nimmt `Text` die erste Schrift der Kette, die es hat – zuerst die
  der App (`set_fallback_fonts`), dann Systemschriften aus einer Liste je OS (Segoe UI Symbol /
  Emoji, YaHei, … bzw. DejaVu, Noto, WenQuanYi, …), gefunden über `FontDb` (Cache
  `cache://fontdb.fdb`). Gilt für den einfachen Textlauf und für das Shaping (HarfRust bekommt
  die Schriften als Fallback-Engines). Im Fenster an, headless aus (gleiche Shots überall);
  `jfgui_FONT_FALLBACK`, `jfgui_FALLBACK_FONTS`. Seit 2026-10-18 kommen zuerst die Schriften
  der UI-Sprache (Han-Zeichen in japanischer, vereinfachter oder traditioneller Form). Es fehlen
  noch: farbige Emoji (COLR / CBDT).
- **P1** · *erledigt* · IME unter X11 ([`plat/linux_ibus.rs`](../lib/plat/linux_ibus.rs)):
  IBus über das Portal `org.freedesktop.portal.IBus` auf einer eigenen D-Bus-Verbindung
  (fcitx5 über sein IBus-Frontend). Fokus und Cursorposition folgen dem Textfeld, Tasten
  gehen zuerst an IBus, Preedit / Commit / weitergeleitete Tasten kommen als
  `E_PREEDIT` / `E_IME_COMMIT` / `E_TEXT`. Getestet gegen einen Fake-Bus, auch mit
  synthetischen X-Ereignissen. Es fehlen noch: XIM (ältere Eingabemethoden ohne IBus-Portal),
  Surrounding Text.
- **P2** · *erledigt* · fontconfig-Ersatz light ([`text/fontconf.rs`](../lib/text/fontconf.rs)):
  generische Familien (`sans-serif`, `serif`, `monospace`, `cursive`, `fantasy`, `system-ui`,
  `emoji`, `math`), Ersatzschriften (Arial → Liberation Sans, Helvetica → Arial …) und
  Schriften je Sprache (ja, zh-Hans, zh-Hant, ko, th, Indisch, Arabisch, Hebräisch …). Unter
  Linux liest ein kleiner Leser die `<alias>`- und Sprachregeln aus `/etc/fonts` (mit
  `<include>` und `conf.d`), danach gelten eingebaute Tabellen je OS; `FontDb::resolve` nimmt
  die erste installierte Schrift (ergibt dieselben Schriften wie `fc-match` in WSL).
  `jfgui_FONTCONF` setzt eigene Regeln (Tests). Darstellung des Systems in `SysSettings`
  (`font_aa`, `font_hinting`, `font_rgba`): Windows `SPI_GETFONTSMOOTHING*`, Linux Portal
  (`font-antialiasing`, `font-hinting`, `font-rgba-order`) bzw. die conf.d-Links; „Glättung
  aus“ zeichnet schwarz-weiße Glyphen (`Text::set_antialias`), die Subpixel-Reihenfolge
  schaltet die Subpixel-Glättung ein (`Text::set_subpixel`, seit 2026-10-20, siehe unten),
  Hinting steht der App zur Verfügung (`ui.font_prefs()`).
- **P2** · *erledigt* · Schriftauswahl ([`ui/fontpick.rs`](../lib/ui/fontpick.rs)):
  `ui.font_picker` (Aufklappliste mit Suche und virtualisierter Familienliste, Größe in Punkt)
  und `ui.font_dialog` (modaler Dialog mit Suche, Familien, den Schnitten der Familie, Größen,
  Vorschau in der Schrift); `FontSel`, `ui.font_load` / `font_resolved` (auch generische
  Namen), `ui.text_in_font`. Getestet mit `fontpicktest` (Auswahl, Dialog, Glättung aus) und
  `fonttest --selftest` / `--conf`.
- **P2** · *erledigt* · Rechtschreibprüfung ([`spell`](../lib/spell/lib.rs),
  [`ui/edit_spell.rs`](../lib/ui/edit_spell.rs)): eigener Hunspell-Leser ohne libc (`SET`
  UTF-8 / ISO-8859-x / KOI8 / cp125x, `FLAG` long / num / UTF-8, `AF`, `PFX` / `SFX` mit
  Bedingungen, Kreuzprodukt und zwei Suffixen, `NEEDAFFIX`, `CIRCUMFIX`, `FORBIDDENWORD`,
  `KEEPCASE`, `ONLYINCOMPOUND`, Komposita mit `COMPOUNDFLAG` / `BEGIN` / `MIDDLE` / `END`,
  `COMPOUNDPERMITFLAG`, `FORCEUCASE`, `CHECKCOMPOUND*`, `CHECKSHARPS`, `BREAK`, `ICONV`,
  `IGNORE`); Vorschläge über `REP`, `MAP`, `KEY`, `TRY`, Vertauschungen und Editierdistanz.
  Windows nimmt `ISpellChecker` ([`plat/spell.rs`](../lib/plat/spell.rs)) und fällt auf
  Hunspell-Dateien zurück; Linux findet die Wörterbücher in `/usr/share/hunspell`, `myspell`,
  `~/.local/share/hunspell`, `DICPATH`; Web / Android nur `app://hunspell`. Textfelder mit
  `TB_SPELL`: rote Wellenlinie, Kontextmenü mit Vorschlägen, „Zum Wörterbuch hinzufügen“
  (`config://spell`), „Ignorieren“; geprüft je Textrevision und Wort-Cache, Wörterbuch im
  Hintergrund geladen; seit 2026-10-19 entstehen auch die Vorschläge auf einem Worker
  (`plat::Job`, `Speller::suggester`): das Menü öffnet sofort mit „Vorschläge werden gesucht …“
  und füllt sich, sobald sie da sind (ein langes Kompositum braucht mit de_DE_frami bis
  ~0,2 s), per Tastatur geöffnet bekommt dann der erste Vorschlag den Fokus; Windows'
  `ISpellChecker` antwortet weiter im UI-Thread, Skripte bleiben synchron
  (`spell_suggest_async(true)` / `spelltest --spell-async` + `sync` testen das Warten). Tests: `apps/spelltest` (eigenes Testwörterbuch, Engine-Selbsttest,
  Skripte), `plattest --test spell`.
  Seit 2026-10-19 gegen echte Wörterbücher geprüft und an Hunspell 1.7 angeglichen (de_DE_frami,
  en_US, en_GB und zwölf weitere aus dem Freedesktop-SDK 26.08; Referenz Hunspell 1.7.3 über
  `libhunspell`; `spelltest --compare AFF DIC WÖRTER`): `COMPOUNDRULE` (`*` / `?`, Flags in
  Klammern, Affixe am letzten Teil; en_US-Ordinalzahlen „21st“, „111th“), versteckte
  Großschreib-Einträge gemischt geschriebener Wörter („KdF“ → „KDF“, „StRG“ → „STRG“), verbotene
  Wurzeln auch mit Endung und als Kompositum („Fotographen“), Kompositum-Flags wie Hunspell
  (Präfix allein: seine Fortsetzungsklasse, mit Suffix: die des Suffixes – frami-
  Bindestrich-Komposita „Initialisierungs-Zeichenkette“), `CIRCUMFIX` bei einem Präfix allein,
  Präfixe in Mittelteilen, `FORCEUCASE` / `KEEPCASE` von der Wurzel, Komposita aus drei oder
  mehr Teilen nur, wenn keine einfache Korrektur ein Wort ist (Hunspell 1.7: „Fahrradweg“ =
  „Fahrrad weg“), Wortpaare mit Leerzeichen, `CHECKCOMPOUNDPATTERN` mit Flags (nl
  „Resolutie-eenheid“), `CHECKCOMPOUNDREP` wie Hunspell, `ICONV` mit „0“ als Ziffer (uk_UA),
  Vorschläge mit zweiteiligen Komposita. Übereinstimmung beim Prüfen (Wortlisten aus den
  Übersetzungen der Flatpak-Runtimes, eigene Listen mit Komposita, Beugungen, ß, Kontraktionen,
  Tippfehlern): de_DE 100 % auf 719 Handwörtern, 4000 Komposita und 4339 Tippfehlern, 99,93 %
  auf 51 046 Textwörtern; en_US 100 % / 99,97 % (32 464); en_GB 100 % / 99,96 %; es, it, ru, pl,
  pt_BR, cs, nl, uk 100 %, sv und fr 99,99 %, da 99,87 %, hu 98,6 % (je 20 000 Wörter). Die
  Abweichungen bei de / en sind GROSS geschriebene Wörter mit Bindestrich („CD-ROM“,
  „INFO-DATEI“), die Hunspell durch einen Fehler ablehnt (es zerlegt die schon in „Cd-rom“
  umgewandelte Form) – JFLib nimmt sie bewusst an. Vorschläge für Tippfehler richtiger Wörter
  (je ~390): das Original steht vorn bei de 83,8 % (Hunspell 75,4 %), en_US 78,4 % (72,0 %),
  en_GB 75,5 % (59,2 %, mit `PHONE`), unter den ersten fünf bei 96,4 / 97,9 / 94,3 % (Hunspell
  86,3 / 91,3 / 77,5 %). Alle Wort-Erwartungen von `--test engine` (de_TEST und 31 kleine
  Wörterbücher, 354 Prüfungen) stimmen mit echtem Hunspell überein. Zeiten in WSL, nacheinander
  gemessen: Laden de_DE 0,13 s (Hunspell 0,21 s), en_US 17 ms (35 ms), en_GB 47 ms (78 ms);
  Speicher höchstens 21 MB für de_DE (Hunspell +27 MB), en_US 4,7 MB, en_GB 10,6 MB (wie
  Hunspell); Prüfen von 51 046 deutschen Textwörtern 9,3 s (Hunspell 12,8–15,3 s), 32 464
  englischen 50 ms (135 ms); Vorschläge de Ø 32 ms, höchstens 0,14–0,19 s (Hunspell 67–79 ms /
  0,23–0,37 s), en_US Ø 3 ms, höchstens 7 ms (15 / 35 ms), en_GB Ø 6 ms (61 ms). Ein langes
  Kompositum aus drei oder mehr Teilen kostet beim ersten Prüfen bis ~15 ms (die
  Vorschlagsprobe; danach im Wort-Cache) – Textfelder prüfen daher höchstens 6 ms je Frame
  (`BUDGET_US`), der Rest folgt per Timer.
  Es fehlen noch: `COMPLEXPREFIXES` (zwei Präfixe; von 109 Wörterbüchern nur ckb), Präfix plus
  zwei Suffixe, `PHONE`-Vorschläge (en_GB, en_ZA, oc_FR), `OCONV`, `COMPOUNDSYLLABLE` /
  `COMPOUNDROOT` (hu_HU), `COMPOUNDMORESUFFIXES` (ko), die Ersetzungen von
  `CHECKCOMPOUNDPATTERN`, Morphologie; Prüfen in `textbox_surface` (jfWord) und im Barrierefreiheitsbaum (Fehler werden
  Screenreadern nicht gemeldet); Grammatik; ein Sprachwechsel je Textfeld (heute eine Sprache
  für die ganze UI).
- **P2** · *erledigt* · Unicode-Segmentierung ([`text/segment.rs`](../lib/text/segment.rs),
  Unicode 15.0): Grapheme und Wörter nach UAX #29 (GB3–GB13, WB3–WB16), Zeilenumbruch nach
  UAX #14 (LB2–LB31, LB25 als Paarregeln, LB30 mit ostasiatischer Breite, LB30a/b). Die Tabelle
  (`segment_data.rs`, ~4100 Bereiche) erzeugt `tools/gen_segment.py` aus Perls Kopie der
  Unicode-Datenbank (in Git für Windows enthalten) und Pythons `unicodedata`. Vorher liefen
  Cursor und Entf pro Codepunkt, Wörter nur nach ASCII-Klassen, Umbruch nur an Leerzeichen.
  Jetzt: Pfeile / Entf über ganze Grapheme (Akzente aus zwei Codepunkten, Emoji-Familien,
  Flaggen, Hangul), Rücktaste löscht Emoji-Folgen ganz und sonst den letzten Codepunkt,
  Strg+Pfeile / Doppelklick über Wörter (`can't`, `3.14` als ein Wort), Klicks rasten auf
  Graphemgrenzen ein, `TB_WRAP` und `TX_WRAP` umbrechen nach Bindestrichen, zwischen
  Ideogrammen, nie in Zahlen oder vor schließenden Klammern. Tests: `uitest --only segment`
  (51 Fälle aus den Regeln; die offiziellen `*BreakTest.txt` liegen hier nicht vor),
  `gallery/tests/segment.uis`. Es fehlen noch: GB9c (indische Konjunkte, kam mit Unicode 15.1),
  Wörterbuch-Segmentierung für Thai / CJK-Wörter (jedes Ideogramm ist ein Wort), das Layout von
  jfWord (`doc_layout` bricht selbst um).
- **P3** · *erledigt* (2026-10-20) · Subpixel-Kantenglättung (ClearType-artig,
  [`text/lcd.rs`](../lib/text/lcd.rs)): Glyphen in dreifacher Auflösung quer zu den Subpixeln
  (RGB / BGR waagrecht, VRGB / VBGR senkrecht), FreeTypes 5-Tap-LCD-Filter, Mischung je
  Farbkanal im linearen Licht (Gamma 1,6, Deckung nach der Helligkeit der Textfarbe angepasst:
  schwarzer und weißer Text so kräftig wie Graustufen-Text, `fonttest --selftest` misst es).
  Nur wo es sicher ist: auf dem deckenden Framebuffer (`FMT_XRGB`); A8- und PARGB-Ziele
  (Ebenen, Bilder), Farb-Glyphen (COLR / CBDT), das Icon-Font, Glyphen zu groß für den
  Glyphen-Cache und schwarz-weißer Text bleiben in Graustufen; der Cache-Schlüssel enthält die
  Art. Die UI übernimmt die Reihenfolge des Systems im Fenster (Wechsel zur Laufzeit zeichnet
  alles neu); headless bleibt alles grau, außer `jfgui_FONT_RGBA` erzwingt es
  (`fontpicktest` `subpixel_*.uis`). RTL-Fenster spiegeln Befehle, nicht Pixel: die Reihenfolge
  bleibt die physische. Es fehlen: Hinting, Abschalten bei skalierten Fenstern (Wayland-
  Compositor ohne passende Skalierung), Subpixel-Positionierung in Dritteln statt Vierteln.
- **P3** · *erledigt* (2026-10-20) · Silbentrennung ([`spell/hyphen.rs`](../lib/spell/hyphen.rs),
  [`ui/hyph.rs`](../lib/ui/hyph.rs)): Liangs Algorithmus auf TeX-Mustern (`\patterns`,
  `\hyphenation`) und auf libhyphens `hyph_xx_YY.dic` (alle Zeichensätze der ersten Zeile,
  `LEFTHYPHENMIN` / `RIGHTHYPHENMIN` / `COMPOUNDLEFTHYPHENMIN` / `COMPOUNDRIGHTHYPHENMIN`,
  `NOHYPHEN`, zwei Ebenen mit `NEXTLEVEL`). .dic-Dateien werden wie von libhyphen gelesen (sein
  Automat wendet nur das längste Muster-Präfix an, Teile laufen erneut durch die erste Ebene):
  auf 21 Wörterbüchern des freedesktop-SDK (de, fr, nl, ru, uk, cs, hu, …) gleiche Ergebnisse
  wie libhyphen 2.8 für 214 000 Wörter (`spelltest --hyphenate`). Zeilenumbruch:
  `text::segment::wrap_end_hyph` (Haken für Trennstellen, weiche Trennstriche U+00AD, sonst
  unsichtbar), `TX_HYPHENATE` / `TB_HYPHENATE`, Sprache aus der UI-Sprache
  (`ui.hyph_language`, `ui.next_hyph_language`), Wörterbücher wie Hunspell-Dateien
  (LibreOffice-Erweiterungen, `/usr/share/hyphen`, `config://hyphen`, `app://hyphen`).
  Tests: `spelltest --test engine --only hyphen`, `uitest --only segment`,
  `spelltest/tests/hyphen*.uis`. Es fehlen: libhyphens nicht-standardmäßige Trennung mit
  Ersetzung (Zucker → Zuk-ker, v. a. hu_HU: solche Stellen trennen nicht), Trennung im Layout von
  jfWord (`doc_layout`), Blocksatz-Abwägung (heute: die letzte passende Trennstelle).
- **P3** · *erledigt* (2026-10-30) · Achsen variabler Fonts in der UI
  ([`text/var.rs`](../lib/text/var.rs), [`ui/fontpick.rs`](../lib/ui/fontpick.rs)): `fvar`
  (Achsen, benannte Instanzen, Namen aus der name-Tabelle, versteckte Achsen), `avar`
  (Segmentkarten, in 16.16 wie HarfBuzz und FreeType), `gvar` für TrueType-Konturen (eingebettete
  und geteilte Peak-Tupel, Zwischenbereiche, geteilte und eigene gepackte Punktnummern, gepackte
  Deltas mit Null-, Byte-, Wort- und Long-Läufen, IUP für nicht genannte Punkte, Phantompunkte für
  Ursprung und Vorschub, Komponenten-Offsets mit USE_MY_METRICS und SCALED_COMPONENT_OFFSET),
  Vorschübe aus `HVAR` (mit und ohne Zuordnung) bzw. den Phantompunkten, `MVAR` (hasc, hdsc,
  hlgp, hcla, hcld, xhgt, cpht, undo, unds, stro, strs), GPOS-Unterschneidung mit
  VariationIndex-Deltas aus `GDEF`. `Text::vary(font, &[(tag, wert)])` / `vary_named` leiten eine
  Instanz als eigene Font-ID ab (eigene Glyph-Cache-Einträge und Metriken; HarfRust formt an
  denselben normalisierten Koordinaten, also mit GSUB-/GPOS-Variationen und denselben
  Vorschüben), dazu `var_axes`, `var_instances`, `var_values`, `var_coords`; für installierte
  Schriften `FontDb::variations`, `var_values`, `load_var` (auch `load` / `load_resolved` nehmen
  bei einer variablen Schrift die Instanz statt synthetischem Fett). `FontSel` hat das neue Feld
  `axes` (`FontSel::new` und `Default` bleiben): Gewicht → `wght`, kursiv → `ital` bzw. das
  schrägste `slnt`, Größe in Punkt → `opsz`, genannte Achsen gewinnen. Schriftdialog: die
  benannten Instanzen sind die Schnitte, je sichtbarer Achse Name, Schieberegler und Zahlenfeld
  (Bereich aus der Schrift), `opsz` mit „Automatisch“; die Aufklappliste bleibt Familie und
  Größe. Theme-Dateien: `family.axes = wdth=87.5, opsz=12`; eine variable Schriftdatei bekommt
  ihre 600 / 700 aus `wght` statt synthetischem Fett. Geprüft gegen HarfBuzz 14.3.1 und FreeType
  2.14.3 aus dem Flatpak-SDK 26.08 in WSL (`tools/var_check.py`: `hb_font_draw_glyph`,
  `FT_Load_Glyph` mit NO_SCALE, `hb_shape`): Bahnschrift, Segoe UI Variable, Cascadia Code, Sitka, Ubuntu Sans Mono und die zwei
  eigenen Testschriften an 33 Instanzen, alle Glyphen – normalisierte Koordinaten gleich,
  Konturen höchstens 0,0007 Einheiten neben HarfBuzz (FreeType rundet die Deltas ganzzahlig:
  höchstens 1,5), Vorschübe glyphengleich mit HarfBuzz, geformte Breiten gleich `hb_shape`, auch
  ohne Formung mit der GPOS-Unterschneidung. Bei Standardwerten bleibt alles wie vorher (Shots
  byteweise gleich). Tests: `fonttest --selftest` mit `tools/var_fixtures.py` (zwei synthetische
  variable Schriften und ihre unabhängig berechneten Erwartungswerte, API, ein Glyph-Cache-Eintrag
  je Instanz, Arbeitsbudget gegen absichtlich teure gvar-Daten, abgeschnittene und verfälschte
  Dateien), `fontpicktest/tests/var_dialog.uis` (hell und dunkel), `uitest --only themes`. Es
  fehlen: avar 2 über die Segmentkarten hinaus, VVAR und vertikale Metriken, Variationen in
  COLRv1; `opsz` einer Theme-Schrift folgt 11 pt (eine Font-ID für alle Textgrößen),
  `ui.font_load` hält nur die Instanzen der letzten 64 variablen Auswahlen. CFF2: der nächste
  Punkt.
- **P2** · *erledigt* (2026-10-31) · CFF2-Schriften ([`text/cff.rs`](../lib/text/cff.rs),
  [`text/var.rs`](../lib/text/var.rs), [`text/fontdb.rs`](../lib/text/fontdb.rs)): Fedora
  installiert Noto Sans / Serif CJK als variable CFF2-Schriften (`google-noto-sans-cjk-vf-fonts`,
  `NotoSansCJK-VF.ttc`); bisher luden sie nicht, CJK-Text zeigte Kästchen. Jetzt: CFF2-Kopf und
  Top DICT ohne Name- / String-INDEX, INDEXe mit 32-Bit-Zählern, CharStrings, globale und lokale
  Subrs (Bias wie CFF), FDArray mit je einem Private DICT (Subrs, `vsindex`, `blend` in seinen
  Werten), FDSelect in den Formaten 0, 3 und 4 (ohne: Font-DICT 0), FontMatrix, `maxstack`
  (193 bis 513), der VariationStore. Charstrings ohne Breite und `endchar`, `vsindex` und
  `blend` mit den Regionen der ItemVariationData an den normalisierten Koordinaten der Instanz
  (derselbe Weg wie bei TrueType: `Text::vary`, Schriftdialog, `FontDb::load_var`; Regionen wie
  HarfBuzz in `var.rs`), Vorschübe aus hmtx + HVAR. Hat eine Schrift CFF2 und CFF, gilt CFF2.
  Collections (`.ttc` / `.otc`, deren Schnitte eine CFF2-Tabelle teilen) und `FontDb` wie bei
  anderen Schriften (Flag `FDFF_CFF2`, Cache-Version 3: ein alter Cache kannte CFF2-Dateien ohne
  Schnitte und wird verworfen), damit auch der CJK-Fallback. Grenzen: Stapel `maxstack`, Subr-
  Tiefe 10, höchstens 512 Regionen je ItemVariationData, `blend`-Operanden gegen den Stapel
  geprüft, `vsindex` nach `blend` ist ein Fehler; kaputte Daten geben leere Glyphen, nie einen
  Absturz. Tests: `fonttest --selftest` mit `tools/cff2_fixtures.py` (eine CFF2-Schrift mit zwei
  Achsen, zwei Font-DICTs, `blend` in Charstrings mit bis zu 79 Operanden und in Private DICTs,
  allen Pfadoperatoren; dieselben Konturen als `.otf` und als Collection mit FDSelect 4 und
  1240 globalen Subrs; CFF-1-Vergleichsschriften mit den vom Generator berechneten Konturen
  von vier Instanzen: die CFF2-Schrift rastert an jeder Instanz byteweise gleich, Masken in
  neun Größen und vier Phasen und eine Textzeile; Erwartungswerte an sechs Instanzen;
  `limits.bin` mit je einer Glyphe pro Grenze; FontDb, Cache, CJK-Fallback auf einem Ordner
  nur mit CFF2-Schnitten; abgeschnittene und verfälschte Dateien),
  `fontpicktest/tests/var_cff2.uis` (Dialog hell und dunkel; die Vorschau an einer Instanz hat
  die Pixel der CFF-Vergleichsschrift: `expect same` mit Ausschnitt). Gegengeprüft mit
  HarfBuzz 14.3.1 und FreeType 2.14.3 aus dem Flatpak-SDK (`tools/cff2_crosscheck.py`, auch für
  echte Schriften gegen `fonttest --outlines`): Konturen höchstens 0,0005 Einheiten neben
  HarfBuzz, Vorschübe gleich; FreeType liest FDSelect 4 nicht (die Collection prüft nur
  HarfBuzz). Es fehlen: Hinting von CFF2 (wie bei CFF: Stems werden gezählt und übersprungen),
  die Probe unter GNOME (mit der echten Schrift auf Fedora KDE geprüft, LINUX_TESTPLAN 1a), `blend` in Private-DICT-Werten wirkt nicht (Hinting-Werte werden nicht
  gebraucht), VVAR / vertikale CJK-Metriken; Schnitte einer Collection teilen ihre Daten nicht
  (jeder geladene Schnitt liest die ganze Datei).

## 5. Internationalisierung

Vorhanden: [`ui/i18n.rs`](../lib/ui/i18n.rs) mit TSV-Katalogen, Deutsch als Quellsprache;
einstellbares Dezimaltrennzeichen. Seit 2026-10-17 auch Systemsprache, Regionalformate,
Pluralregeln und ICU-artige Nachrichten, seit 2026-10-18 Bibliothekstexte in neun Sprachen,
Sortierung nach Sprache und Groß- / Kleinschreibung.

- **P1** · *erledigt* · RTL-Layout ([`ui/rtl.rs`](../lib/ui/rtl.rs)): Ist die UI-Sprache
  rechts-nach-links (Arabisch, Hebräisch, Persisch, Urdu …) oder `--rtl` / `set_rtl` gesetzt,
  wird jedes Fenster als Ganzes gespiegelt (wie `WS_EX_LAYOUTRTL`): Layout und Hit-Tests
  bleiben logisch, die aufgezeichneten Befehle werden vor dem Rendern gespiegelt. Boxen,
  Scrollbars, Menüs / Untermenüs, Checkboxen, Regler und eigene Titelleisten kippen; Text,
  Bilder und Zeichenflächen behalten ihre Richtung; Richtungs-Icons werden getauscht. Zeiger
  und Pfeiltasten folgen dem Bildschirm. Textfelder, Zeichenfläche und Farbwähler sind
  LTR-Inseln (`ltr_begin` / `ltr_end`). Skripte, Agent, Popup-Fenster, WM_NCHITTEST,
  Fenstergriffe und IME sehen physische Koordinaten. Getestet mit `gallery/tests/rtl.uis`.
  Bibliothekstexte gibt es auch auf Arabisch und Hebräisch (`datagallery/tests/lang_ar.uis`).
  Seit 2026-11-22 stehen die Texte der Steuerelemente (Beschriftungen, Schaltflächen,
  Checkboxen, Optionsfelder, Überschriften, Listen) in der richtigen Reihenfolge; zuvor standen
  hebräische und arabische Wörter rückwärts, z. B. „מחיקה“ als „הקיחמ“ (gesehen 2026-11-21 in
  `datagallery --lang he` und im Setup, U7), weil das Shaping dort aus ist. Eine Zeile mit
  Zeichen von rechts nach links ordnet [`text/bidi.rs`](../lib/text/bidi.rs) jetzt auch ohne
  Shaping nach dem Unicode-Bidi-Algorithmus (`Text::set_bidi`, an): RTL-Läufe aus einer
  TrueType-Ersatzschrift formt HarfRust (arabische Verbindungen, Zeichen), die übrigen stehen
  Cluster für Cluster von rechts nach links, Klammern gespiegelt. Zeilen ohne solche Zeichen
  behalten Maße und Pixel. Textfelder zeichnen, setzen den Cursor und markieren in derselben
  Reihenfolge. Getestet mit `lib/text/tests.rs` (`cargo test --lib`) und Bildern von
  `datagallery --lang he` / `lang_ar.uis` mit `jfgui_FONT_FALLBACK=1`.
  Es fehlen noch: rechtsbündige Eingabe für RTL-Text in Textfeldern, Pfeiltasten in visueller
  Richtung (der Cursor geht logisch), Bidi im Rich-Text- und Code-Editor (Abschnitt 6), der
  native Fensterrahmen (Titelleiste des Systems).
- **P1** · *erledigt* · Pluralregeln (CLDR) und Platzhalter mit Namen bzw. Index
  ([`ui/i18n_msg.rs`](../lib/ui/i18n_msg.rs)): `i18n::msg` versteht `{name}`, `{0}`, `{}`,
  `plural` (Kategorien `zero` … `other`, `=N`, `#`, `offset`), `select`, `number` (gruppiert,
  `percent`, `integer`, `currency/EUR`, `size`) und `date` / `time` / `datetime`.
  Eigene Pluralregeln für über 30 Sprachen (u. a. fr, ru, pl, cs, ar, he, ja); alle übrigen
  wie Deutsch / Englisch (`one` nur für 1).
- **P1** · *erledigt* · Locale-Formate und Systemsprache
  ([`ui/i18n_locale.rs`](../lib/ui/i18n_locale.rs), [`plat/locale.rs`](../lib/plat/locale.rs)):
  Zahlen (Gruppierung inkl. Indien, Mindestgruppierung), Prozent, Währungen (Symbol und
  Stellung je Region, Nachkommastellen je Währung), Dateigrößen, kurzes / langes Datum mit
  Genitiv-Monatsnamen, Uhrzeit 12 / 24 h, erster Wochentag, Schreibrichtung – rund 45
  Regionen. Systemsprache und Regionalformat: Windows (`GetUserPreferredUILanguages`,
  `GetUserDefaultLocaleName`), Linux (`LANGUAGE`, `LC_*`, `LANG`), Browser
  (`navigator.languages`), Android (`LocaleList`); `jfgui_LANG` überschreibt, headless bleibt
  es Deutsch. Kataloge wählen die passende Spalte selbst. Zahlenfelder und Datumsauswahl
  nutzen das Format. Es fehlen noch: Ziffern anderer Schriften (arabisch-indisch).
- **P2** · *erledigt* · Bibliothekstexte in weiteren Sprachen ([`ui/i18n.rs`](../lib/ui/i18n.rs)):
  Deutsch, Englisch, Französisch, Spanisch, Italienisch, Niederländisch, Polnisch, Arabisch,
  Hebräisch (`i18n::library_languages`), je Sprache auch Monats- und Wochentagsnamen
  (`month_name`, `month_short`, `weekday_short`, `weekday_abbr`; eigenständige Formen, Polnisch
  „październik“). Die Bibliothekssprache folgt `language_code()`, sonst Englisch. Jetzt über
  `tr` verdrahtet: Dateidialog (Titel, Knöpfe, Meldungen, Werkzeugleiste), Tastennamen der
  Kürzel („Strg+Umschalt+S“ → „Ctrl+Maj+S“), Register-Pfeile, Baum-Chevrons, Ribbon,
  Zurücksetzen-Knopf, Datumsauswahl, Toasts. `--lang CODE` wirkt wie `jfgui_LANG` (Skripte:
  `#!args --lang ar`). Getestet: `i18ntest --only library` (jede Sprache hat jeden Text,
  Arabisch / Hebräisch in ihrer Schrift), `datagallery/tests/lang_fr.uis`, `lang_ar.uis`.
  Es fehlen noch: die englischen Beschriftungen der eigenen Titelleiste (`chrome.rs`:
  Minimize / Maximize / Close), weitere Sprachen.
  *Bewertung Englisch als Quellsprache:* Für die Bibliothek lohnt es sich – englische Schlüssel
  sind für Mitwirkende ohne Deutsch lesbar, passen zu gettext / Weblate / Crowdin, und Englisch
  ist ohnehin die Rückfallsprache. Der Umbau ist mechanisch und auf `lib/ui` begrenzt (rund 45
  Aufrufe, Tabelle mit Englisch in Spalte 0); headless bleibt Deutsch, Skripte ändern sich
  nicht. Vorschlag: (1) Bibliothek: `tr("Open")` mit Englisch als Schlüssel, Deutsch als
  Spalte; (2) App-Kataloge: die erste Spalte des TSV-Kopfs ist schon frei wählbar, nur
  `LANG_DE` = Spalte 0 und `t()` (Quelltext bei Spalte 0) setzen Deutsch voraus – ein
  `LANG_SOURCE`-Alias und die Quellsprache aus dem Kopf genügen, BackupCraft und PaintCraft
  bleiben deutsch.
- **P2** · *erledigt* · Sortierung nach Locale und Unicode-korrekte Groß- / Kleinschreibung
  ([`ui/i18n_collate.rs`](../lib/ui/i18n_collate.rs)): `i18n::collate(a, b)`,
  `Locale::collate`, `Collator::new(tag)` mit Stärken (Grundbuchstabe, Akzente, Groß / Klein,
  identisch), `numeric` („Datei 2“ vor „Datei 10“, auch arabisch-indische Ziffern),
  `phonebook` (ä = ae; auch `-u-co-phonebk`, `de-DE_phoneb`), Sortierschlüssel (`key`, `sort`).
  Vereinfachter UCA ohne CLDR-Daten: Leerzeichen < Satzzeichen < Ziffern < Latein < andere
  Schriften; Akzente aus einer generierten Zerlegungstabelle
  ([`ui/i18n_unicode.rs`](../lib/ui/i18n_unicode.rs) aus UnicodeData per
  [`tools/gen_unicode.py`](../tools/gen_unicode.py), 1033 Zerlegungen, rund 8 KB).
  Sprachregeln: de, sv, fi, da, nb, es, cs, sk, pl, tr; überall ß = ss, æ = ae, ø / ł / đ als
  Varianten, kyrillische Zusatzbuchstaben an ihrem Platz, hebräische Endformen, Katakana wie
  Hiragana. Groß / Klein: `to_upper`, `to_lower`, `fold`, `eq_ignore_case` (Sprache aus dem
  Regionalformat, `*_in(lang, s)` für eine feste): core / alloc bringen die vollständigen
  Unicode-Abbildungen (ß → SS, finales Sigma) – ergänzt sind Türkisch / Aserbaidschanisch und
  Case Folding. Der Dateidialog sortiert damit (Ordner zuerst, Zahlen nach Wert); Raster
  sortiert die App (`datagallery` zeigt es mit `collator().numeric(true)`). Getestet:
  `i18ntest --only collate`, `--only case`. Es fehlen noch: weitere Sprachregeln (hu, ro, lt,
  hr, Litauisch-Punkt, Griechisch-Großschreibung ohne Akzente), Persisch-Reihenfolge,
  `contains` ohne Groß / Klein für Filter.
- **P3** · *erledigt* · Werkzeug, das Übersetzungsschlüssel extrahiert und fehlende Einträge
  meldet (`python build_rs.py i18n [APP|lib] [--update]`, [`tools/i18n_check.py`](../tools/i18n_check.py),
  seit 2026-10-22; GUIDE.md „Checking the catalogues“): liest die Texte aus den Quellen
  (`t` / `tc` / `tr` / `tf`, `msg!`-Vorlagen, `list(&TABELLE)`, mit `// i18n` markierte
  Tabellen, Befehls- und Menübeschriftungen, wenn die App sie übersetzt; bei der Bibliothek
  `tr("…")` gegen `LIB_TEXTS`) und meldet je App fehlende Zeilen, unübersetzte Zellen je
  Sprache, nicht mehr benutzte Zeilen, abweichende Platzhalter (`{}`, `{0}`, `{name}`, Arten
  von `i18n::msg`; `tf`-Texte nur `{}`) und Pluralformen (`other`, die CLDR-Kategorien der
  Sprache). `--update` hängt fehlende Texte mit leeren Zellen an den passenden Katalog an
  (Quellreihenfolge, bestehende Zeilen bleiben unberührt). Die Suite prüft mit `--check`:
  Fehler und Lücken in den heute vollständigen Katalogen (BackupCraft, JFNetworker,
  Bibliothek) machen sie rot, die übrigen Lücken werden nur gezählt. Stand 2026-10-22:
  BackupCraft und JFNetworker vollständig (JFNetworker: eine unbenutzte Zeile „Disk“),
  Bibliothek vollständig („Neue Ausgabe“ des Terminals ergänzt; „Dateityp:“ und „Neuer
  Ordner“ unbenutzt), PaintCraft: 147 Texte ohne Zeile (u. a. Effekt-Untermenüs,
  Einstellungen, Druck-, Speicher- und Absturzdialog) und 7 unbenutzte Zeilen; „B&ild“ (das
  Menü hieß im Katalog noch „&Bild“) korrigiert. Getestet in `tools/tests/test_devkit.py`.

## 6. Widgets und Layout

Gut abgedeckt: Grid, Tree, Ribbon, Splitter, Docking, Rich-Text- und Code-Editor, Breadcrumb,
Wizard, Charts, Datums- und Farbwahl, Toasts, mehrere echte Fenster, Popups über den
Fensterrand hinaus.

- **P2** · *erledigt* · Grid-Layout ([`ui/grid.rs`](../lib/ui/grid.rs), `gridbox_begin`):
  Spalten fest / natürlich / Füllanteil, Zeilen nach dem höchsten Kind oder vorgegeben, Spannen
  über Spalten und Zeilen, freie Zellwahl, Ausrichtung je Grid und je Kind; gemessen über
  Pässe wie die Boxen, gespiegelt mit RTL. Getestet mit `gallery/tests/gridbox.uis`.
- **P2** · *erledigt* · Docking-Framework ([`ui/dock.rs`](../lib/ui/dock.rs),
  `dock_begin` / `dock_next` / `dock_end`): Panels links, rechts und unten um einen
  Dokumentbereich in Tab-Gruppen, Splitter mit gespeicherten Größen, Andocken per Ziehen mit
  Zielmarken und Vorschau (Seitenränder, als Register, davor / dahinter, in eine Tab-Leiste),
  Lösen als schwebendes Toolfenster und Zurückdocken (auch per Ziehen aus dem Toolfenster),
  Ein- / Ausblenden, Einklappen zur Icon-Leiste, Gruppenmenü; der Zustand `DockState` gehört
  der App und wird als Text gespeichert / geladen. RTL gespiegelt, Tastatur (Tab-Leiste als
  Fokusstopp, Strg+Bild auf / ab, `DockState::focus` für Kommandos). Getestet mit
  `apps/docktest` (8 Skripte, Windows und Linux). PaintCraft behält seine eigene Platzierung
  schwebender Paletten im Hauptfenster (anderes Modell,
  [`dock.rs`](https://github.com/JFLibrary/JFPainter/blob/main/src/workspace/panels/dock.rs), heute in JFPainter).
- **P2** · *erledigt* · Allgemeine Undo/Redo-History für Apps
  ([`ui/history.rs`](../lib/ui/history.rs)): `History<S>` mit `Edit` (apply / revert / merge),
  `Snapshot` für kleine Zustände, Gruppen, Grenze, gespeicherter Stand (`dirty`), `undo_keys()`
  für Strg+Z / Strg+Y außerhalb von Textfeldern. Getestet mit `apps/uitest`.
- **P2** · *erledigt* · Fertiges Rich-Text-Widget und Code-Editor (2026-10-20). Beide halten ihr
  Dokument in einem eigenen Modell mit Auswahl und Undo (`ui::History`, Tippen und
  Backspace-Folgen als ein Schritt) und teilen einen Editier-Kern
  ([`ui/ed_core.rs`](../lib/ui/ed_core.rs): Graphem-Cluster, Wörter, Zeilen mit
  Vorzugs-x, Seiten, Zwischenablage- und Undo-Tasten wie die Textfelder); solange sie den Fokus
  haben, übernehmen sie den Bearbeitungszustand der Textfelder (Tastenfilter, `textbox_select`,
  Screenreader-Auswahl), IME und Lupen bekommen den Caret über `ime_pos`, die Komposition
  (IBus- / Wayland-Preedit) wird am Caret gezeichnet, der Baum bekommt einen
  `K_TEXTBOX`-Eintrag.
  * Rich-Text: [`ui.richtext`](../lib/ui/rich_edit.rs) über `RichDoc`
    ([`ui/rich_doc.rs`](../lib/ui/rich_doc.rs)): Absätze mit Läufen (fett, kursiv,
    unterstrichen, durchgestrichen, Farbe, Hervorhebung, Größe, Schriftfamilie über
    `ui.font_register` / `ui.font_load`, Links), Ausrichtung inkl. Blocksatz, Aufzählungen und
    Nummerierung nach Ebene, Überschriften, Zitate; Umbruch mit `text::segment`
    (Zeilenumbruch-Stellen, Cluster in zu langen Wörtern), nur sichtbare Absätze gezeichnet,
    Layout je Absatzversion gecacht. Tastenkürzel (Strg+B / I / U, Strg+K Link-Flyout, Strg+L /
    E / R / J, Strg+Umschalt+8 / 7, Strg+1..3 / 0, Tab-Ebenen …), `ui.richtext_toolbar`
    (Undo, Formatvorlage, Schrift, Größe, Zeichenformate, Farben, Link, Ausrichtung, Listen,
    Einzug, Format löschen), Links per Strg+Klick (`richtext_link`). Zwischenablage: Text und
    HTML mit eingebettetem exaktem Fragment; HTML von Browsern / Office wird gelesen
    ([`ui/rich_html.rs`](../lib/ui/rich_html.rs)). Speichern: JSON (`to_json` / `from_json`),
    HTML und Text mit Listenzeichen.
  * Code: [`ui.code_editor`](../lib/ui/code_edit.rs) über `CodeDoc`
    ([`ui/code_doc.rs`](../lib/ui/code_doc.rs)) mit `Highlighter`
    ([`ui/highlight.rs`](../lib/ui/highlight.rs)): Zeilennummern, Monospace-Schrift
    (`mono_font_set`), Tabs / Einrückung (Auto-Einrückung, schließende Klammer eine Ebene
    zurück, Block-Einzug mit Tab / Umschalt+Tab, Backspace bis zum Tabstopp), aktuelle Zeile,
    Klammerpaare (außerhalb von Strings / Kommentaren), Suchen / Ersetzen (inkrementell,
    Groß/Klein, ganzes Wort, F3, „Alle ersetzen“ als ein Schritt), Strg+/ Kommentare,
    Alt+Hoch / Runter Zeilen verschieben. Große Dateien: nur sichtbare Zeilen werden gesetzt
    und hervorgehoben, Zustände je Zeile folgen dem Änderungsjournal (`changes_since`) und
    stoppen, sobald die alten Zustände wieder passen – 100 000 Zeilen: Frame-Aufbau ≈ 0,2 ms,
    Tippen oben tokenisiert 1 Zeile. Regel-Engine (Zeilenkommentare, verschachtelte
    Blockkommentare, Strings mit Escapes / mehrzeilig, Rust-Raw-Strings, Wortlisten, Zahlen,
    eigene Funktionen) mit Grammatiken für Rust, JSON, INI, TOML und eine Markdown-Teilmenge;
    Farben `CodeTheme` hell / dunkel / hoher Kontrast (`ui.code_theme()`).
  * Diagnosen (L6, 2026-10-21): `CodeDoc::set_diagnostics(&[Diag])` (Zeile / Spalte ab 1 in
    Zeichen, Fehler / Warnung / Hinweis, Meldung) zeichnet Wellenlinien in der Farbe der
    Schwere und Marken in einer eigenen Spalte der Leiste (Kreis mit Kreuz, Dreieck, „i“ –
    Formen, auch im hohen Kontrast unterscheidbar; `CE_MARKS` hält die Spalte); Tooltip mit
    den Meldungen, F8 / Umschalt+F8 zur nächsten / vorigen, die am Caret in `code_status` /
    `code_diag` und als Eintrag für Screenreader. Sie folgen jeder Änderung (Tippen, Enter,
    Löschen, Block-Einzug, Kommentare, verschobene Zeilen, Undo / Redo) bis zur nächsten
    Prüfung: ersetzter Text lässt eine Diagnose schrumpfen, ganz gelöscht entfällt sie. Nur
    sichtbare Zeilen werden angesehen, eine Wellenlinie ist ein Zeichenbefehl (100 000 Zeilen
    mit 13 000 Diagnosen so schnell wie ohne). Grammatik `Highlighter::jfs()` für die
    Skriptsprache (`${…}` mit hervorgehobenem Code: neue Regel `Rule::Interp`), Token für
    Token gegen `script::tokens` geprüft. Getestet mit `tests/code_diag.uis` (Hover, F8,
    Bearbeiten, Prüfen beim Tippen, 100 000 Zeilen, Shots hell / dunkel bei 100 / 150 %,
    hoher Kontrast) und `--test model` (jetzt 266 Prüfungen). Offen: Quick-Fixes,
    Markierungen in der Bildlaufleiste, mehrzeilige Tooltips (lange Meldungen werden bei
    300 DIP abgeschnitten); das Folgen vergleicht alten und neuen Text der geänderten Zeilen –
    mehrdeutige Änderungen (eine Zeile löschen, die wie die nächste beginnt) können eine
    Diagnose bis zur nächsten Prüfung leicht verschieben.
  * Lange Zeilen (2026-10-22): eine Zeile von 7000 Zeichen kostete bis zu 1 s je Durchgang,
    100 000 Zeichen rund 2 Minuten – `text::segment` suchte für jeden Cluster und jedes Wort ab
    dem Zeilenanfang (jede Spaltenberechnung quadratisch), der Editor tokenisierte die Zeile je
    Frame und bei der Klammersuche je Kandidat neu und lief bis zur sichtbaren Spalte durch.
    Jetzt schauen Graphem- und Wortfunktionen nur in die Nähe der Stelle (ab der nächsten Stelle
    davor, an der keine Regel verbindet oder hinüberschaut; neu `segment::cluster_end`), und
    [`ui/code_long.rs`](../lib/ui/code_long.rs) hält für Zeilen ab 4 KB Spalten-Stützpunkte
    (alle ~1 KB) und die Token samt Wiederaufsetzpunkten; nach einer Änderung werden Spalten ab
    dem Stützpunkt davor bis zum Wiedertreffen der alten neu gezählt (danach verschoben, ein Tab
    gleicht die Verschiebung aus) und Token ab 4 KB vor der Änderung neu gescannt, bis der Scan
    wieder dort ist, wo der alte war. Gezeichnet wird nur der sichtbare Teil, Treffer und
    Diagnosen nur dort. 1 MB in einer Zeile (minifiziertes JSON, Rust mit Umlauten / CJK /
    Emoji / Tabs): Tippen 0,7–2 ms, Caret, Auswahl, seitliches Scrollen, F3 0,05–0,2 ms je
    Frame; das erste Laden ~30–80 ms. Getestet mit `tests/code_longline.uis` (Benchmarks mit
    Grenze 30 ms, Spalten und Treffer nach Änderungen), `--test model` (`ui::code_long_check`:
    gehaltene Spalten und Token durch 65 Änderungen gegen frisches Zählen und Scannen, Rust,
    JSON, JFS, Text; jetzt 274 Prüfungen) und `uitest` (die nahen Graphem- und Wortsuchen gegen
    die ganze Zeile); die 63 Shots von editortest und mdviewtest sind byteweise gleich geblieben.
    Offen: ein Konstrukt, das weiter als 4 KB vorausschaut (Markdown-Hervorhebung, die auf ihr
    Ende wartet), wird erst beim nächsten Scan der ganzen Zeile neu bewertet; Undo hält je
    Schritt die ganze alte und neue Zeile (bei 1 MB 2 MB je Schritt); der
    Barrierefreiheits-Text einer einzelnen Zeile über 64 KB bleibt leer.
  * Sprachdienste und Debugger-Leiste (SK6, 2026-10-30): `ui.code_editor_with(…, Some(&mut
    assist), …)` mit einem `CodeAssist` der Sprache ([`ui/code_assist.rs`](../lib/ui/code_assist.rs)):
    Vervollständigungs-Popup (beim Tippen eines Worts, nach einem Auslösezeichen, Strg+Leertaste;
    filtert beim Tippen, Hoch / Runter / Bild↑ / Bild↓ / Eingabe / Tab / Esc, Klick; Art-Abzeichen,
    Detailspalte, Beschreibung des gewählten Eintrags; Einfügen als ein Undo-Schritt), Hover-Texte
    unter den Diagnosen, Signaturhilfe über dem Caret – beide auf der Popup-Ebene in den Farben des
    Code-Themas, als `K_LIST` / `K_LISTITEM` bzw. `K_TEXT` für Screenreader. Strg+Klick / F12, F2,
    Umschalt+Alt+F und Klicks in die Haltepunkt-Spalte (`CE_BREAKPOINTS`) sind `CodeEv`
    (`ui.code_events`). `CodeDoc` hält Haltepunkte (gesetzt, deaktiviert, mit Bedingung), die
    Ausführungszeile und Faltbereiche, die den Änderungen folgen; gefaltete Zeilen fehlen in
    Ansicht, Caret-Bewegung und Suche, Bearbeiten darin oder ein dorthin gesetzter Caret faltet
    auf; `apply_edits` / `replace_text` sind je ein Undo-Schritt (Umbenennen, Formatieren). Ohne
    Faltung ist eine Zeile eine Reihe – 100 000 Zeilen so schnell wie vorher; 80 000 Zeilen mit
    10 000 gefalteten Funktionen: Tasten ≈ 0,2–0,4 ms je Frame. Getestet mit
    `tests/code_assist.uis`, `tests/code_ide.uis` und `--test model` (Gruppe `ide`, jetzt 307
    Prüfungen). Offen: Popups bleiben im Fenster (kein Popup-Fenster der Plattform), kein
    Snippet-Einfügen mit Platzhaltern, keine Minikarte der Faltungen.
  * Getestet mit `apps/editortest` (13 Skripte mit `--verify-dirty`, Windows und Linux, und
    `--test model`: 168 Prüfungen der Modelle und Grammatiken).
  * Offen: kein bidirektionaler Text innerhalb eines Absatzes (die Reihenfolge bleibt logisch:
    seit 2026-11-22 zeichnen beide Editoren Zeichen von rechts nach links einzeln, damit sie zu
    Cursor und Auswahl passen; einfache Textfelder ordnen um, Abschnitt 5); Android-IME (Komposition über `android_ime_*`) nicht angebunden –
    auf Android kommt nur getippter Text an; keine Rechtschreibprüfung, kein Kontextmenü, kein
    Ziehen von Text, keine Bilder / Tabellen im Rich-Text; RTF-Export fehlt (nur HTML / Text /
    JSON); Code-Editor ohne Zeilenumbruch, Mehrfach-Cursor und Regex-Suche (Faltung seit SK6);
    der Barrierefreiheits-Text großer Dateien (> 64 KB) enthält nur die sichtbaren Zeilen.
- **P2** · *erledigt* · Popups und Tooltips über den Fensterrand hinaus (2026-10-18; die Teile für
  Toolfenster seit U3): Flyouts, Menüs und Untermenüs, Kombolisten, der Kalender von
  `date_picker`, Kontextmenüs und Tooltips **aller** Fenster, auch des Hauptfensters, dürfen
  den Arbeitsbereich des Monitors nutzen – unter / rechts vom Anker, wenn Platz ist, sonst
  darüber bzw. links davon ([`ui/popup.rs`](../lib/ui/popup.rs) `pp_bounds`,
  [`ui/win.rs`](../lib/ui/win.rs) `uiw_popup_area`). Was außerhalb des Fensters liegt, wird
  ein Popup-Fenster der Plattform (Win32 `WS_POPUP` owned / `NOACTIVATE`
  ([`plat/win_popup.rs`](../lib/plat/win_popup.rs)), X11 override-redirect, Wayland
  `xdg_popup`); Eingaben kommen als Ereignisse des Besitzers zurück, Fokus und Tasten bleiben
  beim Fenster, DPI des Besitzers. Wayland verrät die Fensterposition nicht: Popups, die ins
  Fenster passen, bleiben darin, größere bekommen einen `xdg_positioner` mit Anker, Flip und
  Slide ([`plat/linux_wl_popup.rs`](../lib/plat/linux_wl_popup.rs)), und die UI legt das
  Popup dort aus, wo der Compositor es laut `xdg_popup.configure` hingesetzt hat
  (`plat::popup_anchor` / `popup_placed`). Schließen: Druck anderswo in der App, Esc, und
  neu: Verlust der Tastatur durch die App. Headless: Skriptbefehl `screen X Y W H` für einen
  virtuellen Bildschirm, `shot … desktop` zeigt die Popups. Tests:
  `gallery/tests/popup_edges.uis` (Testhaken 9105 / `--popup-edges`: Steuerelemente an allen
  Rändern, Bildschirm mit Platz, rechts unten, links oben, 150 %),
  `gallery/tests/popups.uis` (Toolfenster), echte Fenster `tools/wincheck.py popups|edges`,
  `tools/x11check.py popups|edges --backend x11|wayland`, `tools/wlproxy/popflip.py`
  (Proxy spielt einen Compositor, der Popups verschiebt). Offen: Win32 / X11 begrenzen auf
  den Monitor des Fensters (nicht den des Ankers, bei Fenstern über zwei Monitore);
  Popup-Fenster rendern in der DPI des Besitzers; X11-Popups ohne runde Ecken (kein SHAPE);
  Wayland: keine `xdg_popup.grab` (die UI schließt selbst), bei Positionswechsel neues
  Popup (`reposition` erst ab Version 3), Flip / Slide nur mit einem Compositor, der es kann
  (GNOME, KDE; mit echtem Compositor nicht von Hand ausprobiert – Weston in WSLg setzt Popups
  ohne Anpassung).
- **P2** · *erledigt* · Animationen mit Easing-Kurven und Übergängen: `ease(curve, t)`,
  `anim_ex` mit `EASE_LINEAR` / `IN` / `OUT` / `IN_OUT` / `OUT_CUBIC` / `OUT_BACK`,
  `anim_color` für Farbübergänge; „Animationen reduzieren“ lässt alles springen.
- **P3** · *erledigt* · SVG-Renderer für Bilder und Icons und Bildbetrachter (2026-10-20,
  [`lib/img_svg`](../lib/img_svg/lib.rs), [`ui/imgview.rs`](../lib/ui/imgview.rs)): eine
  praktische Teilmenge von SVG 1.1 / SVG Tiny, einmal geparst und über den Pfad-Rasterizer von
  gfx in jeder Größe scharf gezeichnet (ohne libc): `svg` (auch verschachtelt mit viewBox /
  preserveAspectRatio), `g`, `defs`, `use` + `symbol`, `switch`, `a`; `path` (alle Befehle,
  Bögen), `rect` (rx / ry), `circle`, `ellipse`, `line`, `polyline`, `polygon`;
  Transformationen; Füllung / Kontur (Farben inkl. Namen und `currentColor`, Deckkraft,
  fill-rule, Breite, Enden, Ecken, Gehrungsgrenze, Strichmuster); lineare und radiale Verläufe
  (Stops, Einheiten, gradientTransform, spreadMethod, Brennpunkt, href-Vererbung); Gruppen-
  Deckkraft in Ebenen; `clipPath`; `<style>` mit Typ-, Klassen-, ID- und Attribut-Selektoren,
  Nachfahren- und Kind-Kombinatoren, `style`-Attribut; Einheiten px / pt / pc / mm / cm / in /
  em / ex / %; `text` / `tspan` mit den Schriften der UI (eine Zeile je Abschnitt,
  text-anchor); `image` mit `data:`-URIs. Robust gegen kaputte Dateien (nachsichtiger
  XML-Leser, Grenzen für Größe, Elemente, Verschachtelung, Entitäten, `use`-Zyklen und
  -Explosionen). Als Bildformat `IMGF_SVG` registriert (`.svg`, `.svgz`: `img_core::io::load`
  / `load_ex` liefern die Bitmap in Eigengröße); `ui.svg(id, &doc, w, h)` zeichnet ein SVG
  scharf in seiner Layoutgröße (currentColor = Textfarbe). `ui.image_view(id, &mut
  ImageViewState, ViewImage::Bitmap / Svg, flags)`: Zoom mit dem Rad am Zeiger, Strg +/-/0,
  Strg+1, Einpassen / 100 % / Zoom auf Rechteck (Strg + Ziehen), Verschieben mit linker oder
  mittlerer Maustaste, Bildlaufleisten, Pfeiltasten / Bild auf / ab / Pos1 / Ende, Doppelklick
  100 % ↔ Einpassen; Bitmaps über Mip-Stufen und bilinear, ab 400 % pixelgenau mit Pixelraster
  ab 800 %, SVGs bei jedem Zoom neu gezeichnet (nur der sichtbare Teil); Schachbrett unter
  Transparenz; hell / dunkel / hoher Kontrast; `K_IMAGE`-Eintrag mit Zoom in Prozent.
  * Getestet mit `apps/svgtest` (`--test unit`: 321 Prüfungen, darunter Präfixe und Mutationen
    aller Fixtures; `gallery.uis` mit 13 selbstgeschriebenen SVG-Fixtures hell / dunkel / hoher
    Kontrast / 200 %, `viewer.uis` und `viewer_modes.uis`: Zoom und Verschieben per Skript;
    alle mit `--verify-dirty`, Windows und Linux).
  * Offen: `pattern` (es gilt die Ersatzfarbe), `mask`, `marker`, `filter`, Text auf Pfaden,
    Positionen je Glyphe, `letter-spacing`, externe Dateien in `use` / `image`, CSS-Pseudoklassen
    und `@media`, Animation. Ungleichmäßig skalierte Konturen werden mit der mittleren Breite
    gezeichnet. Eingebettete Bilder brauchen die Decoder der Bildformate (die Laufzeit
    registriert PNG, JPEG, BMP, GIF).
- **P3** · *erledigt* · Stylesheets von außen und was ein Element bekam (2026-11-01,
  [`ui/md_doc.rs`](../lib/ui/md_doc.rs), [`ui/rich_html.rs`](../lib/ui/rich_html.rs)):
  `doc.sheet_links()` nennt die `<link rel="stylesheet">` eines Dokuments, `doc.set_sheet(href, text)`
  gibt den Text von der App (der Viewer liest nichts selbst) und er zählt, wo der Link zwischen den
  `<style>`-Elementen steht; `doc.style_of(node)` sagt, was die Kaskade einem Element gibt. Im Einsatz
  im Webbrowser von JFNetworker (B4), getestet in `mdviewtest` (Gruppe `css`).
- **P3** · *erledigt* · Markdown- / HTML-Viewer, Listen mit variabler Zeilenhöhe (2026-10-21,
  [`ui/md_doc.rs`](../lib/ui/md_doc.rs), [`ui/md_view.rs`](../lib/ui/md_view.rs),
  [`ui/vlist.rs`](../lib/ui/vlist.rs)): `ui.markdown_view(id, &mut MdViewState, text, MV_*)` /
  `ui.html_view(...)` zeigen ein Dokument nur lesend (Hilfeseiten, README, Versionshinweise,
  Chat-Ausgabe). Markdown nach CommonMark mit den GFM-Teilen: Überschriften (ATX, Setext),
  Absätze mit faulen Fortsetzungszeilen, Zitate, Aufzählungen und nummerierte Listen
  (Startnummern, enge / lockere Abstände, Aufgaben `[ ]` / `[x]`), Code-Blöcke mit Zaun und
  eingerückt, Trennlinien, Tabellen mit Ausrichtung, HTML-Blöcke, Link-Referenzen; im Text
  Hervorhebung nach den Begrenzer-Regeln, `~~durch~~`, Code, Links (inline, Referenz, `<…>`,
  nackte `https://` / `www.`), Bilder, harte und weiche Umbrüche, Entities, Escapes, etwas
  Inline-HTML. HTML über den Leser des Rich-Text-Editors (`rich_html.rs`, erweitert um Regeln,
  Bilder, `pre` / `code class="language-x"`, Tabellen, Listennummern; kein zweiter
  HTML-Parser). Layout: Einzüge, Zitatbalken, Listenmarken nach Tiefe, Aufgaben-Kästchen,
  Überschriften 1–6, Code in Monospace mit der Hervorhebung des Code-Editors, Tabellen mit
  Spaltenbreiten aus den Zellen, Bilder über das VFS (`app://`, Pfade nach `base`; SVG über
  `lib/img_svg`, nie `http(s)`), Umbruch mit `text::segment`; Hebräisch / Arabisch von rechts
  nach links (Richtung je Absatz und Dokument aus dem ersten starken Zeichen, geformt mit
  `text_shape`). Nur sichtbare Blöcke werden gesetzt und gezeichnet, gescrollt wird am ersten
  sichtbaren Block verankert (50 000 Blöcke: rund 1 ms pro Bild). Auswahl mit Maus
  (Ziehen, Doppelklick, Umschalt), Strg+A / Strg+C als Text (Listenmarken, Zellen mit Tab) und
  HTML; Tastatur (Pfeile, Bild auf / ab, Leertaste, Pos1 / Ende, Tab durch die Links, Enter
  aktiviert, Esc); Links werden gemeldet (`MdEv::link`), geöffnet nur mit `MV_OPEN_LINKS` nach
  Klick oder Enter über `open_url`. Barrierefreiheit: neue Art `K_HEADING` (Wert: Ebene),
  `K_LINK`, `K_LISTITEM`, `K_CHECKBOX`, `K_IMAGE` (Alt-Text), `K_TEXT`. Robust gegen kaputte und
  böswillige Eingaben (Verschachtelung begrenzt, Budget für Link- und Tag-Suche, Index für
  Code-Spans: linear). `ui.vlist_begin(id, &mut VListState, count)` / `vlist_item_begin` /
  `vlist_item_end` / `vlist_end`: virtualisierte Liste mit gemessenen oder vorgegebenen
  Zeilenhöhen (Fenwick-Bäume: O(log n)), Verankerung an der ersten sichtbaren Zeile (Zeilen
  darüber dürfen wachsen, eingefügt oder entfernt werden, ohne dass die Ansicht springt),
  Tastatur, Auswahl, `reveal`, Bildlaufleiste und weiches Mausrad (100 000 Zeilen: rund 1 ms
  pro Bild); der Viewer scrollt seine Blöcke mit demselben Höhen-Cache.
  * Getestet mit `apps/mdviewtest` (`--test unit`: 152 Prüfungen, darunter böswillige Eingaben
    mit Zeitgrenzen, die Höhen von 100 000 Zeilen und die Überschriften im
    Barrierefreiheits-Baum; `doc_shots.uis` hell / dunkel / hoher
    Kontrast / HTML / Hebräisch, `doc_rtl.uis`, `doc_scale.uis` (150 %), `doc_links.uis`,
    `doc_select.uis`, `doc_keys.uis` (auch 50 000 Blöcke), `vlist.uis` (100 000 Zeilen); alle mit
    `--verify-dirty`, Windows und Linux).
  * Offen: Suche im Dokument, Fußnoten und Definitionslisten, HTML-Blöcke nur bis zur nächsten
    Leerzeile, Bidi-Neuordnung über Formatwechsel hinweg (je Lauf), synthetischer Fettdruck für
    Ersatzschriften in geformten Läufen, Bilder aus dem Netz und `data:`-URIs; Screenreader
    finden nur die Überschriften der sichtbaren Blöcke (nur sie haben Records).
  * Seit 2026-10-22 kommen die Überschriften als echte Überschriften mit Ebene bei den
    Screenreadern an (UIA, AT-SPI, Web, Android; Abschnitt 11), vorher als Beschriftung.
- **P3** · *teilweise* · Mehrfarbige Vektor-Symbole aus SVG (2026-10-19,
  [`ui/symbol.rs`](../lib/ui/symbol.rs), [`tools/vsym.py`](../tools/vsym.py)): handgezeichnete
  SVG-Dateien (Pfade, Grundformen, Gruppen, Transformationen) werden zu Pfad-Ebenen mit
  Paletten-Rollen; `Symbol` parst sie einmal, `SymPalette::from_theme` färbt hell / dunkel /
  hoher Kontrast, `SymbolCache` rastert einmal pro Größe und Palette. Erster Nutzer: die 26
  Gerätesymbole von JFNetworker (`apps/symboltest`). Beliebige SVG-Dateien (Verläufe, Text,
  Clipping, CSS, Bilder) zeichnet seit 2026-10-20 `lib/img_svg` (`ui.svg`).
- **P3** · *erledigt* · Feste Obergrenzen lockern (2026-10-22, [`ui/ctx.rs`](../lib/ui/ctx.rs)):
  Tasten eines Durchgangs, Befehle und Timer wachsen nach Bedarf (vorher 16 / 32 / 16), ebenso
  Zeigerpunkte, Hit-Boxen, Widget-Records, Clip-Ebenen, Register (Tabs), Leinwände und
  umbrochene Zeilen; die Obergrenzen (1024 Tasten, 65536 Befehle, 4096 Timer ...) fangen nur
  durchgehende Apps ab, im Normalbetrieb wird nichts nachalloziert. Fällige Timer feuern nach
  ihrer Frist, gleiche Fristen in der Reihenfolge des Setzens. Was eine Obergrenze oder eine
  feste Schachtelungstiefe (Fenster, Popups, Menüs, Listen) zurückhält, meldet ein `UIWARN`
  einmal (`limit_hit`). Getestet mit `apps/lifetest/tests/queues.uis` (neuer Skriptbefehl
  `keys N`: 100 Tasten in einem Durchgang, 200 und 5000 Befehle, 100 Timer). Der 256er-
  Ereignisring von plat hat eine Überlaufschlange (bis 65536 Ereignisse, in Reihenfolge): X11
  und Wayland verlieren keine Tasten mehr, wenn ein Lesevorgang mehr als etwa 85 Tastendrücke
  bringt, auch nicht beim Warten auf eine Antwort (`tools/keyburst.py`, `plattest --test evq`).
- **P2** · *erledigt* · Knoten-/Kanten-Leinwand ([`ui/diagram.rs`](../lib/ui/diagram.rs),
  `ui.diagram` / `diagram_minimap` / `diagram_sems`, 2026-10-19): Zoom und Verschieben (Rad,
  Strg+Rad am Zeiger, Mitteltaste, Leertaste, Hand-Werkzeug), Raster mit Einrasten,
  räumlicher Index (256er-Felder), Hit-Test Wegpunkt > Port > Knoten > Kante, Rahmenauswahl,
  Verschieben, Verbinden (aus Ports ziehen, Verbinden-Werkzeug, zwei Klicks), Kanten gerade /
  Kurve / rechtwinklig mit Wegpunkten, Tastatur, Minimap, ein `listitem` pro sichtbarem
  Knoten; die App malt über `DgPaint`. Getestet mit `apps/diagramtest` (8 Skripte mit
  `--verify-dirty`, auch gespiegelt). Seit 2026-10-20 auch die Kanten für Screenreader
  (`diagram_edge_sems`), Tab über die Kanten (`tab_edges`) und ein Name der Leinwand.
- **P2** · *erledigt* · Konsolen-Widget ([`ui/term.rs`](../lib/ui/term.rs), `ui.terminal` /
  `TermState`, 2026-10-19): Scrollback-Ring mit ANSI-Teilmenge (SGR, `\r`, `ESC[K`, `ESC[2J`,
  BEL), 16 Farben aus den Theme-Tokens, Eingabezeile auf `textbox_surface` (IME, Zwischenablage),
  Verlauf, Tab → `Complete`, IOS-`?` (`TF_QHELP`), Strg+C / Strg+Umschalt+6 → `Interrupt`,
  `--More--`-Pager, Busy-Modus mit Type-Ahead, Roh- und Passwortmodus, Mausauswahl, Suche,
  „Neue Ausgabe“; `ui.mono_font_set` / `mono_font` (Apps betten DejaVu Sans Mono ein).
  Getestet mit `apps/termtest` (9 Skripte mit `--verify-dirty`, Windows und Linux). Seit
  2026-10-20 eine feste Seitenlänge `page_len` (wie `terminal length`), und eine beschäftigte
  oder blätternde Konsole hält die Tastatur wie ein Textfeld (keine Einzeltasten-Kürzel,
  Strg+Z / Strg+Y bleiben bei ihr); im Einsatz in den Konsolen von JFNetworker (U3).
- **P2** · *erledigt* · Zeitleiste und Hex-Ansicht für den Simulationsmodus
  ([`ui/timeline.rs`](../lib/ui/timeline.rs) `timeline`, [`ui/hexview.rs`](../lib/ui/hexview.rs)
  `hex_view`): Zeitachse mit 1-2-5-Schritten, Ereignis-Ticks je Spur als Balken pro
  Pixelspalte (viele Tausend Ticks bleiben billig, ein gecachtes Zeichenobjekt), Abspielkopf
  mit Zeit, Suchen per Klick / Ziehen, Strg+Rad-Zoom, Verschieben, Bereichsauswahl, Tasten von
  Tick zu Tick, „Live folgen“; virtualisierte Hex-/ASCII-Zeilen in Monospace mit
  durchscheinenden Markierungen (Protokollfelder), Auswahl per Klick / Ziehen / Tasten, der
  Schlüssel der Markierung unter dem Klick, Strg+C als Hex, Tooltip mit Offset; beide bleiben
  in RTL-Fenstern links → rechts. Getestet mit `datagallery/tests/timeline.uis`,
  `hexview.uis`, `simulation.uis` (hell, dunkel, 150 %).
- **P2** · *erledigt* · Liniendiagramm für Zeitreihen ([`ui/chart.rs`](../lib/ui/chart.rs)
  `line_chart` / `SeriesBuf`, L5 für das Verteilte-Systeme-Labor von JFNetworker): Ringpuffer
  mit Kapazität (Lücken als NaN, Binärsuche, Spalten mit Min/Max je Pixel, sodass 100 000
  Punkte so schnell gezeichnet werden wie 500), mehrere Serien als Linie oder Fläche, x als
  Zeit (Sekunden oder Nanosekunden, Beschriftung 0:05 / 1:00 / 1:30) oder Zahl, y mit
  „schönen“ Schritten und Einheiten (ms / µs, req/s, %, Bytes mit k / M / G), Bereich fest
  oder automatisch, Raster, Legende, Fadenkreuz mit Karte aller Werte, Markierungen (Linien
  und Bereiche: Fehlerinjektionen) und Schwellwerte mit Etiketten, die sich nie überdecken,
  „Live folgen“, Leerzustand, Zusammenfassung für Screenreader; hoher Kontrast mit Strichmustern,
  in RTL-Fenstern links → rechts. Getestet mit `datagallery/tests/linechart.uis`,
  `linechart_hc.uis` und `uitest --only chart`.
- **P2** · *erledigt* · Fenster in einer Fläche, Taskleiste und Vollbild (L7, 2026-10-30, für den
  Mini-Desktop von JFNetworker): [`ui/desk.rs`](../lib/ui/desk.rs) `desk_begin` /
  `desk_next` / `desk_end` mit `DeskState` (reine Daten: Plätze, Z-Reihenfolge, maximiert,
  minimiert, an Hälften eingerastet, das aktive Fenster; als Text gespeichert / geladen) --
  Titelleiste mit Symbol, Titel und Knöpfen (einzeln abschaltbar, feste Größe), Ziehen an der
  Titelleiste, Größe an allen Rändern und Ecken mit Mindestgrößen, Doppelklick maximiert,
  Klick holt nach vorn, Einrasten an den Rändern und an der linken / rechten Hälfte mit
  Vorschau, maximiert ohne den freigehaltenen Streifen einer Taskleiste, minimiert bis zur
  Wiederherstellung, neue Fenster kaskadiert, beim Schrumpfen der Fläche erreichbar; Alt+F6 /
  Alt+Umschalt+F6, Alt+F10, Alt+F9, Alt+- (Fenstermenü), der Fokus kehrt ins aktive Fenster
  zurück, Tab erreicht die Fenster dahinter nicht; für Screenreader je Fenster ein Dialog
  mit Titel und Zustand, der seinen Inhalt auch dort enthält, wo andere Fenster ihn verdecken;
  nur geänderte Zellen werden neu gezeichnet; RTL gespiegelt, hoher Kontrast, Maler
  `StyleShell::desk_*` (Standard aus den Tokens, NetLab eigen). Taskleiste
  (`desk_taskbar_begin` / `desk_taskbar` / `desk_taskbar_end`): Knopf je Fenster, zweiter
  Klick minimiert, Menü, „Weitere Fenster“ bei Überlauf, Platz für Start und Uhr der App.
  Vollbild `ui.window_fullscreen` für Haupt- und Werkzeugfenster (`UWS_FULLSCREEN`,
  `UIC_FULLSCREEN`): Windows (randlos über dem Monitor, Platzierung und Stil zurück), X11
  (`_NET_WM_STATE_FULLSCREEN`), Wayland (`set_fullscreen`), Browser (Fullscreen API);
  F11 bleibt der App. Getestet mit `apps/desktest` (12 Skripte mit `--verify-dirty`, Windows
  und Linux), `desktest --check-fullscreen` mit echten Fenstern (Windows, X11 und Wayland unter
  WSLg) und `tests/fullscreen_web.mjs` (Chromium, Firefox).

## 7. App-Framework und Architektur

- **P1** · *erledigt* · Logging-Framework ([`plat/log.rs`](../lib/plat/log.rs)): Stufen
  ERROR … TRACE, `plat::log!` formatiert nur bei aktiver Stufe; Ringpuffer (64 KiB) für
  Absturzberichte – ein Absturz oder Panic gibt die letzten Zeilen auf stderr aus und markiert
  die Datei, bevor der Crash-Hook der App läuft (`rt::crash` Vor-Hook); stderr ab WARN; Datei
  `logs://APP.log` (der Log-Ordner der App, §2) mit Rotation (1 MiB, 3 alte Dateien) per `AF_LOG_FILE` oder
  `jfgui_LOG_FILE`; `jfgui_LOG` setzt die Stufen. `Ui::warn` landet ebenfalls im Log.
- **P1** · *erledigt* · Lebenszyklus-Hooks als `UIC_*`-Befehle: `UIC_ACTIVE` (App-Fokus),
  `UIC_SUSPEND` (Ruhezustand / Aufwachen: Windows `WM_POWERBROADCAST`, Linux logind
  `PrepareForSleep`), `UIC_SESSION_END` (Abmelden / Herunterfahren: `WM_QUERYENDSESSION`, SIGTERM),
  `UIC_SETTINGS` (Theme, Format, Kontrast, Schriften: `WM_SETTINGCHANGE`, Settings-Portal;
  Theme und Locale folgen dem System selbst); Start und Exit gibt es mit `init` und `UIC_EXIT`
  (auch bei `--auto-close`). Browser und Android (seit 2026-11-01): `visibilitychange` bzw.
  `onStop` / `onStart` als `UIC_SUSPEND` 2 / 0 (Skriptbefehl `system background|foreground`),
  `onPause` / `onResume` als `UIC_ACTIVE`. Getestet mit `lifetest` (Skriptbefehl `system …`),
  Fake-Bussen, `system_web.mjs` und `android_system.py`. Es fehlen noch: Speicherknappheit
  (`onTrimMemory`) hat keinen passenden `UIC_*`-Befehl.
- **P2** · *erledigt* · Typisierte Einstellungen ([`base/settings.rs`](../lib/base/settings.rs)):
  `Key<bool | i64 | f64 | String | usize (Auswahl) | u32 (Farbe)>` mit Vorgabe, Grenzen,
  Beschriftung, Hilfetext, „versteckt“ und „Neustart nötig“; ein `Schema` mit Version,
  Abschnittstiteln und Migration (`migrate(from, &mut Ini)`, `rename`). In der Datei stehen nur
  Werte, die von der Vorgabe abweichen; ungültige Werte gelten als Vorgabe (WARN im Log),
  Zahlen werden begrenzt. `ui.settings_page(id, &mut settings)`
  ([`ui/settings_page.rs`](../lib/ui/settings_page.rs)) baut die Einstellungsseite aus dem
  Schema: Schalter, Zahlenfelder, Textfeld, Auswahlliste, Farbwahl, je Zeile ein
  Zurücksetzen-Knopf. Fensterzustand ([`ui/winstate.rs`](../lib/ui/winstate.rs)): mit
  `AF_SAVE_STATE` merkt sich die Laufzeit Position, normale Größe und „maximiert“ des
  Hauptfensters sowie offen/Platzierung der Werkzeugfenster (Paletten) in
  `config://windows.ini`; eine Position außerhalb aller Monitore wird zentriert. Getestet mit
  `uitest` und `prefstest` (Seite, Zustand, IDs) sowie echten Fensterläufen unter Windows,
  Wayland und X11. Unter WSLg legt der Compositor X11-Fenster selbst ab, dort kommt die
  gespeicherte Position nicht an.
- **P2** · *erledigt* · Asynchrone Ausführung (Executor in der Ereignisschleife), nicht
  blockierende Netz- und Dateiaufrufe ([`plat/task.rs`](../lib/plat/task.rs),
  [`ui/tasks.rs`](../lib/ui/tasks.rs), seit 2026-10-18): ein eigener Executor ohne libc über
  `core::future` (Waker per `alloc::task::Wake`, kein `unsafe`). `ui.spawn(fut) -> Task<T>`
  lässt Futures (auch ohne `Send`) auf dem UI-Thread zwischen den Pässen laufen; `App::frame`
  fragt den Handle ab (`take`, `is_done`, `cancel`, Drop bricht ab, `detach`), ein gelaufener
  Task bekommt einen weiteren Pass – ohne `UIC_WAKE`-Verdrahtung. Weckrufe anderer Threads
  kommen als `plat::wake` / `E_WAKE`; die Fensterschleife wartet höchstens bis zum nächsten
  Task-Timer, Web und Android bekommen ihn als Frame-Verzögerung. Dazu `spawn_blocking` /
  `spawn_cancellable` (eigener Pool mit höchstens 8 Threads, getrennt vom Rechen-Pool),
  `sleep` (headless auf der virtuellen Skript-Uhr), `CancelToken`, `Progress`, `join` /
  `join_all` / `select`, `block_on` für Konsolenprogramme. Netz:
  `netio::Client::request_async` und `download` (Fortschritt aus Content-Length, Abbruch
  zwischen zwei Stücken). Skripte bleiben deterministisch: `sync` wartet auf Pool-Jobs und
  deren Weckrufe, `wait` bewegt die Task-Uhr. Getestet mit `plattest --test async`
  (Reihenfolge, Weckrufe aus anderen Threads, Abbruch, Timer, Panics in Tasks und Jobs),
  `coretest` (HTTP) und `apps/asynctest` (Skripte mit Fortschrittsbalken und Abbrechen-Knopf,
  `--selftest` im echten Fenster unter Windows, X11 und Wayland). Es fehlen: asynchrone
  Sockets ohne Pool-Thread (Reaktor über IOCP / epoll), asynchrone DNS-Auflösung, ein
  Abbruch laufender HTTP-Anfragen innerhalb eines Lese-Timeouts (heute zwischen zwei Stücken),
  Threads für den Blocking-Pool unter Android und im Browser ohne Shared Memory (dort laufen
  die Jobs zwischen den Frames auf dem UI-Thread; der `web_threads`-Build ist ungetestet).
- **P2** · *erledigt* · Hilfen für Widget-IDs ([`ui/ids.rs`](../lib/ui/ids.rs)): `ui.id("name")`
  und `ui.id_n(i)` hashen Namen bzw. Nummern im aktuellen Bereich (`id_push` / `id_push_str` /
  `id_pop`, `id_scope(i, |ui| …)`); `wid("name")` und `wid_path(&["a", "b"])` liefern dieselben
  Werte als Konstanten. Gehashte IDs liegen ab `ID_HASH_BASE` (0x0800_0000) und treffen nie
  handvergebene IDs; Skripte und `jfgui_DEBUG=1` warnen bei zwei Namen mit gleichem Hash, bei
  doppelt benutzten IDs (mit Namen) und bei offenen Bereichen am Ende des Frames.
- **P3** · *erledigt* (2026-10-22) · Stil zur Laufzeit wechseln bzw. eigene Themes für Apps ohne
  neues Style-Crate: App-Themes ([`ui/theme_app.rs`](../lib/ui/theme_app.rs),
  [STYLES.md](STYLES.md#app-themes), [GUIDE §34](GUIDE.md)) überschreiben die Tokens des aktiven
  Stils – Farben je Rolle für Hell, Dunkel und hohen Kontrast, den Akzent (über die Akzent-Rampe
  des Stils), Eckenradien (DIP oder Prozent; Pillen bleiben Pillen), Abstände (Polsterung und
  Lücken der Boxen und Raster), die Höhe der Standard-Steuerelemente, Größe, Zeilenhöhe und
  Stärke je Textstil und eine Schriftfamilie (Datei neben dem Theme, VFS-Pfad oder installierte
  Familie). Format: INI (`base::ini`, neu `Ini::items` mit Zeilennummern); `Theme::from_ini` /
  `load` / `to_ini` / `save`, `ui.set_theme` / `clear_theme` / `load_theme`, `--theme-file`.
  Fehler nennen die Zeile in der UI-Sprache, ein kaputtes Theme lässt das alte stehen; wirksam
  ab dem nächsten Frame. Kein Stil musste dafür umgebaut werden: die Theme-Schicht sitzt in
  `theme_build`, `cmd_rrect` / `cmd_shadow`, `box_begin` / `gridbox_begin`, den Größenaufrufen
  der Standard-Controls und `ts_font` / `ts_line`; ohne Theme rendert alles pixelgleich (Shots
  von gallery in winui, classic und kde und von datagallery samt den Shots ihrer Skripte unter
  Windows und Linux). Stilwechsel zur Laufzeit: `build_rs.py` linkt jedes `style_NAME`, das die
  Quellen einer App nennen, dazu; `ui.styles_add` / `style_names` / `set_style` (`Style::name`;
  `Text::set_embedded` tauscht die eingebetteten Schriften, abgeleitete Schriften folgen).
  Getestet mit `apps/themedemo` (Seite „Darstellung“ mit Live-Editor, Speichern nach
  `config://`, vier gelinkte Stile; Skripte für Token, Pixel und Rechtecke in Hell, Dunkel,
  hohem Kontrast und bei 150 % Text, kaputte Dateien, gleiche Pixel nach dem Rückweg),
  `apps/gallery/tests/themes*.uis` (mit jedem der sieben Stile gebaut) und `uitest --only
  themes` (Format, Fehler mit Zeile, Textform). Grenzen: feste Werte eines Stils bleiben (die
  graue 3D-Fläche von classic kommt aus seiner eigenen Palette, Titelleisten-Schriften,
  Innenabstände der Widgets).
- **P3** · *erledigt* · Bausteine für Simulationen (seit 2026-10-19, für JFNetworker):
  deterministische Zufallszahlen [`base/rng.rs`](../lib/base/rng.rs) (PCG32 nach der
  Referenzimplementierung, SplitMix64, Sprung nach vorn, abgeleitete Generatoren pro Objekt)
  und das Paket-Crate [`netpkt`](../lib/netpkt/lib.rs) ohne I/O: Adressen und Präfixe,
  Internet-Prüfsumme (auch inkrementell) und CRC-32, Codecs für Ethernet, 802.1Q, LLC, ARP,
  IPv4 (Fragmentierung, Reassembly), IPv6-Kopf, ICMP, UDP, TCP mit Optionen, ein Dissektor
  mit Feldern und Bytebereichen für Paket-Inspektoren (auch für IP-Pakete ohne Ethernet, etwa
  auf seriellen Leitungen) sowie pcapng schreiben und lesen.
  Seit B4 von JFNetworker auch Cookies nach RFC 6265 ([`netpkt/cookie.rs`](../lib/netpkt/cookie.rs),
  Gruppe `cookie`) und TLS 1.3 ohne I/O mit einem X.509 für eigene Zertifikate
  ([`netpkt/tls.rs`](../lib/netpkt/tls.rs), [`netpkt/x509.rs`](../lib/netpkt/x509.rs), Gruppe `tlscore`:
  RFC-8448-Werte, in beide Richtungen gegen `netio::tls`; `tools/tls_interop.py --core` gegen OpenSSL).
  Getestet mit `coretest` (Gruppen `netpkt`, `rng`; RFC-Vektoren, unabhängig berechnete
  Prüfsummen). Seit E6 auch DHCP (RFC 2131/2132 mit typisierten Optionen, Relay-Information
  RFC 3046, lange Optionen RFC 3396), DNS-Nachrichten (RFC 1035 mit Namenskompression in beide
  Richtungen, A/AAAA/NS/CNAME/PTR/MX/SOA/TXT, Kürzen auf 512 Byte), NTP und Syslog samt
  Dissektor, getestet mit einem echten mitgeschnittenen DHCP DISCOVER und den Beispielen aus
  RFC 1035 (Gruppen `dhcp`, `dnsmsg`, `ntp`), sowie Metrik-Grundtypen
  [`base/metrics.rs`](../lib/base/metrics.rs) (Counter, Gauge, log-lineares Histogramm,
  Fenster mit 300 × 1 s für p50/p95/p99 ohne Einzelwerte; Gruppe `metrics`). Seit T2 auch
  HTTP/1.1 als inkrementeller Codec ([`netpkt/http.rs`](../lib/netpkt/http.rs): Parser für
  Stücke beliebiger Größe, Content-Length, chunked, Keep-Alive, Pipelining, Dissektor; Gruppe
  `httpmsg`). Seit D1 auch Consistent Hashing mit vnodes und Präferenzlisten
  ([`base/hashring.rs`](../lib/base/hashring.rs)) und eine LRU-Tabelle nach Anzahl und Gewicht
  ([`base/lru.rs`](../lib/base/lru.rs); Gruppen `hashring`, `lru`), im Einsatz im
  Loadbalancer, KV-Speicher und Cache des Labors von JFNetworker. Dazu typisiertes JSON
  ([`formats/src/jmap.rs`](../lib/formats/src/jmap.rs), bis U2 in `agent_core`: `record!`,
  `wire_enum!`, aus BackupCraft in die Library gezogen; `bc_proto` nutzt es mit) und eingerücktes
  JSON für
  Dateien (`json::stringify_pretty`), getestet mit der coretest-Gruppe `jmap`.
  Seit D2 fasst `Window::hist_between` die Slots eines Zeitraums zu einem Histogramm zusammen
  (die Zeitreihen des Labors von JFNetworker: ein Punkt pro Intervall, Perzentile beliebiger
  Zeiträume; Gruppe `metrics`). Seit R1 (2026-10-22) übersetzt
  [`netpkt/nat.rs`](../lib/netpkt/nat.rs) Adressen und Ports in Paketen an Ort und Stelle und
  führt jede Prüfsumme inkrementell nach (RFC 1624; ICMP-Fehler samt Zitat nach RFC 5508,
  Fragmente), `checksum::update` folgt einem geänderten Bytebereich (Gruppe `netpkt`: das
  Ergebnis gleicht dem frisch gebauten Paket Byte für Byte); im Einsatz in NAT und den
  Zugriffslisten von JFNetworker.
  Seit R4 auch die BPDUs von STP und RSTP ([`netpkt/stp.rs`](../lib/netpkt/stp.rs):
  Configuration-, TCN- und RST-BPDUs mit ihren Flags, Bridge- und Port-IDs, Pfadkosten nach
  802.1D-2004, Prüfung nach 9.3.4, Frames mit LLC, Dissektor; Gruppe `stp`), im Einsatz im
  Spanning Tree der Switches von JFNetworker.
  Seit R2 auch RIP ([`netpkt/rip.rs`](../lib/netpkt/rip.rs): Version 2 nach RFC 2453 und 1 nach
  RFC 1058, Requests und Antworten mit ihren Einträgen, der Authentifizierungs-Eintrag erkannt,
  Dissektor mit den Problemen, die ein Empfänger ablehnt; Gruppe `rip`), im Einsatz in den
  Routern und L3-Switches von JFNetworker.
  Seit R3 auch OSPF ([`netpkt/ospf.rs`](../lib/netpkt/ospf.rs): Version 2 nach RFC 2328, der
  Kopf mit Prüfsumme und Authentifizierungsfeld, Hello, Database Description, Request, Update und
  Acknowledgement, Router-, Network-, Summary- und AS-externe LSAs mit der Fletcher-Prüfsumme,
  welche von zwei Instanzen neuer ist, Dissektor mit jedem LSA; Gruppe `ospf`), im Einsatz in
  den Routern und L3-Switches von JFNetworker.
  Seit R5 auch ICMPv6 und Neighbor Discovery ([`netpkt/icmpv6.rs`](../lib/netpkt/icmpv6.rs):
  Echo und Fehler nach RFC 4443 mit Zitat und Prüfsumme über den Pseudo-Header, Router- und
  Neighbor-Solicitations und -Advertisements und Redirects nach RFC 4861 mit ihren Optionen und
  der Prüfung des Empfängers; [`netpkt/ipv6.rs`](../lib/netpkt/ipv6.rs): Erweiterungsköpfe,
  Fragmente und Reassembly nach RFC 8200 und 5722; Solicited-Node-Gruppen und EUI-64,
  Dissektor mit jedem Feld; Gruppe `icmpv6`), im Einsatz im IPv6 von JFNetworker.
  Seit R5b auch die Auswahl der Zieladresse nach RFC 6724
  ([`netpkt/addrsel.rs`](../lib/netpkt/addrsel.rs): Scope, Präzedenz und Label der
  Standard-Policy-Tabelle, die Regeln 1, 2, 3, 5, 6, 8, 9 und 10; Gruppe `addrsel` mit den
  Beispielen aus RFC 6724 10.2), im Einsatz im Resolver von JFNetworker.
  Seit W1 auch EAPOL ([`netpkt/eapol.rs`](../lib/netpkt/eapol.rs): der EAPOL-Key-Rumpf des
  4-Wege-Handshakes mit seinen Key-Information-Bits, welche der vier Nachrichten ein Frame ist,
  das MIC-Feld und was es abdeckt, RSN-Element, GTK- und IGTK-KDEs, Dissektor; Gruppe `netpkt`)
  und in [`crypto`](../lib/crypto/lib.rs) SHA-1, PBKDF2 über jeden Hash, der AES Key Wrap nach
  RFC 3394 und AES-CMAC nach RFC 4493 (Gruppe `crypto`), im Einsatz im WLAN von JFNetworker.
  Seit R6 auch BGP-4 ([`netpkt/bgp.rs`](../lib/netpkt/bgp.rs): der Kopf mit Marker und die
  Nachrichten aus einem TCP-Strom, OPEN mit Capabilities (Multiprotocol, Route Refresh, 4-Byte-AS
  nach RFC 6793), UPDATE mit jedem Pfadattribut in 2- und 4-Byte-Form, NOTIFICATION, KEEPALIVE,
  ROUTE-REFRESH, die Prüfungen von RFC 4271 6.1 bis 6.3 mit Code und Subcode der NOTIFICATION,
  Dissektor mit jeder Nachricht eines Segments; Gruppe `bgp`), im Einsatz in den Routern,
  L3-Switches und der Firewall von JFNetworker.
  Seit X1a auch TFTP und FTP ([`netpkt/tftp.rs`](../lib/netpkt/tftp.rs): RRQ, WRQ, DATA, ACK,
  ERROR und OACK nach RFC 1350 und 2347 mit Optionen, netascii, die Form eines Pakets nach dem
  Portwechsel; [`netpkt/ftp.rs`](../lib/netpkt/ftp.rs): Befehle, Antworten auch über mehrere
  Zeilen, PORT, 227, EPRT und 229 nach RFC 959 und 2428; Dissektor; Gruppen `tftp` und `ftp`),
  im Einsatz in den Dateidiensten von JFNetworker.
  Seit X1b auch SNMP ([`netpkt/ber.rs`](../lib/netpkt/ber.rs): BER nach RFC 3417 mit den Typen
  von SNMPv2-SMI und den drei Ausnahmen; [`netpkt/snmp.rs`](../lib/netpkt/snmp.rs): die
  Nachrichten von SNMPv1 und v2c, Fehler und Traps beider Versionen nach RFC 3584;
  [`netpkt/mib.rs`](../lib/netpkt/mib.rs): eine kleine eingebaute MIB mit Namen, Syntax und
  Zugriff; Dissektor; Gruppe `snmp`), im Einsatz in den SNMP-Agenten und Werkzeugen von
  JFNetworker.
- **P2** · *erledigt* · Style `netlab` ([`styles/netlab`](../styles/netlab)) für JFNetworker:
  nüchterne graue Flächen, 1-DIP-Rahmen, kleine Radien, Auswahl als Akzent-Tönung mit Rahmen,
  klassische Dock-Register, kompakt (28-DIP-Controls, 22-DIP-Grid-Zeilen), Inter und eigene
  Vektor-Icons ([STYLES.md](STYLES.md)).
- **P3** · *erledigt* · Skriptsprache für JFNetworker ([`script`](https://github.com/JFLibrary/JFScript/blob/main/script/lib.rs), seit
  2026-10-19, Meilenstein SK1): `.jfs`-Dateien, klein und dynamisch typisiert (JS/Lua-artig,
  Closures, `try`/`catch`, `??`, Interpolation `"${x}"`). Lexer mit `tokens()` für die
  Syntaxhervorhebung (deckt jedes Byte ab, scheitert nie), Pratt-Parser mit Fehlerkorrektur
  (weiter bei der nächsten Anweisung, ein Fehler pro Zeile, fehlende Klammern am Zeilenende
  werden ergänzt), Syntaxbaum mit Positionen (Zeile/Spalte), `check()` für den Editor
  (unbekannte Namen mit Vorschlag, doppelte Deklarationen, `break`/`continue`/`return` am
  falschen Ort; deutsche Meldungen), `outline()`; Verschachtelung begrenzt (`MAX_DEPTH`).
  Getestet mit `coretest --only script`. Seit 2026-10-20 (SK2) auch Compiler und VM
  ([GUIDE §29](GUIDE.md)): Stack-Bytecode mit Slots, Closures über Zellen, Ausnahmetabellen,
  Zeile und Spalte je Instruktion; VM mit 16-Byte-Werten, Arena-Heap mit Mark-and-Sweep, Fuel
  als virtuelle CPU-Zeit (`run(host, fuel)` → `Done | Yielded | Error`; ein Lauf in beliebig
  kleinen Stücken ergibt dasselbe wie ein ununterbrochener), harte Grenzen für Heap, Stapel,
  Aufruftiefe und Fuel pro Aufruf mit deutschen Meldungen samt Stacktrace, Float-Arithmetik in
  Software (`script::num`, bit-gleich auf allen Zielen), Host-Schnittstelle mit
  Native-Funktionen nach Namen, Methoden der eingebauten Typen und Rückrufen (`Cx::call`),
  `Vm: Clone + Send`. Getestet mit `coretest --only scriptvm` (auch Yield an jeder Instruktion
  gegen einen ununterbrochenen Lauf, Soft-Float gegen die Hardware, Windows und Linux). Seit
  2026-10-20 (SK3) mit Standardbibliothek ([GUIDE §29](GUIDE.md)), die jeder Host bekommt und
  die vor dem Host nach Namen gefunden wird (`s.split(",")` = `str.split(s, ",")`): `str`
  (Längen und Indizes in Zeichen, `slice`, `split`/`join`, `trim`, `find`, `replace`,
  `upper`/`lower` mit vollem Unicode, `format` mit Breite, Ausrichtung, Genauigkeit und
  Hex), `list` (`insert`, `remove`, `slice`, stabiles `sort` mit Vergleichsfunktion,
  `map`/`filter`/`reduce`, `contains`, `index`), `map` (`keys`/`values`/`entries` in
  Einfügereihenfolge, `has`, `get`, `delete`, `merge`), `bytes` (UTF-8, Hex, `slice`), `math`
  (`exp`, `log`, `log2`, `log10`, `pow`, `sin`, `cos` als fdlibm-Portierung auf `script::num`,
  unter 1 ulp, `exp`/`pow` bitgleich mit Javas `StrictMath`, exakte Argumentreduktion;
  Konstanten), `int.parse`/`float.parse`, `json.encode`/`decode` über `agent_core::json` mit
  Maps in Einfügereihenfolge und Fehlerposition. Fehler sind fangbare deutsche Meldungen;
  Fuel nach Arbeit (Text, Listen, Map-Einträge, Vergleiche), lange Operationen bezahlen
  unterwegs und brechen an der Fuel-Grenze mittendrin ab, Ergebnisse unterliegen der
  Heap-Grenze (große Texte werden vorab geprüft); Ausnahmen aus Rückrufen behalten ihre
  Position. `agent_core::json` prüft doppelte Schlüssel großer Objekte jetzt in O(n log n).
  Getestet mit `coretest --only scriptlib` (Windows und Linux mit gleichem Hash über die
  Mathe-Ergebnisse) und `tools/script_math_check.py --target both` (Genauigkeit gegen
  Pythons `decimal`, Windows gegen Linux Bit für Bit). Seit 2026-10-21 (SK4) laufen Skripte als
  Dienste in den Hosts von JFNetworker (`jfn_sim::scriptsvc`, App-README „Skripte in Hosts“):
  ereignisgesteuert über Rückrufe (UDP, TCP, HTTP-Server und -Client, DNS, Timer, Disk,
  Metriken), Fuel als Rechenzeit einer CPU mit einem Thread (`Cx::fuel()` nennt den Augenblick
  eines Aufrufs), Grenzen und Fehler mit Zeile und Spalte, der Befehl `script` in der
  Linux-Shell; getestet mit der Selbsttest-Gruppe `script` und dem Golden-Szenario
  `scen_script_kv.uis`. Seit 2026-10-22 (U7) bearbeitet der Reiter Skripte im Gerätefenster
  eines Hosts sie mit `ui.code_editor` (Prüfung mit `check()` beim Tippen, die Fehler des
  laufenden Programms mit Zeile und Spalte als Marken, F8), Übernehmen ist ein
  Rückgängig-Schritt, nach dem das laufende Skript Disk und Zahlen behält
  (`Action::ScriptSource`; App-README „Skript-Editor“).
- **P3** · *erledigt* · Eigenständiger jfs-Runner mit Konsolenausgabe (gewünscht am 2026-10-25,
  seit 2026-10-26): [`jfs`](https://github.com/JFLibrary/JFScript/blob/main/jfs/README.md) führt Skripte der Sprache aus
  JFScript außerhalb von JFNetworker aus, wie `python datei.py` (`rt::main!`, Windows und
  Linux). `jfs DATEI.jfs [ARGS…]` übersetzt und startet ein Skript (die Argumente in
  `config.args`), `jfs -e "CODE"` und `jfs -` (stdin) für Einzeiler, `jfs --check` gibt nur die
  Diagnosen als `DATEI:ZEILE:SPALTE: Fehler: …` und Warnungen auf stdout aus (Exit-Code 1 bei
  einem Fehler). Der Konsolen-Host beantwortet die Namen von `script::GLOBALS`: `print` nach
  stdout, `log` / `log.debug|info|warn|error` nach stderr (ein Log beendet den Fuel-Abschnitt,
  so bleibt die Reihenfolge zu stdout), `now` in Millisekunden seit dem Start, `rand` (PCG32,
  `--seed N`), `config` aus `JFS_CONFIG` (JSON), `--config K=WERT` oder einem JSON-Objekt und
  `--env NAME`, `timer.after/every/cancel` in einer Ereignisschleife mit echter Uhr oder
  virtueller Uhr (`--virtual-time`; `--until MS` beendet sie), `disk.get/put/delete/scan` wie in
  JFNetworker, im Speicher oder mit `--disk DATEI` als JSON-Objekt mit einem Schlüssel je
  Zeile. `net`, `dns`, `http` und `metrics` werfen einen fangbaren Fehler; sonst hat ein Skript
  keinen Zugriff auf Dateien, Programme oder das Netz. Grenzen per `--fuel` (0: keine),
  `--heap` (auch `64k`, `16M`), `--depth`, `--stack`, sonst `Limits::default()`. Fehler beim
  Übersetzen oder Laufen erscheinen auf stderr mit Datei, Zeile:Spalte, der Quellzeile mit
  Marke und der Aufrufkette (Rekursionen zusammengefasst), Exit-Code 1; ein falscher Aufruf
  ergibt 2. Sprache und VM sind unverändert; neu in JFScript ist nur
  `compile_with(name, src, globals)`: Namen gegen die des Hosts (dazu Built-ins und
  Standardbibliothek), ein unbekannter Name ist dort ein Fehler statt einer Warnung (getestet
  in `coretest --only scriptvm`). Eine REPL gibt es nicht. Tests: `python build_rs.py test jfs`
  startet `jfs --selftest tests/cases`, 14 Fälle (`*.test`) mit Läufen von `jfs`
  samt Argumenten, Umgebung und stdin und der erwarteten Ausgabe auf stdout und stderr, dem
  Exit-Code und Dateiinhalten: Hallo Welt, Argumente und `config`, Timer mit virtueller und
  echter Uhr, Fehler mit Zeile:Spalte und Aufrufkette, `--check`, `-e`, stdin, überschrittene
  Grenzen, die Namen von JFNetworker, die Disk-Datei über zwei Läufe, `log`, `rand` mit
  Startwert; Windows und Linux. Export und Import als `.jfs`-Datei im Skript-Editor gehören zu
  JFNetworker (SK5 im App-README).
- **P3** · *erledigt* · Module, Debugger und Tests für `jfs` (gewünscht am 2026-10-30, Phase 6
  von JFNetworker, Meilenstein SK7; [GUIDE §29](GUIDE.md)): `let m = import("pfad.jfs")` ist
  eine Funktion statt neuer Syntax und gibt die obersten Namen einer anderen Datei als Map
  (Namen mit `_` bleiben privat); der Host liefert die Dateien (`Host::load`: der Runner aus
  dem Dateisystem, nur `.jfs`-Dateien, JFNetworker die des Geräts). Ein Modul läuft einmal je
  VM im Aufruf, der es importiert (dasselbe Fuel, dieselben Grenzen; es kann pausieren und
  schrittweise laufen), relative Pfade gelten ab der importierenden Datei, Zyklen sind ein
  Fehler mit der Kette, Fehler eines Moduls nennen dessen Datei, Zeile und Spalte
  (`Diagnostic`, `Error` und `TraceLine` haben jetzt `file`; Meldungen einzelner Dateien bleiben
  gleich). Debug-Schnittstelle der VM ohne Oberfläche (`script::debug`): Zeilentabelle,
  Haltepunkte nach Datei und Zeile (auch mit Bedingung und in noch nicht geladenen Modulen),
  Pause-Anforderung, Schritt hinein / über / heraus, `run` liefert `Status::Paused` auch mitten
  im Fuel (pausiert und fortgesetzt gleich ununterbrochen), Aufrufliste, lokale Variablen,
  Upvalues und Globale mit Text und Aufklappen von Listen und Maps, Ausdrücke im Rahmen; ohne
  Haltepunkte so schnell wie vorher (`coretest --bench vm`: gleich schnell im Rauschen).
  `assert` und `assert_eq` in der Standardbibliothek, `jfs --test DATEI…` führt die Funktionen
  `test_*` je in einer frischen VM aus, `jfs --debug DATEI` ist ein kleiner Debugger auf der
  Konsole. In JFNetworker importieren Skript-Dienste Dateien des Geräts (mit der Lesezeit der
  Disk) und lassen sich in virtueller Zeit anhalten und schrittweise fortsetzen
  (`Action::ScriptDebug`; die Oberfläche kommt mit IDE1). Tests: `coretest --only scriptmod`,
  die Fälle von `jfs` (Module, `--test`, `--debug`) und die Selbsttest-Gruppe `scriptmod` von
  JFNetworker.
- **P3** · *erledigt* (2026-10-30) · Bausteine für den Webbrowser von JFNetworker (gewünscht am 2026-10-25;
  der Browser selbst mit den Meilensteinen B1 bis B4 steht im App-README unter „Fahrplan“).
  Der Browser zeigt Seiten mit `ui.html_view` (`md_doc`, `md_view`, `rich_html`) statt mit einer
  eigenen Engine. Dafür braucht die Library: (1) *erledigt* (2026-10-26) Bilder aus anderen
  Quellen: `MdViewState::images` = `MI_ASK` (http:, https: und data: fragt die Ansicht bei der
  App an, VFS und Pfade liest sie weiter selbst) oder `MI_APP` (jedes Bild kommt von der App,
  die Ansicht liest keine Datei); `image_requests()` nennt jede Adresse der Bilder im Blick
  einmal, `set_image(adresse, Some(bytes) | None)` antwortet (sofort dekodiert: SVG oder
  img_core; Fehler: der Alt-Text); bis dahin steht ein Rahmen mit dem Alt-Text in der Größe aus
  dem HTML, danach wird der Block neu gesetzt, ohne dass die Ansicht springt. (2) *erledigt*
  (2026-10-26) Formulare im Dokument: `<form action method>`, `<input>` (Text und weitere
  Texttypen, Passwort, Häkchen, Radio, versteckt, submit, image, reset, button),
  `<textarea>`, `<select>`/`<option>`, `<button>`, `<label>` (umschließend oder `for=`),
  `form=`; die Felder sind die Widgets der Library im Textfluss (Stil, hoher Kontrast,
  Textgröße, gespiegeltes Fenster), `MdDoc::forms()` / `fields()` beschreiben sie, die Werte
  liegen im `MdViewState` (`field_text` / `field_checked` / `field_selected`, Setter,
  `form_data`, `reset_form`, `focused_field`); `MdEv::field` meldet Eingaben, `MdEv::submit`
  das Absenden (`MdSubmit`: Formular, action, method, Name/Wert-Paare wie ein Browser, Knopf).
  Tastatur: Tab/Umschalt+Tab durch Links und Felder in Lesereihenfolge (eine Radiogruppe ist
  ein Halt, die Pfeile wählen), Leertaste schaltet, Eingabe sendet (mit dem ersten
  Absendeknopf), Esc zurück in die Ansicht; Passwortfelder geben ihren Text weder an
  Screenreader noch an die Zwischenablage; ohne Felder bleibt die Ansicht lesend wie zuvor
  (alle bisherigen Shots byteweise gleich). Getestet mit `mdviewtest --test unit` (Gruppen
  `forms`, `form view`) und `--page form` (`form_keys.uis`, `form_mouse.uis`,
  `form_images.uis`, `form_scale.uis`, `form_rtl.uis`; Windows und Linux). Offen: die Felder
  folgen der Spiegelung des Fensters, nicht der Richtung ihres Absatzes; keine Datei-Felder,
  keine Mehrfachauswahl. (3) *erledigt* (2026-10-30) Ein veränderbares Dokument (für B3,
  Seitenskripte): ein HTML-Dokument behält seinen Elementbaum ([`md_dom.rs`](../lib/ui/md_dom.rs);
  Leerelemente, Rohtext, `<p>`/`<li>`/`<td>`/`<tr>`/`<option>` wie im Browser geschlossen, Tiefe
  und Knoten begrenzt); `MdNode`-Handles bleiben über Änderungen gleich (`raw()`/`from_raw` für
  die Objekte eines Skript-Hosts). Suchen: `by_id` (Index), `select`/`select_first`/`select_in`/
  `matches` mit Tag, `*`, `#id`, `.klasse`, `[attr]`, `[attr=v]` (auch `~= |= ^= $= *=`),
  Nachfahren- und Kind-Kombinator, Listen mit Komma (Pseudoklassen und Geschwister-Kombinatoren
  treffen nichts); `parent`/`children`/Geschwister, `tag`, `attr`/`attrs`/`has_class`,
  `text_of`, `inner_html`. Ändern: `set_text`, `set_attr`/`remove_attr`, `add_class`/
  `remove_class`/`toggle_class`, `create_element`/`create_text`, `insert(parent, before, n)`,
  `remove` (bleibt erhalten), `free`, `set_inner_html`; `hidden` und `display:none` blenden aus.
  `MdDoc::update()` leitet die Blöcke neu ab: eine Änderung innerhalb eines Blockelements, das
  allein einen Absatz formatierten Texts zeigt, nur diesen Block (O(Absatz)), jede andere alle
  (linear, etwa ein neues Parsen, ohne Layout). Die Ansicht (`MdViewState::doc_mut`, `update`,
  sonst jeder Frame) behält Layouts und Höhen der übrigen Blöcke, den Bildlauf (am Block
  verankert), Auswahl und fokussierten Link, die Werte der Formularfelder über ihre Elemente
  (vom Nutzer oder der App gesetzte bleiben, die anderen folgen dem Dokument) und den Fokus
  eines Felds, vor dem Felder kommen oder gehen; `MdBlock`/`MdField`/`MdForm::node`,
  `field_of`. Getestet mit `mdviewtest --test unit` (Gruppen `dom`, `dom changes` mit 300
  zufälligen Änderungen, `dom view`, `dom cost`) und `--page dom` (`dom_steps.uis`, Windows und
  Linux). Seit B3 (2026-11-01) nennt `MdEv::click` das Element unter einem Klick, auch inline
  (`MdDoc::element_at`, `mdviewtest --test unit`, `doc_clicks.uis`), `MdDoc::dom_size` die Größe des
  Baums, und `Vm::add_script` in JFScript gibt die Skripte einer Seite in eine VM mit gemeinsamen
  obersten Namen (coretest `scriptmod`). Offen: strukturelle Änderungen (Einfügen, Entfernen) leiten
  das ganze Dokument neu ab statt nur den betroffenen Container.
  (4) *erledigt* (2026-10-30) Eine CSS-Teilmenge in `rich_html` (für B4): `<style>`-Elemente
  (media screen/all) und `style=`; Selektoren wie in (3) (Tag, `*`, `#id`, `.klasse`,
  Attribute, Nachfahre, Kind, Listen); Kaskade nach Spezifität und Reihenfolge, dann
  `style=`, `!important` darüber, je Eigenschaft die letzte; Regeln nach id, Klasse oder Tag
  ihres Subjekts indiziert, Abgleich mit Budget proportional zu Seite und Stylesheets. Vererbt
  werden die Texteigenschaften wie bisher (`color`, `font-weight`, `font-style`,
  `text-decoration`, `text-align`, `white-space: pre`; `font-size` gelesen, nicht gezeigt);
  Links behalten ihre Linkfarbe, außer eine Regel für sie gibt eine. Blockelemente (auch
  `ul`/`ol`/`nav`/`form`/`body`) bekommen Kästen (`MdBox`, `MdDoc::boxes`, `MdBlock::boxes`):
  `margin`, `padding`, `border` (Breite, sichtbarer Stil durchgezogen, Farbe; Kurzformen, je
  Seite, `-width`/`-style`/`-color`) und Hintergrund um ihre Blöcke, an ihrem Platz zwischen
  den Einzügen von Zitaten und Listen; ein von CSS gegebener Rand oben/unten ersetzt den
  Abstand zwischen Blöcken; auf einem Hintergrund liest sich Text ohne eigene Farbe (Felder
  bekommen den Themenhintergrund), hoher Kontrast lässt Seitenfarben und Hintergründe weg und
  zeichnet Rahmen in Textfarbe, links/rechts bleiben physisch auch in rechts-nach-links
  Dokumenten; `display:none` blendet aus. Unbekannte Eigenschaften, At-Regeln, Pseudoklassen und
  Geschwister-Kombinatoren werden ignoriert; `RichDoc::from_html` liest weiter keine
  Stylesheets. Seiten ohne `<style>` bleiben gleich (alle bisherigen Shots byteweise gleich).
  Getestet mit `mdviewtest --test unit` (Gruppe `css`: Spezifität, Reihenfolge, `!important`,
  Vererbung, Kästen, Ignoriertes, physische Seiten in rechts-nach-links, Kosten; die 300
  zufälligen Änderungen von (3) mit Stylesheet) und `--page css` (`css_shots.uis` hell, dunkel,
  hoher Kontrast, gespiegelt; `css_scale.uis` 150 %; Windows und Linux). In JFScript nur
  `compile_with` (siehe den Runner), damit der Browser-Host seine eigenen Globals (`document`,
  `fetch` …) prüfen lässt. Bewusst nicht: eine vollständige HTML/CSS-Engine (Box-Modell mit
  Breiten und Höhen, Floats, Flexbox, Grid, Positionierung) und JavaScript. Offen: Schriftgrößen
  und -familien aus CSS in der Ansicht, Hintergründe einzelner Tabellenzellen, zusammenfallende
  Ränder, `@media`; im dunklen Thema bleiben Textfarben der Seite, wie sie sind.
  Benutzt seit B1 und B2 (2026-11-01) vom Webbrowser des App-README: `doc_view` mit `MI_APP`,
  `MdEv::link`, `MdEv::submit`, `MdDoc::by_id`/`select_first`/`parent` für Fragmente und Titel.
  Dabei behoben: Der Name eines Links am Anfang eines Listeneintrags enthielt für Screenreader
  die Listenmarke („- Text“). Neu in `lib/netpkt` dazu: `uri` (URI-Referenzen nach RFC 3986,
  Auflösen, Prozent- und Formular-Kodierung) und `http::mime_of`.
- **P3** · *erledigt* · Befehlsbäume für Konsolen (seit 2026-10-19, für JFNetworker):
  [`base/cmdtree.rs`](../lib/base/cmdtree.rs) mit IOS-Abkürzungen (`sh ip int br`), `?`-Hilfe
  im IOS-Layout, Tab, Modi mit Prompt, `no`-Form, typisierten Parametern (Zahl mit Bereich,
  IPv4, Maske, Präfix, MAC, Wort, Rest der Zeile, Namen wie Interfaces von der App) und der
  Fehlerposition für `% Invalid input detected at '^' marker.`; getestet mit der
  coretest-Gruppe `cmdtree`, im Einsatz in der IOS-Konsole von JFNetworker. Seit R1 findet
  `find_mode` einen Modus über seinen Prompt (die Modi der Zugriffslisten von JFNetworker).
- **P3** · *erledigt* · Sprachdienste für jfs (SK6, 2026-10-30, für die IDE von JFNetworker):
  [`script::ls`](https://github.com/JFLibrary/JFScript/blob/main/script/ls.rs) indiziert die Deklarationen eines Skripts (globale und
  lokale `let`, `fn` samt Parametern, Closures, Schleifen- und catch-Variablen) und jede
  Verwendung nach den Gültigkeitsregeln von `ast.rs`, auch auf Code, der nicht parst
  (`parse_partial`); darauf `definition` (in importierte Module über einen Lade-Callback des
  Aufrufers, für `let m = import("…")` aus SK7), `references`, `rename` (verweigert
  Schlüsselwörter, ungültige und kollidierende Namen – geprüft, indem der umbenannte Text neu
  aufgelöst wird), `complete` (Namen im Gültigkeitsbereich, Globale des Hosts mit
  Kurzbeschreibung, Built-ins und Module der Standardbibliothek, Methoden von str / list / map /
  bytes nach dem Typ eines Literals, Schlüsselwörter am Anweisungsanfang; nach Art und Präfix
  sortiert), `hover` (Art, Signatur, `///`-Doku-Kommentar; deutsche Beschreibungen jeder
  Funktion der Standardbibliothek in [`lsdoc.rs`](https://github.com/JFLibrary/JFScript/blob/main/script/lsdoc.rs)), `signature`,
  `folding`, `symbols` (Gliederung). [`script::fmt`](https://github.com/JFLibrary/JFScript/blob/main/script/fmt.rs) formatiert
  (Einrückung nach Klammern, Leerzeichen um Operatoren, eine Anweisung je Zeile, Kommentare und
  höchstens eine Leerzeile bleiben, idempotent), verweigert Code mit Syntaxfehlern und prüft,
  dass der Baum des Ergebnisses dem des Originals gleicht – der übersetzte Code bleibt gleich.
  Getestet mit der coretest-Gruppe `scriptls` (227 Prüfungen). Offen: keine Typinferenz über
  Literale hinaus, Umbenennen nur ohne Syntaxfehler, der Formatierer bricht keine langen Zeilen
  um.

## 8. Rendering

- **P2** · *entschieden* (2026-10-31) · Allgemeiner GPU-Support in der Library für die UI,
  2D-CAD und 3D-Spiele (Entscheidungsvorlage „GPU-Rendering in JFLib“, Fassung vom
  31.10.2026, alle acht Empfehlungen freigegeben).
  - Grafik-APIs: Vulkan unter Windows, Linux und Android, WebGPU im Browser, Metal auf macOS und iOS
    (Stufe Basis seit AP6, [APPLE.md](APPLE.md)); D3D12 höchstens als späterer Rückfall unter Windows (Remote-Desktop,
    VMs, WARP). D3D11, WebGL2 und GLES entfallen.
  - Shader in WGSL mit eigenem Compiler nach SPIR-V (später MSL); der Browser nimmt WGSL direkt.
  - Linux: GUI- und Spielprogramme werden dynamisch gegen glibc gelinkt (sonst nichts),
    `libvulkan.so.1` per `dlopen`, Threads über `pthread_create` (der rohe `clone` in
    `linux_thread.rs` hat keinen TLS, den Treiber voraussetzen), das Bild als dmabuf über den
    eigenen Wayland- und X11-Code (`zwp_linux_dmabuf_v1`, DRI3/Present). Kommandozeilen- und
    Serverprogramme bleiben statisch ohne libc.
  - Zwei Funktionsstufen der GPU-Schicht: Basis (was WebGPU und Vulkan 1.1 können: Compute,
    Speicherpuffer, einzelnes indirektes Zeichnen) und Voll (Vulkan 1.3: Bindless, indirektes
    Zeichnen mit Anzahl aus der GPU, Subgroups; Mesh-Shader und Raytracing, wo vorhanden).
  - Die UI rastert weiter auf der CPU und bleibt pixelgleich; die GPU übernimmt Ausgabe,
    Ebenen, Bilder und Leinwände. Ohne GPU zeichnet die UI wie heute.
  - Reihenfolge: G1 GPU-Schicht und Messszene (Windows), G2 Shader-Compiler, G3 UI über die
    GPU, G4 Linux / Android / Browser, G5 3D-Engine-Kern (nach der Messung aus G1 entschieden, in
    den Stufen G5a bis G5e), G6 2D-Renderer für CAD, G7 Spiel-Bausteine.
- **P2** · *erledigt* (2026-10-31) · G1a: GPU-Schicht `lib/gpu` mit Vulkan unter Windows
  ([GPU.md](GPU.md)). `vulkan-1.dll` wird nur aus System32 geladen (das Programm startet ohne
  Vulkan), die handgeschriebene FFI ist gegen `vulkan_core.h` geprüft (Konstanten, 91
  Strukturgrößen und -offsets). Adapter (diskrete zuerst, `jfgui_GPU_ADAPTER`), Funktionsstufen
  Basis / Voll, Puffer (Device / Upload / Readback), Texturen (2D, Arrays, Cube, 3D, Mips,
  Tiefe, BC), Sampler, Bind-Groups und auf Voll eine Bindless-Tabelle, Compute- und
  Render-Pipelines (Dynamic Rendering, Vertex-Pulling), Befehlslisten mit indirektem Zeichnen
  (auf Voll auch mit Anzahl aus der GPU), Timeline-Semaphoren, GPU-Zeitstempel, Swapchain auf
  einem plat-Fenster (`plat::win_native`; FIFO, MAILBOX, IMMEDIATE, Größe, minimiert),
  Gerät-verloren mit neuem Gerät danach; `jfgui_GPU=0` schaltet ab, `jfgui_GPU_VALIDATE=1`
  nimmt die Khronos-Validierung samt Synchronisationsprüfung dazu (nur zum Testen, Vulkan SDK).
  `gputest`: zehn Skripte, alle auch unter Validierung ohne Meldung; die Validierung fand zwei
  echte Fehler (Swapchain vor dem Ende eines Presents zerstört, Zeitstempel ungelöscht
  gelesen). Gemessen (RTX 2070 SUPER, Treiber 610.88, Ryzen 5 3600, 165-Hz-Bildschirm,
  Dev-Build): Instanz beim ersten Mal 440–880 ms, danach 23–32 ms; Gerät 65–110 ms;
  Swapchain 58–700 ms; Löschen und Zeigen FIFO 6,06 ms je Bild, MAILBOX 3,1 ms, IMMEDIATE
  0,39 ms (Median); 1 Mio. Elemente Compute samt Zurücklesen 1,0–1,5 ms. Es fehlen: Linux,
  Android und Browser (G4), eine zweite Queue, Spezialisierungskonstanten, Pipeline-Cache,
  MSAA, Stencil, Textur-zu-Textur-Kopien, ein Ring für Uploads (jeder Submit mit Uploads nimmt
  mindestens 4 MiB Staging); die Wege für Vulkan 1.1 / 1.2 sind ungetestet.
- **P2** · *erledigt* (2026-10-31) · G1b: SPIR-V-Schreiber `lib/shader` ([SHADER.md](SHADER.md)):
  Modul-Builder für SPIR-V 1.3 bis 1.6 (Typen und Konstanten ohne Doppelte, Fähigkeiten
  automatisch, strukturierter Kontrollfluss, Schnittstellenlisten je Version), Disassembler
  (gleiche Ausgabe wie `spirv-dis` für alle zwölf Module der Messszene), eigene Prüfung mit 15
  Regeln (kein vollständiges spirv-val; die Lücken stehen in SHADER.md), std140- / std430-Layouts,
  die sechs Shader der Messszene (`move`, `cull_reset`, `cull`, `vs_instanced`, `vs_single`,
  `fs_lambert`) samt CPU-Fassungen von `move` und `cull`. `shadertest`: 300 Prüfungen, darunter
  ein SPIR-V-Interpreter (Bewegen und Sichtbarkeit bitgleich zur CPU-Fassung) und, wenn das SDK
  da ist, `spirv-val` (nimmt alle Module an, lehnt 33 von 34 kaputten ab; die Ausnahme ist die
  Gerätegrenze für Push-Konstanten). Es fehlen: Mesh- und Task-Shader, Subgroups,
  Spezialisierungskonstanten, MSL, die WGSL-Seite (G2).
- **P2** · *erledigt* (2026-11-01) · G1c: Messszene in `gputest` mit `lib/gpu` und den
  Shadern aus `lib/shader` (`gputest --bench N`, [GPU.md](GPU.md) „Messszene“): bis 1 000 000
  bewegte Würfel, Bewegen und Sichtbarkeit per Compute-Shader, ein indirekter Zeichenbefehl
  gegen einen je Objekt, drei Bilder in Arbeit; je Bild wandert nur die Kamera (176 Byte) zur
  GPU. `gputest`: zwölf Skripte, alle auch unter Validierung ohne Meldung; `move` bitgleich zu
  `move_all`, `cull` gleich `cull_ref`, ein Bild bekannter Würfel (oben, rechts, Farbe,
  Tiefenfolge, Rückseiten weg), indirekt und einzeln pixelgleich. Dabei behoben: die Kamera
  aus `lib/shader` rechnet jetzt in der Bildschirmausrichtung von `lib/gpu` (NDC y oben, sonst
  stand das Bild kopf), und `lib/gpu` schaltet das Vulkan-Speichermodell nur mit seinem
  Geräte-Scope ein (sonst lehnt die Validierung jedes Atomic im Geräte-Scope ab). Gemessen
  (Release-Build, RTX 2070 SUPER, Median aus drei Läufen, etwa 53 % der Würfel sichtbar):
  indirekt 1 Mio. Würfel 1,71 ms je Bild in 1080p (545 fps) und 2,54 ms in 4K (380 fps),
  100 000 Würfel 0,30 ms in 1080p; Vollbild 1080p ohne Vsync 1,87 ms bei 1 Mio.; die CPU
  braucht je Bild 0,06–0,14 ms. Ein Zeichenbefehl je Objekt: 1 Mio. 90 ms (11 fps), 100 000
  8,5 ms, CPU-gebunden mit etwa 90 ns je Objekt bei 10–15 % GPU-Last. Engpass indirekt:
  Geometriedurchsatz (6,35 Mio. Dreiecke je Bild bei 1 Mio., 3,5 Mrd. Dreiecke/s in 1080p),
  in 4K zusätzlich Rasterung und Pixel; `cull` liest mit etwa 360 GB/s. Für G5 folgt daraus:
  Verdeckung (Hi-Z in zwei Durchgängen), Detailstufen, kompakte Objektdaten für die
  Sichtbarkeit, eine zweite Queue für Compute neben dem Zeichnen, Instanzlisten je Mesh statt
  Befehlen je Objekt. Es fehlen in `lib/gpu`: eine zweite Queue, Abfragen der
  Pipeline-Statistik.
- **P2** · *erledigt* (2026-11-01) · G2a: WGSL-Frontend `lib/wgsl` ([WGSL.md](WGSL.md)): Lexer,
  Parser und Prüfung nach der W3C-Spezifikation (alle Literalformen, Template-Listen nach dem
  Algorithmus der Spezifikation, die volle Grammatik mit Fehlererholung und Tiefengrenzen;
  Deklarationen in beliebiger Reihenfolge, alle Typen, abstrakte Zahlen und Überladungen,
  Konstantenauswertung exakt mit i64 / f64 und einmaligem Runden, Overrides, alle eingebauten
  Funktionen außer Subgroups und buffer_view, Adressräume, Layouts, Attribute, Einstiegspunkte,
  Verhalten von Anweisungen). Fehlermeldungen auf Deutsch mit Zeile und Spalte. Ergebnis ist ein
  voll typisiertes IR für das Backend. Die sechs Shader der Messszene liegen als WGSL in
  `lib/wgsl/bench`. `wgsltest`: 870 Prüfungen je Plattform, darunter 560 000 zufällige
  Mutationen ohne Absturz in getrennten Läufen. Ein Shader mit 27 000 Zeilen braucht 135 ms
  (Release). Gegen Chrome 156 stichprobenweise gleich bis auf fünf Fälle, in denen Chrome
  großzügiger ist als die Spezifikation; dort gilt die Spezifikation. Es fehlen die
  Uniformitätsanalyse (G2d), Subgroups, buffer_view und Prüfungen, die von Override-Werten oder
  dem Bind-Group-Layout abhängen.
- **P2** · *erledigt* (2026-11-01) · G2b: Unterbau für den Compiler. Spezialisierungskonstanten
  in `lib/shader` (auch für die Arbeitsgruppengröße: auf Basis über das `WorkgroupSize`-Built-in,
  auf Voll über `LocalSizeId`), `shader::reflect` (Einstiegspunkte, Konstanten und ihre Werte),
  Pipeline-Konstanten in `lib/gpu` (umgerechnet wie in WebGPU, gegen Einstiegspunkte und
  Grenzen geprüft). Texturen in Shadern erstmals auf der GPU getestet (Laden, Abtasten mit und
  ohne Filter, Speichertexturen, Tiefenvergleich, Arrays, Würfel, Größenabfragen, Bindless):
  exakt bzw. Fehler unter 1e-5. Das Vergleichswerkzeug `tools/wgsl_ref.mjs` holt Tints Urteil
  über Chrome (headless, echte GPU), die Sammlung `tools/wgsl_corpus` hat 494 eigene Shader
  samt Tints Urteil. Es fehlen: `Rgba32Sint` in `lib/gpu`, Konstanten nach Namen.
- **P2** · *erledigt* (2026-11-01) · G2c: Backend IR → SPIR-V in `lib/wgsl` (`wgsl::compile`,
  ein Modul je Einstiegspunkt, Basis und Voll). Alles, was das Frontend annimmt, außer den
  Lücken unten: alle Adressräume und Layouts, alle eingebauten Funktionen samt Texturen und
  Atomics, `discard` (Voll über Demote, Basis wie Tint), die Laufzeitregeln von WGSL (Division
  durch 0, Shifts, sättigende Umwandlung) und Robustheit (Indizes und Texturkoordinaten
  geklemmt). Overrides werden Spezialisierungskonstanten. `Output::constants` rechnet sie samt
  abgeleiteter Ausdrücke auf der CPU aus und nimmt Namen oder `@id`, mit den Fehlern von
  WebGPU. Dazu kommen die Pipeline-Prüfungen von WebGPU (`check_pipeline`, `check_interface`).
  672 Module (322 Quellen, beide Stufen) bestehen `shader::val` und `spirv-val`. Gegen Tint
  stimmen 478 von 494 Dateien der Sammlung; die 16 übrigen sind 11 Fälle der
  Uniformitätsanalyse, 4 Subgroups und `01f`. Auf der GPU gleichen 13 469 Ergebnisse dem
  Konstantenauswerter, gegen Chrome 156 ohne Unterschied. Die Messszene mit WGSL-Shadern ergibt
  dieselben Bilder wie mit SPIR-V und ist gleich schnell (1,62 ms statt 1,63 ms bei 1 Mio.
  Würfeln in 1080p). Die Robustheit kostet in `move` 0,007 ms (2,8 %). Die sechs Shader
  übersetzen in 1,3 ms (Release). Es fehlen: Pipeline-Fehler von Override-Ausdrücken in
  Funktionen, die Prüfung der Puffergröße beim Binden, `layout: 'auto'`, std140-Zerlegung für
  `matCx2` (braucht `uniformBufferStandardLayout`), Dual-Source-Blending in den Pipelines von
  `lib/gpu`, mehrere Ebenen bei `texture_external`.
- **P2** · *erledigt* (2026-11-01) · G2d: Abschluss des Compilers. Uniformitätsanalyse nach
  Kapitel 15.2 (`lib/wgsl/uniformity.rs`): Barrieren immer ein Fehler, Ableitungen über
  `derivative_uniformity` mit Filtern, Meldung am Aufruf mit Hinweisen zurück zur Ursache; 10 ms
  beim Shader mit 27 000 Zeilen (4,4 % von Parsen und Prüfen). Subgroups: `enable subgroups`,
  `subgroup_size_control`, alle Built-ins und 25 Funktionen, `lib/gpu` meldet und schaltet sie
  frei (`Features::subgroups_webgpu`, `create_compute_pipeline_sized`); auf der GPU 31 068
  Ergebnisse je Stufe gleich der CPU-Referenz. Grenzen der Spezifikation, Chromes eigene
  strengere Grenzen und Override-Fehler in Funktionsrümpfen. `Diagnostic::render` zeigt die
  Quellzeile, Vorschläge bei Tippfehlern, einheitliche Meldungen. Die Sammlung wuchs auf 932
  Dateien: 918 stimmen mit Tint überein, keine nimmt JFLib an und Tint lehnt ab; die 14 übrigen
  lehnen wir bewusst ab (`01f`, 13 × Mindestgrenzen, die Chrome überschreitet). Warnungen und
  Hinweise gleichen Tint auf allen 297 Dateien in `unif` und `diag`; die erste Fehlerstelle
  trifft in 435 von 490 Fehlerdateien dieselbe Stelle (vorher 373). 1,5 Mio. Mutationen ohne
  Absturz. Es fehlen: `buffer_view`, `layout: 'auto'`, die Anzahl der Bindungen je Stufe,
  volle Subgroups bei `@subgroup_size` (`REQUIRE_FULL_SUBGROUPS`), Tests auf anderen GPUs und
  unter Linux.
- **P2** · *erledigt* (2026-11-01) · G3a: UI-Fenster unter Windows zeigen ihr Bild über eine
  Swapchain, standardmäßig an (`jfgui_GPU=0` schaltet ab)
  ([`lib/ui/gpu_out.rs`](../lib/ui/gpu_out.rs), [GPU.md](GPU.md#ausgabe-der-ui)). Die UI rechnet
  weiter auf der CPU; die ersten Bilder kommen über den CPU-Weg, Geräteaufbau auf einem
  Hintergrundthread, Rückfall bei Größenänderung, Fehler, Remote Desktop oder fehlendem Vulkan.
  Die Swapchain liegt auf einem Kindfenster, weil GDI auf einem Fenster unsichtbar bleibt, sobald
  dort eine Swapchain präsentiert hat. 70 zurückgelesene Bilder auf den Galerie-Seiten stimmen Byte
  für Byte. Start, Größenänderung und Latenz sind wie beim CPU-Weg. Der Standard kostet: im Leerlauf
  1,6–5 ms CPU je Sekunde durch Treiberthreads, 47 MiB Arbeitsspeicher und 42 MiB GPU mehr, das
  Beenden dauert 100 ms länger; sichtbar wird der Gewinn erst mit G3b und G3c. Jede Windows-App wird
  187 KB größer, auch mit abgeschaltetem Weg. Es fehlen Messungen auf anderen GPUs und Laptops, mit
  60 Hz, ein echter Treiber-Reset, Sperrbildschirm und Remote Desktop im laufenden Betrieb, der Stift
  auf echter Hardware.
- **P2** · *erledigt* (2026-11-01) · G3b: Ebenen (Dialog, Popup, Tooltip) und große Bilder als
  eigene GPU-Texturen ([GPU.md](GPU.md#ebenen-und-bilder)), `jfgui_GPU_LAYERS=0` schaltet ab. Die
  GPU blendet nichts: Überblenden wich in rund einem Achtel der durchscheinenden Pixel um 1–2
  Stufen ab, und Subpixel-Text braucht einen undurchsichtigen Grund. Die CPU rechnet deshalb jede
  Ebene über das, was wirklich darunter liegt, und die GPU legt fertige Zellen von 32 × 32 Pixeln
  übereinander. Ein Popup schließt ohne Upload (vorher 737 KB) in 0,3 statt 1,1 ms. Öffnen und
  Verschieben laden so viel hoch wie zuvor und sparen 20–30 % CPU. Ein großes Bild wird erst zur
  Textur, wenn seine Neuzeichnungen das Hochladen aufgewogen haben (Budget 256 MiB), dann sinkt
  eine Seitenänderung darüber von 13,5 auf 5,8 ms. Stehende Bilder gewinnen nichts, und `image_view`
  und Leinwände nutzen den Weg erst mit G3c. `Ui::fb()` kann dabei Pixel solcher Bilder auslassen,
  `Ui::gpu_settle()` holt sie nach. Nicht getestet: ein echter Treiber-Reset, andere GPUs, ein
  Bildcache über zwei Fenster, ein echtes Bild in RTL.
- **P2** · *erledigt* (2026-11-02) · G3c: Leinwand-API `ui.canvas_gpu` mit Kacheln von 256 Pixeln
  ([`lib/ui/canvas.rs`](../lib/ui/canvas.rs), [GPU.md](GPU.md#leinwände)), genutzt von `image_view`,
  `diagram` (damit JFNetworker), Kritzel und PaintCraft. Verschieben zeichnet in 0,6–2 ms statt 6–30
  ms, unter 1 ms aber nur dort, wo nichts über der Leinwand gezeichnet wird; das Zoomen im Diagramm
  dauert 0,6 statt 13 ms. Im Ruhezustand ist das Bild Byte für Byte das des CPU-Wegs: 180 ms nach der
  letzten Bewegung zeichnet die CPU einmal neu, was 3–31 ms kostet. Während des Zoomens sind Diagramm
  und Bildansicht bis dahin etwas weicher, Kritzel und PaintCraft zoomen auf der CPU (6 ms) und
  weichen nie ab. `jfgui_GPU_CANVAS_CPU`, `_PAN` und `_ZOOM` schalten je Leinwand um. Auf der CPU
  bleiben PaintCraft mit Pixelraster, Auswahl oder Werkzeug-Overlay, RTL-Fenster sowie Charts,
  Zeitleisten und Terminal, die andere `Cmd::Custom` nutzen. Die GPU belegt je nach Leinwand 50–146
  MiB statt 16–23 MiB, bis die Kacheln 30 s nach der letzten Bewegung gehen. Nicht getestet: ein
  echter Treiber-Reset, Remote Desktop, andere GPUs, ein großes JFNetworker-Modell, Linux und Web nur
  gebaut, Android nicht.
- **P2** · *erledigt* (2026-11-02) · G4a: glibc-Build für GPU-Programme und `lib/gpu` mit Vulkan unter
  Linux, noch ohne Fenster ([GPU.md](GPU.md#linux)). Eine Datei `apps/NAME/GLIBC` wählt den Build je
  App, bisher nur `gputest`; statische Programme bleiben Byte für Byte gleich. Gelinkt wird ohne
  Installation gegen selbst erzeugte Stubs, alle Importe auf `GLIBC_2.2.5`. `gputest` besteht in WSL
  (llvmpipe) und auf einer Intel HD 610 (Mesa, Vulkan 1.4), der ersten GPU neben der RTX 2070: 1 Mio.
  Würfel in 70 ms, 100 000 in 9,2 ms je Bild. Der Lauf fand einen echten Fehler (ein Device-Puffer
  auf einem CPU-Adapter ließ sich beschreiben); `rgba8unorm` darf jetzt eine Stelle von k / 255
  abweichen. Das llvmpipe auf demselben Rechner (Mesa 26, ohne AVX) stürzt ab oder rechnet falsch;
  die UI wählt CPU-Adapter ohnehin nicht. Nicht getestet: glibc vor 2.34, NVIDIA und AMD unter Linux,
  die Validierungsschicht unter Linux.
- **P2** · *erledigt* (2026-11-02) · G4b: Ausgabe unter Linux als dmabuf über den eigenen Wayland- und
  X11-Code ([GPU.md](GPU.md#ausgabe-unter-linux)), ohne libwayland und libxcb: dieselbe
  Ausgabe wie unter Windows, mit Ebenen, Bildern und Leinwänden, standardmäßig an (`jfgui_GPU=0`
  schaltet ab). Ein Bild geht erst an den Compositor, wenn die GPU damit fertig ist, das kostet rund
  1 ms, hängt aber von keiner impliziten Synchronisation ab. Programme mit UI bauen gegen glibc,
  Kommandozeilen- und Serverprogramme bleiben statisch, `--static` baut die Variante ohne GPU für
  Systeme wie Alpine. Pakete: deb und rpm mit `libc6` / `glibc`, Vulkan empfohlen, Flatpak mit
  `--device=dri`. Geprüft auf der HD 610 und der NVIDIA T500 mit proprietärem Treiber unter KWin, auf der Iris Xe
  unter KWin und Mutter, jeweils Wayland und X11. Der Weg läuft nur auf der GPU des Compositors, PRIME ist nicht gebaut; eine
  erzwungene andere GPU fällt auf den CPU-Pfad zurück. Auf der HD 610 kostet er 1,7–2,6 ms GPU je Bild
  bei 1280 × 800 und rund 40 MiB RSS plus 25–50 MiB im Treiber, im Leerlauf nichts. Nicht getestet: AMD,
  die ganze GNOME-Oberfläche und andere Compositors, X11 ohne Xwayland, ein echter Treiber-Reset, die Validierungsschicht
  unter Linux, glibc vor 2.34, ein installiertes Paket auf einem System mit GPU.
- **P2** · *erledigt* (2026-11-02) · G4c: Ausgabe unter Android ([GPU.md](GPU.md#ausgabe-unter-android)): dieselbe
  Ausgabe wie unter Windows und Linux, mit Ebenen, Bildern und Leinwänden. `libvulkan.so` wird zur Laufzeit
  geladen, die Swapchain liegt auf einem `SurfaceView` über der View mit ihrem Bitmap, die weiter Eingaben,
  Tastatur und Barrierefreiheit nimmt. Standardmäßig an (`GPU_DEFAULT` in `GalleryActivity`), ohne Vulkan 1.1
  bleibt alles beim Bitmap. Durch die GPU fällt die Auflösungsgrenze (`GPU_FULL_RESOLUTION`, 1080 × 2104 statt
  768 × 1496 auf dem A56), der CPU-Pfad behält sie, weil er sie braucht. Ein Treiber, der das Programm beendet,
  bekommt zwei Versuche (`files/gpu-state`). Geprüft auf dem Samsung A56 (Xclipse 540) und im Emulator.
  Volle Auflösung kostet rund 100 MiB PSS mehr und hält dort beim Rollen 120 Hz, kleine Änderungen kommen
  rund 8 ms früher an. Quer komponiert der Compositor auf der GPU (in einem Lauf 98 statt 118 von 120 Bildern beim
  Rollen), `preTransform` ist nicht gebaut. Nicht getestet: Adreno, Mali, Vulkan 1.1, Android 8 und 9, schwache
  Telefone, ein echter Treiber-Reset, ein echter Treiberabsturz, TalkBack auf dem GPU-Pfad, ein Lauf ohne die
  Spiegelung von Android Studio, die Akkulaufzeit.
- **P2** · *erledigt* (2026-11-03) · G4d: Ausgabe im Browser ([GPU.md](GPU.md#ausgabe-im-browser)): `lib/gpu` läuft über
  WebGPU hinter derselben API, Shader gehen direkt als WGSL (`ShaderModule::from_wgsl`), kein SPIR-V und kein Vulkan in den
  Bündeln. Die UI zeigt ihr Bild wie auf den anderen Zielen mit Ebenen, Bildern und Leinwänden auf einer Leinwand über
  `#screen`; das Programm wartet nicht auf WebGPU, ohne brauchbares WebGPU bleibt alles beim alten Weg. Auf dem Desktop standardmäßig
  an (`DEFAULT_ON_BROWSER`), Telefone und Tablets bleiben beim alten Weg, bis eins getestet ist; `?gpu=0|1` in der Adresse. Bis auf rund 95 MiB mehr Speicher und Ausreißer beim Rollen gewinnt der
  Weg: rund 7–10 ms früher auf dem Schirm, ein Achtel der Daten beim Ziehen einer Leinwand. Nebenbei: Die Leinwand liegt
  jetzt bei jeder Skalierung auf ganzen Gerätepixeln, auch der alte Weg war bei 110, 125 und 175 % weich. Geprüft in
  Chrome 156 (alle Bündel) und Firefox 159 (echtes Fenster, ohne Ebenen, Bilder, Leinwände). Ein Wächter auf der Seite schaut nach jedem Wechsel, ob bei der Leinwand
  etwas angekommen ist; sonst geht der Lauf über den alten Weg. Was der Compositor daraus macht, sieht er nicht. Nicht getestet: Safari, Chrome auf
  Android und Linux, Telefone, AMD, Intel, ein echter Treiber-Reset, ein Tab im Hintergrund. Nicht gebaut: Zeitstempel,
  Bindless.
- **P2** · *erledigt* (2026-11-04) · G5a: der Kern der 3D-Engine ([RENDER3D.md](RENDER3D.md)): `lib/render3d` mit Szene, Meshes in
  gemeinsamen Puffern, Material-Tabelle (sichtbar: die Grundfarbe), Instanzen, Kamera, Sonne, Sichtbarkeit im Rechen-Shader und
  einer Instanzliste je Mesh; auf Voll ein Multi-Draw, auf Basis und im Browser ein indirekter Befehl je Liste, aus denselben
  WGSL-Quellen. Reverse-Z, Positionen `f64` auf der CPU und `f32` relativ zu einem Ursprung auf der GPU, nur Geändertes geht hoch.
  Gemessen wie `gputest --bench` (1 Mio. Würfel, 1080p, RTX 2070 SUPER): GPU 1,31 ms je Bild gegen 1,63 ms der nackten Szene, die
  Würfel stehen dabei still; Sichtbarkeit 0,063 statt 0,133 ms, Zeichnen gleich. Gefunden: 32-Bit-Indizes kosten dort ein Drittel bis die Hälfte,
  feste Vertex-Attribute rund drei Viertel mehr als 16 Bit und Speicherpuffer. Bilder gegen einen Strahlenwerfer auf der CPU; Voll, Basis
  und Chrome 156 (alle Bündel) zeigen dieselben Bilder, 0 von 57 600 Pixeln anders. Nicht getestet: andere GPUs, Linux, Android,
  Firefox. Nicht gebaut: Meshes entfernen, negative Skalierung, orthografische Kamera, Durchsichtigkeit. In der Durchsicht gefunden und
  behoben: eine fehlende Barriere zwischen Sichtbarkeit und Vertex-Shader, die weder die Bilder noch die Validierung zeigten; die
  Synchronisationsprüfung sieht seitdem auch, was Shader lesen und schreiben ([GPU.md](GPU.md#validierung)).
- **P2** · *erledigt* (2026-11-09) · G5b: Texturen, glTF-Import und gespiegelte Instanzen ([RENDER3D.md](RENDER3D.md#texturen),
  [GLTF.md](GLTF.md)). Texturen in einem Array je Größenklasse (128 bis 2048) und Farbraum, im Fragment-Shader über das Material
  gewählt, auf Voll, Basis und im Browser aus demselben WGSL (kein `binding_array` in `lib/wgsl` und WebGPU); Mip-Stufen als
  Kastenfilter auf der CPU, sRGB in linearem Licht; Wrap- und Filtermodi von glTF genau im Shader, ein Sampler; MASK. Das Material
  trägt die fünf Texturen von glTF für G5c. Neue Bibliothek `lib/gltf` (`jflib-gltf`): `.gltf` und `.glb`, ohne GPU, Dateien als
  nicht vertrauenswürdig geprüft und begrenzt; `render3d::gltf::upload`. Gespiegelte Instanzen in eigenen Listen mit einer zweiten
  Pipeline. Gemessen (1 Mio. Würfel, 1080p, RTX 2070 SUPER): Zeichnen 1,240 ms (G5a), 1,266 ms ohne und 1,339 ms mit 256 Texturen.
  Texturen gegen einen Strahlenwerfer mit eigener Filterung (genau, trilinear auf 6), Stufen Byte für Byte gegen einen eigenen
  Kastenfilter; Voll, Basis und Chrome 156 zeigen dieselben Bilder, 0 Pixel anders; abgeschnittene und verfälschte glTF-Dateien sind
  Fehler, keine Panik. Nicht gebaut: Bindless auf Voll, Mip-Stufen auf der GPU, BLEND, beidseitige Materialien, Scherung.
- **P2** · *erledigt* (2026-11-09) · G5c: PBR, Licht, Schatten ([RENDER3D.md](RENDER3D.md#pbr-g5c)): die BRDF von glTF 2.0 Anhang B mit allen fünf Texturen (Normalenkarten mit dem Tangentenrahmen des Dreiecks aus Ableitungen, Abweichung von MikkTSpace dokumentiert), Belichtung und Khronos PBR Neutral im Fragment-Shader, die zweite Summe der Split-Sum aus einer eingebetteten Tabelle; kaskadierte Schatten der Sonne (bis vier Kaskaden als eigene Sichten mit Sichtbarkeit auf der GPU, stabil auf das Texelraster gerastet, PCF, Bias auf der Seite des Empfängers, MASK mit Löchern); Punkt- und Spotlichter nach `KHR_lights_punctual`, auch aus glTF (`lib/gltf` liest die Erweiterung); Umgebungslicht aus 9 Harmonischen und einer vorgefilterten Würfel-Textur (prozeduraler Himmel oder Seiten des Aufrufers). Alles gegen den Strahlenwerfer in `f64` und exakte Schattenstrahlen getestet, Voll = Basis, im Browser 0 Pixel anders außer einem Pixel um 1 im Lichter-Bild. Gemessen (1 Mio. Würfel, 1080p, RTX 2070 SUPER): Zeichnen 1,578 ms mit PBR (G5b 1,278), 1,653 mit Umgebung, Schatten mit vier Kaskaden 3,4 ms mehr, je Punktlicht 0,11 ms (Cluster-Shading offen).
- **P2** · *erledigt* (2026-11-09) · G5d: Verdeckung, Detailstufen, zweite Warteschlange ([RENDER3D.md](RENDER3D.md#verdeckung-g5d), [GPU.md](GPU.md#rechen-warteschlange-g5d)). Verdeckung der Kamera in zwei Phasen gegen eine Hi-Z-Pyramide (R32Float, Minimum bei Reverse-Z, in einem Rechen-Shader je Stufe): Phase 1 zeichnet, was Phase 2 des Bildes davor sah, Phase 2 prüft alles im Kegel gegen die Pyramide dieses Bildes, also fehlt auch nach Sprüngen, neuer Größe, neuem Ursprung und neuen Instanzen nichts; Voll, Basis und Browser aus demselben WGSL, normale und gespiegelte Listen. Detailstufen je Mesh vom Aufrufer (`Renderer::set_lods`, auch „nichts“ als Stufe), je Instanz in der Sichtbarkeit gewählt, Schatten nehmen die Wahl der Kamera. Eine Rechen-Warteschlange in `lib/gpu` (eigene Familie, eigene Zeitleiste, `submit_after`, concurrent sharing; `None` im Browser und ohne eigene Familie). Gemessen (1 Mio. Würfel, 1080p, RTX 2070 SUPER): GPU je Bild 1,637 → 0,551 ms mit Verdeckung, Kugeln mit 256 Dreiecken 16,96 → 2,73 → 0,87 ms mit Detailstufen; die Rechen-Warteschlange versteckt neben dem Zeichnen keine oder nur einen Teil der Arbeit, render3d benutzt sie nicht. Alles gegen ohne Verdeckung und den Strahlenwerfer 0 Pixel anders, Voll = Basis, im Browser innerhalb der Toleranz. Nicht gebaut: Verdeckung der Kaskaden, eine eigene Grenze für kleine Werfer (gemessen, trägt nicht), `draw_indexed_indirect_count`, Mesh-Vereinfachung.
- **P2** · *erledigt* (2026-11-09) · Listen je Alpha-Modus in `lib/render3d` ([RENDER3D.md](RENDER3D.md#listen-je-alpha-modus)): eine Liste je Mesh, Seite und Alpha-Klasse (`AlphaClass::Opaque`, auch glTFs BLEND, und `Mask`). Deckende Listen zeichnet ein Fragment-Shader ohne `discard`, der frühe Tiefentest bleibt; MASK-Listen zeichnet `fs_mask`. Im Schatten werfen deckende Objekte nur Tiefe, MASK-Objekte nehmen `fs_shadow`, solange `Renderer::set_shadow_mask` an ist. `Scene::prepare` legt die Listen fest, die Zeichenbefehle liegen nach Indexbreite, Klasse und Seite (`ListInfo::record`), auf Voll ein Multi-Draw je Seite, Klasse und Durchgang. Gemessen (1 Mio. Würfel, 1080p, RTX 2070 SUPER): Hauptdurchgang 9 bis 23 % schneller, die Kosten von `fs_shadow` für deckende Werfer sind weg; ohne Verdeckung kostet die Sichtbarkeit gemischter Szenen 0,08 ms mehr. Bilder unverändert: Galerie vorher gegen nachher, Voll gegen Basis, Browser. Nicht gebaut: eine dritte Klasse für Durchsichtiges.
- **P2** · *erledigt* (2026-11-09) · G5e1: 3D-Ansicht in der UI ([GPU.md](GPU.md#3d-ansicht-g5e1), [RENDER3D.md](RENDER3D.md#in-der-oberfläche-g5e1)). `ui.gpu_view` zeigt GPU-Inhalt (`GpuContent`: `attach`/`detach` je Gerät, `draw` in ein Ziel von der Größe der Ansicht) zwischen Widgets, unter Popups und Tooltips, auf dem Gerät der UI; `AF_GPU_3D` legt es auf Stufe Voll auf dem schnellsten Adapter an, ohne das Flag bleibt es Basis auf dem sparsamen. Der Framebuffer bleibt die Wahrheit: Zeigt das Fenster über die Swapchain, zeichnet der Render-Durchgang der Ausgabe die Textur, und der Framebuffer bekommt das Bild zurückgelesen, sobald jemand ihn liest, und einmal in Ruhe; sonst wird jedes Bild zurückgelesen; ohne GPU malt der Inhalt. Verlorenes Gerät, Größe, DPI, Minimieren, zweites Fenster; render3d in der App angebunden (`lib/ui` hängt nicht davon ab). Unter Windows geprüft: 8 Tests in echten Fenstern, gegen render3d offscreen 0 Pixel anders, gegen den Strahlenwerfer 0 falsch, jedes dargestellte Bild gleich dem Framebuffer, Validierung 0 Fehler. Gemessen (1200 × 700, 3000 Instanzen, RTX 2070 SUPER): zusammengesetzt 126 µs CPU für das Bild gegen 104 µs offscreen, jedes Bild zurückzulesen kostet rund 2,6 ms mehr. Nicht gebaut: sRGB-Ziele, Ansichten in höheren Ebenen auf der GPU, ein eigener Takt der Ansicht.
- **P2** · *erledigt* (2026-11-10) · G5e2: die 3D-Ansicht auf den anderen Zielen, sRGB ([GPU.md](GPU.md#3d-ansicht-g5e1), [RENDER3D.md](RENDER3D.md#srgb-g5e2)). render3d kodiert für 8-Bit-Ziele ohne sRGB (`Bgra8Unorm` der Ansichten und Swapchains) im Fragment-Shader nach der Definition, die Löschfarbe ebenso (`RendererDesc::encode_srgb`, Vorgabe an, `RendererDesc` jetzt `#[non_exhaustive]`); gegen ein Float-Ziel auf der CPU kodiert höchstens 1 Stufe Abstand, sRGB-, Float- und lineare Bilder vorher gegen nachher 0 Pixel anders. Geprüft: Linux auf Fedora (Intel HD 610) und ThinkPad (Iris Xe, Quadro T500), Wayland und X11, alle 8 Tests; Chrome kopflos und im echten Fenster alles bestanden, Firefox 159 4 von 5; Android-Emulator 5 von 5. Gefunden und behoben: im Browser kamen Ansichten nie in den Framebuffer. Mit zwei GPUs unter Wayland nimmt `AF_GPU_3D` die GPU des Compositors (nur sie kann darstellen), PRIME ist nicht gebaut. Gemessen (1200 × 700, 3000 Instanzen, Bildabstand zusammengesetzt auf Voll): HD 610 5,38 ms, Iris Xe 1,12 ms, T500 1,17 ms; im Browser 32 ms (Chrome) und 36 bis 42 ms (Firefox). Ohne Takt stellt der Compositor unter Linux auf Intel kein Bild dar. Die Galerie für das Telefon hat die Seite „3D-Ansicht“ mit Selbsttest.
- **P2** · *erledigt* (2026-11-10) · G5e3: die Entscheidungen des Nutzers vom 10.11.2026 nach G5e2. Schatten auf Stufe Basis 2 Kaskaden × 1024 bis 100 (`Shadows::BASIS`, `Shadows::for_level`; [RENDER3D.md](RENDER3D.md#g5e2-schatten-auf-basis-schwache-gpus), dort auch, wie es aussieht). Das Bild einer Ansicht ist an den Bildschirm gebunden: Ein neues Bild des Inhalts erst, wenn das letzte des Fensters dargestellt ist, höchstens 100 ms später (`GpuViewInfo::held`, `uigputest --test viewgate`; [GPU.md](GPU.md#3d-ansicht-g5e1), „G5e3“). Ohne Takt stellt das Fenster unter Linux auf Intel jetzt 294–300 von 300 Bildern dar statt keins, im Takt bleibt es gleich. Dazu der Lauf auf dem Telefon (Galaxy A56): der Selbsttest der Ansicht fünf von fünf, vor und nach der Bindung, 300 von 300 Bildern bei 120 Hz.
- **P2** · *fehlt* · Nach G5e3: Windows mit zwei GPUs, die Validierung unter Linux (die Schicht ist auf Fedora und ThinkPad nicht installiert), Firefox in Ruhe nach dem Drehen (das Bild davor blieb im Framebuffer; die Korrektur ist gebaut, aber nicht bestätigt), ein Telefon mit Adreno oder Mali, die T500 unter Linux mit der Bindung, „angekommen“ unter Windows als Bildwiederholung statt Übergabe (`VK_KHR_present_wait` fehlt in `lib/gpu`).
- **P3** · *erledigt* (2026-11-18, G7f Teil 1, auf anderem Weg: das Vorsammeln in Arbeitsgruppen-Speicher war in drei Varianten langsamer; jetzt addieren die Instanzen eines Warps in vier Runden je Liste, ohne Verdeckung 0,067 statt 0,145 ms und 0,067 statt 0,317 ms bei zwei Listen im Wechsel, [RENDER3D.md](RENDER3D.md)) · Mit der ersten richtigen 3D-Test-App (Entscheidung des Nutzers vom 09.11.2026): die Zähler der Listen in `cull.wgsl` je Arbeitsgruppe vorsammeln, statt dass jede sichtbare Instanz einzeln auf den Zähler ihrer Liste addiert. Liegen deckende und MASK-Objekte in denselben Arbeitsgruppen, steigt die Sichtbarkeit ohne Verdeckung sonst von 0,064 auf 0,145 ms (1 Mio. Würfel); mit Verdeckung, der Vorgabe, kostet es nichts. Mehrere deckende Listen im Wechsel kosten heute ebenso. Vorher und nachher in der App und in der Messszene messen ([Messung](RENDER3D.md#messung-der-listen-je-alpha-modus)).
- **P2** · *entschieden* (2026-11-10) · G6: 2D-Renderer für CAD (Linien mit Breite und Muster, Kurven, Füllungen, Schraffuren, Text, Auswahl und Fang, große Koordinaten). Entscheidungen des Nutzers vom 10.11.2026, alle wie vorgeschlagen: eine eigene Bibliothek `lib/render2d` (`jflib-render2d`) als Inhalt einer `gpu_view` mit einer Test-App, echte Apps später; eine Szene mit IDs, Ebenen und Stilen, dazu eine Überlagerung je Bild; Strecken und Bögen analytisch im Shader (Deckung aus dem Abstand, kein MSAA), Kurven je Zoomstufe auf der CPU zerlegt, Breiten und Strichmuster in Pixeln oder Einheiten; Füllungen auf der CPU in Dreiecke zerlegt (f64, mit Löchern) mit geglättetem Umriss, Schraffuren im Fragment-Shader, weit draußen als Flächenton; Text aus einem MSDF-Atlas aus den Umrissen von `lib/text`; Koordinaten in f64, auf der GPU als Paar aus zwei f32 relativ zur Kamera; ohne GPU zeichnet ein CPU-Weg mit `lib/gfx` dieselbe Szene (auch die Referenz der Tests); Auswahl und Fang auf der CPU über einen R-Baum; ein DXF-Leser als eigene Bibliothek. Stufen: G6a Kern (G6a1 Szene, Strecken und Polylinien, große Koordinaten, Sichtbarkeit, Test-App unter Windows; G6a2 Bögen und Kreise, Strichmuster, Browser, Messszene), G6b Flächen (Kurven, Füllungen, Schraffuren, Transparenz, Blöcke), G6c Text, G6d Auswahl und Fang, G6e CPU-Weg, DXF, andere Ziele. Messziel: 1 Mio. Strecken und 100 000 Zeichen Text im Bildtakt auf RTX 2070 SUPER und Iris Xe, mindestens 30 Bilder/s auf der HD 610 und im Browser; bis ±10⁷ Einheiten ruhig bis 10⁻⁶ Einheiten je Pixel.
- **P2** · *erledigt* (2026-11-10) · G6a1: der Kern von [`lib/render2d`](RENDER2D.md): eine Szene aus Entitäten, Ebenen und Stilen, Strecken und Polylinien mit Breite, Enden und Ecken (Deckung exakt im Fragment-Shader, kein MSAA; durchscheinend ohne doppeltes Mischen an Ecken), f64-Koordinaten als Paare aus zwei f32 relativ zur Kamera, Sichtbarkeit in Compute-Shadern in Zeichenreihenfolge, Stufen Basis und Voll, die Test-App `render2dtest` gegen `lib/gfx`. Bisher nur unter Windows auf der RTX 2070 SUPER gelaufen; Linux, Android und Web sind gebaut. 1 Mio. Haarlinien im schlimmsten Fall (dichter Zufallsweg): 61,6 ms je Bild, das Messziel ist also noch nicht gezeigt.
- **P2** · *erledigt* (2026-11-11) · G6a2a: `render2d` läuft im Browser (Chromium auf D3D12: große Koordinaten, Besitzregel und Sichtbarkeit wie unter Vulkan) und auf HD 610, Iris Xe und T500 (441 Prüfungen). Messszene Stadtplan mit 1 Mio. Segmenten ([RENDER2D.md](RENDER2D.md#messung)): RTX 2070 SUPER 11,8 ms in der Übersicht, Messziel erreicht, im Browser auf der RTX ebenso; Iris Xe 60,7 ms und HD 610 348 ms in der Übersicht, dort verfehlt. Text ist noch nicht dabei. Kurze dünne Striche rechnen nahe ihrer Enden eine Näherung statt der genauen Fläche.
- **P2** · *erledigt* (2026-11-11) · G6a2b: Bögen und Kreise (Stücke von höchstens π/8, der Abstand vom Kreis bei jedem Radius genau in `f32`) und Strichmuster in Pixeln oder Einheiten (über die Ecken einer Polylinie weiter, ab einer Periode unter 2 Pixeln eine Fläche) in [`lib/render2d`](RENDER2D.md); Ebenen mit Bögen oder Strichmustern zeichnen über eine zweite Pipeline. Genau bis 0,0073 px bei Radius 10⁷ und 10⁻⁶ Einheiten je Pixel, Strich-Enden bis 0,045 px. Messszene mit Bögen und Strichmustern auf der RTX 12,9 ms in der Übersicht. In der Durchsicht ein Fehler der Sichtbarkeit behoben (eckige Enden breiter Bögen). Damit ist G6a fertig. Nicht geprüft: die Intel-GPUs (nicht erreichbar), eine verlässliche Messung im Browser.
- **P2** · *erledigt* (2026-11-12) · G6b1: Kurven (Bézier, Ellipsen, Splines bis Grad 3 auch rational, je Zoomstufe auf der CPU in Strecken zerlegt, bei tiefem Zoom nur ein Fenster um die Ansicht), Füllungen mit Löchern (Earcut in `f64`, Rand exakt geglättet, durchscheinend einmal gemischt) und Schraffuren (bis vier Linienscharen im Fragment-Shader, weit draußen ein Flächenton) in [`lib/render2d`](RENDER2D.md). Kurven bis 0,0048 px bei 10⁻⁶ Einheiten je Pixel. Stadtplan mit Flächen auf der RTX 16,0 ms in der Übersicht. Nicht geprüft: die Intel-GPUs (nicht erreichbar), Android.
- **P2** · *erledigt* (2026-11-13) · G6b2: Blöcke (Records einmal auf der GPU, jedes Insert eine Instanz; verschoben, gedreht, auch ungleich skaliert, gespiegelt, Felder wie MINSERT, Blöcke in Blöcken bis 16 Ebenen, Stile „von Block“ je Eigenschaft) und Transparenz je Ebene, Entität und Block (0 bis 90 %, je Objekt gemischt wie in AutoCAD) in [`lib/render2d`](RENDER2D.md). Inserts bis 0,021 px genau bei 10⁻⁶ Einheiten je Pixel; ein Block mit 1001 Records 10 000-mal: 0,7 statt 641 MB. Ein Absturz unter der Validierungsschicht, den der Agent sah, ließ sich nach dem Merge nicht nachstellen; `gputest` zeigt ihn auch ohne G6b2. Damit ist G6b fertig. Nicht geprüft: Android, Metal, Firefox.
- **P2** · *erledigt* (2026-11-14) · G6c: Text in [`lib/render2d`](RENDER2D.md#text). Schriften aus ihren Bytes, Textstile wie DXFs STYLE, einzeilig mit allen Ausrichtungen von TEXT und mehrzeilig mit den Grundlagen von MTEXT, gesetzt über HarfRust (Kerning, Bidi, Arabisch, Ersatzschriften); gezeichnet aus einem eigenen Atlas mehrkanaliger Abstandsfelder (zwei Größenklassen auf Abruf, auf allen Zielen Byte für Byte gleich), unter 7 px je em als ein Balken je Wort, ab 160 px je em als Fläche seiner Umrisse; auch in Blöcken. Die Messszene hat 102 301 Zeichen; der Text kostet in der Übersicht auf der RTX 0,3 bis 1,0 ms, auf der Iris Xe 0,3 bis 0,7 ms. Lage bis 0,028 px bei 10⁻⁶ Einheiten je Pixel, die alten Bilder Byte für Byte gleich. Iris Xe 744 von 746 Prüfungen (offen nur `phase`), T500 und Browser bestanden. Nicht geprüft: die HD 610 (nicht erreichbar), Android, Metal, Firefox, Devanagari.
- **P2** · *fehlt* · Nach G6c: Offen zur Entscheidung eine Detailstufe für schwache GPUs in der Übersicht (Entscheidung 32); das Messziel ist in der Übersicht auf der RTX (20 ms) und der Iris Xe (115 ms) verfehlt, schon ohne Text, im Browser erreicht. Auf Intel unter Linux (Mesa 26.0.8) sind zwei Fehler des Intel-Compilers umgangen (2026-11-13: die Strichmuster, zufällige Pixel in Strichen, die `fs_fill` zeichnet; der zweite war nach G6e3 vermutlich der geteilte Scratch-Speicher des Treibers); offen dort: die Periode von einer Million Pixeln (0,1055 px statt höchstens 0,0625). Nicht geprüft: Chromium auf Vulkan mit NVIDIA, der Browser auf Intel, Firefox, Safari, die HD 610 seit G6b2.
- **P2** · *erledigt* (2026-11-15) · G6d: Auswahl und Fang in [`lib/render2d`](RENDER2D.md) (Entscheidungen 24 und 30). Ein eigener R-Baum in `f64` (ein Baum je Block, ein Eintrag je Insert, Änderungen bis zur nächsten Abfrage gesammelt); Auswahl per Klick genau gegen die gezeichnete Form, oberstes zuerst, Fenster und Kreuzen als Rechteck oder Polygon; Fang auf Endpunkt, Mitte, Zentrum, Quadrant, Schnittpunkt, Lot, Tangente, nächsten Punkt und Einfügepunkt, auch in Blöcken; Hervorheben über zwei Bits je Record und Instanz ohne neuen Upload der Geometrie; eine Überlagerung je Bild für Gummiband, Auswahlrechteck, Griffe und Fangmarken. Messszene (Übersicht, Median): Klick 0,12 ms, Fang 0,6 ms (99. Perzentil bis 7 ms unter fremder Last), 100 000 ausgewählte Objekte +3,5 bis +4,7 % GPU-Zeit. Gegen eine Rechnung über jedes Objekt 0 anders, auch bei 10⁷ und 10⁻⁶ Einheiten je Pixel. Nicht geprüft: die HD 610 (nicht erreichbar), Messungen auf Intel und T500.
- **P2** · *erledigt* (2026-11-16) · G6e1: der CPU-Weg von [`lib/render2d`](RENDER2D.md) (Entscheidung 29). `Scene::draw_cpu` zeichnet dieselbe Szene über `lib/gfx`: dieselbe Kamera, Reihenfolge und dasselbe Aussehen, Text aus den Umrissen, Hervorhebung und Überlagerung; aussortiert über den R-Baum, vor `lib/gfx` in `f64` zugeschnitten (bei 10⁷ und bei 10⁻⁶ Einheiten je Pixel mindestens so genau wie die GPU). Eine Szene kann ohne Gerät bestehen (`Scene::new_cpu`, `attach`, `detach`); eine Ansicht ohne Gerät malt sie (`GpuContent::paints`), auch nach einem verlorenen Gerät. Gegen die GPU auf 91 Bildern 0,33 % der Pixel über 2 Codes, vor allem Text (Abstandsfelder gegen Umrisse) und kleine runde Kappen; gegen die unabhängige Referenz ist der CPU-Weg in jeder Kategorie mindestens so nah wie die GPU. Dieselben Bytes unter Windows, Linux und in allen drei Browser-Bündeln. Messszene (Ryzen 5 3600, 1080p, 16 Streifen): Übersicht 0,22 bis 0,44 s, Arbeitsansicht 15 bis 24 ms, 13- bis 21-mal langsamer als die GPU. Der CPU-Weg ist Referenz der Bildtests, die unabhängigen Referenzen bleiben daneben. Nicht geprüft: Android auf einem Gerät, Firefox, macOS, ein echtes Linux-Fenster.
- **P2** · *erledigt* (2026-11-17) · G6e2: ein DXF-Leser als eigene Bibliothek `lib/dxf` (Entscheidung 31) und `render2d::dxf`, das eine Zeichnung schon beim Lesen in eine Szene legt ([RENDER2D.md, DXF](RENDER2D.md)). Gelesen wird ASCII-DXF von R12 bis 2018: Kopf, Tabellen (Ebenen, Linientypen, Textstile, Blöcke, Bemaßungsstile), Blöcke und die üblichen Entitäten. Ein binäres DXF ergibt einen klaren Fehler. `dxf::read` liest gestreamt: die Zürcher Datei (1,02 GB) in 5 bis 6 s mit 4 MB Speicher für den Leser. Ausbuchtungen werden zu Bögen; bei PLINEGEN, schräger Normale und konstanter Breite wird die ganze Polylinie ein rationaler quadratischer Spline. render2d selbst bleibt unverändert (die 273 Bilder von `--dump` sind Byte für Byte gleich). MTEXT mit Formatcodes setzt der Leser in einzeilige Texte; SHX- und TrueType-Schriften ersetzen Schriften des Repositorys mit einer Breitenkorrektur. Vom Korpus außerhalb des Repositorys (fünf öffentliche Quellen) laden 149 von 153 Dateien: 3 sind binär, 1 ist ein Fuzzer-Fall. Die Zählung je Art stimmt in allen geladenen Dateien mit einer unabhängigen Zählung überein. Zürich (1,33 Mio. Entitäten), ganze Stadt: 120 ms je GPU-Bild, 2,2 s auf dem CPU-Weg; vierzigfach vergrößert: 9,6 bzw. 47 ms. Bei der Durchsicht behoben: eine Endlosschleife, wenn das CR einer zu langen Zeile genau auf das letzte Byte des größten Fensters fällt; eine Spline-Auswertung, deren Laufzeit quadratisch wuchs; Schraffuren mit Tausenden Linienscharen (jetzt höchstens 64). Offen: XCLIP, MULTILEADER, MLINE, IMAGE, Bemaßungen ohne Block, senkrechter Text, Papierbereich. Geprüft nur unter Windows. Die ganze Stadt braucht einen Detailgrad (Entscheidung 32).
- **P2** · *erledigt* (2026-11-17) · G6e3: [`lib/render2d`](RENDER2D.md) auf den anderen Zielen ([RENDER2D.md, Die anderen Ziele](RENDER2D.md#die-anderen-ziele-g6e3)). Metal auf dem Mac mini (M2, Voll und Basis): alle Tests (917 von 917), die Bytes des CPU-Wegs wie unter Windows, Metals API- und Shader-Validierung ohne Meldung, echte Fenster mit und ohne die Ausgabe der UI. Linux auf der Iris Xe (914 von 916: es bleibt die bekannte Periode von einer Million Pixeln) und der T500 (916 von 916, kein `NoAdapter` mehr): echte Fenster auf dem KDE-Desktop und in einem eigenen KWin, 0 Pixel anders. Firefox bestand zuerst 18 von 40 Prüfungen: Es übersetzt das HLSL mit DXC ohne IEEE-Strenge (`-Gis` fehlt) und gruppierte dabei die Zwei-Summen um, Linien bei 10⁻⁶ Einheiten je Pixel verschwanden, die Zeichnung bei 10⁷ lag bis 3031 px daneben; `opq` steht jetzt an jedem Schritt der genauen Rechnung, Firefox besteht 40 von 40 in allen drei Bündeln, die Bilder auf Vulkan, Metal und in Chromium bleiben Byte für Byte. Große Szenen schickten auf Metal (wie in WebGPU und auf vielen Telefonen: 65 535 Arbeitsgruppen) ihr erstes Bild nicht ab, weil der Scatter einen Dispatch überschritt (Zürich); jetzt in Stücken (Test `bigscatter`). Android: die Seite „2D-Zeichnung“ der Pocket Gallery mit Prüfung gegen den CPU-Weg und Messung, im Emulator und auf dem Telefon (Samsung A56, Xclipse 540) je 39 von 39; die Handprobe des Nutzers fand die Geste mit zwei Fingern unzuverlässig (`ui.touch_two` hält einen zweiten Finger zurück, der mehr als 200 ms nach dem Losziehen des ersten kommt), die Seite nimmt das Paar jetzt aus `ui.touch_fingers`. Die HD 610 (Fedora, Mesa 26.0.3 und nach einem Upgrade 26.2.6) lief am Abend nach: zuerst 901 von 917, die Periode in `phase` wie auf der Iris Xe, dazu 13 Prüfungen des Hervorhebens und die DXF-Vorlage mit Fehlern in 2 × 2 Pixeln, die von Lauf zu Lauf wanderten (nicht aus G6e3). Die Ursache liegt im Treiber: ANV gibt zwei auslagernden Fragment-Shadern (`fs_full` 1 KB, `fs_fill` 2 KB je Faden) dieselbe Adresse des Scratch-Speichers und lässt ihre Zeichenbefehle ohne Warten nacheinander laufen; ihre Fäden überschrieben einander ausgelagerte Register (nachgewiesen mit `INTEL_DEBUG=bat` und einer Probe, die dieselbe Zeichnung zwölfmal zeichnet: 11 von 11 Bildern anders). Umgangen: Auf Intel unter Vulkan bekommt jede Folge solcher Ebenen einen eigenen Render-Pass nach einer Barriere (`RendererDesc::separate_scratch`); kein Pixel ändert sich (RTX: 273 Bilder Byte für Byte), neuer Test `repeat` (923 Prüfungen in `--test all`); danach HD 610 921 von 923 in zwei Läufen (nur die Periode in `phase`), Iris Xe 921, T500 und RTX 923; Kosten auf der Iris Xe 0,1 ms je Bild. Vermutlich war auch der frühere „Compiler-Fehler“ in `fs_fill` (2026-11-13) dieser (nicht nachgeprüft). Echte Fenster in einem eigenen KWin 0 Pixel anders; `--bench-dxf` misst nach einem verlorenen Gerät weiter. Gemessen für Entscheidung 32 (Median von drei Läufen, Übersicht der Messszene mit Text, 1080p): RTX 18 ms, T500 57, Iris Xe 116, Telefon 149, M2 200 (Wandzeit), HD 610 609, Firefox auf der RTX 37 (eine Grenze der Seite); Arbeitsansicht 1,3 bis 12,8 ms, auf der HD 610 49; Zürich ganz 120, 323, 872 und 1157 ms, auf der HD 610 setzt der Kernel das Bild nach 3 s zurück (i915), vierzigfach 228 ms. Nicht geprüft: iOS, Safari, Chromium über Vulkan, andere Telefone.
- **P2** · *fehlt* · Nach G6e3: der geteilte Scratch-Speicher von Mesas Treiber auf Gen9 und Gen12 ist in render2d nur umgangen (der frühere Fehler von `fs_fill` auf der Iris Xe war derselbe, nachgeprüft 2026-11-18; andere Programme mit zwei auslagernden Fragment-Shadern in einem Pass treffen ihn ebenso; `render3d` und `lib/ui` treffen ihn auf der HD 610 nicht, 2026-11-17: in ihren Tests braucht dort kein Fragment- und kein Rechen-Shader Scratch-Speicher, docs/RENDER3D.md unter Tests; Intels Treiber unter Windows hat ihn nicht (UHD 615, 2026-11-18), Gen11 ungeprüft; ein Bericht an Mesa entscheidet der Nutzer); auf der HD 610 verliert Zürich ganz das Gerät (für Entscheidung 32: ein Bild über etwa 3 s unter Linux, 2 s unter Windows kommt gar nicht; ein großes Bild in mehrere Abgaben zu teilen, ist nicht gebaut); für Ansichten, die nur schieben und zoomen, ein Merkmal in `lib/ui`, das den zweiten Finger jederzeit nimmt (heute nimmt die Seite „2D-Zeichnung“ das Paar selbst aus `ui.touch_fingers`); iOS (`ios` nicht in den TARGETS von render2dtest; der Simulator bricht indirekte Befehle in seiner API-Validierung ab), Safari, Chromium über Vulkan. Der Instanzdurchgang hat dieselbe Grenze eines Dispatchs ab 4,2 Mio. Instanzen (nicht gebaut). Wohin die Zeit des M2 geht (die Übersicht kostet dort auch bei 320 × 180 noch 180 ms; `lib/gpu` hat auf Metal keine Zeitstempel). `bigscatter` teilt nur auf Geräten mit 65 535 Arbeitsgruppen; unter Windows prüft es das Aufteilen nicht. Entscheidung 32 (Detailgrad) ist offen: Nur die RTX hält in der Übersicht den Bildtakt.
- **P3** · *fehlt* · Nach dem ersten Test von Intels Windows-Treiber (2026-11-18, Surface Go 3, UHD 615, ohne Fenster; zwei seiner Fehler umgangen: die Striche einer Ebene mit Fläche in render2d, docs/RENDER2D.md, und ein Pass, der nur löscht, in `lib/gpu`, docs/GPU.md; die Ursache des ersten und von `blocks_uneven`: `&&` / `||` in `lib/wgsl` über eine Variable vom Typ `bool`, seit 2026-11-19 über `u32`; Fenster dort geprüft, Tiefen-Passes ohne Zeichenbefehl nicht betroffen): eine neuere Intel-GPU unter Windows geprüft (2026-11-27, Meteor Lake, Treiber 32.0.101.8425: die beiden Fehler nicht; die beiden Abweichungen dort behoben: der Gleichstand an Ecken, `JOIN_TIE` in render2d, und die beim Öffnen skalierten Fenster im Wächter von `uigputest --test switch`, docs/GPU.md); ein Bericht an Intel entscheidet der Nutzer (der Treiber für Gen9 bekommt nur noch Wartung).
- **P3** · *entschieden* (2026-11-17) · G7: eine eigene Spiel-Engine auf `render3d`, Plan mit den Stufen G7a bis G7p in [GAME.md](GAME.md). Entscheidungen des Nutzers: alles zuerst in JFLib (Crates in `lib/`, Spiele und Werkzeuge in `apps/`), Engine, Spiele und IDE später in eigenen Repositories, `render3d` bleibt dauerhaft in JFLib; die Spiel-Bausteine in eigenen Crates (`physics`, `anim`, `geom`, `game`), nicht in `render3d`; Modelle und Welten in JFScript, das dafür ausgebaut wird; eine eigene Physik; Spiel 1 ein eigener Mehrspieler-Shooter in Cartoon-Grafik im Browser und auf dem Desktop. Dazu am selben Tag angenommen: JFScript bleibt im eigenen Repository (die Anbindung in den Apps, nicht in veröffentlichten Crates), im Browser trägt zuerst WebSocket das Netz, das Crate des Spielkerns heißt `lib/game`. Umgesetzt ist noch nichts.
- **P3** · *erledigt* (2026-11-17) · G7a Teil 1 ([GAME.md](GAME.md)): Pointer-Lock und rohe relative Bewegung in `plat` (Windows Raw Input mit `ClipCursor`, Wayland Pointer-Constraints mit Relative-Pointer, X11 `XI_RawMotion` mit Grab, macOS, Browser mit `unadjustedMovement`), in der UI `ui.pointer_lock` und `ui.pointer_motion`; Tasten nach ihrer Lage als USB-HID-Usage (`KC_*`, `KeyEvent::code`, `key_label`) auf allen Zielen außer Android; Test-App `apps/inputtest`. Die Tests laufen mit eingespeisten Ereignissen; der Lock mit einem echten Zeiger ist nicht geprüft.
- **P3** · *erledigt* (2026-11-17) · G7c Teil 1 ([PHYSICS.md](PHYSICS.md)): das Crate `lib/physics` (`jflib-physics`, `jflib::physics`) mit Kugel, Kapsel, Quader, konvexer Hülle und Dreiecksnetz, dynamischen AABB-Bäumen und den Abfragen Strahl, Sweep, Überlappung, Kontakte und nächster Punkt, deterministisch in `f64`; `apps/physicstest` prüft gegen eigene Referenzen, die Prüfsumme ist auf Windows, Linux, macOS, im Browser und auf Android gleich.
- **P3** · *erledigt* (2026-11-18) · G7f Teil 1 ([RENDER3D.md](RENDER3D.md)): `render3d` entfernt Meshes, Materialien und Texturen (Ids mit Generation, wiederverwendete Bereiche der Pools), kennt doppelseitige Materialien und glTFs BLEND (`MaterialDesc`): durchsichtige Instanzen auf der GPU von hinten nach vorn sortiert und mit einem Befehl gezeichnet. Dabei behoben: eine Szene, deren Zeichenbefehle wuchsen, ohne dass `list_first` wuchs, zeichnete nichts. Nicht geprüft auf der HD 610.
- **P3** · *erledigt* (2026-11-18) · G7b Teil 1 ([GAMECORE.md](GAMECORE.md)): der Spielkern `lib/game` (`jflib-game`, `jflib::game`) mit Weltmodell (Entitäten mit Generation, Sparse-Sets mit Versionen), festem Takt mit Interpolation, Eingabe-Aktionen nach der Lage der Tasten (Pointer-Lock-Regeln vom 18.11., Faktor je Plattform) und Kameras; die Brücke `lib/game_render3d` zu `render3d` als eigenes Crate, damit ein Server ohne GPU baut; `apps/gametest` (901 Prüfungen, Prüfsumme auf Windows, Linux und macOS gleich), `apps/gamedemo`.
- **P3** · *erledigt* (2026-11-18) · G7g Teil 1 ([GEOM.md](GEOM.md)): der Modellierkern `lib/geom` (`jflib-geom`, `jflib::geom`) mit Netzen in `f64`, Grundkörpern, Profilen (Extrudieren, Prisma, Sweep, Drehkörper), Operationen, Normalen, UV und Prüfungen; `gltf::write_document`; `apps/modeltool` baut Modelle aus JFScript und liefert Bilder, Bericht und `.glb` (31 338 Prüfungen, Prüfsumme auf Windows, Linux, macOS und im Browser gleich).
- **P3** · *erledigt* (2026-11-18) · G7d Teil 1 ([TRANSPORT.md](TRANSPORT.md)): WebSocket nach RFC 6455 in `netio` (Server im HTTP-Server, Client, Decoder für fremde Bytes), `plat::net` auf allen Zielen und der WebSocket des Browsers über den Worker (geprüft gegen `net.connect`), das Crate `lib/netchan` (`jflib-netchan`) mit einem Kanal mit Folgenummern über UDP und WebSocket; `apps/nettest` (475 Prüfungen, 2,12 Millionen Fuzz-Fälle), Desktop und Browser am selben Server.
- **P3** · *erledigt* (2026-11-19) · G7e Teil 1 ([NETCODE.md](NETCODE.md)): der Netcode in `lib/game` (`game::net`): Server mit festem Takt und Räumen, Vorhersage mit bitgleichem Abgleich, Delta-Schnappschüsse unter 1200 Bytes, der volle Stand eines Beitritts über WebSocket, Lag-Ausgleich, Bots und eine simulierte Leitung; `apps/gametest` (Prüfsumme der Sitzung auf Windows, Linux, macOS und im Browser gleich, echte Sockets über UDP und WebSocket).
- **P3** · *erledigt* (2026-11-19) · G7f Teil 2 ([RENDER3D.md](RENDER3D.md)): Kamera ohne Perspektive, Cartoon-Material, Umrisse, FXAA, Waffe vor der Kamera, Partikel; `modeltool`s Ansichten ohne Perspektive mit Umrissen; dabei behoben: `FrameStats::visible` las ohne durchsichtige Instanzen einen nie geschriebenen Platz.
- **P3** · *fehlt* · G7f: `render3dtest --test all` auf der HD 610 (Fedora) für die Shader beider Teile (`vs_blend`, `fs_blend`, Cartoon, Partikel, Umrisse, FXAA; geteilter Scratch-Speicher auf Gen9); Partikel ohne Sortieren, solange nur additive leben (nach den Zahlen aus G7h).
- **P3** · *erledigt* (2026-11-19) · G7c Teil 2 ([PHYSICS.md](PHYSICS.md)): der kinematische Character-Controller in `lib/physics` und eine portable Wurzel in `rt` (`rt::fx::sqrt_portable`, im Browser und im x86-64-Android-Emulator 5- bis 20-mal schneller, Bit für Bit gleich); Prüfsumme des Controllers auf Windows, Linux, macOS, im Browser und im Android-Emulator gleich.
- **P3** · *fehlt* · G7c: bewegte Plattformen, `World::set_shape` (eine duckende Figur), die Vorgaben von Hand (mit G7h); die f32-Wurzel in `rt`s portablem Code über denselben schnellen Weg (gegen alle 2³² Eingaben prüfen, für die UI im Browser). Später: drehende Sweeps, Netz gegen Netz, Höhenfelder, zusammengesetzte Formen.
- **P3** · *erledigt* (2026-11-20) · G7a Teil 2 ([GAME.md](GAME.md), [GAMECORE.md](GAMECORE.md)): Gamepads in der Standard-Belegung des W3C auf Windows (XInput), Linux (evdev), macOS (GameController) und im Browser (Gamepad API), `plat::pads()`, `ui.gamepads()`, in `lib/game` Quellen, Totzone, Schauen mit dem Stick und eigene Einstellungen; ein Pad spielt ohne Pointer-Lock. Geprüft mit eingespeisten Eingaben auf allen vier Zielen.
- **P3** · *fehlt* · G7a: die Prüfung von Hand auf Windows, Linux (Wayland und X11), macOS und im Browser, mit Maus und echten Pads (Checkliste in `apps/inputtest/README.md`); der PERMISSIONS-Schlüssel `gamepad` ist da (2026-11-24, Flatpak `--device=input` nur damit; Spiel 1 braucht ihn, sobald es Pads liest; ob ein sandboxtes macOS-Programm Pads sieht, ist ungeprüft); Vibration (später, eigener Schritt für alle Systeme); Pads ohne XInput unter Windows (PlayStation heute nur über Steam Input); Gamepads auf Android und iOS (mit der Touch-Steuerung).
- **P3** · *erledigt* (2026-11-20) · G7h Teil 1 ([GAME1.md](GAME1.md)): Spiel 1 spielbar (Arbeitsname `game1`): Client für Fenster und Browser, Server ohne Fenster, eine Karte und die Figur aus JFScript, der Character-Controller über den Netzcode, eine Hitscan-Waffe mit Lag-Ausgleich, jeder gegen jeden, Bots, Look C, HUD und Menüs; Prüfsummen gleich auf Windows, Linux, macOS und in Node; `lib/` unverändert.
- **P3** · *erledigt* (2026-12-03) · G7h Teil 2, Welle 1 ([GAME1.md](GAME1.md)): vier Waffen von Anfang an (der Werfer mit fliegenden Geschossen als dritte Art von Entität), Bots machen am Spieler ein Zehntel Schaden, Klang im Programm berechnet, Einstellungen für Maus, Tasten, Grafik und Ton; der Rückstoß hebt die Mündung, die Munitionsanzeige steht im schmalen Fenster über der Waffe, kein „?“ mehr in der Abschussmeldung; im Browser kommt der Druck einer Maustaste auch bei gefangenem Zeiger an (`web/loader.js`), sonst `lib/` unverändert.
- **P3** · *fehlt* · G7h Teil 2: weitere Karten, Teams und Runden; Figuren gehen durcheinander durch, Bots mit Schwierigkeit (Glätten und Abmelden kamen mit G7e Teil 2); die Karte mit Booleschen Operationen (G7g Teil 2, entschieden 2026-11-24); die kleinere Waffe rechts unten (entschieden und umgesetzt 2026-11-24, Variante B); Klang auf dem Mac (`plat::audio`); Messungen auf Iris Xe, HD 610 und dem Mac; ein echter Browser gegen den Server; der Name des Spiels (vor der ersten Veröffentlichung, bis dahin `game1`); die Runde des Nutzers mit Mitspielern (Browser und Desktop gemischt).
- **P3** · *erledigt* (2026-11-20) · G7b Teil 2 ([GAME.md](GAME.md), [GAMECORE.md](GAMECORE.md)): die Wege des Spielfensters gemessen (Vorschlag Weg a), „Schleier“ in der GPU-Ausgabe von `lib/ui` statt Zurücklesen unter einer HUD, Assets mit Handles, `Models` / `Textures` in `lib/game_render3d`, Raumklang über den Mischer von `plat::audio` (`Voice::set_gains`).
- **P3** · *fehlt* · G7b (entschieden 2026-11-24: Weg a, die `gpu_view` mit der UI darüber): im Browser zeichnete eine Ansicht nur rund 30 Bilder/s (behoben 2026-11-24: die Seite gibt die Runde zur nächsten Frist der App, eine App in Ruhe wird nicht öfter geweckt); für Spiele `MIN_PRESENT_US` und das Halten von G5e3 abstimmen, ein Begrenzer in `lib/game`; auf dem Mac ist die GPU-Ausgabe der UI aus (Ansichten lesen zurück; für Weg a nötig); Messungen auf Iris Xe, HD 610 und in echten Linux-Fenstern; der Test „passt“ in `gp_split_draw` legt bei dünnen Rahmen jedes Bild neu an; von Hand: die Faktoren der Mausbewegung, der Raumklang der Demo.
- **P3** · *erledigt* (2026-11-20) · G7g Teil 2 ([GEOM.md](GEOM.md)): Boolesche Operationen auf konvexen Körpern mit exakten Prädikaten, Abschrägen, `modeltool --watch`, Importe nur aus dem Ordner des Skripts, der Bewertungslauf (fünf Objekte nur nach Bildern).
- **P3** · *fehlt* · G7g: die Wünsche an JFScript (GEOM.md) folgen jetzt dem Richtungspapier von JFScript (`docs/RICHTUNG.md` dort, S1 fertig am 2026-11-24: Mathematik in Grad, Warnungen mit Zeile; Host-Typen und Vektoren mit S2); Tempo der Booleschen Operationen bei runden Körpern, ebene Teilflächen zusammenführen, Abschrägen nichtkonvexer Körper; der Beobachtungsmodus von Hand und in echten Fenstern unter Linux und macOS.
- **P3** · *fehlt* · G7d Teil 2: `wss:` mit dem TLS von `netio` prüfen (im Browser mit einem Zertifikat, dem er traut), Messungen zwischen Rechnern und über WLAN, Grenzen abstimmen; Android mit Netz (netchan baut seit G7e für iOS). Die Verschlüsselung über UDP ist seit U3 (2026-11-21) gebaut, Abschnitt 13.
- **P3** · *erledigt* (2026-11-20) · G7e Teil 2 ([NETCODE.md](NETCODE.md)): zuverlässige Ereignisse, Abmelden, geglättete Korrekturen, Räume auf dem Worker-Pool (bitgleich), Raumcodes aus dem kryptographischen Zufall, echtes Netz (Server auf dem Mac im WLAN), der Browser als Client; Spiel 1 nimmt sie.
- **P3** · *fehlt* · G7e (entschieden 2026-11-19: Lag-Ausgleich 300 ms, am 2026-11-24 bestätigt bis zu Messungen im echten Netz; der volle Stand eines UDP-Clients nach Priorität aufgefüllt, der WebSocket-Abruf als Option `fetch_full`; am 2026-11-24: WebSocket-Clients behalten den Tick mehr Marge, ein UDP-Socket von `net.listen` antwortet Absendern ohne `net.connect`-Regel): ein Lauf mit Fedora als Server, WLAN an beiden Enden, Telefone; Deltas gegen eine Vorhersage (die Antworten über `net.listen` sind seit 2026-11-24 da).
- **P3** · *fehlt* · Später: D3D12-Rückfall, GPU-Rasterung der Widgets.
- **P2** · *erledigt* (2026-10-22) · Stufe 0 des GPU-Plans, Teil 1: Scroll-Kopie
  (`lib/ui/scrollcopy.rs`). Hat sich in einer Scroll-Ansicht nur der Inhalt verschoben, werden
  die noch sichtbaren Pixel im Framebuffer verschoben (Zeilen per `copy_within`, Reihenfolge
  gegen Überlappung) und nur der neu sichtbare Streifen und echte Änderungen gezeichnet --
  bytegleich zum vollen Neuzeichnen (`--verify-dirty`).
  - Jede Ansicht, deren Ursprung sich in den letzten 60 Frames bei gleichem Clip bewegt hat,
    bekommt beim Hashen der Dirty-Zellen ein Raster aus 32-px-Zellen am Inhaltsursprung:
    Inhaltsbefehle zählen mit Hash und Box relativ zum Ursprung, andere Befehle über der
    Ansicht nur dort, wo sie flach sind (Fensterhintergrund, Karten; deckende setzen die Zelle
    zurück). Neu gezeichnet wird, was sich beim Verschieben ändern kann (der Rasterizer rechnet
    in absoluten f32-Koordinaten: runde Ecken, Kreise, Linien; `Draw`-Objekte, vom Stil oder
    Icon-Hook gemalte Icons, Schrift über 128 px oder links vom Fenster), und alles, was andere
    Ebenen darüberlegen (Scrollbalken, Popups, Tooltips, Fokusrahmen).
  - Mitmachende Ansichten: `scroll_begin`, Listen, Grids, Bäume, Hex-Ansicht, `vlist`,
    Markdown-Ansicht, Code-Editor, mehrzeilige Textfelder; eigene Widgets über
    `ui.scroll_copy_begin(id, ox, oy)` / `scroll_copy_end()`. Haken in `render_live`: drei Zeilen
    (die verschobenen Zellen werden mitpräsentiert, die Kosten des Frames gemessen).
  - Eine Kopie liest und schreibt die Zelle (bei 4K etwa 0,4 µs je 32er-Zelle), flache Flächen
    neu zu füllen ist kaum teurer: kopiert werden nur Zellen mit Text, Icons, Bildern; je
    Ansicht entscheiden gemessene Frame-Kosten (kopieren gegen zeichnen, alle 16 Frames erneut
    probiert); eine Ansicht, die vier bewegte Frames lang nicht kopiert, bekommt 60 Frames kein
    Raster. Mit `--verify-dirty` kopiert jeder Frame, der kann.
  - Keine Kopie: waagrechte Bewegung im gespiegelten Fenster, offener Inspektor, ausstehender
    Canvas-Schaden, voller Redraw (Größe, DPI, Theme); seitenweise Sprünge (PgDn) lassen nichts
    zu kopieren; der Code-Editor zeichnet waagrecht nur die sichtbaren Spalten, also neu.
  - Messung (Windows-Dev-Build, `bench 20`, Median aus fünf abwechselnden Läufen, µs vorher →
    nachher): Code-Editor Rad 1134 → 833 (1920×1080) und 3327 → 1917 (3840×2160),
    Strg+Unten 1051 → 670 und 3483 → 1627; Markdown Rad 1617 → 1442 und 3960 → 3605, Unten
    2883 → 2577 und 5245 → 4854; vlist-Rad 1626 → 1373 (1080p), bei 4K gleich; Galerie-Seite
    und Daten-Galerie unverändert im Rauschen (flache Widgets: die Messung wählt das
    Neuzeichnen). Die Läufe streuen auf der belasteten Maschine um ±15 %.
  - Getestet: neue Skripte `gallery/scrollcopy.uis`, `gallery/scrollcopy_rtl.uis`,
    `mdviewtest/doc_scrollcopy.uis`, `editortest/code_scrollcopy.uis`,
    `datagallery/scrollcopy.uis` (Rad, Tasten, Scrollbalken-Daumen, flüssiges Scrollen per
    `bench N anim`, 150 %, RTL, Inspektor ohne Kopie; `expect scrollcopy [N]|none`); alle
    Skripte von gallery, datagallery, mdviewtest, editortest, uitest und JFNetworker zusätzlich
    mit erzwungenem `--verify-dirty` ohne Abweichung; alle Shots dieser vier Apps bytegleich
    (außer dem Inspektor-Shot, der die von der Binär-Adresse abgeleitete Menüleisten-Id zeigt).
  - Offen: die Kopie auch in der Present-Schicht (ScrollWindowEx / XCopyArea, eigener Teil);
    paralleles Zeichnen der Rechtecke macht Neuzeichnen billiger -- die gemessene Wahl passt
    sich an, die Kopie selbst läuft auf einem Kern; Ansichten mit `Draw`-Objekten (Terminal,
    Bildbetrachter) kopieren nicht.
- **P2** · *erledigt* (2026-10-22) · Große Neuzeichnungen auf mehreren Threads (Stufe 0 des
  GPU-Plans, Teil 2; [`ui/render_par.rs`](../lib/ui/render_par.rs)): ab etwa drei Millionen
  schmutzigen Pixeln (1,5-mal Full HD; in einem Framebuffer über 16 MB wie 4K ab 750 000)
  zerlegt `render_live` die schmutzigen Rechtecke in Zeilenbänder (etwa 256 KiB
  Framebuffer, mindestens vier je Thread), die der Worker-Pool in eigene Puffer zeichnet
  (`Dc::begin_rows`: die Koordinaten bleiben die des Fensters, also rechnen Pfade, Rasterizer
  und Glyphen wie auf einem Thread) und ab 4 MiB Framebuffer am Cache vorbei zurückkopiert
  (`gfx::blend::copy_stream`, `movntdq`). Jedes Band bekommt nur seine Befehle, jeder Befehl
  trägt seinen Clip mit. Texte und Font-Icons setzt der UI-Thread vorher (`Text::record_n` /
  `record_icon`: Shaping, Fallback-Schriften, Masken in den Glyph-Cache), die Worker mischen
  sie lesend aus dem Cache (`text::GlyphView`). Eigene `Draw`-Objekte, Icons aus Icon-Hook
  oder Stil und Glyphen über der Cache-Grenze zeichnet der UI-Thread: die Worker zeichnen ein
  solches Band bis zum ersten davon, der UI-Thread den Rest (`render_from`); die API bleibt
  unverändert (`Rc`, `Draw` ohne `Send`). Die Bytes sind die der Ein-Thread-Schleife
  (Abdeckung des Rasterizers je Pixel unabhängig vom Clip, `panel_fx` beginnt seine
  Maskenbänder jetzt an der Platte); `jfgui_RENDER_PAR=0` schaltet ab, `=1` erzwingt die
  Bänder, `=2` zeichnet jedes Bild auf beide Arten und warnt bei einem abweichenden Byte
  (alle Skripte von gallery, uitest, datagallery, editortest, mdviewtest, PaintCraft,
  Kritzel und JFNetworker damit ohne Abweichung). Nach dem Zeichnen gilt wieder die Schrift
  der Durchläufe. Im Browser ohne Shared Memory und auf Android (kein Pool) bleibt alles auf
  einem Thread. Gemessen (`bench 30`, volle Neuzeichnung, Ryzen 5 3600, 6 Kerne / 12
  Threads, gallery, datagallery, editortest, PaintCraft, Kritzel, mdviewtest): 2560 x 1440
  1,3- bis 2,9-mal, 4K 2,3- bis 5,4-mal (4,7 .. 11,9 ms auf 1,8 .. 3,2 ms), 8K 1,8- bis
  4,7-mal so schnell (21 .. 35 ms auf 6,9 .. 11,6 ms); Mausrad in 4K (gallery, editortest,
  mdviewtest) 2,6- bis 2,8-mal; Full HD bleibt auf einem Thread. 4K und 8K begrenzt der
  Speicherdurchsatz, gallery in 8K zusätzlich seine `Draw`-Objekte auf dem UI-Thread. Es
  fehlen: eigene `Draw`-Objekte auf Workern (Leinwände von PaintCraft und Kritzel, Charts,
  Diagramme, der Farbwähler; dafür bräuchte `Draw` eine Variante ohne `&mut Text`) und Icons
  der Stile netlab, jfoffice und backupcraft bleiben auf dem UI-Thread.
- **P2** · *erledigt* (2026-10-22) · GPU-Plan Stufe 0, Teil 3: weniger Kopien zwischen dem
  fertigen Bild und dem Bildschirm ([GUIDE §12](GUIDE.md) „Presenting“). Die Änderungsrechtecke
  gehen einmal aus dem Framebuffer zum Bildschirm; Pixel außerhalb müssen sein, was das letzte
  Present zeigte (die Dirty-Rechtecke der UI decken jede Änderung).
  - X11: die zwei MIT-SHM-Segmente sind ganze Bilder, die wissen, wo sie veraltet sind
    (`lib/plat/linux_damage.rs`), und bekommen genau das aus dem Framebuffer – bevorzugt das
    Segment des letzten Puts. Das Schattenbild entfällt (vorher Framebuffer → Schatten →
    Segment); nur wenn beide Segmente belegt sind, wartet der Schaden in einem Zwischenbild.
    Expose und das Neuzeichnen nach dem Mappen lesen das Segment des letzten Puts.
    PutImage-Modus unverändert.
  - Wayland: ein freier wl_shm-Puffer bekommt das Bild direkt (Pufferalter: der eigene Schaden
    plus der seit seiner letzten Verwendung) und wartet auf seinen Commit (Frame-Callback);
    die Kopie des Fensters entfällt, ein Zwischenbild nur, wenn alle drei Puffer belegt sind.
    Nach dem Ausblenden kommt das letzte Bild aus dem zuletzt committeten Puffer.
  - Windows: die Kopie für WM_PAINT ist eine DIB-Section (BitBlt statt SetDIBitsToDevice,
    GdiFlush, WM_PAINT malt nur seinen Bereich; `jfgui_WINPRESENT=dibits` nimmt den alten
    Weg). Die Kopie selbst bleibt: sie ist 35–70 % eines ganzen Bildes, entfällt aber erst,
    wenn der Framebuffer selbst in einer Section liegt (rt-Allokator) und nie gezeichnet wird,
    während Nachrichten laufen. Für Scrollen gemessen (`WT_SCROLL`): die halbe Fensterfläche
    per BitBlt im Fenster zu verschieben kostet 60–70 µs statt ~830 µs für neues Zeigen
    (1920 × 530 px), 0,3 statt 1,5 ms bei 3840 × 530.
  - Browser und Android: die Fensterpixel liegen als R, G, B, A vor (getauscht beim Kopieren in
    Rust statt pro Rechteck in JS bzw. C), ein einzelnes Fenster ohne Popup ist die Leinwand
    selbst (keine Komposition), der Worker packt die Rechtecke eines Bildes in einen Puffer aus
    einem Pool, Android kopiert Zeilen ins Bitmap (`memcpy`).
  - Gemessen (`plat::present_time`; `linuxtest --test pbench`, `tools/tests/web_present.mjs`,
    `GalleryPresentInstrumentation`), Mediane pro Bild, vorher → nachher: X11 (WSLg) 1920 × 1080
    Viertel 0,54 → 0,27 ms, 40 Rechtecke 1,14 → 0,13 ms, zwei Kästchen 48 → 44 µs; 3840 × 2160
    Viertel 2,05 → 0,93 ms, 40 Rechtecke 5,7 → 0,27 ms. Ganze Bilder (`None`) kopierte der alte
    X11-Weg bei gleicher Größe gar nicht ins Schattenbild (ein Fehler: ein volles Neuzeichnen –
    Themenwechsel, Fenster wieder gezeigt – erschien nur, wo spätere Teilbilder kopierten); jetzt
    kommen sie an (1920 × 1080 0,94 ms; 3840 × 2160 13 ms, wenn der Server nicht nachkommt und
    jedes Bild über das Zwischenbild geht). Wayland (WSLg) 1920 × 1080 ganz 1,77 → 0,98 ms,
    Viertel 0,96 → 0,30 ms, 40 Rechtecke 2,62 → 0,18 ms; 3840 × 2160 ganz 12,9 → 5,3 ms, Viertel
    2,56 → 1,0 ms, 40 Rechtecke 8,2 → 0,26 ms. Browser-Worker (gallery) ganz 10,0 → 4,6 ms
    (1920 × 1080) und 51 → 17 ms (3840 × 2160), Hover 91 → 43 µs, offenes Menü (komponiert)
    130 → 100 µs. Android-Emulator (Bitmap 823 × 1635) ganzes Bild 4,0–4,9 → 0,8–1,5 ms.
    Windows (hier höchstens 3840 × 1061: zwei 1080p-Monitore) unverändert: ganz 1,76 / 3,8 ms,
    40 Rechtecke 0,80 → 0,68 ms; davon ist das Kopieren in die WM_PAINT-Kopie 0,63 ms bzw.
    1,8–2,7 ms.
  - Geprüft: `linuxtest --test pcheck` (Fensterinhalt zurückgelesen: Windows-DC, GetImage,
    der committete wl_shm-Puffer; Teilbilder, Bilder ohne Pause, viele Rechtecke, ein ganzes Bild
    bei gleicher Größe, Aus-/Einblenden, minimiert, WM_PAINT, neue Größe) auf Windows, X11 (fd,
    SysV, PutImage) und Wayland; Browser: Leinwand gleich Framebuffer in Chromium und Firefox
    (100/200 %), dieselben Pixel wie vorher, Teilbilder gleich Vollkomposition; Android:
    dieselbe Bitmap wie vorher, `GalleryInstrumentation` (78), `GalleryA11yInstrumentation`
    (31), `android_files.py`.
  - Es fehlen: der Framebuffer in einer Section (Windows ohne Kopie), Scrollen per BitBlt /
    ScrollDC im Fenster und in der Kopie, DwmFlush-Taktung (nicht eingebaut: kein messbares
    Reißen, würde den UI-Thread pro Bild bis zu einem Refresh blockieren), `ImageBitmap` /
    `OffscreenCanvas` im Browser; Androids Renderskala (≤ 2/density, ≤ 2048 px) ließe sich
    vom Present her lockern (ein ganzes Bild in nativer Auflösung ~1,7 ms), begrenzt ist
    jetzt das Rechnen des Bildes.

## 9. Plattformen

- **P1** · *erledigt* (2026-11-10) · Native macOS-Version auf Apple Silicon (Cocoa über `objc_msgSend`, gegen
  libSystem gelinkt, weil macOS keine stabilen Syscalls hat), mit `.dmg`, Notarisierung, Updates, Metal (AP6) und
  VoiceOver ([VOICEOVER.md](VOICEOVER.md)). Plan mit den Meilensteinen AP0 bis AP8, zusammen mit iOS:
  [APPLE.md](APPLE.md).
- **P2** · *erledigt* (2026-11-10) · Native iOS-Version, auf dem Host-Weg von Android ([APPLE.md](APPLE.md) AP5).
- **P2** · *erledigt* (2026-11-28) · Android so weit wie Windows, Linux und Apple: echte Threads und der Pool,
  `sync`, `net` mit `netio`, `fs` mit `datastore` und `cas`, `watch`, `certs`, Drucken über den Dialog des Systems
  und die Schriften des Systems; was Android nicht kennt (Prozesse, Dienste, `update`, Tray, Hotkeys), antwortet
  `Unsupported`. `jfWord` läuft als App auf Android; `coretest`, `plattest`, `asynctest` und der Selbsttest von
  `jfWord` laufen im Test-APK, lokal und als Workflow `android.yml` (`tools/android_ci.py`). Plan mit den
  Meilensteinen AN0 bis AN5: [ANDROID.md](ANDROID.md); der Workflow ist auf GitHub grün, `jfWord` lief auch auf dem A56 (dessen Funde zur
  Bildschirmtastatur und zum PDF-Namen sind behoben, der Nachtest auf dem Telefon ist grün). Offen: die Punkte unter
  „Offen nach AN4“ und „Offen nach AN5“.
- **P3** · *teilweise* (2026-11-14) · Intel-Macs (`x86_64-apple-darwin`) im selben Universal-Programm
  ([INTEL_MAC.md](INTEL_MAC.md), IM0 bis IM6). Fertig: der Bau (`--target mac --arch x86_64`, `lipo` in
  `tools/package.py` und `cargo jflib`, `-universal.dmg`, Update-Kanal für `macos-x86_64`), `rt` mit CPUID und x87
  wie unter Windows, `plat` mit den `$INODE64`-Funktionen, `objc_msgSend_stret` und dem Absturzkontext von x86-64.
  Geprüft unter Rosetta 2 auf dem Mac mini: `coretest`, `plattest` ohne und mit Fenstern, die Skripte von `gallery`,
  `updatetest` in beiden Teilen, `portabletest` mit dem Digest von Windows. Auf GitHubs Intel-Runner (Job `intel` in
  `apple.yml`, Core i7-8700B) dieselbe Suite ohne Fenster grün. Offen: die Website; Metal auf Intel- und AMD-GPUs
  ist gebaut, aber nicht geprüft.
- **P2** · *teilweise* · Native ARM64-Version für Windows und Linux (`aarch64-pc-windows-msvc`,
  `aarch64-unknown-linux-gnu`), vom x86-Rechner aus gebaut; heute läuft ARM64 auf Android, Linux und Windows (dort auf dem
  Runner `windows-11-arm` geprüft). Plan mit den Meilensteinen ARM0 bis ARM9: [ARM64.md](ARM64.md).
  - Erledigt: `build_rs.py --arch aarch64` (ARM0), Syscall-Nummern, Flags und Kernel-Layouts in einer
    Tabelle pro Architektur ([`lib/rt/kernel.rs`](../lib/rt/kernel.rs), ARM1), `rt` (ARM2) und `plat` (ARM3)
    auf Linux ARM64, Plugins und Module mit `rt::plugin_abi!` und `LIBE_ARCH` (ARM4, 2026-11-10), NEON für
    `lib/simd` (ARM6), das auf Android schon jetzt wirkt; Windows ARM64 (ARM5, 2026-11-11: `__chkstk`, TEB über `x18`,
    `CONTEXT`, Unwind-Daten des Trampolins; `coretest`, `plattest` und die `gallery` auf `windows-11-arm` grün bis auf
    `screen.uis`, Workflow `arm64-windows.yml`, seit ARM9 `arm64.yml`); das Speichermodell (ARM7, 2026-11-17: jedes `Relaxed` in `lib/` durchgesehen,
    Funktionszeiger-Caches unter Windows mit Release/Acquire, `plattest --test atomics` auf Mac mini, `ubuntu-24.04-arm` und
    `windows-11-arm` mit LSE und LL/SC ohne Fehler, ebenso auf dem A56, Workflow `arm64-atomics.yml`); Fenster und GPU (ARM8,
    2026-11-17: alle Skripte von `gallery` und `jfWord`, `gputest` und `uigputest` in der VM unter Wayland und X11, auf
    `ubuntu-24.04-arm` und `windows-11-arm`, dazu mit lavapipe; ohne Vulkan oder Treiber bleibt die UI auf dem CPU-Weg und nennt den
    Grund im Log); Pakete und Updates (ARM9, 2026-11-19: `tools/package.py --arch aarch64` macht jedes Format als eigene
    ARM64-Datei, ein Update-Kanal dient beiden Prozessoren, `lib/update` lief in der ARM64-VM und auf beiden Runnern komplett durch;
    `arm64.yml` installiert und startet jedes Format auf den Runnern).
  - Zu tun: ein echtes ARM-Gerät mit GPU von Hand (ARM8, Paket für das Surface bereit). Die Arbeit nützt später
    auch macOS und iOS auf ARM.
  - Getestet wird mit QEMU in WSL und den ARM-Runnern von GitHub; für das Speichermodell und die GPU
    braucht es echte Hardware.
- **P2** · *erledigt* (2026-10-20) · Android vervollständigen: Dateiauswahl, dauerhafter
  Speicher, System-Zwischenablage ([VFS.md](VFS.md) „Android“, GUIDE §5, §7, §8,
  [apps/androidGallery/README.md](../apps/androidGallery/README.md)).
  - Dateiauswahl: `ui.filedlg` / `plat::file_dialog` öffnen das Storage Access Framework
    (`FD_OPEN` `ACTION_OPEN_DOCUMENT`, `FD_SAVE` `ACTION_CREATE_DOCUMENT`, neu `FD_FOLDER`
    `ACTION_OPEN_DOCUMENT_TREE`; Startort über `EXTRA_INITIAL_URI`). Der Picker antwortet
    später: `file_dialog` gibt `FD_PENDING`, `plat::file_dialog_poll` die Antwort, der Dialog
    wartet ohne zu zeichnen. Das Ergebnis ist ein `content://`-Name für alle Dateifunktionen
    (§2), die Freigabe wird dauerhaft genommen (`plat::web::content_grants` /
    `content_release`). `FD_FOLDER` auf dem Desktop: Linux-Portal mit `directory`, sonst der
    eigene Dialog nur mit Ordnern (auch Windows). `pick_file` liefert den Namen als Drop,
    `download` speichert eine Kopie über den Picker.
  - Dauerhafter Speicher: die virtuellen Ordner des Host-Adapters (`config://`, `data://`,
    `cache://`, `logs://`, `documents://`) sind echte Dateien in `filesDir` / `cacheDir`
    (`lib/plat/android_files.rs`, Bionic) statt Arbeitsspeicher: atomares Schreiben
    (Geschwisterdatei, fsync, rename), `flock`, `/tmp` beim Start geleert; `persist` ist
    sofort `Durable`. `documents://` bleibt der App-eigene Ordner (Androids geteilter
    Dokumente-Ordner ist nur über den Picker erreichbar).
  - System-Zwischenablage: Text und HTML über den `ClipboardManager`, Bilder als PNG über den
    App-Provider `GalleryFiles`; RTF / DOCX bleiben in der App, solange der Systemclip der
    eigene ist (Zeitstempel, ohne Fokus der Inhalt). Strg+V in Textfeldern fügt den Systemtext
    ein.
  - Getestet: `plattest --test content` (55 Prüfungen, Windows und Linux),
    `apps/androidGallery/tests/android_files.py` auf dem x86_64-Emulator (Android 15 / API 35):
    Phase 1 Selbsttest der App mit 76 Prüfungen und 8 der Instrumentation (der echte
    DocumentsUI-Picker per UiAutomation bedient: Ordner, Öffnen, Speichern), Neustart, Phase 2
    mit 15 + 6 (Dateien und Freigaben nach dem Neustart, Einfügen und Kopieren im Textfeld);
    `GalleryInstrumentation` (78) und `GalleryA11yInstrumentation` (30) weiter grün.
  - Es fehlen: atomares Schreiben auf `content://`, ein Namens-Cache in Bäumen, Mehrfachauswahl,
    Antworten des Pickers nach einem Prozessende, Papierkorb und `plat::fs` auf Android, Tests
    auf einem echten Gerät (dort nur die arm64-APK gebaut) und mit Cloud-Anbietern, die über
    Pipes liefern; die Zwischenablage liest nur mit Fensterfokus (Androids Regel).
- **P2** · *erledigt* (2026-11-01) · Android-Galerie mit dem technischen Umfang der großen
  Galerie und die Sensoren des Telefons ([apps/androidGallery/README.md](../apps/androidGallery/README.md),
  [GUIDE §36](GUIDE.md)).
  - Seiten hinter den Karten der Startseite, für den Finger (eine Spalte, 44 DIP): Schaltflächen,
    Menüs (Menüleiste, Kalender, Kontextmenü), Texteingabe, Listen und Bäume, Container, Werte und
    Farben, Fenster und Dialoge, Randfälle. Dazu im Host: die Zurück-Taste als Esc
    (`plat::back_trap`); der Finger siehe unten.
  - Sensoren: `plat::sensors` mit Wasserwaage, Handylage, Kompass und GPS (ohne Karten, ohne
    Netzwerk), gestartet nur auf ihrer Seite, im Hintergrund gestoppt; `android/GallerySensors.java`,
    `web/sensors.js`, Skriptbefehle `sensor` und `location`.
  - Geprüft mit `tests/pages.uis`, `level.uis`, `attitude.uis`, `compass.uis`, `gps.uis` (Windows,
    Linux), `tests/sensors_web.mjs` (Chromium, Firefox), `tests/android_sensors.py` (Emulator
    API 35; am 2026-11-01 auch auf einem Samsung SM-A566B mit Android 16, dort auch
    `android_system.py`, beide grün). Das Telefon lag dabei still: Dass Lage und Kompass einer
    Bewegung folgen, und ein Fix vom GPS statt vom Netz, stehen dort noch aus (das Skript meldet
    beides). Es fehlen größere Menüzeilen in den Menüs der Menüleiste.
- **P2** · *erledigt* (2026-11-01) · Der Finger wie in einer nativen App ([GUIDE §37](GUIDE.md),
  [`lib/ui/touch.rs`](../lib/ui/touch.rs)), nach dem ersten Lauf auf einem echten Telefon (Rollen
  nicht flüssig, zu wenig Weg, seitwärts gar nicht, Rollleisten, Fenster nicht verschiebbar).
  - Ein Gestenerkenner in Rust für jeden Host (`plat::finger` mit Finger-Id und Alter des Werts, ein
    zweiter Finger stört nicht und kann später Zoom werden): Mitführen 1:1 mit gesperrter Richtung, verschachtelte Sichten von innen
    nach außen, Weiterrollen auf der Kurve von `OverScroller`, Berührung hält an und klickt nicht;
    Tippen, langes Drücken (auch Hinweise) ohne Drückblitz beim Rollen. Widgets nehmen den Finger
    selbst (Regler auf ihrer Achse, Farbrad, Trenner, Griffe, Text seitwärts) oder entscheiden mit
    `ui.touch_take` (`TF_HOLD`, `TF_TWO`, `TF_DECLINE`, ...); `ui.touch_drag` nur noch für Teile ohne
    eigenen Hit-Box.
  - Keine Rollleisten beim Finger (Platz bleibt, nichts springt; die Maus bringt sie zurück), Fenster
    an der Titelleiste in alle Richtungen, nicht aus der Reichweite, breitere Griffe.
  - Bilder im Takt des Displays, solange ein Finger liegt oder etwas rollt; beim Finger immer
    Scroll-Kopien, auch für flache Zellen. SM-A566B, 120 Hz, Startseite: `dumpsys gfxinfo` Median
    von 24 auf 11 ms, verpasste Vsyncs von 159 auf 0 bis 1, `nativeRender` von etwa 12 auf etwa 6 ms.
  - Skriptbefehle `tap`, `longpress`, `swipe`, `flick`, `finger`; geprüft mit `touch.uis` (mehrere
    Apps, Windows, Linux), `touch_web.mjs` (Chromium), `android_touch.py` (Emulator, SM-A566B).
  - NEON für `lib/simd` (2026-11-03, [ARM64.md](ARM64.md) ARM6): `nativeRender` im Median von 5,7 auf
    5,2 ms, auf „Werte & Farben“ von 6,9 auf 6,3 ms bei 6 statt 17 % ruckelnden Bildern, dieselben Pixel.
    Dazu `rt::fx` mit `fsqrt` und `fcvtns` (`lib/rt/aarch64/fx.rs`): noch einmal rund 0,5 ms je Bild.
  - Offen: Die größten Posten liegen nicht in `lib/simd` (`simpleperf`, Startseite): die Bilder gehen
    zweimal durch den Speicher (Fenster, dann Bitmap; `memmove` 32 %), vom GPU-Weg abgesehen;
    `to_rgba` 17 % (ein Release-Bau vektorisiert es, ein Entwicklungsbau nicht); Ziehen und Ablegen
    braucht in rollenden Sichten einen Griff (`ui.touch_drag`); der
    Browser auf einem echten Telefon ist nur in Chromiums Emulation geprüft.
- **P2** · *erledigt, auf dem Gerät noch zu prüfen* (2026-11-01) · Finger auf dem Desktop, angestoßen von PaintCraft auf einem
  Surface ([GUIDE §37](GUIDE.md), [`lib/plat/win_touch.rs`](../lib/plat/win_touch.rs),
  [`docs/TOUCH.md`](https://github.com/JFLibrary/JFPainter/blob/main/docs/TOUCH.md) von JFPainter):
  - Windows: `WM_POINTER` statt Maus-Emulation (kein Strg + Rad aus dem Pinch, keine Rechtsklicks), mehrere Finger mit Id;
    ein Finger über einem Fensterrahmen gehört dem Fenster, dessen Inhalt darunter liegt (der breite Kontakt traf sonst den
    unsichtbaren Rahmen eines Werkzeugfensters); ein Fenster folgt dem Finger selbst (`begin_move`). Bildschirmtastatur über
    `InputPane`.
  - Linux: `wl_touch` (Hauptfenster, Kindfenster, Popups) und XInput-2.2-Touch auf X11.
  - Bibliothek: Zwei-Finger-Geste (`ui.touch_two`), Halten vor dem Ziehen eines Panels (`WF_TOUCH_HOLD`, 600 ms, mit
    Anzeige), größere Trefferflächen vom Hintergrund aus (44 DIP), der Stift geht vor (Handballen), `TF_REST`, ein Tippen
    bleibt ein Klick, wenn der Finger etwas rollt.
  - PaintCraft: Pinch und Verschieben in jede Richtung, ein Finger malt oder verschiebt (Einstellung).
  - Geprüft: Skripte (`pinch`, `pan2`), Attrappen und eingespeiste Ereignisse (`plattest --test touch`), echte Kontakte ohne
    Touchscreen (`tools/touchcheck.py`). Offen: alles, was nur ein echter Finger zeigt, und die Bildschirmtastatur
    (Prüfliste in `TOUCH.md`, `docs/LINUX_TESTPLAN.md` Abschnitt 9); `wl_touch` und XI 2.2 sahen noch nie einen echten
    Finger (gegen WSLgs Xwayland und Compositor nur: die Auswahl wird angenommen).
- **P2** · *fehlt* · Safari / iOS im Web-Testplan.

## 10. Auslieferung und Updates

Vorhanden: `.deb`, Windows-Setup ([`plat/win_inst.rs`](../lib/plat/win_inst.rs),
[`tools/package.py`](../tools/package.py)), Absturzhandler. Seit 2026-10-17 auch der Updater
im Framework und die Code-Signierung, seit 2026-10-18 AppImage, Flatpak, MSIX und RPM-.spec.

- **P1** · *erledigt* · Auto-Updater im Framework mit Signaturprüfung und Rollback
  ([`lib/update`](../lib/update/lib.rs), [UPDATES.md](UPDATES.md)): signiertes `update.json`
  (Ed25519 über die Bytes, öffentlicher Schlüssel in der App) mit Version, Ziel-OS/Arch,
  Adresse, Größe und SHA-256; Prüfung von App-ID, Ablaufdatum, Downgrade und Replay (nie
  älter als ein schon gesehenes Manifest). Download über `netio` im Hintergrund mit Fortschritt,
  Abbruch und Fortsetzen per `Range`; die `net.connect`-Regeln der App gelten auch für
  Umleitungen. Bereitgestellt unter `data://update`, beim nächsten Start eingesetzt (Dateien
  als `.jfupd-new` geschrieben, alte gesichert und weg-umbenannt, Neustart über
  `plat::restart_self`). Die neue Version läuft auf Probe bis `update::healthy()`; sonst stellt
  der nächste Start die alte wieder her und sperrt die Version. Arten `exe`, `bundle` (Programm
  mit Modulen) und `package` (Installer, nur geprüft bereitgestellt).
  `tools/update_manifest.py` (Ed25519 in reinem Python) bzw. `package.py --update` schreiben
  und signieren den Kanal; der Schlüssel kommt aus Datei oder Umgebung. Getestet mit
  `apps/updatetest` gegen `tools/update_server.py`, auch mit echten Prozessen (Neustart,
  Rollback) unter Windows und Linux. Es fehlen noch: Delta-Updates, ein Wächter-Prozess für
  Versionen, die vor `startup()` abstürzen oder hängen; automatischer Health-Marker über die
  Lebenszyklus-Hooks (§7).
- **P1** · *erledigt* · Code-Signierung ([`tools/codesign.py`](../tools/codesign.py),
  [PACKAGING.md](PACKAGING.md) „Signing“): Authenticode mit signtool für Programme, Module und
  Setup (der Installer findet seine Nutzlast vor der Signatur, `uninstall.exe` ohne
  Signaturverweis); signiertes apt-Repository (`InRelease`, `Release.gpg`, `repo.gpg`) mit gpg;
  Android `--release` mit Release-Schlüssel aus der Umgebung statt Debug-Key. Ohne
  Werkzeug/Schlüssel meldet `package.py`, was fehlt (`--sign`: Fehler). Ohne echte Zertifikate
  geprüft mit `tools/sign_check.py`: selbstsigniertes Test-Zertifikat (signtool, Installation
  des signierten Setups), Wegwerf-GPG-Schlüssel (gpgv), Test-Keystore (apksigner). Es fehlen
  noch: Zeitstempel (nicht getestet), Signatur im `.deb` selbst (apt prüft sie nicht), AAB /
  Play App Signing.
- **P2** · *teilweise* · Weitere Paketformate (`package.py --formats`, [PACKAGING.md](PACKAGING.md)
  „Other formats“): **AppImage** je Stil mit eigener Runtime
  ([`apps/appimagert`](../apps/appimagert/src/main.rs): statisch, ohne libc und ohne FUSE, liest
  das SquashFS selbst (zstd/lz4), entpackt beim ersten Start nach `$XDG_CACHE_HOME/appimage-run`
  und startet AppRun über das neue `plat::process::exec`; Typ-2-Magie und `.upd_info` setzt
  `package.py`), Abbild über mksquashfs bzw. appimagetool; **Flatpak**-Manifest mit finish-args
  aus `PERMISSIONS` (Portale statt Löcher, wo plat sie nutzt), Bundle über flatpak-builder;
  **MSIX** mit AppxManifest (Identität, Logos, Dateitypen, Protokolle, StartupTask, Fähigkeiten),
  MakeAppx und signtool; **RPM**-.spec mit allen Stilen als `update-alternatives`. In MSIX meldet
  `autostart_set` jetzt `Unavailable` (HKCU ist dort virtualisiert). Geprüft mit
  [`tools/pkg_check.py`](../tools/pkg_check.py) (die Suite ruft `--quick`): Validatoren
  (desktop-file-validate, appstreamcli, MakeAppx), Runtime gegen mksquashfs-Abbilder, Template als
  AppImage und im Flatpak-Sandkasten gestartet, MSIX mit Test-Zertifikat signiert.
  Seit 2026-10-30 ([UPDATES.md](UPDATES.md) „Packages“): **Updates über `lib/update`** je nach
  Installationsart (`update::install` = `plat::pkg::packaged()`): ein AppImage ersetzt seine
  `.AppImage`-Datei durch den `appimage`-Eintrag des Kanals (neben ihr kopiert, geprüft,
  atomar umbenannt; Probelauf, Rollback, Neustart über die Datei), ein schreibgeschützter
  Ordner meldet `Error::ReadOnly`; ein Flatpak prüft und installiert über das Flatpak-Portal
  (UpdateMonitor über den eigenen D-Bus-Client, `Update` mit Fortschritt, `Spawn` der neuen
  Version), ohne Portal `Check::Managed(Flatpak)`; MSIX erkennt die Paketidentität und meldet
  über WinRT (rohes COM, `Package.GetAppInstallerInfo` / `CheckUpdateAvailabilityAsync`)
  `Check::Managed(AppInstaller | Msix)`, `package.py` schreibt die `.appinstaller`-Datei
  (UpdateSettings OnLaunch, Hintergrundprüfung; PACKAGE `appinstaller_url=`). **Signaturen**:
  AppImages mit GPG in `.sha256_sig` / `.sig_key` wie `appimagetool --sign` (die Runtime hat
  die Abschnitte), `lib/update` prüft sie mit lib/crypto (OpenPGP v4: RSA, ECDSA, Ed25519) und
  nimmt bei einem signierten AppImage nur Updates mit einem Schlüssel aus dessen Block;
  Flatpak-Repository (`flatpak/repo`, bleibt zwischen Läufen) und Bundle GPG-signiert, das
  Bundle mit Schlüssel und Remote (`flatpak_repo_url=`), dazu `.gpg` und `.flatpakrepo`.
  **StartupTask aus der App**: `autostart_set` / `autostart_get` schalten im MSIX-Paket die
  StartupTask über WinRT (`GetAsync`, `RequestEnableAsync`, `Disable`, `State`; MTA-Thread);
  `msix_alias=` gibt dem Paket einen Ausführungsalias. **Installation im Test**
  (`pkg_check.py --install`): updatetest als Flatpak aus signiertem Repository mit
  `flatpak --user` in ein temporäres HOME installiert und über das Portal auf 2.0.0
  aktualisiert; als MSIX im (schon aktiven) Entwicklermodus registriert, StartupTask an und
  aus, wieder entfernt; `updatetest --test apply` aktualisiert ein echtes AppImage
  (appimagert) selbst und rollt zurück; `pkg_check --quick` prüft die AppImage-Signatur mit
  gpgv (Wegwerf-Schlüssel). Es fehlen noch: ein gebautes und signiertes RPM (rpmbuild und
  rpmsign fehlen im Testsystem: nur .spec und Tarball), AAB für Google Play (bundletool fehlt;
  die Schritte stehen in PACKAGING.md), die Installation eines signierten `.msix` (braucht ein
  vertrauenswürdiges Zertifikat) und ein Update über App Installer von einem Webserver,
  Rollback eines Flatpak-Updates aus der App (nur `flatpak update --commit=`), Delta-Updates
  für AppImages (zsync); später Notarisierung für macOS.
- **P2** · *erledigt* · Versionsverwaltung (2026-10-20, [VERSIONING.md](VERSIONING.md)): die
  Library hat eine Version (`lib/VERSION`, `ui::VERSION`), jede App ihre eigene (`version=` in
  `PACKAGE`, im Code `rt::app_version!()`, auch für `update::Config`); SemVer-Regeln,
  `build_rs.py api-diff` und `release`, `CHANGELOG.md` (Details in Abschnitt 12).

## 11. Barrierefreiheit

Basis vorhanden: `sem()`-Records (semantischer Widget-Baum), Fokusrahmen, Mnemonics. Seit
2026-10-17 der Barrierefreiheits-Baum für Screenreader: [`ui/a11y.rs`](../lib/ui/a11y.rs) baut
aus den Records jedes Frames Fenster → Knoten mit Rolle, Name, Zustand, Wert und Rechteck,
[`plat/a11y.rs`](../lib/plat/a11y.rs) veröffentlicht ihn, leitet Ereignisse aus den
Unterschieden ab und nimmt Aktionen entgegen, die der nächste Pass über das normale
Widget-Verhalten ausführt ([GUIDE.md](GUIDE.md), Abschnitt 19).

- **P1** · *erledigt* · Die Records abbilden auf UIA (Windows), AT-SPI (Linux, D-Bus),
  `AccessibilityNodeInfo` (Android) und einen ARIA-Schattenbaum im DOM (Web).
  Linux über AT-SPI2 ([`plat/linux_atspi.rs`](../lib/plat/linux_atspi.rs):
  Accessibility-Bus, Registry-Embed, Accessible / Component / Action / Value / Text /
  EditableText, Ereignisse für Fokus, Zustände, Namen, Werte, Text und Kinder) und Windows
  über UI Automation ([`plat/win_uia.rs`](../lib/plat/win_uia.rs): Provider für
  `WM_GETOBJECT`, Fragment-Baum, Invoke / Toggle / Value / RangeValue / SelectionItem /
  ExpandCollapse / Text / Text2, Fokus-, Eigenschafts-, Text- und Strukturereignisse).
  Seit 2026-10-19 Browser und Android: beide Hosts halten einen Spiegel des Baums, den die
  Library nach jedem Frame mit den Unterschieden füttert
  ([`plat/a11y_wire.rs`](../lib/plat/a11y_wire.rs): neue / geänderte Knoten, Reihenfolge bei
  Strukturänderungen, Ereignisse; [`plat/web_a11y.rs`](../lib/plat/web_a11y.rs): Bridge,
  `jfgui_a11y` / `jfgui_a11y_act`). Web ([`web/a11y.js`](../web/a11y.js)): unsichtbare
  Elemente über dem Canvas an den Knotenrechtecken mit ARIA-Rollen, Namen, Zuständen und
  Werten, echte `<input>` / `<textarea>` mit Text und Auswahl, `<input type=range>` für
  Slider; der DOM-Fokus folgt dem App-Fokus, sobald Tastatur oder Screenreader steuern (ein
  Zeiger gibt die Tastatur an das versteckte `#input` zurück); Klick, Fokus, Wert, Text und
  Auswahl aus dem DOM gehen als `a11y::Act` zurück; Updates laufen vom Worker als
  Service-Anfrage 11 zur Seite; `?a11y=0` schaltet ab. Android
  ([`android/GalleryAccessibility.java`](../android/GalleryAccessibility.java)):
  `AccessibilityNodeProvider` mit virtuellen Views (Klassen, Text, Hinweis, Zustände,
  `RangeInfo`, Auswahl, Bildschirm-Rechtecke), Aktionen Klick / Fokus / Accessibility-Fokus /
  Fortschritt setzen / Scrollen / Text setzen / Auswahl, Explore-by-Touch (Hover), Ereignisse
  für Fokus, Text, Auswahl, Zustand, Wert, Struktur und Dialoge; an- und ausgeschaltet mit
  dem Accessibility-Schalter des Systems. Tests: `plattest --test a11y` (beide Suites, auch
  das Update-Format), `tools/platshared/atspi_bus.py` (Fake-Bus und echtes at-spi2-core über
  libatspi), `plattest --test uia` (IUIAutomation, von Hand),
  `apps/androidGallery/tests/a11y_web.mjs` (Chrome headless über das lokale Playwright:
  Chromiums eigener Accessibility-Baum per DevTools-Protokoll, Klicks, Slider, Tab-Fokus,
  Tippen, Auswahl, Ersetzung, Zeiger, `?a11y=0`; 33 Prüfungen, seit 2026-10-22 mit
  Überschriften 36) und `GalleryA11yInstrumentation` (x86_64-Emulator, Android 15 / API 35:
  über UiAutomation, die Client-Seite von TalkBack – Baum, Aktionen, Ereignisse,
  Accessibility-Fokus, Hover mit Touch-Exploration; 30 Prüfungen, seit 2026-10-22 31; dazu
  `uiautomator dump`). Von Hand geprüft
  (2026-10-19): der Schattenbaum im eingebauten Browser der Desktop-App (Baum, Klicks,
  Slider, Fokus, Text). Offen: mit echten Screenreadern (Orca, Narrator, NVDA, JAWS,
  VoiceOver, TalkBack) noch nicht ausprobiert – auf dem vorhandenen Emulator-Image ist
  TalkBack nicht installiert (bräuchte ein Google-APIs-Image oder die TalkBack-APK);
  Touch-Exploration mobiler Browser über den Schattenbaum (der keine Zeiger-Ereignisse
  annimmt) ungetestet; IME-Kandidatenfenster liegt bei Tastaturfokus im Schatten-Textfeld nur
  ungefähr am Caret (Zeilenhöhe übernommen, Spalte nicht); Live-Regionen für Meldungen gibt es
  nicht (der Baum kennt keine).
- **P2** · *erledigt* · Überschriften (2026-10-22): `K_HEADING`-Records (die Überschriften des
  Markdown-/HTML-Betrachters, neu `ui.heading(level, style, text)` für Abschnittstitel) werden
  `Role::Heading` mit Ebene (`Node::value`, `Node::level()`; vorher eine Beschriftung), damit
  die Überschriften-Navigation der Screenreader (H / 1–6 in NVDA, JAWS, Orca, Narrator,
  TalkBack) sie findet. UIA: Steuerelementtyp Text mit `HeadingLevel1`–`9`, dazu AriaRole
  `heading` und AriaProperties `level=N`, Eigenschaftsereignis bei neuer Ebene; AT-SPI2: Rolle
  `heading` mit Objektattribut `level:N` (`GetAttributes`, `object:attributes-changed`); Web:
  `role="heading"` mit `aria-level` im Schattenbaum; Android: `setHeading(true)` ab API 28,
  darunter (API 26 / 27) das Heading-Flag einer `CollectionItemInfo` (Android kennt keine
  Ebene). Ein Textfeld, Slider usw. direkt unter einer Überschrift nimmt wie bei einem Text
  deren Namen. Die Abschnittstitel der androidGallery sind Überschriften. Tests:
  `plattest --test a11y` (Rolle, Ebene, Diff, Rollennummer im Update-Format), `--test uia`
  (HeadingLevel über IUIAutomation), `atspi_bus.py` (Fake-Bus und libatspi: Rolle, `level:2`),
  `a11y_web.mjs` (Chromiums Baum: heading, level 2), `GalleryA11yInstrumentation`
  (`isHeading()`), `mdviewtest --test unit` (die Überschriften des Betrachters im Baum); am
  2026-10-22 alle grün (`--test a11y` 56, `--test uia` 50, `atspi_bus.py --real` 78,
  `a11y_web.mjs` 36, `GalleryA11yInstrumentation` 31 auf dem API-35-Emulator, `--test unit`
  152). Offen:
  Überschriften im Dokument des Rich-Text-Editors (ein Textfeld: bräuchte Text-Attribute, UIA
  `StyleId_Heading1`… / AT-SPI-Textattribute), `nav_section` (Gruppentitel der Navigation, als
  Text gelassen: Skripte wählen ihn als `text:`), die Ebene unter Android (keine API) und der
  API-26-Weg (nur auf einem API-35-Emulator getestet); mit echten Screenreadern nicht
  ausprobiert.
- **P2** · *erledigt* · Rollennamen in der UI-Sprache (2026-10-22): UIA bekam für Dialoge,
  Schalter und Überschriften fest „Dialog“, „Umschalter“, „Überschrift“ als
  `LocalizedControlType`, AT-SPI2 für jede Rolle englisch („push button“) als
  `GetLocalizedRoleName`. Jetzt hält `plat::a11y::ROLE_TEXTS` die Namen aller Rollen (dazu
  Fenster, Anwendung, unbekannt) deutsch als Schlüssel; ui reicht der Plattform beim ersten
  Frame `i18n::tr` (`plat::a11y::set_translator` – plat darf ui nicht kennen), `role_name`
  liefert sie in der UI-Sprache und folgt einem Sprachwechsel sofort; die Texte stehen in
  `LIB_TEXTS` in allen neun Sprachen (Englisch wie AT-SPI sie nennt). UIA nennt die übrigen
  Steuerelementtypen weiter selbst (in der Sprache des Systems); `GetRoleName` bleibt englisch.
  Web (ARIA-Rollen, die der Browser benennt) und Android (Klassennamen, die TalkBack benennt)
  hatten keine festen Texte. Tests: `plattest --test a11y` (deutsch, englisch nach Wechsel),
  `--test uia` (`LocalizedControlType` von Schalter und Überschrift deutsch, nach Wechsel
  englisch und französisch, eine Schaltfläche behält den von UIA), `atspi_bus.py` (ein zweiter
  Lauf mit `--lang en`), `i18ntest` (jeder Rollenname ein Bibliothekstext, in de / en / fr / he);
  am 2026-10-22 grün: `--test a11y` 59, `--test uia` 54, `atspi_bus.py --real` 136, `i18ntest`
  2514 (Windows und Linux). Offen: `web/index.html` hat fest `lang="de"` (die Seite folgt nicht der UI-Sprache); weitere
  feste deutsche Texte in plat (Titel der Linux-Dateidialoge über das Portal, Fehlermeldungen von
  Diensten, Zertifikaten, Prozessen) laufen noch nicht über eine Übersetzung.
- **P1** · *erledigt* · Theme mit hohem Kontrast ([`ui/theme.rs`](../lib/ui/theme.rs)
  `contrast_tokens`): alle Tokens aus dem Kontrastschema – unter Windows die Systemfarben,
  sonst Weiß auf Schwarz bzw. Schwarz auf Weiß –, deckende Flächen, Ränder in Textfarbe,
  Akzente in der Hervorhebungsfarbe, Links in der Linkfarbe; folgt dem System
  (`SPI_GETHIGHCONTRAST`, Portal `contrast`, GNOME `high-contrast`) oder `--contrast high` /
  `ui.set_contrast`.
- **P2** · *erledigt* · „Animationen reduzieren“ folgt dem System, Textskalierung getrennt von
  der UI-Skalierung (`ui.set_text_scale`, `--text-scale`, System-Wert). Cursorposition für
  Bildschirmlupen (2026-10-18): Textfelder melden ihren Caret (`ime_pos` →
  `Node::caret_rect`, Auswahl `Node::anchor`, `char_rect` / `offset_at`: am Caret exakt,
  daneben geschätzt). Windows: versteckter System-Caret im Fenster mit der Tastatur (vorher
  immer im Hauptfenster; Lupe, ZoomText über `GetGUIThreadInfo` und die Caret-Ereignisse),
  UIA Text- / Text2-Pattern ([`plat/win_uia_text.rs`](../lib/plat/win_uia_text.rs): Bereiche,
  `GetCaretRange`, Auswahl, `Select`), Ereignisse `TextSelectionChanged` / `TextChanged`.
  Linux: `CaretOffset`, `GetCharacterExtents` in Bildschirmkoordinaten,
  `object:text-caret-moved` auch beim Fokuswechsel ins Textfeld, `SetCaretOffset` /
  `SetSelection` / `GetSelection`. Aktion `a11y::Act::Select`. Tests: `plattest --test a11y`
  (headless), `--test uia` und `--test caret` (Windows, echtes Fenster: System-Caret und
  TextPattern2 stimmen überein und folgen), `tools/platshared/atspi_bus.py` (Fake-Bus und
  `--real` mit libatspi). Offen: Zeichenrechtecke abseits des Carets nur geschätzt
  (umbrochene Zeilen unbekannt); mit Windows-Lupe, NVDA, Orca und der GNOME-Lupe noch nicht
  von Hand ausprobiert. Browser / Android: das Schatten-Textfeld bzw. die virtuelle View trägt
  Text und Auswahl, das Caret-Rechteck nur indirekt (Browser: über die Lage des Feldes).
- **P2** · *erledigt* · Vollständige Tastaturbedienung (2026-10-20,
  [`ui/kbnav.rs`](../lib/ui/kbnav.rs), [GUIDE.md](GUIDE.md) Abschnitt 27). Vorher: Tab /
  Umschalt+Tab über alle Fokus-Boxen, Fokusrahmen, Menüleiste mit Alt / F10 / Mnemonics,
  Beschleuniger, Listen-Tasten. Neu: **Fokusgruppen** (ein Tab-Stopp, Pfeile innen, Pos1 / Ende;
  Radios einer Variablen mit Auswahl, die dem Fokus folgt, Werkzeugknöpfe einer Variablen,
  Farbfelder einer Box, `focus_group_begin` für Werkzeugleisten und Knopfraster; eine Zeile oder
  Spalte läuft um, ein Raster geht zum nächsten Nachbarn), **Bereiche** und **Fenster** (F6 /
  Umschalt+F6 über die Bereiche eines Fensters – Dock-Gruppen, Dokumentbereich, beide Seiten
  einer Split-Ansicht, `focus_pane_begin` – und weiter zum nächsten Fenster; Strg+F6 direkt zum
  nächsten Fenster; Toolfenster leihen sich dann die Tasten des Hauptfensters bis Esc, F6 oder
  Klick; Tab, F6 und Pfeile in Gruppen bleiben im Toolfenster statt an den Besitzer zu gehen),
  **Splitter** per F8 (Split-Ansicht, Dock-Seiten und -Gruppen; Pfeile 8 DIP, Umschalt 1 DIP,
  Pos1 / Ende, Enter / Esc zurück; mit Datensatz „Teiler“), **Menütaste / Umschalt+F10** überall
  (ohne `context_menu` als Rechtsklick des fokussierten Widgets, `menu_popup` öffnet dann am
  Widget; in Listen, Rastern und Bäumen für die ausgewählte Zeile), **Listen**: Enter =
  Doppelklick, Leertaste = Kontrollkästchen der Zeile, `LF_REORDER` mit Strg+Pfeil / Strg+Pos1 /
  Strg+Ende, Widgets in Zeilen nur in der ausgewählten Zeile als Tab-Stopp (Raster und Bäume:
  Leertaste / Enter gingen vorher im Fokus-Verhalten verloren); **Fokus**: Dialogfenster
  starten auf dem ersten Steuerelement (Esc schließt trotzdem sofort), Tab nach einem
  verschwundenen Fokus-Widget geht an seiner Stelle weiter, Kontrollkästchen / Radios / Schalter
  nehmen nur die Leertaste (Enter gehört der Standardschaltfläche), die Tab-Stopps eines
  Bereichs bleiben zusammen (Dock: Tab-Leiste, Knöpfe, Inhalt), Strg+Tab bleibt der App;
  Farbfelder und die Teile des Farbwählers (Spektrum, Farbton, Deckkraft) sind fokussierbar.
  PaintCraft: Ebenenfenster (Pfeile wählen, Strg+Auf / Strg+Ab / Strg+Pos1 / Strg+Ende
  verschieben, Leertaste Sichtbarkeit, Enter Eigenschaften mit Deckkraft, Menütaste Ebenenmenü,
  Esc zurück), Werkzeug-Raster, Farbpalette (16 × 6 mit Pfeilen, Menütaste = Sekundärfarbe),
  Primär- / Sekundärfarbe, Bild-Tabs, Titel- und Werkzeugleiste als Gruppen (Haupt-Tab-Ring
  18 statt 30 Stopps), Strg+F6 durch Werkzeuge / Verlauf / Ebenen / Farben (F5 – F8 bleiben
  paint.net-Fensterschalter). Werkzeug `tools/kbwalk.py` (Tab-Ring per Skript abgehen), Dump mit
  `"keys"` / Fenster-`"focus"`, Skript `expect window ID keys`. Tests: `gallery/tests/keyboard.uis`,
  `PaintCraft/tests/keyboard.uis`, `docktest/tests/kbnav.uis`. Offen: Zugriffstasten
  (Alt+Buchstabe) für Schaltflächen und Beschriftungen in Dialogen (heute nur Menüs);
  Toolfenster und Dialogfenster mit Bibliotheksrahmen per Tastatur verschieben / in der Größe
  ändern (Systemrahmen: Alt+Leertaste des Systems); der Schließen-Knopf der Bild-Tabs (Strg+W
  reicht); mit echten Fenstern unter Windows / X11 / Wayland nur headless geprüft (das Ausleihen
  der Tasten durch Toolfenster ist dort derselbe Weg wie beim Klick, U3).

## 12. Entwickler-Erlebnis

- **P2** · *fehlt* · Cargo-Integration bzw. Veröffentlichung als Crates; heute baut nur
  `build_rs.py` mit `rustc`, fremde Crates sind schwer einzubinden.
- **P2** · *erledigt* · Projekt-Generator (`build_rs.py new NAME`), stabile API mit SemVer,
  Changelog (2026-10-20). `python build_rs.py new NAME --kind window|console|tool|service
  [--style S] [--title T]` ([`tools/scaffold.py`](../tools/scaffold.py)) legt `apps/NAME` an:
  `src/main.rs` (Fenster mit Befehlstabelle, Menü, Info-Dialog und Statusleiste; Konsole mit
  `--check`; Werkzeug als Fenster + Kommandozeilenprogramm in `BINS` + app-lokale Crate; Dienst
  mit Arbeitsschleife, `plat::service` und `--once`), `TARGETS`, `STYLE`, `PERMISSIONS` (nötige
  Regeln aktiv, weitere als Kommentar), `PACKAGE` (`version=0.1.0`, `app_id` und `homepage` aus
  dem Git-Remote, z. B. `io.github.<owner>.<App>`), `tests/smoke.uis`, `README.md`; verweigert
  vorhandene Namen (auch in anderer Schreibweise), ungültige Bezeichner, Crate-Namen und
  Schlüsselwörter. `new --lib NAME --deps rt,plat` legt `lib/NAME/src/lib.rs` an, trägt die
  Crate in `LIBS` und `tools/gendoc.py` ein und erzeugt API.md neu. `build_rs.py test NAME` baut
  eine App und führt nur ihre Skripte aus. Alle vier Arten unter Windows und Linux gebaut und
  getestet; `apps/scaffoldtest` ist die Ausgabe der Art `tool` und läuft in der Suite mit
  (`tools/tests/test_devkit.py` prüft, dass der Generator genau sie erzeugt). Versionen
  ([VERSIONING.md](VERSIONING.md)): eine Bibliotheksversion in `lib/VERSION` (`rt::VERSION`,
  `plat::VERSION`, `ui::VERSION`, zur Übersetzungszeit als SemVer geprüft), die App-Version
  bleibt `version=` in `PACKAGE` und kommt als `rt::app_version!()` in jedes Programm der App;
  SemVer-Regeln für die öffentliche API (was öffentlich ist, was welche Stelle erhöht,
  0.x wie bei Cargo, Abkündigung mit `#[deprecated]`). `build_rs.py api-diff`
  ([`tools/apidiff.py`](../tools/apidiff.py)) vergleicht die öffentlichen Items (wie in API.md:
  Pfade über `pub use`, Signaturen ohne Parameternamen, Felder, Varianten, Trait-Mitglieder,
  Derives) mit dem Schnappschuss der letzten Version (`docs/api/0.1.0.txt`) und meldet
  Entferntes, geänderte Signaturen, neue Varianten erschöpfender Enums, neue Pflichtmethoden
  öffentlicher Traits als inkompatibel; die Suite zeigt eine Zusammenfassung. `CHANGELOG.md`
  (Keep a Changelog, 0.1.0 aus der Git-Historie nach Roadmap-Bereichen), `build_rs.py changelog`
  fügt Einträge an, `build_rs.py release X.Y.Z` schneidet die Version (Changelog,
  `lib/VERSION`, Schnappschuss; verweigert zu kleine Sprünge). Es fehlen noch: Prüfung der
  Nicht-Rust-Verträge (`PERMISSIONS`-Syntax, `PACKAGE`-Schlüssel, Skriptsprache) bei einer
  Version, Git-Tags und Veröffentlichung (bewusst Handarbeit), eine Versionsprüfung beim
  Bauen fremder Apps gegen eine Mindestversion der Library.
- **P2** · *teilweise* · Website und Dokumentation für die Library. Die Website liegt im eigenen
  Repository [JFLibrary/jflibWebsite](https://github.com/JFLibrary/jflibWebsite): Startseite,
  Features und Apps von Hand gepflegt, ein Workflow baut und veröffentlicht sie, vorerst als
  Vorschau, mit Docs und Galerie aus dem JFLib-Commit in ihrer `jflib.lock`. Hier bleibt der
  Generator der Docs (2026-10-21, seit 2026-11-02 nur noch die Docs,
  [`tools/site.py`](../tools/site.py), nur Python-Standardbibliothek), denn seine Prüfung läuft in
  jeder Suite und er liest die Dokumente von hier: `python build_rs.py site [--out DIR]` schreibt
  sie nach `build/site/`, der Build der Website legt sie in ihren Ordner `docs/`. Kopfleiste, Fuß,
  Farben und Schriften wie auf der Website, die Links dorthin und die Schriften liegen einen Ordner
  höher; ohne Website gelten die Systemschriften. Eine schlichte Startseite aus der Tabelle `DOCS`
  (Kacheln für Entwicklerhandbuch, API-Referenz, Changelog und Roadmap, darunter die übrigen
  Anleitungen und die Apps); als Seiten README, die Dokumente aus `docs/` (ohne dieses Präfix im
  Pfad), die App-READMEs, Changelog, Roadmap (als deutsch markiert, wie alle deutschen Seiten) und
  Drittanbieter-Hinweise; GUIDE.md mit einer Seite pro Abschnitt (Vor/Zurück), API.md mit einer
  Seite pro Crate (große Crates pro Abschnitt bzw. Modul) und einem Anker für jedes Item
  (`#fn.run`, `#Ui.text`). Die GitHub-Anker der Überschriften gelten weiter, Links auf `.md`
  werden zu Seite und Anker, andere Dateien und Ordner des Repositorys zu GitHub-Links.
  Navigation an der Seite (am Telefon als Schublade), Kopfleiste mit Suche über Titel,
  Überschriften und API-Items, helles und dunkles Design (System oder Schalter, gemerkt in
  localStorage unter demselben Schlüssel wie auf der Website), Rust-Code farbig, keine fremden
  Schriften oder CDNs. Der Markdown-Konverter
  kann genau das, was die Dokumente nutzen (Tabellen, Code-Blöcke auch in Listen, verschachtelte
  Listen, `<img>`, `<br>`, `<a id>`); anderes HTML erscheint als Text.
  `python build_rs.py site --check` (läuft in jeder Suite, einige Sekunden) baut in einen
  temporären Ordner und prüft interne Links und Anker, Bilder, Links auf Repository-Dateien
  (auch deren Anker), die HTML-Verschachtelung, Titel, Beschreibung und Sprache jeder Seite,
  dass kein lokaler Pfad in der Ausgabe steht und dass zwei Läufe byteweise gleich sind. Die
  Website selbst braucht sie nicht: Was den Ordner verlässt, muss eine der bekannten Seiten und
  Schriften der Website aus der richtigen Tiefe sein, und jede Seite muss alle diese Seiten
  verlinken. Es fehlt der Start auf jflib.org (bisher die Vorschau mit `--preview`), dazu wahlweise
  eine Fassung der Docs pro Release.
- **P3** · *erledigt* · Hot-Reload, Live-Inspector bzw. Debug-Overlay (`--dump` als Basis).
  Live-Inspector erledigt (2026-10-20, [GUIDE.md §30](GUIDE.md), `lib/ui/inspect.rs`): aus
  ohne Kosten und ohne Einfluss auf die Bilder (byteweise gleich), an mit `--inspect`,
  `jfgui_INSPECT=1` (nur Tastenkürzel) oder `ui.inspect_enable` / `ui.inspect_show`, umgeschaltet
  mit Strg+Umschalt+I und F12 (`ui.inspect_keys`). Overlay in allen Fenstern der App: Widget unter
  dem Zeiger mit Rechteck und Etikett (Art, Kennung hex mit dem Namen aus `ui.id`, Beschriftung,
  Größe, Zustand), Auswahl, wahlweise alle Layout-Boxen, Tab-Reihenfolge und die neu gezeichneten
  Rechtecke der letzten Bilder (verblassend); es liegt außerhalb der Befehlslisten, die
  Dirty-Regionen der App bleiben ihre eigenen, `--verify-dirty` prüft es mit. Werkzeugfenster
  „Inspektor“: Baum des aktuellen Durchgangs (semantische Einträge in ihren Layout-Boxen,
  einklappbar, Auswahl hebt in der App hervor), Eigenschaften (Rechteck in DIP und px, Kennung,
  Art, Beschriftung, Wert/Min/Max, Zustand, Ebene, Fenster), Skript-Selektor (`kind:"Label"` /
  `#id`) mit Kopieren und Strg+C, Bildstatistik (Durchgänge, Aufbau- und Zeichenzeit,
  neu gezeichnete Fläche, Zeichenbefehle, Glyphen-Cache), Theme-Farben, Auswählen per Klick
  (der Klick erreicht die App nicht, Esc beendet). Das eigene Fenster fehlt in Baum, Overlay und
  Auswahl; es stiehlt keinen Fokus. Skriptbefehle `inspect …` (u. a. `expect same` / `idle`
  für „aus ändert nichts“), Tests `apps/gallery/tests/inspect.uis` und `inspect_rtl.uis`
  (Windows und Linux, auch mit `--verify-dirty`). Bearbeiten im Inspektor und
  Hot-Reload: Stufen 1 bis 3 des nächsten Eintrags erledigt (2026-10-26), Stufe 4 (Quelltext
  öffnen) am 2026-10-30.
- **P2** · *erledigt* · Hot-Reload und beschreibbarer Inspektor („Live-Edit“, wie das F12-Menü
  eines Browsers), als Debug-Variante. Festgelegt am 2026-10-25: (a) Eine Art Hot-Reload: Code
  ändern, die laufende App zeigt die Änderung; die Elemente bleiben gebauter Rust-Code, nichts
  wird zur Laufzeit beschrieben oder interpretiert. (b) Nur als Debug-Variante und nur wenn
  möglich: im Entwicklungs-Build (Standard von `build_rs.py`), nicht in `--release`. (c) Es wird
  nichts umgebaut, damit der Inspektor veränderlicher wird: keine neue Pflicht-API in den Apps,
  keine vorgeschriebene Zustandsstruktur, kein Plugin-Umbau. Grundgrenze: immediate-mode, die
  Werte von Slider, Häkchen und Textfeld gehören der App, der Inspektor schreibt sie nicht
  direkt. Stufen, jede einzeln nützlich: (1) Hot-Reload (`build_rs.py watch NAME`): beobachtet
  die Quellen (Dateibeobachter `lib/plat/watch.rs` prüfen), baut beim Speichern inkrementell und
  startet die App neu; wiederhergestellt werden Fensterposition und -größe, Seite, Skalierung,
  Stil und der Inspektor mit seiner Auswahl; den App-Zustand holt das Abspielen des mit
  `--log-events` protokollierten Eingabestroms zurück (virtuelle Uhr, wie ein `.uis`-Skript),
  ohne Änderung am App-Code, bei Abweichung startet die App frisch; schlägt der Bau fehl, läuft
  die alte Fassung weiter und der Fehler erscheint im Inspektor. (2) Werte im Inspektor ändern,
  nur was es schon gibt: Tab „Farben“ editierbar (`T_*`-Tokens mit Farbwähler), Eckenradius,
  Abstände, Höhe der Steuerelemente, Textgrößen und Schrift, Skalierung, hell/dunkel/Kontrast,
  Akzent, Stil und Sprache, über das vorhandene App-Theme (`ui.set_theme`,
  [GUIDE.md §34](GUIDE.md); `apps/themedemo` hat einen Live-Editor); das ausgewählte Widget
  bedienen (ziehen, setzen, tippen, `cmd ID`) über dieselben synthetischen Eingaben wie die
  `.uis`-Skripte (`lib/ui/auto.rs`); geänderte Werte markiert, einzeln zurücksetzbar,
  Rückgängig/Wiederholen (`Snapshot`). (3) Übernehmen: als `.theme`-Datei speichern oder die
  Änderungen als Liste kopieren; Layout und Texte ändert man im Code, das zeigt Stufe 1.
  (4) Optional Quelltext öffnen: Datei und Zeile des Widget-Aufrufs per `#[track_caller]`, nur
  im Entwicklungs-Build bei eingeschaltetem Inspektor, „Im Editor öffnen“. Bewusst nicht:
  Debug-Variablen per `ui.inspect_var`, App-Logik als nachladbares Plugin, Zustand als `Ini`
  sichern (alle verlangen Änderungen an den Apps). Bleibt wie bisher: aus kostet nichts und
  ändert kein Bild (`inspect expect same` / `idle`); Änderungen im Inspektor gelten nur für die
  laufende Sitzung, bis man sie übernimmt. Tests: Skriptbefehle `inspect set …` /
  `inspect reset`, `apps/gallery/tests/inspect*.uis`.
  Stufe 1 erledigt (2026-10-26, [GUIDE.md §30](GUIDE.md) „Hot reload“, `tools/hotreload.py`,
  `lib/ui/hotreload.rs`): `build_rs.py watch NAME [--target win|linux] [-- ARGS]` beobachtet die
  Quellen der App und aller Bibliotheks- und Stil-Crates, die sie linkt (Änderungszeiten per
  `os.scandir` je Ordner abgefragt; `lib/plat/watch.rs` ist Rust und passt nicht in das
  Python-Werkzeug), baut beim Speichern den Entwicklungs-Build und startet die App als Kopie
  `NAME.hot[.exe]` in ihrer Sitzung `build/<t>/hot/NAME` neu. Nur im Entwicklungs-Build für Windows
  und Linux (`--cfg jfgui_dev` für `ui`) und nur mit `jfgui_HOTRELOAD`: die App zeichnet ihre
  Eingaben auf (die Felder von `--log-events` mit Zeit, dazu Fenstergröße und dpi, `UIC_ACTIVE`
  und die Antworten der Zwischenablage); der nächste Start spielt sie vor dem ersten Warten ab
  (virtuelle Uhr: Timer zu ihren Fristen, Animationen springen), Zwischenablage, Dateidialoge,
  Töne und andere Programme des Systems bleiben dabei unberührt. Prüfung: jedes Drücken, Rad,
  Loslassen, jede Taste und jeder Text muss dasselbe Widget erreichen wie bei der Aufnahme, sonst
  „diverged“, Exit-Code 3 und frischer Start; Eingaben von außen (Ablegen aus anderen Programmen,
  der Dateidialog des Systems, Ziehen hinaus) machen das Protokoll unabspielbar. Daneben bleiben
  Fensterposition und -größe (`window.ini` über `jfgui_STATE`), Stil, Textskalierung und der
  Inspektor mit Reiter, Optionen und Auswahl (Skript-Selektor) erhalten (`carry.ini`), auch bei
  frischem Start. Schlägt der Bau fehl, läuft die alte Fassung weiter und der Fehler steht oben im
  Inspektor („Bau fehlgeschlagen“), der sich dafür öffnet. Tests: `tools/tests/test_hotreload.py`
  (der Beobachter mit einem Ersatzprogramm, läuft in der Suite; eine vorübergehende App gebaut,
  aufgezeichnet, abgespielt, abgewichen, Bau gescheitert, headless auf Windows und Linux; die
  Fensterschleife unter Windows auf einem eigenen Desktop, nie auf dem Bildschirm). Grenze: was das
  Abspielen nicht kennt (Dateien, Netz, Zeitpunkte von Hintergrundaufgaben, Agenten-Aktionen, die
  echte Uhr), kann nach dem Neustart abweichen.
  Stufen 2 und 3 *erledigt* (2026-10-26, [`ui/inspect_edit.rs`](../lib/ui/inspect_edit.rs),
  [GUIDE.md §30](GUIDE.md)): nur im Entwicklungs-Build (`build_rs.py` setzt dort
  `--cfg jfgui_dev`; in `--release` bleibt der Inspektor nur lesend). Tab „Farben“ editierbar
  (Hex-Feld und Farbwähler, die Farben des Modus in Gebrauch; die Zeile von `T_ACCENT` setzt den
  Akzent, aus dem der Stil seine Abstufungen ableitet), neuer Tab „Darstellung“: Stil,
  hell/dunkel/hoher Kontrast, Akzent, Sprache, Skalierung des Hauptfensters, Textskalierung,
  Eckenradius, Abstände, Höhe der Steuerelemente, Schriftfamilie, Textgrößen; Theme-Werte über
  `ui.set_theme` über dem App-Theme, der Rest über die vorhandenen Aufrufe. Geänderte Werte
  markiert, einzeln zurücksetzbar, „Alles zurücksetzen“, Rückgängig/Wiederholen (Leiste,
  Strg+Z/Strg+Y; `History` mit `Snapshot`-Schritten, ein Ziehen ist ein Schritt); das
  Werkzeugfenster selbst bleibt im Aussehen des Stils, damit es bedienbar bleibt. „Bedienen“
  (Tab „Widgets“): Klicken, Ziehen um dx/dy, Wert eines Schiebereglers (wie ein Screenreader
  ihn setzt), Text tippen, `cmd ID` -- als synthetische Ereignisse in der Ereignisschlange, mit
  der passenden Skriptzeile. Übernehmen: „Als Theme speichern“ (das App-Theme mit den
  Änderungen; Schriftdateien relativ zur Theme-Datei), „Liste kopieren“ („Das hast du
  geändert“: Theme-Zeilen, der Rest als Code-Zeilen). Skriptbefehle `inspect set|reset|undo|
  redo|save|list|do …`, `inspect expect changes|value|list|undo|redo|message`; Tests
  `apps/gallery/tests/inspect_edit.uis`, `inspect_edit_rtl.uis` (gespiegelt, 150 %),
  `apps/themedemo/tests/inspect_edit.uis` (die gelinkten Stile, Änderungen über einem
  App-Theme), Windows und Linux, auch mit `--verify-dirty`.
  Stufe 4 *erledigt* (2026-10-30, [`ui/inspect_src.rs`](../lib/ui/inspect_src.rs),
  [GUIDE.md §30](GUIDE.md) „Sources“): nur im Entwicklungs-Build. Die öffentlichen
  Widget-Aufrufe der Bibliothek (158, von `ui.button`, `ui.textbox`, `ui.slider`, `ui.combobox`,
  `ui.list_item`, `ui.box_begin` bis `ui.dialog_buttons`, dazu `ui.sem`) tragen
  `#[cfg_attr(jfgui_dev, track_caller)]` und öffnen als erste Anweisung einen Bereich, der bei
  offenem Inspektor den gerade gebauten Aufruf setzt (`Location::caller()`); ein Aufruf aus der
  Bibliothek selbst behält den umgebenden der App, so melden zusammengesetzte Widgets
  (Zahlenfeld, Kombinationsfeld, Menü- und Listenzeilen, Dialogknöpfe) die Zeile der App. Aus
  kostet es einen Flag-Test je Aufruf, nichts wird gespeichert (`inspect expect same` / `idle`
  halten); `--release` hat weder `#[track_caller]` noch Bereiche (`inspect_src_off.rs`). Tab
  „Widgets“: „Quelle: apps/x/main.rs:123“ (relativ zum Repository, wie rustc den Pfad bekommt)
  mit Kopieren und „Im Editor öffnen“: `jfgui_EDITOR` (`{file}`, `{line}`, `{col}`), sonst
  `VISUAL` / `EDITOR` (bekannte Editoren mit Zeile), sonst gefunden: CLion, VS Code; die Datei
  absolut unter `jfgui_SRC`, dem Ordner über `build/` oder dem Arbeitsordner. Gestartet wird
  über das neue `plat::process::launch` (eigenständig, ohne Pipes, überlebt die App und den
  Neustart durch Hot-Reload), geprüft wie `Command::spawn` vom Manifest der App
  (`process`-Regel, `ask process` fragt, danach noch einmal öffnen): Entscheidung für die
  Entwicklungszeit, keine Ausnahme für den Inspektor, eine Ablehnung steht mit dem
  Programmnamen unter der Quelle, Kopieren bleibt. Skripte starten nie den Editor des Nutzers, nur einen mit `inspect editor` gesetzten.
  Skriptbefehle `inspect editor|open [dry]`, `inspect expect source|sources|opened|note`
  (`sources`: jeder Eintrag der App-Fenster hat eine Quelle in der App, kein Widget-Aufruf der
  Bibliothek ist unmarkiert; so auch für datagallery, docktest, diagramtest, editortest,
  termtest, officeicontest, themedemo, uitest und BackupCraft geprüft); Tests
  `apps/gallery/tests/inspect_source.uis`, `apps/audiotest/tests/inspect_perm.uis` (Manifest
  ohne `process`: abgelehnt), `apps/plattest/tests/launch.uis`, Windows und Linux, auch mit
  `--verify-dirty`.

## 13. Universelle Library: Crates außerhalb der GUI

Bestandsaufnahme vom 2026-11-21 über die Crates unter `lib/`, ohne `ui`, `plat`, `text` und die
Renderer (Abschnitte 1 bis 12) und ohne `netio`, `netpkt` und `crypto`, deren
Sicherheitsüberarbeitung läuft. Bewertet nach dem Bedarf von Apps allgemein, nicht nach dem der
JF-Apps. Die Prioritäten gelten hier so: **P1** = Sicherheitsrisiko oder Grundbaustein, den fast
jede App braucht · **P2** = wird von einer universellen Library erwartet · **P3** = Fach-Crate,
später.

Sicherheit:

- **P1** · *erledigt* (2026-11-21, U3) · `netchan`: Verschlüsselung über UDP. Paketformat Version 2: der Handschlag
  tauscht flüchtige X25519-Schlüssel (RESPONSE, ACCEPT mit einer Bestätigung der Schlüssel), danach ist jedes DATA und
  DISCONNECT mit ChaCha20-Poly1305 versiegelt, der Kopf authentisiert, die Nonce die volle Paketnummer
  ([`netchan/src/seal.rs`](../lib/netchan/src/seal.rs), [TRANSPORT.md](TRANSPORT.md) „Verschlüsselung“). Optional ein
  statischer Schlüssel des Servers, den der Client kennt (`ClientConfig::server_key`, wie Noise NK): dann kann auch
  niemand auf dem Weg den Server ersetzen. Vorwärtssicher, Schlüssel werden genullt. Geprüft in `nettest` (Mitlesen,
  jedes gekippte Byte, Fälschungen, Wiederholungen, der statische Schlüssel, ein Server in der Mitte; Fuzzing der
  versiegelten Pakete); `gametest --netsum` blieb `4118995e45c0c067`. Kosten: 94 µs Server-Zeit je ACCEPT, die Flut über
  UDP 199 statt 460 MB/s auf einem i7-1165G7. Die Fuzz-Ziele `packet` und `endpoint` für `tools/net_fuzz` gingen an die
  Sicherheits-Sitzung.
- **P1** · *erledigt* (2026-12-05, U25a bis U25e) · Fuzzing der Datei-Parser. `tools/net_fuzz.py` und
  `tools/cov_fuzz.py` decken zstd, LZ4, X.509, DNS, HTTP, TLS, die IP-Reassembly und `netpkt` ab, dazu inzwischen
  DEFLATE, zlib, gzip und Brotli (`compress`: die einmaligen Decoder, die Stream-Decoder in Stücken gegen sie und die
  Encoder in Rundreisen), `formats::json`, `formats::xml` (`Reader`, `Lenient`) und die Zeichensätze, seit 2026-11-28
  auch JPEG 2000 und JBIG2 (`img_jp2`, `img_jbig2`). U25 hat die übrigen Datei-Parser in fünf Teilen gefuzzt: jeder
  Parser bekommt in seiner Test-App eine Gruppe mit festem Seed, die in der Suite läuft
  ([`apps/codectest/fuzzkit.rs`](../apps/codectest/fuzzkit.rs): Mutationen auf Byte-Ebene und nach Format, die Zeit
  jedes Aufrufs unter 1 s, der Spitzenspeicher unter 1 GiB; `JFLIB_FUZZ_SCALE=N` für längere Läufe, `JFLIB_FUZZ_TRACE=1`
  nennt jede Eingabe vor ihrem Aufruf, `JFLIB_FUZZ_DUMP=DIR` schreibt die Seeds); gesucht wurde vorher mit libFuzzer
  (cargo-fuzz, abdeckungsgeführt, mit Debug-Assertions und Überlaufprüfung, außerhalb des Repos; Seeds wie in den Apps
  und lokale Dateien). **U25a** (archive, sheet_io, doc_io, base::ini): `codectest --archive --only fuzz` (ZIP: Bytes,
  Kopffelder nach ihrer Signatur, Datensätze vor dem Bauen geändert, je 10 000; CFB aus diagramiotests `cfbkit.rs` und
  LibreOffices .doc/.xls in Bytes und Feldern, je 8000; OPC: Teile als Text geändert und neu gepackt, 8000; was gelesen
  wird, schreibt sich und liest sich gleich zurück), `codectest --sheet --only xlsx_fuzz` (4000) und `csv_fuzz` (6000),
  jfWord `--self-test-fuzz`, auch Teil von `--self-test` (RTF und HTML der Zwischenablage, DOCX als Modell und als
  `DocxFile`, Literaturlisten, Fragment, Quellenbibliothek: 10 600; was ein Leser liefert, geht durch alle Writer und
  zurück), coretest `ini` (6000, mit den Zusagen von `ini.rs`: der geschriebene Text liest sich als dieselben Einträge,
  `get` nach `set`, die Einstellungen im Schema). Seeds: die eigenen Writer, handgeschriebene Eingaben und Dateien von
  LibreOffice aus synthetischem Text (`apps/codectest/fixtures/lo`, `apps/jfWord/fixtures/lo`). libFuzzer: 12 Ziele je
  30 min (RTF und HTML eine Stunde, ZIP nach dem Fix noch einmal 30 min), zusammen rund 7 CPU-Stunden und 48 Mio. Läufe
  (von 0,43 Mio. bei HTML bis 11,8 Mio. bei der Quellenbibliothek). Gefunden und behoben: ein ZIP64-Locator nahe dem
  Ende von u64 ließ `archive::read` beim Suchen des Endsatzes überlaufen (Panic mit Überlaufprüfung, wie im Debug-Build
  eines Nutzers der Library; Test `codectest --archive` `zip64/locator_u64_end`, der ohne den Fix mit Überlaufprüfung
  abbricht). Alle neuen Gruppen laufen auch mit Überlaufprüfung (`CARGO_PROFILE_DEV_OVERFLOW_CHECKS=true`) durch.
  **U25b** (die Bild-Decoder): `codectest --fuzz` (`img_fuzz.rs`, in der Suite über `tests/fuzz.uis`; `--fuzz-file NAME
  DATEI [--maxpx N] [--maxmem M]` für einen Fund): PNG, JPEG, BMP, GIF, TIFF, TGA, DDS, WebP, AVIF, HEIF, JPEG XL, JPEG XR, PDN und
  PSD, jede Datei durch die Decode-Funktion ihres Codecs (bis zu vier Frames, ICC, EXIF und XMP kopiert, gerade und
  vormultipliziert), `probe` und `img_core::io::decode_ex` unter 2^22 Pixeln und 256 MiB, dazu `exif` und die ICC-Leser;
  Seeds aus jedem Encoder in allen Optionen, die er kennt, aus `fixtures/` und handgebaute BMPs (OS/2, Bitfields, RLE8,
  RLE4, 1 Bit, V5), TGAs (Palette, RLE, Grau) und PSDs; mutiert in Bytes, an Ort und Stelle (die Größen von Boxen,
  Chunks und Segmenten bleiben stimmig) und nach Format (ein PNG-Chunk mit neuer CRC, die Bilddaten eines PNG entpackt,
  geändert und neu gepackt, TIFF-Verzeichniseinträge): 58 000 Eingaben in rund 11 s. libFuzzer: 17 Ziele (jeder Codec,
  `exif`, `icc`, `decode_ex` auf allem) je 20 bis 60 min, zusammen rund 11 CPU-Stunden und 27,5 Mio. Läufe (von 0,1 Mio.
  bei JPEG XR und PDN bis 6,4 Mio. bei BMP). Gefunden und behoben: `img_core::io::core_decode` (PNG, JPEG, BMP, GIF)
  rechnete `w * h * 4` auch für einen Kopf, den `dims_check` schon mit `ERR_DIMS` abgelehnt hatte: mit Speicherbudget
  kam `ERR_LIMIT` statt `ERR_DIMS`, bei 2^32 - 1 × 2^32 - 1 lief das Produkt über (Test `codectest --limits` „core“,
  schlägt ohne den Fix fehl); `img_jxl` erlaubte ein ICC-Profil von 256 MiB, und 229 Byte, deren Histogramm jedes
  Profilbyte in null Bits kodiert, ließen schon `probe` 256 MiB anlegen und 3 bis 4 s rechnen; jetzt höchstens 16 MiB
  (Test `--hostile` `jxl_icc`, ohne den Fix 3 s); `img_jp2`s Prüfung gegen `ImgDec::maxmem` lief bei Köpfen nahe 2^32
  über (Panic mit Überlaufprüfung; Test `--hostile` `jp2_mem/huge`; die Ziele von `net_fuzz` setzen kein `maxmem`).
  Andere Eingaben, die im instrumentierten Debug-Build 19 bis über 60 s brauchten (JPEG XL, PDN), brauchen im Build der
  Apps 18 bis 201 ms. Offen zur Entscheidung: das Standardbudget `IMG_MAXPX_DEF` = 2^28 Pixel lässt eine JPEG von 288
  Byte über den klassischen Weg (`img_core::io::decode` ohne `ImgDec`) rund 1 GiB anlegen und 1,3 s rechnen. **U25c**
  (Schriften, SVG, fontconf, der Cache von fontdb): `fonttest --selftest` hat einen Abschnitt mit festem Seed
  (`mutate.rs`): die 13 Fixtures (TrueType, CFF, CID, TTC, eine Mac-cmap, CBDT, die variablen Fonts, CFF2) in Bytes, an
  Ort und Stelle in einer Tabelle (die Größen bleiben, die Änderung erreicht den Parser der Tabelle) und in einem
  Eintrag des Tabellenverzeichnisses (Offset und Länge an Grenzwerten oder auf eine andere Tabelle) geändert, jede durch
  den Durchgang von `--fuzz` (Metriken, Namen, jedes Glyph, die cmap, Zeichnen, ein synthetischer Stil, jede zweite mit
  komplexem Textlayout): 1200; variable Fonts an Instanzen: 1000; fontconf-Dateien als Text: 4000; der Cache von fontdb
  in Bytes, meist mit neu berechneter FNV-Prüfsumme, damit die Änderung die Datensätze dahinter erreicht: 3000. `svgtest
  --test fuzz` (`fuzz.rs`): die Fixtures und zwei handgeschriebene Dokumente auf der Ebene der SVG-Tokens geändert
  (Zahlen, Einheiten, Pfaddaten, Transformationen, Verweise auf ids, CSS, Entities, Elemente), gelesen und gezeichnet:
  10 000. libFuzzer: 6 Ziele (font, font_var, font_shape, svg, fontconf, fontdb_cache) je 30 bis 60 min, zusammen rund
  4,3 CPU-Stunden und 2,7 Mio. Läufe; Seeds dazu lokal die Schriften unter /usr/share/fonts, Icons und /etc/fonts.
  Gefunden und behoben: eine Zeile mit Text von rechts nach links ohne Shaping (`text/bidi.rs`) addierte Vorschübe und
  Kerning mit Überlauf und rechnete die Carets in i32, eine Schrift, deren Kerning den Stift über das Ende von i32
  schiebt, ließ das überlaufen (Panic mit Überlaufprüfung); jetzt sättigt der Stift wie in geshapten Läufen, die Carets
  entstehen in i64 (Test: `fonttest --selftest` „bidi kerning past the end of i32“, `mini.ttf` mit 16 Einheiten je Em
  und jedem Kerning-Paar −32 768; bricht ohne den Fix mit Überlaufprüfung ab). Nicht behoben (fremde Crate): HarfRusts
  `ShaperFont::new` geht über alle Paarsätze von GPOS, und `text_shape` baut ihn für jedes Skript-Segment jedes Aufrufs
  neu; eine mutierte Schrift von 709 KB braucht so für den Durchgang von `fonttest --fuzz` 2,1 s (den `ShaperFont` je
  `Engine` einmal zu bauen, wäre der Weg). Langsame fontconf-Eingaben des instrumentierten Builds brauchen im Build der
  Apps höchstens 43 ms. **U25d** (`pdf::read` mit dem Renderer): `pdftest` hat zwei neue Gruppen (`rfuzz.rs`), die an
  xref, FlateDecode und der Verschlüsselung vorbeikommen, an denen Byte-Mutationen sonst scheitern: eine Seed-Datei (das
  Sample, das Formular des Writers, die Fixtures mit RC4 und AES-128, Seiten, die viel zeichnen) wird geöffnet, ein oder
  zwei ihrer Objekte werden geändert (die entpackten Daten eines Streams, ein Content-Stream auf der Ebene seiner
  Operatoren und Operanden, ein Wert eines Dictionarys durch einen Grenzwert, einen Verweis auf sich selbst, ein
  riesiges Array oder einen riesigen String) und als inkrementelles Update gespeichert (`pdf::edit::Update`);
  `read_fuzz` liest dann alles, was der Leser bietet, jede achte Datei schreibt es auch ganz neu und liest sie wieder
  (5000), `render_fuzz` zeichnet die ersten zwei Seiten bei 36 dpi (600); die ganze Suite von pdftest: 2847 von 2847.
  libFuzzer: 5 Ziele (`pdf_read` beliebiger Dateien mit Revisionen, inkrementellem und vollem Neuschreiben;
  `pdf_render`; `pdf_content`, die Eingabe als Content-Stream einer Seite mit Schriften, Bildern, Form, Muster und
  Shading; `pdf_font`, die Eingabe als eingebettetes TrueType-, Type-1-, CFF-, OpenType- oder CID-Programm; `pdf_image`,
  die Eingabe als Bilddaten hinter DCT, JPX, JBIG2, CCITT, Flate mit Prädiktoren, LZW, RunLength, ASCIIHex, ASCII85) je
  30 bis 60 min, zusammen rund 3,8 CPU-Stunden, aber nur 145 000 Läufe: die Ziele sind langsam (die
  AES-256-Schlüsselableitung, das volle Neuschreiben, das Zeichnen). Gefunden: nichts, das abstürzt oder hängt. Langsame
  Eingaben des instrumentierten Builds brauchen im Build der Apps unter 0,2 s zum Lesen; ein Content-Stream, der
  mehrfach mit `50 0 0 50 0 0 cm` vergrößert und dann gestrichelt zeichnet, braucht bei 50 dpi 1,1 s, innerhalb des
  Arbeitsbudgets des Renderers (`render_budget`: 20 s je Seite). **U25e** (`diagram_io`, `dxf`, `gltf`, `spell`):
  `diagramiotest --check` hat die Gruppe `fuzz` (`fuzz.rs`): die Muster aller sechs Formate der VSDX-Familie und
  JFDiagrammers Testzeichnungen, ein XML-Teil (meist eine Seite, das Dokument, die Master) mit Tokens von Visios Schema
  geändert (Zellen mit Grenzwerten, Zeilen, Abschnitte, Shapes, Connects, Textmarken) und neu gepackt: 2000;
  VDX-Zeichnung, -Schablone und -Bitmap als Text: 3000; jede gelesen, die Anzeigeliste jeder Seite gebaut, als VSDX
  geschrieben und wieder gelesen (die binären Schablonen hatten schon abgeschnittene und mutierte Dateien in `vss.rs`).
  `render2dtest --test dxf`: Zeichnungen paarweise geändert (Wert, Gruppencode, ein Paar entfernt, vervielfacht,
  verschoben, ein Entity-Typ, ein Abschnittsmarker; FIXTURE, R12, drei von ezdxf, jede dritte durch die Abbildung auf
  render2d): 400, neben den 600 schon vorhandenen Byte-Mutationen. `render3dtest --test gltf`: Dateien formatbewusst
  geändert (Zahlen, Namen und Arrays des JSON, die .glb mit stimmigen Chunk-Längen neu gebaut, ihr Binär-Chunk): 3000,
  neben den 1200 vorhandenen. `spelltest --test fuzz` (`fuzz.rs`): die Wörterbücher von app://hunspell und kleine mit
  FLAG long, num und UTF-8, Komposita, REP, MAP, ICONV, BREAK zeilenweise und in Bytes geändert, geladen, Wörter
  geprüft, Vorschläge gesucht: 800; Trennmuster: 3000. libFuzzer: 7 Ziele (vsdx, vdx, vss, dxf, gltf, spell, hyphen) je
  30 min, zusammen rund 3,5 CPU-Stunden und 21 Mio. Läufe. Gefunden: nichts, das abstürzt oder hängt. Alle neuen Gruppen
  von U25b bis U25e laufen auch mit Überlaufprüfung durch. Offen zur Entscheidung (nicht geändert): die Standardgrenzen,
  die eine kleine Datei viel anlegen lassen: `IMG_MAXPX_DEF` = 2^28 Pixel (siehe U25b) und `gltf::Limits::DEFAULT` (1
  GiB Puffer samt den Nullen von Accessoren ohne bufferView, 64 Mio. Eckpunkte: 385 Byte mit `count: 5e6` ergeben 5 Mio.
  Eckpunkte eines Dreiecksfächers); HarfRusts `ShaperFont` (siehe U25c). Für `cov_fuzz` der Sicherheits-Sitzung lohnen
  sich als Ziele: `archive::read`, `archive::cfb::File::read` mit `stream`, `archive::opc::Package::read`,
  `sheet_io::xlsx::Workbook::open` mit `sheet`, `sheet_io::csv::read`, `doc_io::clipboard_rtf_decode`,
  `clipboard_html_decode`, `decode_docx` und `DocxFile::open`, `decode_bibliography`, `base::ini::Ini::parse`, die
  Codecs von `img_all` über `img_core::io::decode_ex` mit `ImgDec::maxmem` (das `img_jp2`-Ziel setzt keins) und
  `img_core::exif`, `icc_cms`, `text::Text::load_mem` mit dem Durchgang von `fonttest --fuzz` (eine Zeile von rechts
  nach links eingeschlossen), `img_svg::Svg::parse` mit `rasterize`, `text::fontconf::FontConf::parse`,
  `FontDb::load_cache` (mit neu berechneter Prüfsumme), `pdf::read::Document::open_with` mit `render` und `text` (ohne
  AES-256-Seeds, sonst sehr langsam), Content-Streams, eingebettete Schriftprogramme und Bilddaten in einer festen
  Seite, `diagram_io::vsdx::read` und `vdx::read` mit dem Bau der Anzeigelisten, `dxf::load`, `gltf::load`,
  `spell::Dictionary::from_bytes` mit `check` und `suggest`, `spell::Hyphenator::from_dic`. Mit `panic = "abort"`
  beendet jeder Panic in einem Parser die ganze App.
- **P2** · *teilweise* (2026-11-21, U6) · `unsafe` außerhalb von `rt` und `simd` prüfen: `plat` hat rund 3000
  Stellen mit `unsafe`, `gpu` rund 300. Durchgesehen sind die Wege, auf denen Daten anderer Programme ankommen
  ([PLAT_INPUTS.md](PLAT_INPUTS.md): Zwischenablage und Drag and Drop unter Windows und Wayland, das Wayland- und das
  X11-Protokoll, D-Bus, die Agenten-Schnittstelle): überall kopiert ein kleiner `unsafe`-Block begrenzt in einen
  eigenen Puffer, gelesen wird in sicherem Rust. Behoben: Wayland schloss von den Deskriptoren eines Ereignisses an
  ein gelöschtes Objekt nur die ersten 8. Alle diese Leser gehen durch `plattest --test wirefuzz` (`plat::fuzz`,
  fester Seed, in der Suite); die zwei, die nur Windows brauchte, laufen dafür seit U6 auf jedem System. Offen: UI
  Automation (`win_uia*.rs`, rund 370 Stellen; braucht Windows mit Narrator und NVDA), macOS und iOS, `gpu`; dass
  `SECURITY.md` PLAT_INPUTS.md nennt (die Datei bearbeitet die Sicherheits-Sitzung).
- **P2** · *fehlt* · `crypto`, sofern nicht schon Teil der laufenden Überarbeitung: die
  RSA-Schlüsselerzeugung zeitkonstant machen oder deutlich abgrenzen (heute laut README „meant
  for simulators and tests“); `tools/ct_check.py` auch für ARM64.
- **P3** · *erledigt* (2026-11-22, U11) · `spell`: Ein präpariertes Wörterbuch (`config://hunspell`) konnte Prüfung
  und Vorschläge hängen lassen, gemessen mit `spelltest --test hostile`: 20 000 leere Suffixe, die einander folgen
  dürfen, brauchten 2–9 s für eine Prüfung und 540 s für einen Vorschlag; Kreuzprodukte aus 3000 × 3000 leeren Affixen
  7–63 s für einen Vorschlag; die Formen des N-Gramm-Schritts über 120 s; 10 000 BREAK-Muster 0,95 s für eine Prüfung;
  Wörter mit gleichem Hash luden quadratisch; 23 000 Affixregeln luden 0,56 s (zwei Schleifen über alle Regeln). Jetzt
  ist die Arbeit gezählt, nicht gemessen, die Antworten hängen weiter nicht von der Maschine ab: Jede Affixregel,
  COMPOUNDRULE, CHECKCOMPOUNDPATTERN, jedes BREAK-Muster und jede REP-Regel von CHECKCOMPOUNDREP, die versucht wird,
  kostet eine Einheit, 6 Mio. je Prüfung, 64 Mio. je Suche nach Vorschlägen, 32 Mio. für die Formen des
  N-Gramm-Schritts (der eine Form erst baut, wenn ihre Länge passt); die Erzeuger der Vorschläge (TRY, KEY, REP, MAP)
  hören auf, sobald die Arbeit verbraucht ist. Die Wortliste sucht ein Wort höchstens 128 Plätze weit und hält den Rest
  in einer sortierten Karte daneben; die Regelgruppen und die äußeren Suffixe entstehen in einem Durchgang. Danach:
  höchstens 0,15 s für eine Prüfung und 1,6 s für einen Vorschlag. 20 echte Wörterbücher (de_DE und de_CH frami,
  en_US, en_GB, hu, ko, fr, es, it, nl, pl, cs, ru, uk, pt_BR, sv, da, tr, he, ar; je rund 5300 Wörter, bei de 11 300,
  dazu 400 Vorschläge) geben dieselben Antworten wie vorher; ihr Höchstes: 638 000 Einheiten je Prüfung (da),
  10,9 Mio. je Suche (hu), 5,3 Mio. für die Formen (hu). Der Längenfilter macht echte Vorschläge schneller: hu 35 →
  9 s für 400 (der langsamste 953 → 275 ms), ko 43 → 20 s.

Grundbausteine am falschen Ort oder mehrfach:

- **P1** · *erledigt* (2026-11-21, U1) · `compress` hat DEFLATE, zlib, gzip, den Brotli-Decoder,
  CRC-32 und Adler-32 aus `img_core` und `img_jxl` übernommen
  ([`compress/deflate/mod.rs`](../lib/compress/deflate/mod.rs), `zlib.rs`, `gzip.rs`,
  `brotli/mod.rs`), mit `compress`/`decompress(data, max_out)` wie bei LZ4 und zstd; `img_core`
  und `img_jxl` behalten ihre Aufrufe als dünne Module, `plat::print` braucht keinen
  `unsafe`-Hook mehr. Byte-gleich mit dem alten Encoder auf allen Stufen; compress hängt weiter
  an nichts, damit die std-Werkzeuge es nutzen können.
- **P2** · *teilweise* (2026-11-23, U12 bis U14) · `compress`: Die Streaming-API ist da
  ([`compress/stream.rs`](../lib/compress/stream.rs)): `Decode::decode(input, out)` und
  `Encode::encode(input, out, flush)` nehmen die Eingabe in Stücken und schreiben in den Puffer
  des Aufrufers, für jedes Format (`deflate`, `zlib`, `gzip`, `zstd` als Decoder und Encoder,
  `lz4::FrameDecoder` / `FrameEncoder`, `brotli::Decoder`), dazu die Pumpen `decode_all` /
  `encode_all` und `Xxh32` / `Xxh64` in Stücken. Der Speicher ist das Fenster des Formats: 32 KiB
  bei DEFLATE (dessen Decoder in Schritten liest, die neu anfangen, wenn die Eingabe ausgeht;
  höchstens 1 KiB wartet), das Fenster des Frames bei zstd (Grenze 128 MiB wie beim zstd-Werkzeug)
  und Brotli, 64 KiB und ein Block bei LZ4. Die Encoder schreiben bis 256 KiB (DEFLATE, zlib,
  gzip) dieselben Bytes wie `compress()`, zstd und LZ4 mit bekannter Größe (`with_size`) bei
  jeder Größe; `Flush::Sync` macht alles bisher lesbar. Geprüft in `coretest --only stream` (534:
  Stücke von 1 Byte bis zur ganzen Eingabe, Puffer ab 1 Byte, die Bytes von `compress()`, die
  Sync-Punkte, beschädigte Ströme scheitern genau dort, wo die einmaligen Decoder scheitern) und
  mit `tools/stream_check.py` gegen `gzip`, Pythons zlib, `zstd` (auch `--long=27`, `-T4`, aus
  einer Pipe) und die Brotli-Ströme der WOFF2-Schriften des Systems. In Stücken entpackt gzip mit
  317 statt 213 MB/s (der einmalige Decoder fängt mit größerem Puffer neu an). zstd-Wörterbücher
  (2026-11-22, U13; [`zstd/dict.rs`](../lib/compress/zstd/dict.rs),
  [`zstd/train.rs`](../lib/compress/zstd/train.rs)): `Dictionary::train` lernt wie
  `zstd --train` (fastCover, k und d an einem Viertel der Beispiele gewählt, die Tabellen aus der
  Kompression der Beispiele), `parse` / `to_bytes` im Format des zstd-Werkzeugs, auch roher
  Inhalt; `compress_with_dict` / `decompress_with_dict` und die Stream-Typen mit
  `with_dictionary`. Der Encoder nutzt die Tabellen des Wörterbuchs und des vorigen Blocks wieder
  (Literale ohne neuen Baum, Repeat_Mode), was auch Frames ohne Wörterbuch bis zu 4 % kleiner
  macht. Geprüft in `coretest --only compress` (17 neue) und mit `tools/zstd_check.py` in beide
  Richtungen gegen `zstd --train` / `zstd -D`: 600 JSON-Datensätze werden mit 16 KiB Wörterbuch
  3,15-mal kleiner (zstds eigenes: 3,22; ohne: 1,2). Ein Brotli-Encoder (2026-11-23, U14;
  [`brotli/enc.rs`](../lib/compress/brotli/enc.rs), [`brotli/senc.rs`](../lib/compress/brotli/senc.rs)):
  `brotli::compress(data, level)` auf den Stufen 0 bis 11 und `brotli::Encoder` in Stücken
  (`with_size` gibt dieselben Bytes, `with_window`, `Flush::Sync`). Bis Stufe 9 Hash-Buckets wie
  in libbrotli mit Lazy Matching, auf 10 und 11 eine nahezu optimale Zerlegung (11 in zwei Runden);
  das statische Wörterbuch mit Leerzeichen davor, großem Anfangsbuchstaben, Suffixen und
  gekürzten Wörtern; 64 Literal-Kontexte (UTF-8 oder signed), zu Clustern zusammengefasst. Am
  Leitfaden (430 KB) macht Stufe 5 158 KB (libbrotli 163 KB, gzip -9 173 KB), Stufe 11 147 KB
  (libbrotli 145 KB); libbrotli ist auf den Stufen 0 bis 9 1,5- bis 3-mal so schnell, auf 10 und
  11 etwa gleich schnell. Geprüft mit
  `tools/brotli_check.py` gegen libbrotli in beide Richtungen, in Chromium 156 (115 Ströme als
  `Content-Encoding: br`) und in `coretest --only compress` / `--only stream`. Dazu
  `lz4::compress_hc` (wie `lz4 -9`). `cargo-jflib` nimmt jetzt `compress` (DEFLATE auf Stufe 9,
  LZ4 HC für das SquashFS, CRC-32) statt seines eigenen Deflate und LZ4; die Pakete werden dabei
  0,2 bis 0,3 % kleiner. Seit 2026-11-28 (Sicherheitsplan 2e) entpackt der HTTP-Client von `netio`
  Content-Encoding gzip, br, zstd und deflate mit diesen Stream-Decodern.
- **P1** · *erledigt* (2026-11-21, U2) · JSON aus `agent_core` gelöst: die neue Blatt-Crate
  `formats` ([`formats/src/lib.rs`](../lib/formats/src/lib.rs), nur `alloc`) hat `json` und `jmap`
  aus `agent_core` und `xml` und `encoding` aus `base` übernommen, unverändert; die alten Pfade
  bleiben als Re-Exporte. `cas`, `datastore`, `gltf` und `update` hängen nicht mehr an
  `agent_core`, `archive`, `doc_core` und `doc_io` nicht mehr an `base` (`doc_core` damit auch
  nicht mehr an `plat`). Seit 2026-11-27 nimmt auch `netio` `formats::json` (Sicherheitsplan 2d).
  Der Name `data` ging nicht: `build_rs.py` erkennt Crates an `NAME::`, und die Stile netlab,
  backupcraft und jfoffice haben ein eigenes Modul `data`.
- **P2** · *erledigt* (2026-11-21, U5) · Ein XML-Leser statt fünf (die Bestandsaufnahme zählte sechs; `design/xml.rs`
  in `diagram_core` schreibt nur): [`formats/src/xml/`](../lib/formats/src/xml/mod.rs) hat einen Leser in zwei
  Arten. `Reader` ist streng (wohlgeformtes XML 1.0 mit Namensräumen, ein Pull-Leser mit Positionen und `skip`, ohne
  Rekursion; aus dem Leser von `diagram_io` verallgemeinert), `Lenient` nachsichtig (die Regeln des SVG-Lesers:
  Entitäten der DOCTYPE mit Budget, kaputtes Markup so weit lesbar). `diagram_io` läuft auf `Reader`, `img_svg`, die
  Theme-Teile von `diagram_core` und `text::fontconf` auf `Lenient`, `xml::parse` als Baum auf `Reader`. Gleich
  geblieben: alle 543 SVG-Dateien des Repositorys und 45 absichtlich kaputte gerendert byte-gleich, der SVG-Baum
  auf 208 000 Eingaben (mit Mutationen) gleich bis auf einen behobenen Fehler, alle Ausgaben von diagramiotest
  (Proben, Zeichnungen, Schablonen, Exporte, Renderings) byte-gleich, fontconf auf den 63 fontconfig-Dateien des
  Systems gleich. Dabei behoben: `<?>` ließ den Leser von `diagram_io` in Panik geraten. Gefuzzt mit festem Seed in
  der coretest-Gruppe `xml`; ein Fuzz-Ziel für `tools/net_fuzz` geht an die Sicherheits-Sitzung.
- **P2** · *erledigt* (2026-11-21, U4; 2026-11-23, U17) · Alte Textkodierungen in `formats::encoding`: `Charset` mit allen
  Einbyte-Kodierungen des WHATWG-Standards, den DOS-Seiten (IBM437, 737, 775, 850 bis 869) und einem genauen
  ISO-8859-1; `label` mit allen 228 Labels des Standards, `decode_label`
  wie das „decode“ des Standards, `Charset::from_code_page`. Eine Tabelle statt zweier:
  [`tools/gen_encodings.py`](../tools/gen_encodings.py) ersetzt `gen_charsets.py` (spell) und
  `gen_dxf_codepages.py` (dxf), `--verify` vergleicht mit den Daten des Standards und Nodes `TextDecoder`. Die
  mehrbytigen Kodierungen Ostasiens (U17, [`formats/src/multibyte.rs`](../lib/formats/src/multibyte.rs),
  [`decode.rs`](../lib/formats/src/decode.rs)): `MultiByte` mit Shift_JIS (Code-Page 932 mit den Erweiterungen von
  NEC und IBM), EUC-JP (mit JIS X 0212), ISO-2022-JP, GBK, gb18030 (GB18030-2022, ganz Unicode außer U+E5E5), Big5 (mit
  HKSCS-2008) und EUC-KR (Code-Page 949, alle Hangul-Silben), lesen und schreiben wie der Standard (`encode` mit
  `Unmappable`, `encode_html` mit Zeichenreferenzen wie beim Absenden eines Formulars); `Decoder` liest jede
  Kodierung in Stücken, ein Zeichen darf zwischen zweien geteilt sein; `encoding::from_code_page` für die
  unterstützten Windows-Nummern (für andere None). Die Tabellen (`cjk.bin`, 300 KB) erzeugt `gen_encodings.py` aus Pythons Codecs und den Stellen,
  an denen der Standard abweicht. Geprüft mit `tools/encoding_check.py` gegen encoding_rs (die Umsetzung von
  Firefox, offline aus Cargos Registry gebaut): jeder Unicode-Codepunkt beim Schreiben, jede Zweibytefolge, die
  Dreibytefolgen von EUC-JP und die 1,6 Millionen Vierbytefolgen von gb18030 beim Lesen, Zufallsströme auf einmal
  und in Stücken; alle 6443 Vergleiche gleich. Lesen mit 206 bis 267 MB/s (encoding_rs 343 bis 401), Schreiben mit
  86 bis 147 MB/s (encoding_rs 23 bis 90). Genutzt von `dxf` (ANSI_932, 936, 949, 950 und `\M+NXXXX`, bisher
  U+FFFD) und vom RTF der Zwischenablage in `doc_io` (`\ansicpg932` und die `\fcharset` Ostasiens, bisher
  abgelehnt). Offen: [`netpkt/imf.rs`](../lib/netpkt/imf.rs) (Mail) liest außer UTF-8 nur ISO-8859-1 (über die
  Sicherheits-Sitzung); Johab (Code-Page 1361), das der Standard nicht kennt.

Crates, die einer JF-App folgen:

- **P2** · *teilweise* (2026-11-23, U15 und U16; 2026-11-26, U19; 2026-11-27, U20; 2026-11-28, U21; 2026-11-29, U22, U23, U24a und U24b) · `pdf`: Lesen ist da ([`pdf/src/read/`](../lib/pdf/src/read/mod.rs),
  `pdf::read::Document`). PDF 1.0 bis 2.0 mit klassischen Tabellen, Querverweis- und Objektströmen,
  inkrementellen Updates und hybriden Dateien; beschädigte, abgeschnittene und Dateien ohne Tabelle
  werden aus ihren Objekten neu aufgebaut. Verschlüsselung mit dem Standard-Handler (RC4 40 bis
  128 Bit, AES-128, AES-256, Revisionen 2 bis 6), Benutzer- und Eigentümerpasswort. Die Filter
  außer den Bildfiltern (Flate auch roh und bis zur Beschädigung, LZW, ASCIIHex, ASCII85,
  RunLength, PNG- und TIFF-Prädiktoren). Der Text jeder Seite mit der Position jeder Glyphe und
  als Zeilen in Lesereihenfolge wie `pdftotext -raw` (ToUnicode, Kodierungen und Glyphennamen über
  die Adobe Glyph List, Type-0-, Type-3- und die 14 Standardschriften mit ihren Breiten,
  Form-XObjects, Hebräisch und Arabisch in Lesereihenfolge); Information, XMP, Lesezeichen mit
  benannten Zielen, Links und andere Anmerkungen, Seitenbeschriftungen, die Felder des Formulars
  mit Werten, Signaturfelder (wie angegeben, nicht geprüft), Anhänge (ZUGFeRD / Factur-X).
  Geprüft mit `tools/pdf_read_check.py` gegen Poppler: 63 von 63 Dateien gleich (Seiten, Größen,
  Titel, Verschlüsselung, Anhänge, die Wörter jeder Seite; eine Tabelle, bei der Poppler zwei Zellen
  zusammenzieht, ist begründet ausgenommen): eigene Proben aller Strukturen, beschädigte Dateien,
  die Verschlüsselungen von Ghostscript und LibreOffice und eigene in allen Revisionen, Ghostscript,
  LibreOffice (Writer und Calc), cairo, Manpages über groff, die PDFs des Systems; in
  `pdftest --only read_*` (411 Prüfungen, auch 1600 Mutationen) und mit 45 000 Mutationen der
  Dateien ohne Absturz und ohne Zeitüberschreitung. Etwa so schnell wie `pdftotext` (die 97 Seiten
  der bash-Manpage in 0,14 s) bei einem Drittel des Speichers. Anzeigen ist da (U16,
  [`pdf/src/read/render/`](../lib/pdf/src/read/render/mod.rs)): `Document::render(seite, &RenderOptions)`
  zeichnet eine Seite in eine `gfx::Surface`, in jeder Auflösung, auch nur einen Ausschnitt
  (Kacheln für einen Betrachter), auf Papier jeder Farbe oder durchsichtig. Pfade mit beiden
  Füllregeln, Striche mit Kappen, Ecken, Gehrung und Strichmustern im Nutzerraum (auch unter einer
  ungleich skalierenden Matrix), dünne Linien und Rahmen auf ganzen Pixeln wie bei Poppler,
  Clipping auch durch Text; alle Farbräume (CalGray, CalRGB, Lab, ICCBased über seine
  Komponentenzahl, Indexed, Separation und DeviceN) und Funktionen aller vier Typen, CMYK wie
  Druckfarben (das Neugebauer-Modell über den Farben der SWOP-Farben; `img_jpeg` gibt dafür die
  Rohwerte eines CMYK-JPEG). Text über die Umrisse der eingebetteten Schriften: Type 1 (ein
  eigener Parser mit eexec, Subrs, Flex und seac), CFF und CID-CFF (seac-Akzente, `text::cff`
  meldet sie jetzt), TrueType nach den cmap-Regeln von 9.6.6.4, OpenType, Type 3; nicht
  eingebettete Schriften aus einer `FontSource` (vorgegeben: die Schriften des Systems, für die 14
  Standardschriften die metrisch gleichen Familien), alle Render-Modi, Glyphen auf Viertelpixeln
  und je Dokument gecacht. Bilder aller Bittiefen und Farbräume mit Decode, Masken aller Arten,
  JPEG, CCITT Gruppe 3 und 4 (ein eigener Decoder), JPEG 2000 (U19) und JBIG2 (U20, beide siehe
  unten), verkleinert
  gemittelt; Shadings aller
  sieben Typen, Kachelmuster farbig und ungefärbt; Alpha, die 16 Mischmodi, weiche Masken,
  Transparenzgruppen; Anmerkungen über ihre Erscheinungsbilder; Optional Content. Die Arbeit
  einer Seite ist begrenzt. Geprüft mit `tools/pdf_render_check.py` gegen Poppler (`pdftoppm`),
  Pixel für Pixel (eine Verschiebung unter einem Pixel zählt nicht): 62 von 62 Dateien bei 72
  und bei 150 dpi gleich, der Korpus des Lesens und eigene Seiten für jede Zeichenfunktion,
  Ghostscript, LibreOffice Draw und pycairo dazu; drei Abweichungen sind begründet ausgenommen
  (Poppler setzt die Zellen eines gedrehten Kachelmusters neben ihr Raster, an 3000 Punkten
  nachgerechnet; die Linien der CUPS-Formulare aus 0,1 pt breiten Rechtecken zeichnet Poppler
  dunkler, als ihre Fläche ist). In `pdftest --only render_*` (524 Prüfungen, ohne Schriften des
  Systems; unter Wine dieselben Pixel bis auf Seiten mit Ersatzschriften) und mit 55 000
  Mutationen ohne Absturz und ohne Zeitüberschreitung. Etwa so schnell wie `pdftoppm` (der Korpus
  bei 150 dpi in 3,4 s, Poppler 3,0 s).

  JPEG 2000 (U19): Die neue Crate [`img_jp2`](../lib/img_jp2/src/lib.rs) ist ein eigener Decoder
  nach ITU-T T.800.
  - **Was sie liest:** JP2, JPX und rohe Codestreams.
  - **Umfang:**
    - alle Progressionen und POC, Kacheln, Precincts, Schichten, SOP/EPH, PPM/PPT
    - alle Codeblock-Stile, ROI, die Wavelets 5/3 und 9/7, RCT/ICT
    - Farbraum, Palette und Kanäle aus dem JP2-Kopf
    - eine kleinere Auflösung (`reduce`)
  - **In img_all:** als `IMGF_JP2`.
  - **In pdf:** zeichnet `JPXDecode` mit eigener Größe und Bittiefe, dem Farbraum des JP2-Kopfs und
    `SMaskInData`.
  - **Geprüft** mit `tools/jp2_check.py`:
    - gegen die Testbilder von SerenityOS: 48 von 48 (alle Codeblock-Stile von JasPer, Dateien von
      Kakadu und OpenJPEG)
    - 284 Dekodierungen von Dateien, die OpenJPEG über Pillow mit all seinen Optionen schreibt,
      auch in kleinerer Auflösung: verlustfrei bitgenau, verlustbehaftet bis auf 1 (bei 16 Bit 4
      von 65535)
    - 6000 beschädigte Kopien ohne Absturz
    - eine Seite von 2500 × 3500 in 0,50 s (OpenJPEG 0,37 s)


  JBIG2 (U20): Die neue Crate [`img_jbig2`](../lib/img_jbig2/src/lib.rs) ist ein eigener Decoder
  nach ITU-T T.88.
  - **Was sie liest:** die eingebettete Form von PDF mit `JBIG2Globals` und JBIG2-Dateien
    (sequenziell und mit wahlfreiem Zugriff, alle Seiten).
  - **Umfang:**
    - generische Regionen: MMR und die Vorlagen 0 bis 3 mit AT-Pixeln und TPGDON
    - Verfeinerung mit TPGRON
    - Symbolwörterbücher und Textregionen, arithmetisch und Huffman (die Standardtabellen und
      eigene), mit Verfeinerung, Aggregat und behaltenen Kontexten
    - Muster und Halbtöne
    - Streifen und Seiten unbekannter Höhe, alle Kombinationsoperatoren
  - **In img_all:** als `IMGF_JBIG2`.
  - **In pdf:** zeichnet `JBIG2Decode`, auch als Maske.
  - **Geprüft** mit `tools/jbig2_check.py` gegen die 111 Testdateien von SerenityOS:
    - jede bitgenau wie jbig2dec (über Ghostscript) und Poppler (`pdfimages`), oder, wo einer der
      beiden sie leer oder anders zeichnet, wie der andere bzw. das Referenzbild von SerenityOS
    - jede in einem PDF auch von pdf selbst gezeichnet
    - 8000 beschädigte Kopien ohne Absturz, keine langsamer als 0,5 s; dafür hat ein Datenstrom
      ein Arbeitsbudget von viermal `max_pixels` plus 2^22 (die Pixel seiner Seiten und
      Regionen; die Segmente werden einmal in ihrer Reihenfolge decodiert, jedes auf die Seite,
      der es zugeordnet ist), und Symbolwörterbücher und
      Textregionen enden, wo ihre arithmetischen Daten aufgebraucht sind (vorher brauchte eine
      Kopie mit zu vielen Symbolen bei den Standardoptionen 30 s)
  - **Behoben** im CCITT-Decoder von pdf: Er suchte den Bezugspunkt einer Zeile vom Zeilenanfang
    an, was mit vielen Wechseln quadratisch wurde.

  CMaps Ostasiens (U21): Die neue Crate [`cidmap`](../lib/cidmap/src/lib.rs) hat die 59
  vordefinierten CMaps aus ISO 32000-1 Tabelle 118 (Adobe-GB1, -CNS1, -Japan1, -Korea1) und die
  Tabellen CID → Unicode der vier Sammlungen, 261 KB aus Adobes Dateien (BSD-3-Clause).
  - **In pdf:** Codes werden richtig zerlegt (Shift-JIS, EUC, GBK, Big Five, UHC), CIDs und
    damit Breiten und eingebettete CID-Glyphen stimmen; ohne ToUnicode kommt der Text aus der
    Tabelle der Sammlung (9.10.2), auch unter Identity-H.
  - **Zeichnen:** Eine nicht eingebettete CJK-Schrift bekommt eine Systemschrift ihrer Sprache
    (`FontQuery::lang`: Noto CJK, Yu Gothic, Microsoft YaHei …), senkrechte Satzzeichen ihre
    senkrechte Form.
  - **Behoben:** Senkrechte Schrift wurde um das Mehrfache der Schriftgröße versetzt gezeichnet,
    meist außerhalb der Seite.
  - **Geprüft:**
    - `tools/cidmap_gen.py --check`: jeder Code und jede CID wie in Adobes Dateien
    - `tools/cjk_check.py`: 57 CMaps mit Text aus Pythons Codecs, als Originaltext gelesen und
      wie pdftoppm gezeichnet

  ICC-Profile (U22): Das neue Modul [`img_core::icc_cms`](../lib/img_core/icc_cms.rs) rechnet
  zwischen Profilen jedes Geräteraums (Grau, RGB, CMYK, Lab, 2 bis 15 Farben; Matrix/TRC, lut8,
  lut16, mAB, mBA), mit den vier Intents und BPC samt der Schwarzpunkt-Erkennung von LittleCMS;
  eine Farbe in f64, viele Pixel über ein vorlinearisiertes Gitter.
  - **In pdf:** ICCBased über sein Profil nach sRGB, die Intents aus `ri`, `RI` und `/Intent`,
    Gerätefarben über `DefaultGray`/`DefaultRGB`/`DefaultCMYK` der Ressourcen, sonst über das
    Profil der OutputIntents (PDF/X, PDF/A) wie bei MuPDF und Acrobat, das ICC-Profil eines
    JP2-Kopfs.
  - **Behoben:** Ein Farbraum namens G, RGB oder CMYK in den Ressourcen galt als die Abkürzung
    aus Inline-Bildern.
  - **Geprüft:**
    - `tools/cms_check.py`: 1372 Transformationen auf 74 Profilen (71 installierte, 3 gebaute)
      höchstens 0,0012 von LittleCMS 2.17 entfernt; deren Gitter höchstens eine Stufe von der
      exakten Rechnung
    - `tools/icc_pdf_check.py`: 283 Seiten wie pdftoppm (Poppler nutzt BPC, wie hier) oder wie
      LittleCMS gezeichnet, höchstens eine Stufe Abweichung

  Formulare (U23): [`pdf::edit::Update`](../lib/pdf/src/edit/mod.rs) ändert ein gelesenes Dokument
  und speichert es als inkrementelles Update. Die Bytes davor bleiben, eine Signatur lässt sich
  über die signierten Bytes also weiter prüfen; ob eine Zertifizierung (DocMDP) die Änderung
  erlaubt, entscheidet der Prüfer (`/P 1` erlaubt keine). Eine verschlüsselte Datei bleibt
  verschlüsselt (RC4, AES-128, AES-256), eine reparierte bekommt einen vollständigen Querverweis.
  `set_field` und `flatten` ändern alles oder, wenn sie scheitern, nichts.
  - **Ausfüllen** ([`edit/form.rs`](../lib/pdf/src/edit/form.rs)): Text-, Kontroll- und
    Optionsfelder, Kombi- und Listenfelder nach ihrem vollen Namen, geprüft gegen Optionen,
    MaxLen, MultiSelect und NoToggleToOff. Jedes Widget bekommt ein neues Erscheinungsbild
    ([`appear.rs`](../lib/pdf/src/appear.rs)) wie bei Acrobat und Poppler: Ausrichtung,
    mehrzeilig, Kamm, Passwort, automatische Größe, Rahmenstile, gedrehte Widgets, Listen mit
    hinterlegter Auswahl, Kontrollzeichen als Pfad. Fehlen der `/DA`-Schrift Zeichen, kommt der
    Text aus Schriften der `FontSource` (Latein, Griechisch, Kyrillisch sowie CJK, Arabisch,
    Hebräisch, Thai, indische Schriften …), als Teilmenge eingebettet. Ein Formular mit
    `NeedAppearances` bekommt die Erscheinungsbilder aller Felder und verliert das Flag, wie
    Acrobat speichert; sonst zeichnete ein Viewer sie neu in der `/DA`-Schrift. `/XFA` entfällt.
  - **Flachmachen:** die Felder (alle oder nach Namen) in ihre Seiten gezeichnet und aus dem
    Formular genommen; Signaturfelder bleiben.
  - **Neue Felder im Writer** ([`form.rs`](../lib/pdf/src/form.rs)): `Canvas::text_field`,
    `check_box`, `radio`, `combo_box`, `list_box`, `push_button`, `signature_field`; Helvetica
    oder eine ganz eingebettete Schrift.
  - **Zeichnen:** Felder ohne Erscheinungsbild oder unter `NeedAppearances` aus ihrem Wert, wie
    Poppler. Ohne `/BS` zeichnen wir den Rahmen aus `/MK /BC` 1 pt breit (ISO 32000-1, Acrobat);
    Poppler zeichnet dann keinen.
  - **Geprüft:**
    - pdftest-Gruppe `form` (308 Prüfungen, auch unter Wine): die acht verschlüsselten Dateien
      aus `tests/read`, Querverweis-Ströme mit Objektströmen, reparierte Dateien, direkte Felder,
      Signaturen, feindliche Formulare (Zyklen, 200 Ebenen, 100 000 Widgets, Werte von 1 MB)
    - `tools/pdf_form_check.py` (125 Prüfungen in 12 Fällen): qpdf findet in den ausgefüllten
      und flachen Dateien keinen Fehler und liest jeden gesetzten Wert; Poppler liest sie wie wir,
      unser Leser liest Popplers ausgefüllte Formulare, ausgefüllte und flache Seiten zeichnen wie
      pdftoppm; die Signatur einer mit openssl signierten Datei lässt sich nach dem Ausfüllen
      laut pdfsig weiter prüfen (über die signierten Bytes, pdfsig sieht die spätere Fassung);
      die beiden Formulare von CUPS mit lateinischem und kyrillischem Text

  Verschlüsseln (U24a): `Document::set_encryption` verschlüsselt neue Dateien
  ([`encrypt.rs`](../lib/pdf/src/encrypt.rs)) mit AES-256 (Revision 6; in PDF 1.7 mit Adobes
  Erweiterungsstufe 8) oder AES-128 (Revision 4), mit Benutzer- und Besitzerpasswort und den
  Rechten des Benutzers; RC4 wird nicht geschrieben. Schlüssel, Salze und Datei-ID kommen aus dem
  Zufall des Systems oder aus einem Seed (gleiches Dokument, gleiche Optionen und gleicher Seed
  geben gleiche Bytes; im Browser nötig). Der Seed ist der Schlüssel: geheim, zufällig und für
  jede Verschlüsselung neu, feste Seeds nur für reproduzierbare Ausgaben wie Tests.
  `Update::save_full` ([`edit/full.rs`](../lib/pdf/src/edit/full.rs)) schreibt eine Datei
  vollständig neu: alles, was der Trailer erreicht, mit den Änderungen des Updates, ohne ältere
  Fassungen und Unerreichbares, mit Objektströmen und Querverweis-Strom, wenn die Datei welche
  hatte. Die Verschlüsselung bleibt, fällt weg oder wird neu gesetzt; sie zu ändern verlangt das
  Besitzerpasswort, eine Datei mit Signaturen verlangt `break_signatures`.
  - **Geprüft:**
    - pdftest-Gruppe `crypt` (544 Prüfungen, auch unter Wine): Passwörter in UTF-8 und PDFDocEncoding,
      127 Bytes (auch mitten in einem Zeichen), ein Passwort für beide, Rechte, keine Markierung im Klartext, gleiche Pixel wie unverschlüsselt, Seeds;
      die acht Dateien aus `tests/read` behalten, entschlüsselt und neu verschlüsselt; Tabellen,
      Querverweis- und Objektströme, aktualisierte, reparierte und signierte Dateien; 600
      veränderte und abgeschnittene Dateien durch `save_full`; indirekte und vom Update
      hinzugefügte `/Crypt`-Filter, Objektnummern bis 8 Millionen, ein direktes `/Root`
    - `tools/pdf_sign_check.py` (302 Prüfungen in 22 Fällen): qpdf öffnet unsere Dateien mit dem
      Passwort und ohne Fehler, lehnt sie ohne ab und liest die Rechte; Poppler ebenso, mit Titel
      und Text; pdftoppm zeichnet sie wie wir. Von qpdf verschlüsselte Dateien (AES-256, AES-128,
      mit und ohne Objektströme) entschlüsselt, neu verschlüsselt und behalten; die acht Dateien
      aus `tests/read` entschlüsselt, mit demselben Text bei Poppler und denselben Pixeln bei
      pdftoppm; ein Passwort von 128 Bytes wie bei qpdf auf 127 gekürzt; eine Datei, die Strings
      verschlüsselt und Ströme nicht, behält ihren Schutz; ein abgeschnittener AES-Strom (auch nur der IV) ist
      beim Entschlüsseln ein Fehler

  Signieren und Prüfen (U24b): [`pdf::sign`](../lib/pdf/src/sign/mod.rs) signiert in einem
  inkrementellen Update, in ein leeres oder ein neues Signaturfeld (unsichtbar oder sichtbar), als
  PAdES (`ETSI.CAdES.detached`) oder `adbe.pkcs7.detached`, mit einem Schlüssel des Programms, aus
  PKCS #12 oder einem `Signer` (Smartcard, HSM, Dienst), auch in zwei Schritten. Ein Zeitstempel
  (der Aufrufer schickt die Anfrage an den TSA) macht B-T, DSS und Dokument-Zeitstempel B-LT und
  B-LTA; Zertifizierung (DocMDP) und FieldMDP-Sperren. `sign::verify` prüft Aufbau und Lage der
  Byte-Bereiche, das CMS, den Zeitstempel, die Kette zu den Ankern des Aufrufers zur Zeit des
  Zeitstempels, OCSP aus dem DSS und die Änderungen nach der signierten Fassung
  ([`sign/diff.rs`](../lib/pdf/src/sign/diff.rs)) gegen die Zertifizierung und die Sperren. Dazu in
  x509: CMS, Zeitstempel (RFC 3161, ein privater TSA), PKCS #12, `Usage::Document` und
  `Usage::TimeStamp`.
  - **Geprüft:**
    - coretest-Gruppe `cms` (110 Prüfungen) mit Testdaten von OpenSSL (DER, BER, CAdES,
      Zeitstempel; keine privaten Schlüssel im Repository)
    - pdftest-Gruppe `sign` (88 Prüfungen): alle Schlüsselarten, Zeitstempel, abgelaufene und
      widerrufene Zertifikate, DocMDP 1 bis 3, FieldMDP, die Angriffe von Mladenov et al. (USF,
      ISA, SWA) und die Shadow-Angriffe von Mainka et al. (hide, replace, hide-and-replace),
      B-LTA, 300 veränderte signierte Dateien
    - `tools/pdf_sign_check.py`, Fall `sign` (101 Prüfungen): pdfsig und `openssl cms -verify`
      finden unsere Signaturen gültig, jede PKCS-#12-Datei von OpenSSL und cryptography signiert
      (die alte mit 3DES abgelehnt), `openssl ts -verify` prüft unseren TSA, von OpenSSL und
      cryptography signierte Dateien prüfen wir als gültig, eine Byte-Änderung als ungültig

  Offen: Knockout- und nicht
  isolierte Gruppen (wie isolierte gezeichnet), Überdrucken, Gruppen in ihrem `/CS` überblenden,
  PDF/A, CRLs beim Prüfen (sie werden gemeldet), SHA-1-Signaturen (`adbe.pkcs7.sha1`), VRI im DSS,
  JavaScript der Formulare (Format, Berechnung), Rich Text in Feldern (`/RV`), XFA, senkrechte
  Formen, die nur das `vert`-Feature einer Ersatzschrift kennt (ー).
- **P2** · *erledigt* (2026-11-24, U18) · `physics`: Starrkörper mit Kontakten, Gelenken und einem Löser
  ([`physics/src/sim.rs`](../lib/physics/src/sim.rs), [PHYSICS.md](PHYSICS.md) „Starrkörper“). `Simulation` bewegt statische,
  kinematische und dynamische Körper in ihrer `World`, Strahlen, Casts und der Character-Controller sehen sie; Masse aus Form
  und Dichte (Hüllen über ihre Tetraeder), Reibung, Restitution, Rollwiderstand, Ebenen, Sensoren, Bullets, Kreiselkräfte.
  Der Soft Step von Box2D v3 in 3D (vier Teilschritte, Kontakte und Gelenke als gedämpfte Federn, Relax), Kontaktpunkte wie
  in Jolt (die Flächen beider Formen entlang der Normale aus GJK und EPA geschnitten, bis zu vier, gegen Netze je Dreieck mit
  den aktiven Kanten), spekulative Kontakte so weit ein Körper im Schritt kommt, Sweeps schneller Körper und ein Strahl des
  Schwerpunkts gegen alles, was sich nicht bewegt, schlafende Inseln, Kontakt- und Sensorereignisse. Gelenke: Kugel mit
  Kegel und Verdrehung, Scharnier, fest, Schieber, Abstand (Seil, Stange), mit Grenzen, Motoren und Federn, genug für
  Ragdolls. `Simulation` ist `Clone`: eine Kopie rechnet zu denselben Bits weiter (Zurückspulen im Netzspiel). Geprüft in
  `physicstest` mit acht neuen Gruppen (1796 Prüfungen: Massen gegen geschlossene Formen, Scheiben und Tonons Tetraeder,
  freie Bewegung gegen die genauen Summen des Integrators, Reibung, Restitution, Rollen, Stapel, Pendelperioden, Ketten,
  Grenzen, Ragdolls, ein Kügelchen mit 500 m/s gegen eine 1 mm dünne Wand, Würfe mit 150 m/s auf den Boden, zufällige
  Szenen mit allen Gelenken ohne Energiegewinn); eine dritte Prüfsumme, gleich unter Linux, Windows (Wine) und in
  WebAssembly unter Node.
  Die Tests fanden auf dem Weg: Kontaktspalte, die an der Oberfläche einer rollenden Kugel verfolgt wurden (ein Kügelchen
  ging durch die Wand), eine Kapsel, die schräg nur ein Ende anbot (sie kippte durchs Netz), leichte Körper, die schwere
  durch den Boden drückten, Gelenke, die einander widersprechen und Energie gewannen (bis zum 60-fachen).
  Kosten auf einem Kern eines i7-1165G7: 207 Körper 0,9 ms je Schritt, 1339 Körper (731 wach) 15 ms, eine Pyramide aus 210
  Kisten 2,1 ms.
  Offen: Massenverhältnisse über 1:10 sacken (1:100: 4 cm), weiche Gelenke geben im Aufprall nach (ein Ragdoll bis
  3,5 cm und 11°), Sweeps drehen nicht, eine Form je Körper, keine Threads; macOS und Android nicht gelaufen.
- **P2** · *erledigt* (2026-11-21, U7) · `installer`: Die Seiten sprechen die Sprache des
  Benutzers (Deutsch, Englisch, Französisch, Spanisch, Italienisch, Niederländisch, Polnisch,
  Arabisch, Hebräisch; die Namen und Beschreibungen der Stile aus `styles/S/INFO` mit). Die
  Optionsseite fragt, für wen: für alle Benutzer nach Program Files mit HKLM und den
  gemeinsamen Verknüpfungen; ohne Administratorrechte startet sich das Setup mit ihnen neu (UAC)
  und macht danach weiter, der Uninstaller ebenso. `--quiet` installiert und entfernt ohne
  Fenster (Optionen für alles auf den Seiten, `--log`, Exit-Codes 0 / 1 / 2 / 740,
  `QuietUninstallString`). Mit einem Stil im Paket entfällt die Stilseite. Geprüft mit
  `tools/setup_check.py` (Windows oder Wine). Arabisch und Hebräisch stehen seit 2026-11-22 in
  der richtigen Reihenfolge (Abschnitt 5, RTL-Layout; gesehen mit `setup_check.py --shots` unter
  Wine). Offen: die Fragen der .deb (debconf) sind deutsch.
- **P2** · *erledigt* (2026-12-05, U10, U28a, U28b, U28c) · `netchan` außer der Sicherheit: Neben den Paketen ein zuverlässiger,
  geordneter Teilkanal über UDP und WebSocket ([`netchan/src/reliable.rs`](../lib/netchan/src/reliable.rs),
  [TRANSPORT.md](TRANSPORT.md) „Zuverlässige Nachrichten“): `send_reliable` nimmt Nachrichten bis 1 MiB, in Stücken von
  einer Nutzlast (die neue Paketart RELIABLE mit den Folgenummern und Acks von DATA), wiederholt nach `Lost` oder einer
  Zeitgrenze wie der Probe-Zeitgrenze von QUIC, gesendet mit festem Tempo unter den Grenzen des Servers; der Empfänger
  setzt zusammen und liefert genau einmal in Reihenfolge, Gegenüber, die das Protokoll brechen, werden getrennt. DATA
  blieb gleich (`gametest --netsum` blieb `4118995e45c0c067`). Geprüft in `nettest --test reliable` (ein Hauptbuch
  gegen Verlust, Duplikate, Umordnung, den Umlauf der Nummern, das Tempo, die Grenzen, feindliche Gegenüber) und über
  echte Sockets (`udp`, `wschan`). Seit U28a (2026-12-05) unzuverlässige Nachrichten über einer Nutzlast
  ([`netchan/src/frag.rs`](../lib/netchan/src/frag.rs), TRANSPORT.md „Unzuverlässige Nachrichten in Stücken“):
  transparent in `send` bis `max_unreliable` (64 KiB), als 2 bis 255 Pakete der neuen Art FRAGMENT, ganz oder gar nicht
  beim Empfänger, ein `Delivered` oder `Lost` je Nachricht unter der Nummer des ersten Stücks (endet die Verbindung vorher,
  keines von beiden); beim Empfänger höchstens
  16 Nachrichten im Bau, 4 × `max_unreliable` Bytes und über UDP 1 s, eine zu große ganz verworfen, kaputte Köpfe getrennt. DATA
  blieb gleich (`netsum` unverändert). Geprüft in `nettest --test frag` (170 Prüfungen: ein Hauptbuch je Nachricht gegen
  Verlust, Duplikate und Umordnung, ganze Nachrichten gegen (1 − p)^n, die Grenzen, Fluten erster Stücke, Speicher,
  Zeitlimit, kaputte Köpfe), über echte Sockets (`udp`: 40 Nachrichten bis 64 KiB hin und zurück) und im Fuzzing.
  Seit U28b (2026-12-05) eine Staukontrolle über UDP ([`netchan/src/cc.rs`](../lib/netchan/src/cc.rs),
  TRANSPORT.md „Staukontrolle“): NewReno wie RFC 9002: alle Pakete mit Nutzlast zählen im Fenster, Pacing nur für den zuverlässigen Teilkanal (`send` geht sofort), Verlust nach drei Paketen
  oder 9/8 der Umlaufzeit (das `Lost` der App blieb), Fast Retransmit, der zuverlässige Teilkanal im Fenster und unter
  `reliable_bytes_per_s`, mindestens mit der Hälfte des Fensters; `send` nur beratend (`congestion()`, auf Wunsch
  `Error::Congested`); bei vollem Fenster höchstens zwei Proben je Zeitgrenze, anhaltender Stau nach RFC 9002 §7.6.
  DATA blieb gleich (`netsum` unverändert). Geprüft in `nettest --test cc` (73 Prüfungen) an einem
  simulierten Engpass gegen ein TCP Reno aus dem Lehrbuch: Leitung voll, auf 64 kB/s 2,7 % statt 56 % Verlust, neben TCP
  Verhältnis 1,00, 0,90 und 0,77 auf drei Leitungen (auf der kleinsten von neun, 0,5 MB/s mit 20 ms, 3,59), zwei Flüsse Jain 1,0, Wechsel der Rate, 1 % Verlust wie TCP, die Grenzen des Servers,
  Spielverkehr. Seit U28c (2026-12-05) NAT-Traversal ([`netchan/src/rendezvous.rs`](../lib/netchan/src/rendezvous.rs),
  [`host.rs`](../lib/netchan/src/host.rs), TRANSPORT.md „NAT-Traversal“): `Host`, ein UDP-Socket, der annimmt und
  verbindet; ein netchan-Server als Rendezvous (WHOAMI wie STUN, REGISTER, `introduce`), PUNCH mit MAC unter einem
  Stanzschlüssel, beantwortet an die Absenderadresse, die Verbindung mit gepinntem Schlüssel des Gastgebers; ohne Erfolg
  in 3 s oder nach einem Fehlschlag weitergeleitet über den Server (RELAYED, Ende zu Ende versiegelt, unter
  `relay_bytes_per_s`; den Gastgeber beglaubigt das nur mit dem Schlüssel aus seinem REGISTER, und auch diesen liefert
  das Rendezvous im INTRO: Gegen ein Rendezvous, das lügt, schützt es nicht). Geprüft in `nettest --test nat` (68 Prüfungen) in einem simulierten Internet mit NATs nach RFC
  4787: alle 25 Paare aus fünf Arten wie erwartet (weitergeleitet nur symmetrisch gegen Port-Restricted oder
  symmetrisch), dasselbe NAT über das LAN, gefälschte und wiederholte PUNCH, jemand in der Mitte, fremde Weiterleitung,
  Fluten; dazu zwei echte `Host`s auf Loopback in `udp`. Gemeldet, nicht geändert: Der Gastgeber braucht mit
  PERMISSIONS `net.connect` für seine Peers (`plat::policy`). Offen außerhalb dieses Pakets: Messungen zwischen echten
  Rechnern und hinter echten NATs, Android (G7d Teil 2).
- **P2** · *teilweise* (2026-12-06, U26c) · `cas` (BackupCraft): Der Speicher ist eine Schnittstelle,
  `cas::Store` ([`cas/store.rs`](../lib/cas/store.rs)): Objekte nach Art und Name, wie S3, SFTP oder WebDAV sie
  halten (`get`, `get_range`, `put`, `delete`, `list`, `init`, `lock`). Ein `put` ist atomar und dauerhaft;
  Chunks und die Reparatur eines verlorenen Index lesen nur Bereiche. Der Ordner ist die erste Umsetzung
  (`cas::Folder`, auch auf Mounts wie `mem://`), `Repo::create_in` / `open_in` nehmen jede andere. Behoben: Ließ
  sich der Ordner der Snapshots nicht lesen, nahm gc das für „keine Snapshots“ und löschte jedes Paket; jetzt
  bricht es ab. Geprüft in `coretest --only cas` (der ganze Ablauf im Ordner und in einem Speicher des Tests,
  dazu ein Speicher, der Fehler macht), mit BackupCraft `http_smoke.py` und `tools/bc_crash.py`.
  Seit U26a (2026-12-05) S3: der neue Crate `netfs` ([`netfs/src/s3.rs`](../lib/netfs/src/s3.rs)) ist ein
  allgemeiner S3-Client auf dem HTTP-Client von `netio` (SigV4, Bereiche, Listen in Seiten; was der Server
  antwortet, wird geprüft: ein Body ohne Länge, ein falscher Bereich, eine abgeschnittene, sich wiederholende
  oder kaputte Liste sind Fehler, nie eine Teilliste; Wiederholungen nach vorübergehenden Fehlern, die Uhr des
  Servers nach RequestTimeTooSkewed). `cas::remote::S3Store` ([`cas/remote/s3.rs`](../lib/cas/remote/s3.rs))
  legt ein Repository wie den Ordner ab; die Sperre ([`cas/remote/lock.rs`](../lib/cas/remote/lock.rs)) sind
  Sperrobjekte, geschrieben und zweimal gelistet (sicher unter der starken Konsistenz von S3), verwaist nach
  30 Minuten nach der Uhr des Servers, alle 5 Minuten von einem Thread aufgefrischt; wer seine verliert (von
  außen entfernt, nach der Serveruhr verwaist, 25 Minuten ohne Auffrischung), schreibt nicht mehr (`InUse`).
  Nach dem Review behoben: die 25 Minuten zählen den Ruhezustand mit (die größere Spanne von monotoner und
  Wanduhr, `Stamp`; die monotone Uhr steht unter Linux und Apple im Ruhezustand), eine Auffrischung, deren
  Liste oder Schreiben erst danach fertig wird, gilt nicht; startet der Thread nicht, wird die Sperre nicht
  genommen; eine Liste ohne Serverzeit (`Date`) nimmt keine Sperre statt der lokalen Uhr; eine Seite mit
  weniger Einträgen als ihr `KeyCount`, ein kurzer Bereich vor dem Ende des Objekts und ein 416 für einen
  Bereich mitten im Objekt sind Fehler. Aus dem zweiten Review: als verloren gilt die Sperre, wenn das eigene
  Sperrobjekt nach der Serveruhr verwaist ist (nicht mehr bei einem fremden daneben: ein Neuling, der aufgibt,
  ließ sonst den Halter verlieren); ein gescheitertes Schreiben der Sperre wird wieder entfernt (ein Versuch:
  scheitert auch das Entfernen, sperrt das Objekt bis zum Ablauf seiner Frist); der
  Auffrisch-Thread hat 256 KiB Stack (eine Auffrischung ist eine ganze Anfrage mit TLS); unsichere
  `LockTimes` lehnt `acquire` ab; `Config::aws` nimmt nur Regionen und Bucket-Namen nach den Regeln von S3
  (beide gehen in den Hostnamen). Geprüft in `coretest --only
  netfs` (70: die vier SigV4-Beispiele der AWS-Doku, ein S3-Server des Tests, der seine Antworten absichtlich
  bricht) und `--only cas` (der ganze Ablauf in S3, die Sperre bis zu drei gleichzeitigen Anwärtern und
  verlorenen Sperren, auf einer Uhr des Tests Ruhezustand und verspätete Auffrischungen, ein Thread, der unter
  `prlimit` nicht startet, gc bricht bei abgeschnittener Liste ohne Löschen ab; jede dieser Prüfungen fiel mit dem
  jeweils entfernten Schutz durch), mit `tools/netfs_interop.py` (curl `--aws-sigv4` gegen den Testserver,
  `rclone serve s3` 1.76 gegen netfs und cas: 66 Prüfungen), BackupCraft `http_smoke.py` und
  `tools/bc_crash.py`.
  Seit U26b (2026-12-05) WebDAV: `netfs::dav` ([`netfs/src/dav.rs`](../lib/netfs/src/dav.rs)) mit PROPFIND
  (jeder Eintrag direkt im gefragten Ordner, jede Datei mit Größe und Zeit, sonst ein Fehler), MOVE, LOCK.
  `cas::remote::DavStore` ([`cas/remote/dav.rs`](../lib/cas/remote/dav.rs)) schreibt nach `tmp/`, fragt die
  Größe zurück und verschiebt auf den freien Namen (atomar); `repo.json` und ein erneut gespeicherter Snapshot
  ersetzen eine Datei, und ein überschreibendes MOVE entfernt das Ziel zuerst (RFC 4918): darum wird die alte
  Fassung erst nach `tmp/` beiseitegeschoben, die neue auf den freien Namen verschoben und die alte entfernt;
  scheitert das, kommt die alte zurück, und wo auch das scheitert, liest der Speicher sie aus `tmp/`, bis der
  nächste Halter sie zurücklegt. Gesperrt wird mit dem LOCK des Servers, wo er Klasse 2 hat,
  sonst mit den Sperrobjekten (dafür bekam `remote::lock` `LockKeeper` und `hold`). Behoben noch vor dem
  Merge: ein gescheitertes MOVE von `repo.json` löschte die Temp-Datei und damit die letzte vollständige
  Konfiguration. Aus dem Review von U26a auch hier: ohne `Date` nimmt `DavStore` keine Sperre mit
  Sperrobjekten (und räumt `tmp/` nicht auf), Bereiche werden wie bei S3 geprüft, `LockKeeper::renew` fragt
  zwischen seinen Schritten, ob die Auffrischung noch rechtzeitig kommt. Aus dem Review von U26b: ein Server
  darf seine Sperre kürzer gewähren als erbeten (nginx-dav-ext: eine Minute); `Dav::lock` und `refresh` lesen
  die gewährte Zeit aus `lockdiscovery`, `DavStore` frischt dann innerhalb dieser Zeit auf (verloren nach
  drei Vierteln); ohne Angabe, oder bei einer kürzer gewährten Auffrischung, hält er keine Server-Sperre.
  Ebenfalls aus dem Review: MOVE wird von netfs nicht wiederholt (nicht idempotent), `DavStore` wiederholt es
  selbst, solange die Quelle da ist, und erkennt ein ausgeführtes MOVE mit verlorener Antwort; Ordner, die
  da sind, aber MKCOL mit 403 ablehnen, gelten als da; `LOCK` wird vor dem LOCK als Datei geschrieben (keine
  Lock-null-Ressource wie bei Apache mod_dav_fs, an der jede Liste scheiterte); Namen in `tmp/` tragen die
  Zeit, damit von zwei beiseitegelegten Fassungen die spätere gelesen wird.
  Aus dem dritten Review (CodeRabbit, 2026-12-06, nach dem Merge von U26b in U26a): ein gescheitertes Ersetzen
  hinterlässt die alte Fassung, nie eine nur hochgeladene neue (s. o.; vorher blieb die neue in `tmp/` und wurde
  gelesen, und ein erneut gespeicherter Snapshot konnte ganz verloren gehen); eine nie veröffentlichte neue
  Fassung in `tmp/` wird nie gelesen. Sperrobjekte tragen im Namen die Lebensdauer ihres Halters, und ein
  Neuling mit kürzeren Zeiten wartet die längere ab (sonst übernahm er eine Sperre, die der Halter noch hielt);
  verwaist erst nach mehr als `stale_s` (die Zeiten des Servers sind abgeschnittene Sekunden); `stale_s`
  höchstens einen Tag. Ein Schreiben oder Löschen, das nach einem vorübergehenden Fehler wiederholt würde, fragt
  vorher die Sperre (S3 `put_if` / `delete_if`, WebDAV `delete_if` und die MOVE-Schleife), damit nach dem Verlust
  nichts mehr geschrieben wird. Was bleibt, steht im Kopf von `lock.rs`: ein Schreiben, das schon unterwegs ist,
  kann keiner dieser Speicher abweisen (kein Fencing auf S3, WebDAV, SFTP). `Dav` sendet Basic-Zugangsdaten nur
  über https oder an diesen Rechner; S3-Listen kommen URL-kodiert (jeder Schlüssel lässt sich listen), müssen eine
  Länge haben, die Serverzeit ist die der letzten Seite, HEAD auf einen fehlenden Bucket ist ein Fehler, HTTP-Daten
  mit Feldern außerhalb ihres Bereichs sind keine Zeit. Nicht prüfbar bleibt jede Seite ohne `KeyCount`, die
  Schlüssel auslässt (manche Server lassen `KeyCount` weg). `netfs_interop.py` erreicht https-Endpunkte mit dem
  Vertrauen des Systems und schreibt nur an einen leeren Ort.
  Aus dem vierten Review (CodeRabbit, 2026-12-06): die Zeit seit der letzten Auffrischung zählt den
  Ruhezustand auch dann, wenn die Wanduhr währenddessen zurückgestellt wurde (neu `plat::boot_time_us`:
  CLOCK_BOOTTIME unter Linux und Android, wo die monotone Uhr im Ruhezustand steht); eine Sperre, deren
  Nehmen selbst `lost_ms` dauerte, wird nicht ausgegeben; eine verspätete Auffrischung einer aufgegebenen
  Sperre lässt die nächste derselben Instanz in Ruhe (Generation je Sperre); `S3Store` bewertet jedes
  Sperrobjekt nach dem `Date` seiner eigenen Listenseite. `DavStore` legt die alte Fassung nur zurück,
  solange die Sperre gehalten wird, löscht beim Löschen zuerst die beiseitegelegten Fassungen, schaut als
  Leser nach einem Fehlgriff noch einmal am Platz nach (eine Ersetzung, die zwischen seinen Blicken fertig
  wurde) und fragt beim Aufräumen von `tmp/` vor jedem Löschen die Sperre. `netfs`: ein PROPFIND ohne den
  Ordner selbst ist ein Fehler (sonst galt er als leer, und gc hätte Packs gelöscht), ebenso ein zu tiefes
  gemeinsames Präfix, ein `Last-Modified`, das kein Datum ist, ein 416 mitten im Objekt (ohne Längenangabe
  über die Größe nachgefragt) und ein fehlschlagender GET nach dem 404 eines HEAD; „this machine“ folgt
  genau der Regel, nach der netio einen Proxy umgeht. Bleibt, als Lücke in netio (Bereich der
  Sicherheits-Sitzung): ein Client mit Verbindungspool sendet ein unbeantwortetes PUT oder DELETE von sich
  aus noch einmal; Speicher mit Sperre sollen einen Client ohne Pool bekommen (dokumentiert).
  Aus dem fünften Review (CodeRabbit, 2026-12-06): ein fallen gelassener Guard wartet auf eine laufende
  Auffrischung; ein Schreiben wartet auf eine laufende Auffrischung und startet nach einer gescheiterten erst nach
  einer gelungenen; Wiederholungen eines Schreibens nur unter der Sperre, unter der es begann
  (`LockState::ticket` / `still`); eine Auffrischung, die erst nach `lost_ms` scheitert, verliert die Sperre; das
  eigene Sperrobjekt gilt nach derselben Regel als verwaist wie für Neulinge; das Neuschreiben einer Auffrischung
  wird nur rechtzeitig wiederholt (`LockRoom::write_if`). `DavStore`: jedes Löschen fragt die Sperre auch vor dem
  ersten Versuch, ein 202 gilt erst, wenn die Datei weg ist, ältere beiseitegelegte Fassungen gehen vor dem
  Beiseiteschieben der aktuellen, eine beim Aufräumen verlorene Sperre wird nicht ausgegeben, unsichere Zeiten
  werden vor dem LOCK abgelehnt, `get_range` sieht, was `get` sieht, und `init` nimmt die Reste eines
  abgebrochenen Anlegens nicht für ein Repository (ebenso `S3Store` ein verwaistes Sperrobjekt). `netfs`: doppelte
  Schlüssel in einer Liste sind ein Fehler, signierte Anfragen gehen über http nur an diesen Rechner (sonst
  `Config::plain_http`), `http_time` prüft die Form vor dem Parsen. `Repo::create_in` schaut unter der Sperre
  noch einmal nach `repo.json`; Änderungen an `repo.json` bauen auf dem gespeicherten Stand auf. Dokumentiert:
  fehlende Mitglieder einer PROPFIND-Antwort sind nicht erkennbar, die Grenze ohne Fencing.
  Aus dem sechsten Review (CodeRabbit, 2026-12-06): Prüfung und Ticket eines Schreibens in einem Schritt
  (`LockState::begin`), ein Schreiben ohne Sperre endet, sobald inzwischen eine genommen wurde, das Ticket einer
  früheren Sperre frischt keine spätere auf, eine Sperre erst nach dem Start ihres Threads, die nächste
  Auffrischung `refresh_ms` nach dem Beginn der letzten; `DavStore` lädt nach `tmp/` nur unter der Sperre hoch,
  Ersetzungen und Löschungen von `repo.json` und Snapshots einer Instanz laufen nacheinander, die Server-Sperre
  wird nur innerhalb von `lost_ms` erneut erbeten; `netfs`: eine 404 gilt nur mit `NoSuchKey` als fehlender
  Schlüssel, doppelte Namen auch innerhalb einer Seite, Bucket-Namen nach den S3-Regeln, `http_time` liest auch
  RFC 850 und asctime, PROPFIND verlangt den Ordner selbst als bestätigte Collection, dreistellige Statuscodes und
  hrefs desselben Servers, ein 202 auf das Löschen eines Ordners zählt erst, wenn er weg ist; `Repo` liest nach
  einem unklaren Schreiben von `repo.json` die Aufbewahrungsfrist neu, bevor es löscht. Dokumentiert: eine
  Serveruhr, die um mehr als die Lease vorspringt, lässt einen Neuling eine noch gehaltene Sperre übernehmen.
  Aus dem siebten Review (CodeRabbit, 2026-12-06): ein Löschen hält die Sperre von `repo.json` von der
  Prüfung der Aufbewahrung bis zum DELETE (eine Erhöhung unterwegs, auch mit verlorener Antwort, kommt vorher
  und zählt oder wartet); `put_if`, `delete_if` und `refresh_if` fragen auch vor dem ersten Versuch
  (`Error::Stopped`; bei S3 nach dem Hash des Bodys); http nur an diesen Rechner nach dem Host, an den die
  Anfrage geht (ein Bucket-Name vor einer Loopback-Adresse ist ein anderer), und TLS nur für das Schema
  „https“, das netio dafür nimmt (auch bei `Dav`); eine Listing-Seite eines anderen Präfixes, ein Sperrname auf
  zwei Seiten und ein Name zweimal in einer PROPFIND-Antwort sind Fehler; `DavStore` fragt einen vorhandenen
  Ordner mit '/' ab, räumt in `tmp/` nur seine eigenen Dateien weg (Objektname mit 24 Hex-Ziffern) und nimmt
  einen Ort mit fremden Dateien in `tmp/` oder `locks/` nicht für ein neues Repository. Dokumentiert: Wiederholungen
  sind nur ohne zweiten Schreiber desselben Namens sicher (`Retry::NONE`, ein Client ohne Pool), `boot_time_us`
  ist auf einem Android-Kernel ohne CLOCK_BOOTTIME `time_us` (auch an `Stamp`). Aus dem achten Review: der
  Wettlauf-Test gibt den PUT erst frei, wenn das Löschen seinen Snapshot gelesen hat; Fehler der Testserver, die
  einem Listing gelten, warten auf eines (`DupEntry`, `NoSelf`, `SelfUntyped` nicht beim Depth-0-PROPFIND),
  `OtherPrefix` nennt stets ein anderes Präfix; `netfs_interop.py` reserviert den Ort eines WebDAV-Laufs auf
  dem Server (MOVE ohne Überschreiben auf `<Lauf>.claim`), benennt Läufe nach Zeit und 16 Zufallsbytes und
  meldet ein gescheitertes Listing samt möglicher Reste; das Aufräumen von `tmp/` ist als bestmöglich
  dokumentiert. Aus dem neunten Review: der zweite Wettlauf-Test sieht den Start der Erhöhung, bevor er das
  DELETE freigibt; PROPFIND-Fehler des Testservers warten auf einen Pfad innerhalb von `fault_path`;
  `tmp_name` kennt Altstände nur von `repo.json` und Snapshots; ein Delimiter direkt nach dem Präfix ergibt
  ein eigenes CommonPrefix (`reports//`); eine Reservierung, deren MOVE-Antwort verloren ging, gilt nur
  bei fehlender Quelle und vorhandenem Ziel als eigene, sonst wird der mögliche Rest genannt. Aus dem zehnten
  Review: beide Wettlauf-Tests prüfen direkt, dass die Sperre von `repo.json` während des gehaltenen PUT bzw.
  DELETE belegt ist (ein Leser kehrt nicht zurück); die Doku trennt `Stopped` vor dem ersten Versuch vom
  Fehler des Versuchs davor; `netfs_interop.py` nennt auch die eigene Claim-Datei und nach einem unklaren
  MKCOL den Laufordner als möglichen Rest.
  Geprüft in `coretest --only netfs`
  (188, mit einem WebDAV-Server des Tests, der seine
  Antworten bricht) und `--only cas` (421: der ganze Ablauf mit Server-Sperre und mit Sperrobjekten, halb
  gespeicherte PUTs, das gescheiterte Ersetzen von `repo.json` und eines Snapshots, Wiederholungen nach dem
  Verlust der Sperre, gc bei kaputtem PROPFIND; jeder Schutz fiel entfernt durch), mit
  `netfs_interop.py` gegen `rclone serve webdav` (116; rclone beantwortet ein MKCOL auf einen vorhandenen
  Ordner mit 201 statt 405), BackupCraft `http_smoke.py` und `tools/bc_crash.py`.
  Seit U26c (2026-12-05) SFTP: `netfs::sftp` ([`netfs/src/sftp/mod.rs`](../lib/netfs/src/sftp/mod.rs), das
  Protokoll ohne I/O in [`proto.rs`](../lib/netfs/src/sftp/proto.rs)) über jeden `netio::Stream`, also einen
  Kanal von `netio::ssh`: Anfragen im Flug, kurze READs nachgefragt, Größe und CLOSE nach dem Schreiben
  geprüft, `fsync@openssh.com`, `posix-rename@openssh.com`, neue Sitzung nach abgerissener Verbindung.
  `cas::remote::SftpStore` ([`cas/remote/sftp.rs`](../lib/cas/remote/sftp.rs)): exklusiv in `tmp/`, gesynct,
  geprüft, atomar umbenannt; ohne posix-rename wird eine vorhandene Datei wie bei WebDAV ersetzt (die alte
  beiseite, die neue auf den freien Namen, bei einem Fehler die alte zurück);
  Sperrobjekte nach der Uhr des Servers (Zeit einer dafür geschriebenen Datei; ein Sperrobjekt, das ohne
  seine Zeit gelistet wird, nimmt keine Sperre, statt als verwaist zu gelten). Wie beim Review von U26b:
  `Sftp::rename` wird nach abgerissener Verbindung nicht wiederholt (nicht idempotent), `SftpStore` wiederholt
  selbst, solange die Quelle da ist und die Sperre gehalten wird, und erkennt ein ausgeführtes; Namen in
  `tmp/` tragen die Zeit. Aus dem dritten Review von U26a übernommen: das Beiseiteschieben ohne posix-rename
  (vorher wurde die alte Datei erst entfernt und eine neue `repo.json` aus `tmp/` gelesen), `Sftp::remove_if`
  und die Prüfung der Sperre vor jedem neuen Versuch; aus dem vierten Review dasselbe wie bei `DavStore`
  (zurücklegen nur mit Sperre, zweiter Blick an den Platz, beiseitegelegte Fassungen zuerst löschen,
  Aufräumen nur mit Sperre), dazu fragt `SftpStore` die Uhr des Servers vor dem Listen der Sperren statt
  danach; aus dem fünften Review ebenso wie bei `DavStore` (Löschen nur mit Sperre auch vor dem ersten Versuch,
  ältere beiseitegelegte Fassungen zuerst, keine Sperre nach Verlust beim Aufräumen, `get_range` und `init`),
  dazu `Sftp::write_file_if` für das Neuschreiben der Sperrobjekte; aus dem sechsten Review die Tickets aus
  `LockState::begin`, der Upload nach `tmp/` nur unter der Sperre und nacheinander laufende Ersetzungen; aus dem
  siebten Review die Regel für `tmp/` (`remote::tmp_name`: nur eigene Uploads, beiseitegelegte Fassungen und
  Uhrproben `tmp/clock.<Suffix>` werden weggeräumt, fremde Dateien in `tmp/` oder `locks/` machen den Ort
  ungeeignet für ein neues Repository), `Sftp::write_file_if` und `remove_if` fragen auch vor dem ersten
  Versuch (`Error::Stopped`), und ein Listing, das einen Namen zweimal nennt, ist ein Fehler. Aus dem Review
  von github-actions (2026-12-09): ein exklusives Schreiben, dessen Verbindung nach dem OPEN abriss, schreibt
  seine eigene Datei auf einer neuen Sitzung noch einmal (ohne EXCL); `go` wird auch vor einem Versuch nach
  gescheiterten neuen Sitzungen gefragt; ein Strom, der beim Abräumen einer Pipeline bricht, beendet die
  Sitzung; `read_file` ohne Größe weist eine Datei über der Grenze ab statt sie abgeschnitten zu liefern;
  `SftpStore` kennt angelegte Ordner nur nach vollem Pfad (eine Wurzel „tmp“ bekommt ihr eigenes `tmp/`),
  ein Löschen entfernt Altstände jeder Art (ein gelöschtes Pack kommt beim Aufräumen nicht zurück), und
  Uhrproben in `tmp/` gehören nur `SftpStore`. Aus CodeRabbits Review von #78 (2026-12-09): `go` wird erst
  gefragt, wenn die Sitzung bereitsteht, ohne gehaltene Sperre, und die Sitzung gleich danach genommen; eine
  Sitzung, die bei einer Operation brach (auch hinter einem anderen Fehler, im CLOSE), wird verworfen; ein
  Schreiben, dessen Größe der Server nicht nennt, ist ein Fehler; Dateinamen, die kein UTF-8 sind, werden
  abgewiesen statt verändert; `netfs_interop.py` zählt eine SFTP-Sitzung, die nicht zustande kam, als Fehler
  statt auf `Folder` auszuweichen. Aus CodeRabbits zweitem Review von #78: die Grenzen des Servers werden
  eingehalten, nie angehoben (die Paketgrenze je Anfrage samt Handle); ein exklusives Schreiben wird nach
  dem OPEN nicht wiederholt, `SftpStore` nimmt dann einen neuen Namen; `Sftp::rename_if` fragt die Sperre,
  sobald die Sitzung steht; READDIR ohne Fortschritt und ein Fehler nach OPENDIR sind Fehler, kein NotFound;
  auch Pfade in Anfragen müssen UTF-8 sein; ein CLOSE mit falschem Antworttyp verwirft die Sitzung. Aus
  CodeRabbits drittem Review von #78: ohne `fsync@openssh.com` keine Puts, außer `SftpStore::allow_unsynced`;
  ein exklusives Schreiben wird nach dem gesendeten OPEN nie wiederholt; beim Abräumen einer Pipeline zählt der
  Antworttyp; `read_file` liest bis zum Dateiende; Handles höchstens 256 Bytes, INIT-Erweiterungen ganz; die
  Tests weichen nie auf `Folder` aus, synchronisieren über einen Handshake und brechen nur die Snapshot-Liste
  ab. Begründet nicht geändert: Prüfung und Senden unter einer Sperre (das wäre Fencing). Danach: Lesen von
  `repo.json` und Snapshots wartet auf die Ersetzungen des Speichers (auch `DavStore`); ein exklusives Schreiben
  folgt vor dem OPEN dem Retry. Begründet nicht geändert: ein fsync des Ordners nach dem Umbenennen (SFTP hat
  keines; OpenSSH synct nur Datei-Handles). Daraus in `cas`: ein Index, dessen Pack fehlt (ein Löschen von gc,
  das ein Absturz des Servers zurücknahm), wird beim Öffnen nicht geladen und von `gc`/`repair_index`
  entfernt. Behoben
  noch vor dem Merge:
  ohne posix-rename ersetzte `put` nur `repo.json`, andere Objekte nicht (der Store-Vertrag verlangt es;
  die Bit-Kipp-Probe des Ablaufs fiel). Geprüft in `coretest --only netfs` (183: Codec in beide Richtungen,
  ein SFTP-Server des Tests, der Verbindungen abreißt, kurz antwortet, halb speichert, falsche IDs und zu
  große Pakete schickt; mit U26a und U26b 269) und `--only cas` (583; die Schutzmechanismen fielen entfernt
  durch), mit
  `netfs_interop.py` gegen OpenSSH 10.2 (sshd + sftp-server über `netio::ssh`, 66 Prüfungen; OpenSSHs `sftp`
  und curls `sftp://` daneben), BackupCraft `http_smoke.py` und `tools/bc_crash.py`. Die Bibliothek nimmt jeden
  Kanal; Tests und Interop starten sftp-server bis auf Weiteres per Exec (Pfad nötig), weil `netio::ssh` den
  Request „subsystem“ noch nicht kennt (Übergabe an die Sicherheits-Sitzung). Offen: der Start über das
  Subsystem, sobald `netio::ssh` ihn hat (reine SFTP-Zugänge mit `ForceCommand internal-sftp` erlauben kein Exec); Apache mod_dav und MinIO nicht geprüft (nicht
  installiert, keine MinIO-Binärdateien mehr); WebDAV nur mit Basic-Anmeldung (kein Digest); BackupCraft
  bietet die Speicher noch nicht an; weiterhin ein Halter je Repository (mehrere Prozesse, die zugleich sichern, bräuchten
  geteilte Sperren und einen Index, der nachgeladen wird; das Sperrobjekt hat dafür schon `exclusive`).
- **P2** · *teilweise* (2026-11-22, U9; 2026-12-05, U27a) · `datastore`: Indizes und Verschlüsselung (U9), die
  Datensätze in einer Seitendatei auf der Platte statt im RAM (U27a). Indizes ([`datastore/index.rs`](../lib/datastore/index.rs)):
  jeder Commit hält sie aktuell, auf einem Feld (`Index::field("owner.id")`, ein Array gibt je Element einen
  Schlüssel) oder einer Funktion des Datensatzes (`Index::by`; nach einem Öffnen erst, wenn `add_index` ihn
  wieder anmeldet, also vor dem ersten Schreiben), auf Wunsch eindeutig (`unique()`: eine
  Transaktion, die das bräche, wird vor dem Schreiben abgelehnt, `StoreError::Conflict`); `find`, `find_one`,
  `range` in beide Richtungen mit Grenze, `count_key`. Schlüssel sind Strings, Wahrheitswerte und ganze Zahlen,
  genau. Verschlüsselung ([`datastore/seal.rs`](../lib/datastore/seal.rs)): `Store::open_encrypted` und
  `Journal::open_encrypted` mit einem 32-Byte-Schlüssel versiegeln jede Seite, jeden Rahmen des Logs und jede
  Zeile eines Journals (XChaCha20-Poly1305); eine Schlüssel-ID in der Meta-Seite unterscheidet einen falschen
  Schlüssel von Schaden (`StoreError::Key`, nie „repariert“). `rekey` verschlüsselt einen Speicher, wechselt den
  Schlüssel oder entschlüsselt, ohne Zwischenzustand; `Journal::rekey` schreibt die Monate neu und ist nach einer
  Unterbrechung wiederholbar. Behoben (U9): Unter Windows schlug ein zweites `compact()` ohne Transaktion
  dazwischen fehl (das Log wurde ein zweites Mal geöffnet).

  Auf der Platte (U27a): Die Datensätze liegen in B+-Bäumen aus Seiten zu 4 KiB in `data.jfs`
  ([`datastore/page.rs`](../lib/datastore/page.rs), [`btree.rs`](../lib/datastore/btree.rs)), das WAL davor bleibt
  (ein fsync je Commit mit `Options::durable`, ohne keiner; Rahmen wie bisher). Ein Checkpoint schreibt die geänderten Seiten per Copy-on-Write an
  freie Stellen, synct und schreibt dann die Meta-Seite in den anderen von zwei Slots; jeder Zeiger trägt die
  Prüfsumme seiner Seite (im Klartext zweimal xxHash64: gegen Schaden und Seiten aus anderer Zeit, nicht gegen
  Absicht; versiegelt das AEAD-Tag), so fallen eine beschädigte und eine aus früherem Stand zurückgelegte Seite
  beim Lesen auf (BLAKE3 kostete 20 µs je Seite: `crypto::blake3` ist portabler Code ohne SIMD, 194 MB/s).
  Öffnen liest die Meta-Seite und das WAL seit dem letzten Checkpoint, nicht mehr jeden Datensatz. Kodierung: JSON in Seiten und WAL (nach Abwägung gegen eine Binärkodierung). Indizes sind
  Bäume derselben Datei, die Checkpoints mit den Datensätzen ändern, und passen nach jedem Absturz zu ihnen;
  `Index::field` steht mit dem Pfad im Katalog und wird ab jedem Öffnen ohne `add_index` gepflegt, `Index::by` mit
  einer Version (`Index::version`); ein neuer Index wird in Stücken gebaut. Scheitert der Ersatz eines Index mit `Conflict`, bleibt der alte erhalten -- außer bei einem nach dem Öffnen nicht wieder angemeldeten `Index::by`, dessen Sammlung sich geändert hat: den verwirft schon der Checkpoint vor dem Neubau. Die Closure von `write` liest über
  eine `View` statt `&Data` (bricht die API); neu sind `scan` (in Stücken, ohne die Sperre dazwischen),
  `vacuum`, `check`, `damage` und `Options::cache_bytes`. Eine beschädigte Seite lassen die Leser aus (`scan` endet dort mit `Corrupt`), `damage()`
  nennt sie, Commits werden abgelehnt, bis ein Öffnen mit `repair` den lesbaren Rest rettet. Eine beschädigte
  neueste Meta-Seite gilt nur dann als Absturz beim Schreiben, wenn das WAL lückenlos an die vorige anschließt,
  sonst `Corrupt` (ein stilles Zurückfallen auf die vorige fand der erste Testlauf). Ein Speicher von 0.2 wird
  beim ersten Öffnen umgewandelt. Grenzen: ids bis 1000 Bytes, Namen bis 255, Pfad oder Version eines Index bis
  1000, ein Indexeintrag bis 1 KiB (Textschlüssel und id zusammen 1020), ein Datensatz bis 16 MiB JSON, 1 Mio. Werte und 200 000 je Array oder Objekt, ein Text darin (auch ein Feldname) bis 8 MiB, kein Wert in mehr als 32 Arrays oder Objekten, eine Transaktion bis 400 000 Datensätze und 4 Mio. JSON-Werte. Nach der
  Review (CodeRabbit) behoben, je mit einem Test, der ohne den Fix fehlschlägt: eine abgebrochene Umwandlung
  hinterließ eine leere Meta-Seite, und das nächste Öffnen löschte die Dateien von 0.2; eine gewachsene
  Rahmenlänge galt als zerrissenes Ende und schnitt den letzten bestätigten Rahmen ab; eine Reparatur ohne
  gültige Meta-Seite leerte die Seitendatei (jetzt `data.bad`), schnitt ein Log nach einem Checkpoint bei 0 ab
  und prüfte einen anderen Schlüssel erst, nachdem sie Dateien geändert hatte; ein Checkpoint, der die Datei
  kürzt, schnitt die Seiten des vorigen ab; eine neueste Meta-Seite mit beschädigter Magic oder fremder
  Schlüssel-ID wurde still übergangen; `drop_index` galt erst ab dem nächsten Checkpoint (ein Absturz brachte
  einen eindeutigen Index über ein Duplikat zurück); ein ersetzter Index war nach einem `Conflict` weg; die
  Wiedergabe einer Reparatur brach an einer beschädigten Seite ab; ein beschädigter Katalog ließ sich nicht
  reparieren; `check()` las aus dem Cache. Aus der zweiten Review (Claude): eine nicht lesbare Dateigröße galt als
  leere Datei und leerte sie; eine leere `data.jfs` neben einem Log nach einem Checkpoint schnitt das Log bei 0
  ab; ein Speicher von 0.2 mit ids über 1000 Bytes ließ sich nicht mehr öffnen (mit `repair` jetzt ohne sie
  umgewandelt und genannt); eine zerrissene Meta-Seite von `add_index` oder `drop_index` verlangte `repair`
  (jetzt trägt auch die versiegelte Meta-Seite die Seq im Kopf, gleiche Seq heißt: nichts verloren); ein
  einzelner Lesefehler sperrte alle Writes. Aus der dritten Review (CodeRabbit): eine Reparatur schrieb eine
  leere Meta-Seite vor dem Wiedereinspielen (abgebrochen, schnitt die nächste das Log ab), eine kleine
  beschädigte Seitendatei wurde ohne Meldung neu angelegt, ein geleerter Meta-Slot galt als unbenutzt,
  `add_index` über einer beschädigten Seite sperrte keine Commits, `check()` las die Freiliste nicht, ein
  Datensatz von 0.2 über 16 MiB verhinderte die Umwandlung auch mit `repair`; dazu BackupCraft: ein nicht
  lesbarer Setup-Eintrag konnte neue Schlüssel anlegen lassen, das Entfernen eines Hosts prüfte den Commit
  nicht. Ein Meta-Write ohne Sync, ein nicht dauerhaft geleertes Log oder eine
  nach dem Umbenennen nicht wieder geöffnete Seitendatei sperren jetzt weitere Writes bis zum nächsten Öffnen
  (ohne Fehlerinjektion in `plat` nicht testbar). Aus der siebten Review (CodeRabbit): nach `vacuum` und
  `rekey` stand im anderen Meta-Slot die leere erste Meta-Seite der neuen Datei, und eine Reparatur nach
  einem beschädigten Slot fiel auf einen leeren Speicher zurück (jetzt geht die Meta-Seite in beide Slots);
  ein Speicher von 0.2 ohne lesbaren Snapshot wurde mit einem falschen Schlüssel und `repair` leer
  umgewandelt und sein Log gelöscht (jetzt prüfen die Rahmen den Schlüssel, und was eine Reparatur nicht
  nutzen konnte, bleibt als `<Name>.bad`); die Umwandlung hält keine Kopie des Logs mehr. Aus der achten
  Review (CodeRabbit): blieb nach einer dauerhaften Meta-Seite von `drop_index` das Leeren des Logs aus, hing
  das nächste Öffnen neue Rahmen lückenlos an die alte Marke, und eine später beschädigte Meta-Seite spielte
  ein Duplikat in den alten eindeutigen Index (jetzt leert das Öffnen ein solches Log, bevor geschrieben wird);
  `check()` übersah eine ältere, gültige Meta-Seite im aktiven Slot; ein Log, das sich nicht syncen oder
  zurückschneiden ließ, sperrte keine weiteren Writes; die Dateien von 0.2 gingen schon vor dem Ende des
  Öffnens, und was eine Reparatur behalten sollte, ging nach einem Absturz oder einem gescheiterten
  Umbenennen verloren (jetzt nennt `legacy.keep` sie vor der Meta-Seite, entfernt wird erst am Ende; bestätigt nichts den Schlüssel, bleibt auch ein Log mit zerrissenem letzten Rahmen). Aus der neunten Review
  (CodeRabbit): ein Log, das sich nach einem Checkpoint nicht leeren ließ, nahm weitere Rahmen hinter den
  alten an (jetzt gesperrt bis zum nächsten Öffnen); `check()` übersah im anderen Slot eine andere Meta-Seite
  derselben Generation; ein Rahmen der anderen Art (versiegelt im Klartext-Speicher oder umgekehrt, die Magic
  liegt außerhalb der Prüfsumme) galt trotz gültiger Meta-Seite als falscher Schlüssel, so dass auch
  `repair` nicht half (jetzt Schaden); `drop_index` ließ den Katalogeintrag einer leeren Sammlung stehen. Aus der zehnten Review (CodeRabbit): zwei
  verschiedene Meta-Seiten derselben Generation öffnete der Speicher still mit Slot 0 (jetzt wie ein beschädigter
  Slot: ohne anschließendes Log `Corrupt`); ein Indexbau hielt die Einträge eines ganzen Stücks Datensätze im
  Speicher (jetzt höchstens 16 MiB) und ließ nach einem Fehler in einer Reparatur seine Seiten unerreichbar in der
  Datei liegen (im Test 7152 statt 2525 belegte Seiten); die Aufräumarbeit an Dateien von 0.2 hielt einen
  fehlgeschlagenen `stat` für eine fehlende Datei; ohne `durable` synchronisierte der Speicher trotzdem Ordner. Dazu: ein kleiner Rahmen konnte
  über die ids in jedem Vorwärtsschlüssel ein Vielfaches an Indexeinträgen im Speicher erzeugen, ohne dass die
  Log-Schwelle einen Checkpoint auslöste (jetzt höchstens 64 MiB Einträge je Transaktion, und die Einträge im
  Speicher zählen zur Schwelle `snapshot_bytes`). Aus der elften Review (CodeRabbit): auch die
  Einträge, die ein Löschen wegnimmt, und die eines wieder angemeldeten `Index::by` zählen zu diesen Grenzen;
  der Name einer `.bad`-Datei kommt aus einem Listing statt aus einem `stat`, der fehlschlagen kann. Auf
  Nachfrage: das Öffnen schreibt beim Wiedereinspielen Checkpoints, sobald die Änderungen im Speicher die
  Schwelle überschreiten (ein Log, das mit einer größeren geschrieben wurde); der Indexbau prüft seine 16 MiB
  auch innerhalb eines Datensatzes; zwei verschiedene Meta-Seiten einer Generation mit gleicher Seq oder ohne
  `wal.log` sind `Corrupt`; `plat` liefert unter macOS und iOS kein Listing mehr, das nach einem
  `readdir`-Fehler Einträge auslässt (dort nicht gebaut: das Apple-Target ist hier nicht installiert). Aus der zwölften Review
  (CodeRabbit): das Öffnen spielt das Log Rahmen für Rahmen aus den gelesenen Bytes ein, ohne alle Nutzlasten
  zu kopieren; unveränderte Indexschlüssel einer Änderung werden nicht im Speicher gehalten; die Slot-Kopie ohne
  `wal.log` gilt nur für eine Meta-Seite der ersten Generation (eine spätere neben einem beschädigten Slot
  wäre sonst still verloren); die Reparatur eines Gleichstands baut die Indizes neu. Die Checkpoints beim Einspielen gelten auch für eine Reparatur, ein gescheiterter beendet das Öffnen; `.bad`-Namen werden ohne Groß- und Kleinschreibung verglichen. Aus der dreizehnten Review (CodeRabbit):
  `check()` prüft jeden Indexeintrag gegen die Datensätze (ein Eintrag zu einem gelöschten Datensatz fiel keinem
  Leser auf); keine Checkpoints beim Einspielen über einem unsicheren Katalog; ein Schaden im Checkpoint einer
  Reparatur führt zum toleranten Neuschreiben statt zum Abbruch; in einem Log von 0.2 bestätigt schon der erste
  gelesene Rahmen die Art des Speichers. Aus der vierzehnten Review (CodeRabbit): die Indexprüfung von
  `check()` liest jeden Rückwärtseintrag einmal (linear, nicht quadratisch je Datensatz); eine Reparatur, die die
  Indizes ohnehin neu baut, hält beim Einspielen keine Indexschlüssel; Dateien von 0.2 neben einem Speicher, den
  eine Reparatur mit verlorenen Datensätzen öffnet, bleiben als `.bad`. Aus der fünfzehnten Review
  (CodeRabbit): eine Freiliste mit einer belegten Seite fiel nicht auf, und der Checkpoint einer Reparatur überschrieb
  deren Datensätze (jetzt prüfen es `check()` und `repair`, dieses vor dem Einspielen; ein normales Öffnen nicht, es
  müsste dafür alle Bäume lesen); ein doppelter Schlüssel im Rückwärtseintrag verdeckte einen überzähligen Eintrag;
  `legacy.keep` entstand erst nach dem Neuschreiben. Aus der sechzehnten Review (CodeRabbit): `check()` verglich die
  Schlüssel eines `Index::field` nicht mit den Datensätzen (jetzt rechnet es sie neu aus; beim `Index::by` kennt sie
  nur die Funktion); eine Umwandlung, die mit `repair` Datensätze auslässt, löschte das Log, das sie noch enthielt;
  ein normales Öffnen räumte übrig gebliebene Dateien von 0.2 weg, ohne die umgewandelten Bäume zu lesen; ein
  Snapshot von 0.2 mit beschädigter Magic oder Schlüssel-ID galt als falscher Schlüssel, und `repair` kam nie zum
  älteren; ein Scan hielt zwei Stücke zugleich. Aus der siebzehnten Review (CodeRabbit): eine Reparatur übernahm
  einen Datensatz, der kein JSON ist, und ließ dafür den Feldindex weg (jetzt fehlt nur dieser Datensatz, und
  `check()` liest jeden Datensatz als JSON); begann ein umgewandelter Speicher ohne gültige Meta-Seite wieder beim
  Log, räumte das Öffnen die übrig gebliebenen Dateien von 0.2 weg; ein bis auf die Magic abgeschnittener Snapshot
  von 0.2 galt als falscher Schlüssel. Aus der achtzehnten Review (CodeRabbit): lagen noch Dateien von 0.2 da, prüfte
  ein normales Öffnen die Bäume erst nach dem Einspielen und die Freiliste gar nicht, ein Checkpoint konnte also eine
  belegte Seite überschreiben (jetzt beides vorher); ein Snapshot von 0.2 mit falscher Magic, hinter der Schlüssel-ID
  oder vor der vollen Mindestlänge abgeschnitten, galt noch als falscher Schlüssel; zwei Datensätze ohne gültiges
  UTF-8 in verschiedenen Sammlungen wurden gleich benannt (jetzt stehen Sammlung und id in Anführungszeichen und
  maskiert, so liest sich kein Paar wie ein anderes). Nicht begrenzt: eine Reparatur, die die Indizes neu baut, hält die
  Änderungen des Logs im Speicher (das Log liest das Öffnen ohnehin ganz).
  Geprüft in `coretest --only datastore` (496, unter Wine 484: acht Checks schreiben in eine offene Datei, vier erzwingen ein scheiterndes Umbenennen über die Pfadgrenze von Linux; ein Zufallsmodell gegen eine `BTreeMap` mit
  Teilen, Zusammenlegen, Überlaufseiten, kleinen Checkpoints und Wiederöffnen, im Klartext und versiegelt;
  20 000 Datensätze und einer zu 3 MiB; Meta-Slots, beschädigte und alte Seiten, Umwandlung, `vacuum`; das
  Index-Zufallsmodell über Wiederöffnen), mit `tools/ds_crash.py` (2205 Kills unter Linux, im Klartext und
  versiegelt, mit Checkpoint-Schwellen von 64 und 8 KiB, 175 unter Wine: nie eine bestätigte Transaktion verloren)
  und mit BackupCraft `http_smoke.py` und `tools/bc_crash.py`. Gemessen mit `coretest --ds-bench` (1 Mio. Datensätze zu
  etwa 150 Bytes mit einem Index, Release-Builds, auf einer Maschine unter der Last anderer Builds, daher
  Spannen): Laden 19–35 s (0.2: 42–64 s); Öffnen, bis die erste Abfrage gehen kann, 0 ms (0.2: 3,6–19 s, mit dem
  neu angelegten Index); Speicher beim Abfragen 69 MB (0.2: 1006 MB); `get` 13–15 µs (0.2: 3–6 µs), `find` mit
  1000 Treffern 7,5–8,6 ms (0.2: 2,2–9,6 ms), `range` von 20 40 µs (0.2: 40–55 µs), `filter` über alles
  1,3–1,5 s (0.2: 0,12–0,26 s: jeder Datensatz wird aus JSON gelesen). Passt alles in den Cache (100 000
  Datensätze), ist `get` 6 µs (0.2: 3 µs) und `find` gleich schnell.
  Offen: Wer den Ordner schreiben kann, kann die ganze Seitendatei samt WAL zurücklegen oder das Ende des WAL
  abschneiden, ohne dass es auffällt (U27b: Kette über WAL und Meta-Seiten, Anker außerhalb des Ordners,
  verkettete Journale); nicht im Web (U27c: OPFS in `plat`; auf Android ist `datastore` seit AN3 da); Lesen
  und Schreiben teilen eine Sperre (`filter` und `list` halten Commits auf).
- **P3** · *teilweise* · `doc_*` (jfWord): DOCX nur im eigenen Profil vollständig, andere
  Dateien nur als Textstücke; kein ODT, XLSX oder PPTX; RTF und HTML nur für die Zwischenablage.
- **P3** · *teilweise* · `eapm`: nur EAP-MD5 und EAP-PWD (für den Simulator). WPA-Enterprise
  braucht EAP-TLS, PEAP-MSCHAPv2 oder EAP-TTLS; für MSCHAPv2 fehlen in `crypto` MD4 und DES.
- **P3** · *teilweise* · `base` mischt Grundbausteine mit Werkzeugen aus dem Labor von
  JFNetworker (`cmdtree`, `hashring`, `metrics`). XML und die Kodierungen sind seit U2 in
  `formats`; `base::xml` und `base::encoding` sind nur noch Re-Exporte.

Geprüft und ohne Eintrag: `diagram_*` (das Visio-Modell als Fach-Crate), `img_pdn`, `gltf` und
`dxf` (nur Import, kein binäres DXF), `spell` (ohne Morphologie) und `update`.
