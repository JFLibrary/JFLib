# ARM64-Plan: Windows und Linux auf ARM-Prozessoren

Stand 2026-11-17, auf Basis von `main` 7c44e9cf. Umgesetzt sind ARM0 bis ARM7: `rt` und `plat` laufen
auf Linux ARM64, statisch und gegen glibc; `plattest`, `linuxtest`, `lifetest` und `sandboxtest` sind in einer ARM64-VM
grün, seit ARM4 auch Plugins und das Modul `jxlenc`. Seit ARM5 laufen `coretest`, `plattest` und die `gallery` auf
`windows-11-arm` (bis auf `screen.uis`, das der Bildschirm des Runners verhindert). Seit ARM7 ist das Speichermodell auf echter
Hardware geprüft: A56, Mac mini (M2), `ubuntu-24.04-arm` und `windows-11-arm`, jeweils mit LSE und mit LL/SC. Seit ARM8 laufen alle Skripte von
`gallery` und `jfWord`, die Fenster-Tests von `plattest` und `gputest` und `uigputest` in der VM unter Wayland und X11, auf `ubuntu-24.04-arm` und
auf `windows-11-arm`, dazu mit lavapipe; ein echtes Gerät mit GPU fehlt noch. Seit ARM9 (2026-11-19, auf `main` 3d251d39) gibt
es jedes Paketformat als eigene ARM64-Datei (`tools/package.py --arch aarch64`), ein Update-Kanal dient beiden Prozessoren, und ein
Update über `lib/update` lief auf ARM64 komplett durch (VM, `windows-11-arm`, `ubuntu-24.04-arm`); `.github/workflows/arm64.yml`
installiert jedes Format auf den Runnern, startet es und entfernt es wieder. Für den Rest gilt: Die Zahlen sind
aus dem Code gezählt, die Aufwände
geschätzt. Syscalls, Flags und `struct stat` sind mit ARM1 gegen die Kernel-Header geprüft (`tools/kernel_table_check.py`),
die Relocations mit ARM3 an einem Test-Plugin. Der Eintrag in der Roadmap steht in
[ROADMAP_2026.md](ROADMAP_2026.md) §9.

## Ziel

Alle Programme, die heute für Windows und Linux auf x86-64 laufen, laufen auch auf
`aarch64-pc-windows-msvc` und `aarch64-unknown-linux-gnu`. Gebaut wird weiter vom x86-PC aus, ein
ARM-Rechner ist nur zum Testen nötig. Die x86-64-Programme ändern sich dabei nicht.

Nicht Teil dieses Plans: 32-Bit-ARM, ARM64EC (x64-Plugins in einem ARM-Prozess), macOS und iOS.
macOS und iOS bleiben eigene Punkte der Roadmap, profitieren aber von NEON, vom ARM-Assembler und
von der Plugin-ABI.

## Ausgangslage

Schon vorhanden:

- **Android ARM64** baut, dafür gibt es `lib/rt/portable/` (`cpu`, `fx`, `math`, `mem`). Android
  nutzt aber Bionic statt eigener Syscalls, der Linux-Pfad ohne libc ist also neu.
- **`lib/simd`** hat mit `neon.rs` ein Backend für ARM64 (ARM6).
- **`lib/gpu`** enthält keinen Architektur-Code. Nur die Syscall-Nummern in `vk_dmabuf.rs` hängen an
  x86-64.
- **`lib/update/manifest.rs`** kennt `windows-aarch64` und `linux-aarch64`.
- **Werkzeuge:** Cross-Build für Linux läuft heute schon von Windows aus (`ld.lld`, eigene
  glibc-Stubs), Windows importiert über `raw-dylib`, und die ARM64-Bibliotheken des SDK liegen unter
  `Windows Kits/10/Lib/10.0.26100.0/um/arm64`. In WSL sind `qemu-aarch64`, `qemu-system-aarch64`
  (8.2.2) und die Firmware AAVMF installiert.

Nur auf x86-64 ausgelegt:

| Bereich | Umfang | Wo |
|---|---|---|
| Syscall-Nummern als Konstanten | 178 Stellen in 29 Dateien | u. a. `plat/fs.rs`, `plat/net.rs`, `plat/linux_x11.rs`, `rt/os.rs`, `gpu/vk_dmabuf.rs` |
| Syscall-Nummern als Zahl im Aufruf | 87 Stellen in 11 Dateien | vor allem `plat/process_linux.rs` (41), `plat/control_ipc_linux.rs` (22) |
| Syscalls, die es auf ARM64 nicht gibt | `open`, `poll`, `fork`, `mkdir`, `unlink`, `rename`, `readlink`, `access`, `dup2`, `chmod`, `arch_prctl` | wie oben |
| Kernel-Layouts und Flags | `struct stat`, `O_DIRECTORY`, `O_NOFOLLOW`, `clone` | `plat/fs.rs`, `plat/linux_sys.rs`, `plat/linux_sandbox.rs`, `plat/linux_thread.rs` |
| Assembler Linux | `_start` (2), Thread-Start, `sigreturn` (2) | `plat/linux.rs`, `linux_glibc.rs`, `linux_thread.rs`, `linux_crash.rs`, `linux_guard.rs` |
| Assembler `rt` | `memcpy` und Verwandte, `cpuid`, x87-Mathematik, `__chkstk`, Syscall | `rt/mem.rs`, `rt/cpu.rs`, `rt/x87.rs`, `rt/fx.rs`, `rt/os.rs` |
| Guard um Plugin-Aufrufe | Trampolin und Test-Code | `plat/plib.rs` (2 Blöcke) |
| Assembler Plugins und Module | `memcpy` und Verwandte, `ud2`, `prepare_tramp` | `plugin/mem.rs`, `plugin/lib.rs`, `plugin/fx.rs`, `modules/modrt/lib.rs` |
| Plugin- und Modul-ABI | 90-mal `extern "win64"` in 13 Dateien, auch auf Linux | `modules/`, `plat/modabi.rs`, `plat/modhost.rs`, `plat/plib.rs`, `apps/plattest/` (PaintCraft's plugins: since 2026-11 in JFLibrary/JFPainter) |
| Eigene Loader | nur `EM_X86_64` und `R_X86_64_*`, nur PE-Machine `0x8664` | `plat/linux_elfload.rs`, `plat/win_lib.rs`, `pe_verify` / `elf_verify` in `build_rs.py` |
| Crash-Berichte | `CONTEXT`, `ucontext`, DWARF-Register, Erkennen von `call` | `plat/win_crash.rs`, `plat/linux_crash.rs` |
| Sandbox | `AUDIT_ARCH_X86_64`, Liste der Syscall-Nummern | `plat/linux_sandbox.rs` |
| Pakete | `amd64`, `x86_64`, `x64` fest eingetragen | `tools/package.py`, `pkg_linux.py`, `pkg_msix.py`, `linux_task.py` |

## Entscheidungen

Das sind Vorschläge, die der Plan voraussetzt. Abweichungen ändern vor allem ARM0 und ARM4.

1. **Architektur als eigene Option:** `build_rs.py ... --arch x86_64|aarch64`, Standard `x86_64`, wie
   schon `--android-abi`. `TARGETS` der Apps bleibt unverändert. Ausgabe nach `build/win-arm64/` und
   `build/linux-arm64/`.
2. **Eine Kernel-Tabelle:** Nummern, Flags und Layouts stehen pro Architektur an einer Stelle in `rt`.
   `plat` und `gpu` definieren keine eigenen mehr.
3. **Alte Syscalls überall ersetzen:** `openat`, `ppoll`, `clone`, `mkdirat`, `unlinkat`, `renameat2`,
   `readlinkat`, `faccessat`, `dup3`, `fchmodat` auch auf x86-64. So gibt es nur einen Codepfad, und
   die bestehenden x86-Tests prüfen ihn mit. Die Sperrliste der Sandbox behält auf x86-64 auch die
   alten Aufrufe.
4. **Plugin-ABI:** x86-64 bleibt bei `win64`, vorhandene Plugins laufen weiter. ARM64 nutzt `extern "C"`,
   ein Makro wählt das aus. Plugins sind pro Architektur eigene Dateien, ein x86-Plugin wird auf ARM
   mit klarer Meldung abgelehnt.
5. **Eine Datei pro Architektur:** getrennte Setup-, MSIX-, deb- und AppImage-Dateien, kein gemeinsames
   Setup.
6. **Mathematik:** ARM nutzt `rt/portable/math.rs` wie Android. Das ist nicht bitgleich zu x87, die
   Abweichungen werden gemessen und dokumentiert (ARM2); `pow`, `sin` und `cos` rechnen dort seit dem Nachtrag zu
   ARM2 auf ein halbes ulp genau.
7. **Seitengrößen:** 4 KB und 16 KB werden unterstützt, die Größe kommt zur Laufzeit aus `AT_PAGESZ`. (Seit ARM3 laufen die
   Tests auch mit 64-KB-Seiten, siehe dort.)
   64 KB wird abgelehnt oder später nachgezogen.

## Meilensteine

Größe: S klein, M mittel, L groß, jeweils nur relativ zueinander.

### ARM0: Build-Grundlage (S)

- `rustup target add aarch64-pc-windows-msvc aarch64-unknown-linux-gnu`.
- `--arch` in `build_rs.py`: Ziel-Triple, Ausgabeordner, Interpreter `/lib/ld-linux-aarch64.so.1` und Version
  `GLIBC_2.17` der glibc-Stubs (seit dem Umzug auf Cargo `glibc_abi` in `lib/jflib_build/src/target.rs`), die
  Plugins und `text_shape` über Cargo.
- Nebenprobe: die heutige x64-Version unter Emulation auf `windows-11-arm` starten. Läuft sie, gibt es
  für Windows auf ARM sofort eine Zwischenlösung.

**Fertig, wenn:** `build_rs.py lib --target linux --arch aarch64` startet und die Fehlerliste den
Stellen dieses Plans entspricht, und die x86-Programme bytegleich zu vorher sind.

**Umgesetzt:** `--arch` gilt für `lib`, `app`, `all` und `plugin`, die Ausgabe liegt in `win-arm64` und
`linux-arm64` unter dem jeweiligen Ausgabeordner (`build/`, `build/release/`, `--out`). `watch` und `test` ohne App
lehnen `--arch aarch64` ab, `--target web` und `android` ebenso; `run` und `test NAME` starten seit ARM2 statische
Linux-Programme über `qemu-aarch64`.

- **x86-64:** `coretest`, `gallery`, `PaintCraft` mit `jxlenc`, alle elf Plugins und die glibc-Stubs sind im
  Release-Bau für beide Ziele Byte für Byte gleich, beide Stände aus demselben Verzeichnis gebaut. Unter Windows
  weichen die drei Programme nur im Zeitstempel des Linkers ab. Auch die Stamps sind gleich, also Quellen und Flags.
- **Linken:** Mit kleinen Programmen ohne die Bibliothek geprüft. Das statische läuft unter `qemu-aarch64` und
  liefert den erwarteten Exit-Code. Das gegen die Stubs gelinkte nennt `/lib/ld-linux-aarch64.so.1` und
  `exit@GLIBC_2.17`, das für Windows hat die PE-Machine `0xAA64`; diese beiden wurden nicht gestartet.
  `text_shape` baut über Cargo für beide Ziele.
- **Nebenprobe:** `.github/workflows/arm64-emulation.yml` startet nur per Hand. Der Workflow baut `coretest`, `plattest`
  und `gallery` auf x64 und lässt ihre Skripte auf x64 und auf `windows-11-arm` (Cobalt 100) laufen, dort unter
  Emulation. Auf x64 sind 85 von 85 grün, unter Emulation 84 von 85, darunter alle 42 der `gallery`, die auch
  richtig zeichnet. Als Zwischenlösung taugt die x64-Version also. Nicht geprüft: der Release-Bau, andere Programme,
  ein echtes Gerät.
  - Die x87-Register der Emulation halten nur Doubles, also 53 Bit Mantisse und den Exponenten eines Double, auch
    wenn das Kontrollwort 64 Bit verlangt. Daran scheiterte zuerst `plattest/ini.uis`: `5e-324` wurde zu `0e-293`,
    `1e-300` zu `2.3372036854775808e-292`. Eine Nachrechnung mit reinen Doubles traf alle zehn Texte aus dem Lauf.
    Jetzt prüft `lib/base/num.rs` die Einheit beim ersten Gebrauch und nimmt ohne echtes x87 `rt::portable::math`,
    damit ist `ini.uis` auch unter Emulation grün. Auf der Einheit bleiben dort `log10_round`, dessen Abweichung
    `f64_format` selbst korrigiert, und `pow`, `exp2`, `log2`, `sin`, `cos` und `atan2`. Diese dürften ungenauer
    rechnen, gemessen ist das nicht; `coretest` bleibt grün.
  - `plattest/screen.uis` scheitert am Runner. Über dem ganzen Bildschirm liegt dort die Windows-Einrichtung
    („Choose privacy settings“, Bild `desktop.png` des Laufs) und verdeckt das Testfenster. Aufnahme und Farbwahl
    lassen sich so auf diesem Runner nicht prüfen.

**Fehlerliste, Stand ARM0.** `build_rs.py lib --target linux --arch aarch64` startet und endet in `rt` mit 150
Fehlern, alle aus ARM2:

| Datei | Fehler | Was |
|---|---|---|
| `rt/x87.rs` | 128 | Register `st(0)` bis `st(7)`, Modifizierer `e`; ARM nimmt `portable/math.rs` |
| `rt/mem.rs` | 9 | `rep movsb`, `rep stosb` |
| `rt/os.rs` | 9 | `syscall` |
| `rt/cpu.rs` | 4 | `core::arch::x86_64`, `xgetbv`; ARM nimmt `portable/cpu.rs` |

Mit `--target win` sind es dieselben ohne `rt/os.rs`, also 141. `build_rs.py plugin --arch aarch64` endet für beide
Ziele mit 25-mal `win64` in `lib/plugin/` (ARM4).

Hinter `rt` kommt der echte Bau nicht. Um den Rest zu sehen, lief jede Crate, jedes Programm und jedes Plugin einzeln
durch `rustc`, ohne zu linken, auf einer Wegwerf-Kopie: `rt` mit den portablen Dateien, `svc 0` und Schleifen statt
`rep movsb`, `extern "C"` statt `win64`. Diese Notlösungen sind nicht im Repository und wurden nie gestartet. Dabei
kam noch dies:

| Stelle | Meldung | Im Plan |
|---|---|---|
| `plat/modabi.rs`, `modhost.rs`, `plib.rs` | 26-mal `win64` | ARM4 |
| `plat/linux_glibc.rs:167` | `SYS_ARCH_PRCTL` fehlt, auf ARM64 gibt es den Aufruf nicht | ARM3 |
| `apps/plattest`, `apps/linuxtest/t_files.rs`, PaintCraft `src/diagnostics/crash.rs` | `plat::crash_test`, `crash_test_caller`, `avx2_probe`, `stack_aligned` fehlen | ARM3, `linuxtest` und PaintCraft nachgetragen |
| `plat`, `global_asm!` | x86-Befehle, erst beim Erzeugen des Codes | ARM3 |
| `rt/os.rs:77` | `__chkstk` (nur Windows), erst beim Erzeugen des Codes | ARM5 |
| `plugin/fx.rs`, `plugin/mem.rs`, `plugin/lib.rs:168` | `prepare_tramp`, `memcpy` und Verwandte, `ud2` | ARM4, `mem.rs` und `ud2` nachgetragen |
| `modules/modrt` | 139 Fehler in den per `#[path]` eingebundenen `rt/cpu.rs`, `rt/fx.rs`, `rt/x87.rs` und in `lib.rs:232`; `lib.rs:75` beim Code | ARM3 nennt nur `modrt`, Einzelheiten unter ARM4 nachgetragen |
| `plugins/crash/lib.rs:22`, `plugins/crashpf/lib.rs:38` | x86-Befehle | ARM3 |

Alles andere baut bis zum Objektcode: für Linux 64 Crates und 15 statische Programme, gegen glibc 64 Crates und 48
Programme, für Windows 63 Crates und 63 Programme, darunter `simd`, `gpu`, `ui` und alle Styles. Neue Stellen außerhalb von
`rt`, `plat`, `lib/plugin`, `modules` und den genannten Programmen gibt es nicht. Viel mehr zeigt der Compiler aber
nicht: Bei `global_asm!` hört LLVM nach dem ersten Fehler einer Codeeinheit auf, deshalb sind die
Assembler-Stellen zusätzlich aus den Quellen gezählt, und die Fallen weiter unten findet er gar nicht.

### ARM1: Kernel-ABI an einer Stelle, noch ohne ARM (L)

- Nummern, `O_*`, `stat`-Felder und `clone`-Reihenfolge in eine Tabelle in `rt`, alle 265 Stellen darauf
  umstellen.
- Alte Syscalls nach Entscheidung 3 ersetzen, `poll` als Helfer mit Millisekunden.
- Lint-Regel: keine Zahl als erstes Argument von `syscall*`, kein `const SYS_*` außerhalb der Tabelle.

**Fertig, wenn:** die Linux-Tests auf x86-64 grün sind (`test --quick`, dazu `plattest`, `linuxtest`,
`sandboxtest`, `lifetest`). Dieser Schritt lässt sich ohne ARM mergen und nützt auch so. Er fasst rund
40 Dateien an, also vorher prüfen, welche Sessions gerade in `lib/plat` arbeiten, und schnell mergen.

**Umgesetzt:** Die Tabelle ist [`lib/rt/kernel.rs`](../lib/rt/kernel.rs), auch erreichbar als `rt::os::*`. Dort
stehen außerdem die Helfer `poll`, `fork`, `clone`, `dup2` und `rename`. `tools/kernel_table_check.py` vergleicht
beide Tabellen mit den Kernel-Headern des Android-NDK, `plattest --test kernel` prüft Flags, `struct stat`, die
`clone`-Reihenfolge und die Helfer auf dem laufenden Kernel. Die Lint-Regel prüft auch, dass beide Tabellen
dieselben Namen enthalten. Die Sperrliste der Sandbox enthielt keinen der ersetzten Aufrufe, sie hat auf x86-64
dieselben Nummern in derselben Reihenfolge wie vorher und kommt jetzt aus der Tabelle.

### ARM2: `rt` auf Linux ARM64 (M)

- `svc 0` statt `syscall`, `_start`, Thread-Start, `rt/lib.rs` wählt für ARM `portable/cpu.rs`,
  `portable/math.rs` (`aarch64/fx.rs` wählt es schon, seit ARM6).
- `rt/mem.rs` trennen: Der Heap mit den 64 Shards gilt für alle, `memcpy` und Verwandte sowie `load8`
  kommen pro Architektur.
- Test-Runner: `build_rs.py test --arch aarch64` startet Programme über `qemu-aarch64` in WSL. Das geht für
  statische Programme; für gegen glibc gelinkte fehlt dort eine glibc für ARM64.
- Outline-Atomics prüfen: `_start` führt ohne libc keine Initialisierung aus, also klären, ob die
  LSE-Erkennung läuft.

**Fertig, wenn:** `coretest` und `portabletest` unter `qemu-aarch64` grün sind und die Abweichungen der
Mathematik zu x86-64 gemessen sind. Zusätzlich ein statisches `coretest` per `adb` auf dem A56 starten:
Das wäre echte ARM-Hardware ohne Zukauf (ob `/data/local/tmp` das zulässt, zeigt der Versuch).

**Umgesetzt** (2026-11-09):

- **`rt`:** `os.rs` ruft den Kernel mit `svc 0` (Nummer in `x8`, Ergebnis in `x0`). `lib.rs` wählt für ARM64
  `portable/cpu.rs` und `portable/math.rs` über `target_arch = "aarch64"`. In `mem.rs` bleibt der Heap gemeinsam,
  ebenso `memcmp`, `bcmp` und `strlen`; `memcpy`, `memmove`, `memset` und `load8` gibt es pro Architektur, für ARM64
  in `aarch64/mem.rs` (32 Bytes pro Schritt mit `ldp`/`stp`, der Rest nach seinen Bits).
- **`plat`:** `_start` (`linux.rs`), der Thread-Start `jfgui_rs_clone` (`linux_thread.rs`, `clone` in der
  Reihenfolge von ARM64) und der Rückweg der Signale (`linux_crash.rs`). Der Crash-Handler meldet auf ARM64 bis ARM3
  nur Signal, `pc` und Adresse: Register und Aufrufkette kennen nur x86-64. Plugin-Loader und Guard
  (`linux_elfload.rs`, `linux_guard.rs`, `plib.rs`, `modhost.rs` mit `win64`) sind auf Linux ARM64 aus, `lib.rs` nimmt
  dort wie Android `web_lib.rs` und `web_modhost.rs`; `current_exe` und `plat_tid` stehen bis ARM4 als Kopie in
  `linux.rs`. Für Windows ARM64 gilt das nicht (ARM4 und ARM5).
  Die x86-Teile tragen ihr `cfg` in derselben Zeile, so verschiebt sich keine Zeilennummer (Panic-Stellen).
- **Outline-Atomics:** Die `compiler_builtins` von Rust für `aarch64-unknown-linux-gnu` enthält den C-Teil von
  compiler-rt. Dessen `__aarch64_cas*`, `__aarch64_ldadd*` usw. nehmen LSE (die Atomics von ARMv8.1) nur, wenn
  `__aarch64_have_lse_atomics` gesetzt ist, und das setzt ein Konstruktor in `.init_array` mit `getauxval(AT_HWCAP)`.
  Ohne libc fehlte `getauxval` beim Linken, und der Konstruktor liefe nie, es bliebe bei LL/SC. (Der Konstruktor von
  `std` hilft nicht: Er entsteht nur ohne diesen C-Teil.) Jetzt liest `rt::os::process_start`, von `_start` gerufen,
  den Auxiliary Vector und führt `.init_array` aus, `rt::os::getauxval` antwortet daraus. Geprüft mit `qemu-aarch64
  -d in_asm` auf `portabletest`: Mit `-cpu max` liefen nur LSE-Befehle (14, kein LL/SC), mit `-cpu cortex-a53`
  (ARMv8.0) nur LL/SC (28). Programme gegen glibc oder mit `std` brauchen das nicht, dort macht es die libc.
- **Test-Runner:** `tools/host_exec.py` liest die Architektur aus dem ELF- oder PE-Kopf und startet ein Linux-Programm
  eines anderen Prozessors als `qemu-aarch64 PROGRAMM` in WSL. Damit gilt das für jeden Aufrufer, `build_rs.py run`
  und `test NAME` mit `--arch aarch64 --target linux` eingeschlossen. Abgelehnt mit Meldung: Windows-ARM64 auf
  x86-64, Apps gegen glibc (in WSL liegt unter `/usr/aarch64-linux-gnu` nur Binutils, keine glibc; `--static` geht),
  `test` ohne App (die ganze Suite braucht ARM3 und ARM4).
- **Ergebnis unter `qemu-aarch64`** (8.2.2, WSL): `coretest` 4728 von 4728 Prüfungen in 72 s, auch mit `-cpu
  cortex-a53`. `portabletest` ist grün mit dem Digest `edea7e9d9579c77a`, demselben wie unter Windows und Linux auf
  x86-64 (auch mit `--simd sse2`).

**Mathematik:** ARM64 rechnet `rt::x87` mit `portable/math.rs`. `portabletest --math-dump` gibt beide Fassungen für
dieselben 360 000 Eingaben aus, `apps/portabletest/tests/math_diff.py` vergleicht den Lauf auf x86-64 mit dem auf ARM64
und misst beide gegen die C-Bibliothek (Pythons `math`, etwa 1 ulp genau). `portable/math.rs` gibt auf beiden
Prozessoren in allen Zeilen dieselben Bits. Je 20 000 Eingaben, Stand nach den beiden Nachträgen unten (in Klammern die
Werte von ARM2 davor):

| Gruppe | Eingaben | gleiche Bits | ARM64 zu x86-64, max / 99 % | x86-64 zur libm, max | ARM64 zur libm, max |
|---|---|---|---|---|---|
| `scale` (`f64_parse`) | m < 2^63, 10^-340 bis 10^308 | 100 % | – | – | – |
| `log10_round`, `scale_round` (`f64_format`) | jeder positive Double, 1 bis 17 Stellen | 100 % | – | – | – |
| `exp2` | -1100 bis 1030, -1 bis 1 | 99,97–99,99 % (40–42 %) | 1 / 1 ulp (4 / 3) | 1 ulp | 1 ulp (4) |
| `log2` | jeder positive Double; 0,5 bis 2 | 99,96 %; 99,98 % (99,8 %; 57 %) | 1 ulp (2; 5) | 1 ulp | 1 ulp (5) |
| `pow` | x bis 100, y ±20 | 99,56 % (5,8 %) | 1 / 1 ulp (118 / 59) | 1 ulp | 1 ulp (118) |
| `pow` (Gamma) | x 0 bis 1, y 0,1 bis 10 | 99,95 % (22 %) | 1 / 1 ulp (58 / 17) | 1 ulp | 1 ulp (58) |
| `sin`, `cos`, `sincos` | -20 bis 20 | 99,91–99,97 % (23–24 %) | 1 ulp, `cos` 38 (9036 / 141) | 1 ulp, `cos` 38 | 1 ulp (9037) |
| `sin`, `cos` weit | -10^6 bis 10^6 | 11 % (0 %) | 47 500 / 309 ulp, absolut ≤ 1,3e-15 (3,9e-11) | 47 500 ulp | 1 ulp (1,4e9) |
| `atan2` | ±100, ±100 | 99,97 % (67 %) | 1 / 1 ulp (5 / 3) | 1 ulp | 1 ulp (5) |
| `rz_exp2`, `rz_log2` | ±16; 0 bis 256 | über 99,99 %; 99,97 % (41 %; 96 %) | 1 ulp (4; 2) | 1 ulp | 1 ulp (4; 2) |

Der Text einer Zahl und die Zahl eines Textes sind also auf ARM64 dieselben wie auf x86-64 (`f64_format` korrigiert
`log10_round` ohnehin selbst). `exp2`, `log2`, `pow`, `sin`, `cos` und `atan2` (auch `rz_exp2`, `rz_log2`) geben in
99,6 bis über 99,99 % der Fälle dieselben Bits wie x87; wo nicht, liegt eine Seite ein ulp daneben, bei `cos` nahe seinen
Nullstellen x87 selbst (bis 38 ulp). Außerhalb von ±20 ist jetzt x87 der ungenauere Teil: `fsin` und `fcos` reduzieren
mit einem 66-Bit-π (bis 47 500 ulp), `portable/math.rs` bleibt bei 1 ulp zur libm. Die Effekte, Audio und die
Oberfläche nutzen diese Funktionen; bitgleiche Bilder zu x86-64 sind damit nicht garantiert, wo Ergebnisse in Pixel oder
Samples gerundet werden, aber selten verschieden.

**Nachtrag: `pow`, `sin` und `cos` genauer** (2026-11-09). `portable/math.rs` rechnet die drei mit Double-Doubles
(hi + lo, Dekkers Produkte mit Veltkamp-Teilung, also ohne FMA) und rundet erst am Ende:

- `pow` = 2^(y log2 x): `log2` aus einer Tabelle `log2(1 + j/64)` (47 Einträge) und `atanh` mit |z| < 0,0056, das
  Produkt mit y als Double-Double, `exp2` aus `2^(j/32)` (32 Einträge) und einer Reihe in |g| ≤ ln 2 / 64.
- `sin`, `cos`: Unter 2^19 reduziert Cody-Waite mit π/2 in vier Teilen (172 Bit, die Produkte exakt), darüber
  Payne-Hanek mit 1216 Bit von 2/π in Ganzzahlarithmetik, also für jeden endlichen Double. Die Taylor-Reihen in r
  (|r| ≤ π/4) haben ihre führenden Glieder als Double-Doubles.

Gegen eine exakte Referenz (Pythons `decimal`, π auf 1400 Bit) liegen 18 Gruppen mit je 20 000 Eingaben höchstens
0,502 ulp daneben: die Gruppen oben, dazu `pow` über den ganzen Exponentenbereich und mit x nahe 1, Winkel bis 10^308, nahe
Vielfachen von π/2 (auch bei 2^19) und der bekannte schlechteste Fall der Reduktion, 6381956970095103 · 2^797. Das eine ulp zur libm in der Tabelle
kommt von der libm. Weiterhin nur IEEE-Operationen auf Doubles und Ganzzahlen, kein `f64::sin` aus std, `no_std`.
`scale`, `scale_round`, `log10_round`, `exp2`, `log2` und `atan2` sind unverändert. Neuer Digest von `portabletest`:
`44721bded2985ff2` unter Windows und Linux auf x86-64 (auch mit `--simd sse2`), unter `qemu-aarch64` und in Nodes
WebAssembly (`compare.mjs`, `portabletest.wasm` und `.simd.wasm`). Zeit je Aufruf auf dem Entwicklungsrechner (x86-64,
unter Last gemessen): `pow` 70 ns (vorher 80), `sin` 54 ns (46), `sincos` 71 ns (47).

**Nachtrag: `exp2`, `log2` und `atan2` genauer** (2026-11-09). Sie bauen auf denselben Double-Doubles auf:

- `exp2` ist das `exp2` aus `pow` (Tabelle `2^(j/32)`) mit exaktem Argument. Subnormale Ergebnisse rundet es jetzt
  einmal statt zweimal: Zu r in [0,98, 2) kommt C = 2^(-1022 - n), dessen ulp genau dem Raster von 2^-1074 nach dem
  Skalieren entspricht; danach ist das Abziehen von C und das Skalieren exakt (gilt auch für `pow`).
- `log2` ist das gerundete `log2` aus `pow` (Tabelle `log2(1 + j/64)`). `log10_round` behält die alte Reihe
  (`log2_series`): Seine ganzen Zahlen müssen die von `fldlg2`/`fyl2x`/`fistp` bleiben, und nahe halben Zahlen
  entscheidet die letzte Stelle.
- `atan2`: t = n/d mit 0 < n ≤ d als Double-Double (der Rest über ein exaktes Produkt), c = j/32 der nächste Wert,
  atan t = atan c + atan((t - c) / (1 + t c)) mit |s| ≤ 1/64, `atan(j/32)` aus einer Tabelle (33 Einträge), die Reihe
  in s bis s^11. Dazu 0, π/2 oder π als Double-Double, eine Rundung am Ende. Sehr kleine Quotienten (t < 2^-60) gehen
  direkt durch, sehr große oder kleine Operanden werden vorher mit 2^±600 skaliert.

Gegen die exakte Referenz (`decimal`, 70 Stellen) liegen 20 Gruppen mit je 20 000 Eingaben höchstens 0,50002 ulp
daneben: die Bereiche der Tabelle, dazu `exp2` mit subnormalen Ergebnissen, knapp unter 1024 und nahe ganzen Zahlen,
`log2` nahe 1 und für subnormale x, `atan2` mit beliebigen Doubles, Quotienten von 2^-70 bis 2^70, nahe den
Stützstellen j/32, an den Grenzen 2^±400 und 2^-60 und mit subnormalen Operanden; Vorzeichen von Nullen und Unendlich
wie vorher. `pow`, `sin` und `cos` bleiben bei 0,502 ulp. `math_diff.py`: `log10_round` weiter 100 % gleich, die
Tabelle oben. Neuer Digest von `portabletest`: `af6940ef15c56d1f` unter Windows und Linux auf x86-64 (auch mit `--simd
sse2`), unter `qemu-aarch64` und in Node (`compare.mjs`, `portabletest.wasm` und `.simd.wasm`). Das Tempo ist nicht
schlechter (Rechner unter Last, verrauscht): `exp2` 26 ns (vorher 38–45), `log2` 33–60 ns (43–48), `atan2` 54–70 ns
(55–80). Die Zeilen 1 bis 260 von `math.rs` behalten ihre Nummern; auf x86-64 nutzt `base/num.rs` daraus nur `scale`
und `scale_round`, beide unverändert.

**A56** (SM-A566B, Android 16, Kernel 6.6 mit 4-KB-Seiten, Cortex-A720 und A520 mit LSE): Das statische `coretest`
aus `/data/local/tmp`, gestartet über `adb shell` mit eigenem `TMPDIR`, läuft auf echter ARM-Hardware: 4720 von 4724
Prüfungen grün. Die vier Fehler kommen von Android, nicht von ARM: `hard link` verbietet die Shell dort (ein `ln` in
`/data/local/tmp` scheitert ebenso), vermutlich aus demselben Grund `unix bind` mit EACCES, und für die beiden Prüfungen
der lokalen Zeitzone fehlt `/etc/localtime` (Android hat die Zone in `persist.sys.timezone`). Vorher geprüft: Das Telefon war seit zehn Minuten nicht bedient, der Bildschirm
bleibt dort wegen einer sehr langen Zeitsperre an; das Programm berührt die Oberfläche nicht und wurde danach gelöscht.

**x86-64 unverändert:** Release-Bau von `coretest`, `plattest`, `gallery` und `PaintCraft` mit `jxlenc` für Windows und
Linux, `16ec0ab4` und dieser Stand nacheinander aus demselben Verzeichnis: Alle Programme sind Byte für Byte gleich,
unter Windows bis auf den Zeitstempel des Linkers (die `.map` nur in dessen Zeile), unter Linux auch `gallery` und
`PaintCraft` gegen glibc. Anders ist nur der C#-Host `pdn-host`, den `dotnet` baut, mit unveränderten Quellen.
`cargo check -p jflib` mit und ohne `std` ist grün für Windows, Linux, wasm32 und Android, für Linux ARM64 ohne `std`;
mit `std` fehlt dort `SYS_ARCH_PRCTL` (`plat/linux_glibc.rs`, ARM3). `build_rs.py lib --target linux --arch aarch64`
baut die ganze Bibliothek. Windows ARM64 kommt jetzt durch `rt` und endet an 26-mal `win64` in `plat` (ARM4), dahinter
wartet `__chkstk` (ARM5).

**Beim Merge mit `apple/ap2`** (AP2 der Apple-Portierung, nicht gemergt) widersprechen sich zwei Stellen, beide mit
derselben Lösung, nämlich beide Bedingungen in das `any(...)`: in `lib/rt/lib.rs` die Zeilen vor `pub mod cpu;` und
`pub mod x87;` (`target_arch = "aarch64"` gegen `target_vendor = "apple"`), in `lib/plat/lib.rs` die vor `mod plib;`
und `mod modhost;` (dort `all(target_os = "linux", target_arch = "aarch64")`), dazu `CHANGELOG.md` (beide Einträge
behalten). `rt/mem.rs` schließt AP2 auf Apple ganz aus, das passt zur Trennung hier. `tools/host_exec.py` und
`build_rs.py` mischen sich ohne Konflikt (geprüft mit `git merge-tree`).

### ARM3: `plat` auf Linux ARM64 (L)

- Signale: `sigreturn` (`mov x8, 139`, `svc 0`), `ucontext`, Guard-Trampolin mit `x19`-`x28`,
  `d8`-`d15`, `FPCR`.
- Crash-Berichte: DWARF-Register, `calls_into` erkennt `bl` und `blr`.
- ELF-Loader: `EM_AARCH64`, `R_AARCH64_RELATIVE`, `ABS64`, `GLOB_DAT`, `JUMP_SLOT`, Befehlscache leeren,
  Seitengröße zur Laufzeit.
- Sandbox: `AUDIT_ARCH_AARCH64` (`0xC00000B7`), die Sperrliste kommt schon aus der Tabelle.
- glibc-Variante: `_start`, `TPIDR_EL0` statt `arch_prctl`.
- `plat/cpu.rs` (Stack-Zeiger, AVX-Probe) und die Crash-Tests in `plat/lib.rs`, für die es den Zweig für
  Android schon gibt. `plattest` und `linuxtest` rufen sie auf (und JFPainter, früher PaintCraft, in seinem eigenen Repository).
- Testprogramme: `jfgui_gt_code` in `plib.rs`, `plugins/crash`, `plugins/crashpf` (seit dem Umzug in JFPainters
  Repository), `modrt`, `tools/memory_safety/native_probe.rs`.
- Von ARM2 übrig: Der Crash-Handler auf ARM64 (`linux_crash.rs`, am Ende) füllt nur `pc` und Adresse, `access` ist
  „unbekannt“ (das ESR im `__reserved` des `sigcontext` sagt Lesen, Schreiben oder Ausführen); die Seitengröße steckt
  noch fest in `GUARD_SIZE` (`linux_thread.rs`) und `PAGE` (`rt/mem.rs`: dort nur verschwendet, nicht falsch).

**Fertig, wenn:** `plattest`, `linuxtest`, `lifetest` und `sandboxtest` in einer ARM-VM grün sind. Die
Sandbox-Tests müssen zeigen, dass jeder gesperrte Aufruf wirklich scheitert.

**Umgesetzt** (2026-11-09). Die x86-Teile tragen ihr `cfg` in derselben Zeile, die ARM-Teile stehen am Ende der Dateien:

- **Crash-Berichte** (`linux_crash.rs`): `CrashInfo::regs` hat auf ARM64 `x0` bis `x15` und `pc` (wie auf Apple), `access`
  kommt aus dem ESR-Eintrag im `__reserved` des `sigcontext` (EC 0x20/0x21 Ausführen, 0x24/0x25 Lesen oder Schreiben nach
  WnR). Die Aufrufkette nutzt das CFI-Lesen von x86-64 mit den DWARF-Registern von ARM64 (`x0`–`x30`, `sp` = 31,
  Rücksprungspalte `x30`, ein eigener Platz für `pc`). Code ohne CFI wird über das Link-Register an seinen Aufrufer
  gehängt, wenn er selbst fehlte (ein Blatt wie `crash_test`), sonst über ein Stack-Wort nach `bl`/`blr`, das in ihn ruft
  (`calls_into`); der Stack-Scan beginnt bei `sp`, das Link-Register zuerst.
- **glibc-Variante** (`linux_glibc.rs`): `_start` für ARM64 (`ld.so` lässt den Finalisierer in `x0`), `glibc_thread_ids` liest
  `TPIDR_EL0`. Fallen, die erst beim Linken oder Starten auffallen: `pthread_attr_t` hat dort 64 Bytes statt 56,
  `PTHREAD_STACK_MIN` ist 128 KB (glibc rechnet mit 64-KB-Seiten), `thread_spawn` fragt dort nie weniger an; TLS ist
  Variante I, `pthread_self()` liegt knapp unter dem Thread-Zeiger (`gputest --test glibc` prüft das jetzt so).
- **Seitengröße zur Laufzeit:** `rt::os::page_size()` aus `AT_PAGESZ` (statisch aus dem Auxiliary Vector von ARM2, gegen glibc
  über `getauxval`, das die glibc-Stubs für ARM64 jetzt mitbringen). Die Page-Runs des Heaps (`rt/mem.rs`) richten sich
  danach. Die Guard-Seiten der Threads sind auf ARM64 fest 64 KB, die größte Seitengröße: So liegen beide Guards und der
  Signal-Stack dazwischen bei 4, 16 und 64 KB auf Seitengrenzen, belegt wird nur Adressraum.
- **Sandbox:** `AUDIT_ARCH_AARCH64`; der Schritt für das x32-Bit von x86-64 bleibt, keine ARM64-Nummer erreicht es.
  `plat::sandbox::denied_syscalls()` gibt die Sperrliste heraus, `sandboxtest` ruft jeden gesperrten Aufruf einmal auf
  (dazu `execve` und `execveat`), mit harmlosen Argumenten, die ohne Filter wo möglich eine andere Antwort als EPERM
  bekommen; auf beiden Architekturen.
- **`cpu.rs`, `lib.rs`:** `stack_aligned` liest `sp`, `avx2_probe` ist `false`, `cpu_brand` kommt aus `MIDR_EL1`
  (Hersteller und Kern, etwa „ARM Cortex-A720“, wenn `AT_HWCAP` `HWCAP_CPUID` hat, sonst „ARM64“); `crash_test` und
  `crash_test_caller` wie auf Apple. `tools/memory_safety/native_probe.rs` hat einen `_start` für ARM64.
- **Für ARM4 geschrieben, aber noch aus** (`plib` bleibt auf Linux ARM64 bis dahin aus): `guard_sig` setzt `pc`, `sp` und
  `x29` im `sigcontext` (`linux_guard.rs`); das Trampolin in AAPCS64 sichert `x19`–`x28`, `x29`/`x30` im Frame und
  `FPCR`, `d8`–`d15` im Record, dessen Felder ihre Offsets behalten (`plib.rs`); der Test-Code `jfgui_gt_code` (ARM64
  teilt ganzzahlig durch null ohne Trap: Fall 4 schickt sich `SIGFPE` mit `tgkill`, der Fehler liegt bei +40); der
  ELF-Loader nimmt `EM_AARCH64` mit `RELATIVE`, `ABS64`, `GLOB_DAT` und `JUMP_SLOT` (die beiden letzten mit Addend, anders als
  auf x86-64), rechnet in der Seitengröße des Kernels (Segmente, die sich eine solche Seite teilen, lehnt er ab) und
  leert den Befehlscache der ausführbaren Segmente (`dc cvau`, `ic ivau`, Zeilen aus `CTR_EL0`). Geprüft mit einem
  temporären Schalter, der `plib` einschaltet und `win64` durch `extern "C"` ersetzt (nicht im Repository, Inhalt unter ARM4).
- **`plattest`:** `t_guard` und `t_lib` sind auf Linux ARM64 bis ARM4 Platzhalter wie auf Apple; die Erwartungen in
  `t_guard.rs` (Offsets 4 und 40) kennen ARM64 schon. Der Platzhalter-Loader fragt dort wie auf Apple zuerst das Manifest.

Getestet in einer VM: `qemu-system-aarch64` 8.2 mit AAVMF in WSL (TCG, 8 Kerne, 6 GB), Ubuntu 24.04 arm64 (Cloud-Image),
Kernel 6.8.0-147 mit 4-KB-Seiten, Weston (headless) und Xvfb als Anzeige:

| Programm | Ergebnis |
|---|---|
| `plattest` | 41 von 42 Skripten; `screen.uis` scheitert nur an Xvfb (RandR ohne Bildwiederholrate). Mit XWayland in der VM besteht diese Prüfung, dort fehlen dem randlosen XWayland Root-Bild und XTEST; unter `qemu-aarch64` mit WSLg ist `screen.uis` grün |
| `plattest --test crash` | 7 von 7: `access` = Schreiben aus dem ESR, `x0` = 16, `pc`, Code-Bereich, 2 Frames mit `crash_test_caller` + 4 |
| `plattest --test kernel` | 50 von 50 (auch `CLONE_PARENT_SETTID`) |
| `linuxtest` (ohne Skripte, jeder Test einmal) | `files` 15, `synth` 23, `x11synth` 118, `cursors`, `window` 7, `wlwin` 8, `pcheck` 9; `crash` Exit 3, `protoerr` Exit 1 wie erwartet |
| `lifetest` | 3 von 3 Skripten |
| `sandboxtest` | 0 Fehler: Landlock ABI 4 (Dateien und Netz), seccomp; alle 23 gesperrten Aufrufe geben EPERM |
| `coretest`, `portabletest` | 3605 von 3605 Prüfungen (56 s); Digest `af6940ef15c56d1f` wie überall |
| ARM4-Teile (temporärer Schalter) | `guard` 24 von 24 (`FPCR` und `d8`–`d15` nach 64 Fehlern zurück, 8 Worker, Stack-Überlauf), `guardlimit` 3 von 3, `guardcrash` 8 von 8; ein Test-Plugin mit allen fünf Relocation-Arten, für 4 und 64 KB gelinkt, lädt und rechnet unter dem Guard 55 |

Gegenprobe zu `sandboxtest`: Dieselben Aufrufe ohne Filter (Python mit `ctypes`, gleicher Kernel) antworten in 16 von 23
Fällen anders (ESRCH, 0, EFAULT, EINVAL, EOPNOTSUPP, EBADF); dort beweist das EPERM den Filter. Sieben geben auch ohne
Filter EPERM, weil das Recht fehlt (`kexec_load`, `kexec_file_load`, die drei Modul-Aufrufe, `pivot_root`,
`open_by_handle_at` vor Linux 6.9): Sie scheitern also, nur nicht nachweislich am Filter. In WSL (x86-64, Kernel 6.18)
antworten 18 anders.

**Mit 64-KB-Seiten** (Ubuntus Kernel `6.8.0-149-generic-64k` in derselben VM, `getconf PAGESIZE` = 65536): dasselbe Bild.
`plattest` 41 von 42 (wieder nur `screen.uis` an Xvfb), `linuxtest` wie oben, `lifetest` 3 von 3, `sandboxtest` ohne
Fehler, `coretest` 3605 von 3605, `portabletest` mit demselben Digest; mit dem temporären Schalter `guard` 24 von 24 und
`guardlimit` (140 Threads mit 64-KB-Guards), und der Loader lehnt das für 4 KB gelinkte Test-Plugin mit `LIBE_FORMAT` ab,
das für 64 KB gelinkte lädt und rechnet. Ein Kernel mit 16-KB-Seiten war nicht zur Hand.

Unter `qemu-aarch64` (User-Mode) waren vorher `plattest` 40 von 42 Skripten und alle `linuxtest`-Tests grün. Grenzen
dieses Wegs: QEMU schreibt keinen ESR-Eintrag in den Signal-Frame (`access` bleibt „unbekannt“) und setzt
`CLONE_PARENT_SETTID` nur im Speicher des Kindes (`kernel.uis`); seccomp und Landlock prüft er nicht.

**x86-64 unverändert:** Release-Bau von `coretest`, `plattest`, `gallery` und `gputest` für Windows und Linux, `39e30a8d` und
dieser Stand nacheinander aus demselben Verzeichnis: unter Linux Byte für Byte gleich (`gallery` und `gputest` gegen glibc),
unter Windows bis auf den Zeitstempel des Linkers (die `.map` nur in dessen Zeile). Absichtlich anders ist `sandboxtest`
(die neuen Proben). `cargo check -q -p jflib` mit und ohne `std` ist grün für Windows, Linux, wasm32, Android und Linux ARM64.

Offen: echte ARM-Hardware (der Befehlscache und das Speichermodell zeigen sich unter TCG nicht, ARM4 und ARM7), ein Kernel
mit 16-KB-Seiten (Asahi), `screen.uis` mit einer vollständigen Anzeige in der VM. `plugins/crash` und `crashpf` gehören zu
JFPainter.

### ARM4: Plugin- und Modul-ABI (M)

- Makro für `extern "win64"` nach Entscheidung 4.
- `prepare_tramp` in `lib/plugin/fx.rs` gibt zwei Register zurück: auf ARM `x0` und `x1`, sauber über
  eine `repr(C)`-Struktur.
- `lib/plugin/mem.rs`: `memcpy` und Verwandte in Assembler, je ein Block für Windows und System V. Auf ARM64
  rufen beide Systeme gleich auf, einer reicht. `plugin::trap` in `lib/plugin/lib.rs` nutzt `ud2`.
- `modules/modrt` hat Kopien von `rt/cpu.rs`, `rt/fx.rs`, `rt/x87.rs` und `plugin/mem.rs` (`shared/`, `lint()` hält sie gleich) und bindet sie per `#[path]` ein, die
  Auswahl in `rt/lib.rs` gilt dort nicht. Dazu kommen `ud2` und der Testfehler `JXT_FAULT` in `modrt/lib.rs`.
- `build_rs.py plugin`, `pe_verify`, `elf_verify`, Meldung für Plugins der falschen Architektur.
- Zurücknehmen, was ARM2 ausgeschaltet hat: `all(target_os = "linux", target_arch = "aarch64")` vor `mod plib;` und `mod modhost;` in
  `plat/lib.rs`, die `cfg` vor `linux_elfload.rs` und `linux_guard.rs` in `linux.rs` und dort die Kopien von
  `current_exe` und `plat_tid`, das `allow(dead_code)` an `open_read_nofollow` (`linux_sys.rs`).
- Von ARM3 vorbereitet und mit einem temporären Schalter in der VM geprüft (siehe ARM3 „Umgesetzt“): Guard-Handler,
  Trampolin, `jfgui_gt_code` und der ELF-Loader für ARM64. Der Schalter tat genau dies, ARM4 macht es dauerhaft: in
  `plat/lib.rs` nur bei `mod plib;` das `all(target_os = "linux", target_arch = "aarch64")` streichen, in `linux.rs` die vier
  `#[cfg(target_arch = "x86_64")]` vor `elfload` und `guard` und die Kopie von `plat_tid`, in `plib.rs` `extern "win64" fn
  thunk` und in `apps/plattest/t_guard.rs` die vier Host-Funktionen auf das Makro, in `apps/plattest/main.rs` die Platzhalter
  für `t_guard` und `t_lib` wieder auf Apple allein. Dazu die Apple-und-ARM64-Bedingung vor `plugin_allowed` in
  `web_lib.rs`, die dann nur noch Apple betrifft.
- Plugins für ARM64 mit `-z max-page-size=65536` linken: Der Loader lehnt Segmente ab, die sich eine Seite des laufenden
  Kernels teilen, ein für 4 KB gelinktes Plugin lädt also auf Kerneln mit 16 oder 64 KB nicht (in der VM mit 64-KB-Seiten
  geprüft). Rust ruft innerhalb eines Plugins über die GOT (`GLOB_DAT`); `JUMP_SLOT` entsteht erst mit `-Z plt=yes`.
- Der Befehlscache: `sync_icache` ist unter TCG nicht prüfbar (QEMU hält Code und Daten von selbst gleich). Ein echtes
  Gerät (A56 mit einem statischen `plattest`, ein Runner `ubuntu-24.04-arm`) sollte `t_lib` laufen lassen.

**Fertig, wenn:** das Modul `jxlenc` und `plattest` (`t_guard`, `t_lib`) auf ARM64 und unverändert auf x86-64
laufen (JFPainters Plugins: in dessen Repository).

**Umgesetzt** (2026-11-10). `lib/plugin` (mit `prepare_tramp`, seinem `mem.rs` und `trap`) und `build_rs.py plugin` sind mit
PaintCraft nach JFLibrary/JFPainter gezogen; in JFLib bleiben `plat`, `modules/` und `plattest`. Was JFPainter braucht, steht
unten unter „JFPainter“.

- **Makro:** `rt::plugin_abi!` (`lib/rt/abi.rs`, Kopie in `modules/modrt/shared/rt/`): auf x86-64 `extern "win64"` wie bisher,
  auf jedem anderen Prozessor `extern "C"`. Die Typform `plugin_abi!(fn(u32) -> u32)` steht in den Records von `modabi.rs`, die
  Form für Funktionen `plugin_abi! { pub fn f(a: u32) -> u32 { a } }` reicht Attribute, Sichtbarkeit, `unsafe`, Generics und den
  Rumpf unverändert durch. Auf x86-64 entsteht genau der alte Code. `modabi.rs`, `modhost.rs`, `plib.rs` (`thunk`), `modrt`,
  `modplat` und die Host-Funktionen in `plattest` nutzen es; übrig sind nur die Deklarationen der x86-Assembler-Symbole
  (`unsafe extern "win64" { … }` neben ihrem `global_asm!`).
- **Für ARM5 festgelegt:** Windows ARM64 nimmt ebenfalls `extern "C"`, also Microsofts ARM64-Konvention. Für die Funktionen
  dieser ABIs (ganze Zahlen und Zeiger, höchstens acht Argumente, Ergebnis in `x0`/`x1`, nichts Variadisches) übergibt sie
  dieselben Register wie AAPCS64; `x18` gehört dort dem System, Code von rustc fasst es nicht an, das Trampolin auch nicht. Die
  Records sind auf beiden Systemen gleich, ein Plugin bleibt pro Prozessor und System eine eigene Datei. Das Modul `jxlenc` baut
  schon für `aarch64-pc-windows-msvc` (2,2 MB, Machine `0xAA64`, keine Importe, ein Export; `pe_verify` grün), gestartet ist es
  dort nicht. Apple auf ARM64 bekäme ebenso `extern "C"`, lädt aber keine Plugins ([APPLE.md](APPLE.md), Entscheidung 6):
  `modabi.rs`, `t_guard` und `t_lib` werden dort nicht übersetzt, neu ist dort nur das Makro selbst.
- **Zwei Rückgaberegister:** `guard_call` gibt auf ARM64 `x0` und `x1` zurück (das Trampolin aus ARM3). `prepare_tramp` gibt
  in JFPainters Plugins dort eine `#[repr(C)]`-Struktur aus zwei Wörtern zurück, die AAPCS64 in `x0` und `x1` legt.
- **Eingeschaltet:** auf Linux ARM64 `plib` und `modhost` (`plat/lib.rs`), `linux_elfload.rs` und `linux_guard.rs` (`linux.rs`);
  die Kopien von `plat_tid` und `current_exe` in `linux.rs` und das `allow(dead_code)` an `open_read_nofollow` sind weg. In
  `plattest` sind die Platzhalter für `t_guard` und `t_lib` wieder nur auf Apple, `web_lib.rs` fragt das Manifest nur dort.
- **`modules/modrt`:** `cpu`, `fx` und `x87` nehmen auf ARM64 Kopien von `rt/portable/cpu.rs`, `rt/aarch64/fx.rs` und
  `rt/portable/math.rs` (`lint()` hält sie gleich); `trap()` ist `udf #0`, `JXT_FAULT` schreibt mit `str` nach 0x10. `mem.rs` hat
  einen ARM64-Block für beide Systeme: `memcpy`, `memmove`, `memset` in 32-Byte-Schritten wie `rt/aarch64/mem.rs`, `memcmp` und
  `bcmp` Byte für Byte, dazu für Windows ARM64 `__chkstk` (Größe in `x15` mal 16), `__CxxFrameHandler3` und `_fltused`. Ein
  Prüfprogramm ohne libc vergleicht die vier mit Byte-Schleifen: jede Länge bis 200 an allen Versätzen bis 16, Überlappung in
  beide Richtungen, 103 767 Prüfungen, unter `qemu-aarch64` und in der VM ohne Fehler; ein eingebauter Fehler im Rückwärtszweig
  von `memmove` fiel mit 5986 Fehlern auf.
- **`build_rs.py`:** Module für `--arch aarch64`: Linux linkt mit `-z max-page-size=65536` und baut mit
  `-C target-feature=-outline-atomics` (siehe Fallen). `pe_verify` und `elf_verify` prüfen die Architektur (Machine `0xAA64`,
  `EM_AARCH64`, die vier `R_AARCH64`-Relocations, Segmente in 64-KB-Seiten) und nennen eine Bibliothek der anderen
  („built for aarch64, not for x86_64 (the loader refuses it: LIBE_ARCH)“).
- **`LIBE_ARCH`** (8, neu in `plat`): Der ELF-Loader lehnt `EM_X86_64` auf ARM64 und `EM_AARCH64` auf x86-64 damit ab, der
  PE-Loader, wenn `LoadLibraryExW` `ERROR_BAD_EXE_FORMAT` meldet und der Kopf der Datei die andere Machine nennt (gelesen wird
  nur die erste Seite); `pe_check` nimmt die Machine des Prozesses (ARM64 für ARM5). Der Modul-Host schreibt dazu „built for
  another processor (error 8)“ und speichert mit dem gelinkten Writer.
- **`plattest --test lib`** passte nicht mehr zu seinen Test-Plugins: Es war für PaintCraft's Assembler-Plugins geschrieben, mit
  JFPainters Rust-Plugins scheiterten auch auf x86-64 vier von 31 Prüfungen (die Falle von `crashq` liegt hinter der Prüfung der
  Tabelle, bei `badinfo` liegt schon der Listenzeiger außerhalb, `crash` und `crashpf` prüfen ihre FXARGS, bevor sie abstürzen).
  Jetzt wird die Falle an ihrem Befehl erkannt (`ud2`, auf ARM64 `udf`) im Code des Plugins, `crash` und `crashpf` bekommen FXARGS
  auf einer Testfläche, und `swapchan` mit der Machine der anderen Architektur muss `LIBE_ARCH` ergeben: 32 Prüfungen.

Getestet mit JFPainters Test-Plugins, für jede Architektur gebaut (für ARM64 aus einer portierten Kopie, siehe „JFPainter“), und
dem Modul `jxlenc` (`codectest --convert-ex … --jxlenc FILE`: zwei Bilder verlustfrei und mit Qualität 90 müssen Byte für Byte
die Datei des gelinkten Writers ergeben, `jfgui_JXLENC_TEST=panic` und `fault` enden mit Exit 3 und Bericht, das Modul der
anderen Architektur ergibt `LIBE_ARCH`):

| Wo | `guard` | `guardlimit` | `guardcrash` | `plugperm` | `lib` | `libfuzz` | `jxlenc` |
|---|---|---|---|---|---|---|---|
| Windows x86-64 | 24 / 24 | 3 / 3 | 8 / 8 | 28 / 28 | 32 / 32 | 11 Dateien, kein Fehler | 6 / 6, `LIBE_ARCH` |
| Linux x86-64 (WSL) | 24 / 24 | 3 / 3 | 8 / 8 | 28 / 28 | 32 / 32 | 11, kein Fehler | 6 / 6, `LIBE_ARCH` |
| `qemu-aarch64` (statisch) | 24 / 24 | 3 / 3 | 7 / 8 (kein ESR) | 28 / 28 | 32 / 32 | 11, kein Fehler | 6 / 6, `LIBE_ARCH` |
| VM, 64-KB-Seiten | 24 / 24 | 3 / 3 | 8 / 8 | 28 / 28 | 32 / 32 | 11, kein Fehler | 6 / 6 gegen glibc und statisch, `LIBE_ARCH` |
| VM, 4-KB-Seiten | 24 / 24 | 3 / 3 | 8 / 8 | 28 / 28 | 32 / 32 | 11, kein Fehler | 6 / 6 gegen glibc und statisch, `LIBE_ARCH` |
| A56 (statisch, `adb`) | 24 / 24 | 3 / 3 | 8 / 8 | 28 / 28 | 32 / 32 | 11, kein Fehler | 2 Bilder gleich, Panik und Fehler mit Exit 3, `LIBE_ARCH` |

Dazu in der VM mit 4-KB-Seiten einmal alle 42 Skripte von `plattest` (jetzt mit `plib`): 41 grün, `screen.uis` scheitert wie bei
ARM3 nur an Xvfb. `build_rs.py test coretest` und `test plattest` sind für Windows und Linux auf x86-64 grün (42 von 42), `test
coretest --target linux --arch aarch64` unter `qemu-aarch64` ebenso.

**A56** (SM-A566B, Android 16, Kernel 6.6 mit 4-KB-Seiten, Cortex-A720 und A520): die statischen Programme aus
`/data/local/tmp`, gestartet über `adb shell`, je einmal (Zeile oben), dazu memtest ohne Fehler. Frisch geladene und relozierte
Plugins laufen also auf echter ARM-Hardware, mit `sync_icache`; ein Lauf ist aber keine Stressprobe, ohne `sync_icache` wären
Fehler zufällig. Das Telefon war unbedient, es gab keine Eingaben, der Ordner wurde danach gelöscht.

**x86-64 unverändert:** Release-Bau von `coretest`, `plattest`, `gallery` und `codectest` mit `jxlenc` für Windows und Linux,
drei Stände nacheinander aus demselben Verzeichnis (Basis `3044b5ac`, Teil 1, Teil 2). Teil 1 (Makro, ARM64-Code, `build_rs.py`)
ist Byte für Byte gleich zur Basis: alle 174 Dateien samt `.map`, `jxlenc.dll` und `jxlenc.so`, unter Windows bis auf den
Zeitstempel des Linkers. Teil 2 (`LIBE_ARCH`, `t_lib`) ändert absichtlich `plattest` und `codectest`, die Programme mit dem
Loader; `coretest`, `gallery` und das Modul bleiben gleich, in ihren `.map` verschiebt sich nur die Nummer anonymer Konstanten
(`.Lanon….2059` statt `.2060`), weil `plat` neue Konstanten hat. `cargo check -p jflib` mit und ohne `std` ist grün für Windows,
Linux, wasm32, Android und Linux ARM64, `cargo check -p jflib-rt` für Windows ARM64.

**JFPainter** (eigenes Repository, dort nichts geändert): Seine Plugins und sein Host brauchen für ARM64 dasselbe. Eine portierte
Kopie von `plugins/` (Stand `abc3551`) liegt in den Übergabenotizen von ARM4, mit Skript und Diff; mit ihr laufen die Tests oben:

- `plugin/abi.rs`: das Makro (eine Kopie von `rt::plugin_abi!`, das Plugin hängt an keiner JFLib-Crate) für alle Funktionszeiger;
  `PrepareFn` auf ARM64 `extern "C" fn(*const FxArgs) -> AuxErr` mit `#[repr(C)] struct AuxErr { aux, err: i64 }`.
- `plugin/fx.rs`: `prepare_tramp` mit `naked_asm!` nur auf x86-64, auf ARM64 ein gewöhnliches `extern "C" fn`, das `AuxErr`
  zurückgibt; die übrigen Trampoline (`fx.rs`, `ft.rs`, `api.rs`) und `pn_plugin_query` über das Makro.
- `plugin/lib.rs`: `trap()` mit `udf #0`; `plugin/mem.rs`: die x86-Blöcke unter `target_arch = "x86_64"`, dazu der ARM64-Block
  aus `modules/modrt/mem.rs`.
- `crash`: das Schreiben nach 0 als `str`; `crashpf`: auf Linux ARM64 `tgkill(getpid, gettid, SIGFPE)` statt `div`, auf Windows
  ARM64 `brk #0xF003` (falsch, siehe ARM5: `brk #0xF004`; `#0xF003` ist `__fastfail` und beendet den Prozess).
- `.cargo/config.toml`: `[target.aarch64-unknown-linux-gnu]` wie x86-64, dazu `-z max-page-size=65536` und
  `-C target-feature=-outline-atomics`; `[target.aarch64-pc-windows-msvc]` wie x86-64. `tools/plugins.py` braucht die Ziele.
- Der Host (`src/integrations/plugins/native.rs`): die PNAPI-Funktionen über das Makro (`rt::plugin_abi!` aus jflib, sobald eine
  Version mit ARM4 veröffentlicht ist), `prepare` liest wie bisher die beiden Ergebnisse von `guard_call`; `LIBE_ARCH` als
  eigener Text unter Einstellungen > Plugins. Native Plugins bleiben auf Apple aus.

Offen: der Befehlscache auf echter Hardware (auf dem A56 ein Lauf grün, keine Stressprobe), Windows ARM64 (ARM5: `__chkstk` in `rt`, `x18`, `CONTEXT`, Unwind-Daten
für das Trampolin, `FlushInstructionCache` im PE-Loader; siehe dort), ein Kernel mit 16-KB-Seiten.

### ARM5: Windows ARM64 (M)

- `__chkstk` (Größe in `x15` mal 16, nur `x16` und `x17` frei), TEB über `x18` statt `gs:`
  (`win_crash.rs`, `win_lib.rs`).
- `CONTEXT` und `RtlVirtualUnwind` in `win_crash.rs`, Guard-Trampolin mit Unwind-Daten. Das Trampolin für ARM64 steht seit
  ARM3 in `plib.rs` (`target_arch = "aarch64"`, ohne Betriebssystem-Teile); es braucht unter Windows `.pdata`/`.xdata`.
  `jfgui_gt_code` gibt es nur für Linux: Windows bekommt für die Division durch null `brk #0xF004` (hier stand `#0xF003`)
  (`STATUS_INTEGER_DIVIDE_BY_ZERO`), die Offsets in `t_guard.rs` (`+40`) gelten dann nur für Linux.
- PE-Loader: Machine `0xAA64`, `FlushInstructionCache`.
- `native_link_args`: Das Ziel braucht keine eigene Angabe, `lld-link` nimmt die Maschine aus den Objekten
  (ARM0, an einem kleinen Programm geprüft). Ob ein ganzes Programm so startet, zeigt erst dieser Schritt.
- `win_clr.rs` lädt die CoreCLR einer anderen Anwendung in den Prozess. Das geht nur, wenn sie auch
  ARM64 ist, bei einer x64-Runtime braucht es eine klare Meldung statt eines Fehlers beim Laden.

**Fertig, wenn:** `coretest`, `plattest` und ein Start der `gallery` auf `windows-11-arm` grün sind.

**Umgesetzt** (2026-11-11). Die x86-Teile tragen ihr `cfg` in derselben Zeile, die ARM64-Teile stehen am Ende der Dateien.
`build_rs.py lib --target win --arch aarch64` baut die ganze Bibliothek, `coretest`, `plattest`, `gallery` und `codectest` mit
dem Modul `jxlenc` linken für Windows ARM64.

- **`__chkstk`** (`rt/os.rs`): die Größe in `x15` mal 16, die Seiten von `sp` abwärts mit `ldr xzr` berührt; es ändern sich
  nur `x16`, `x17` und die Flags, wie der Compiler es von diesem Aufruf annimmt (dieselben Schritte wie compiler-rt und
  `modrt/mem.rs`). Mit `std` bringt es die C-Laufzeit.
- **TEB über `x18`:** `plat_tid` liest `[x18, #0x48]` (`win_lib.rs`), der Crash-Handler die Stack-Grenzen aus `[x18, #0x10]` und
  `[x18, #0x08]` (`win_crash.rs`); die Felder liegen wie auf x64. `x18` wird nur gelesen, auch vom Trampolin nie berührt.
- **Guard** (`win_lib.rs`): Der VEH-Handler setzt im ARM64-`CONTEXT` `Pc` (0x108), `Sp` (0x100) und `Fp` (0xF0); ein
  Richtungs-Flag gibt es dort nicht.
- **Trampolin** (`plib.rs`): eines für Linux und Windows. Die Zeilen `jfseh` sind ein Assembler-Makro, das nur für Windows die
  SEH-Direktiven ausgibt (`.seh_save_fplr_x`, `.seh_set_fp`, `.seh_save_regp`, Prolog und Epilog); LLVM macht daraus
  `.pdata`/`.xdata`, `llvm-readobj --unwind` zeigt sie im fertigen `plattest.exe`. Damit steigt `RtlVirtualUnwind` durch das
  Trampolin in den Host, etwa bei einem Fehler in einem Plugin außerhalb eines Guards.
- **Testcode** `jfgui_gt_code` für Windows: `udf` ergibt `STATUS_ILLEGAL_INSTRUCTION`, `brk #0xF000` `STATUS_BREAKPOINT`, die
  Division durch null prüft wie MSVC den Teiler und springt auf `brk #0xF004` (`STATUS_INTEGER_DIVIDE_BY_ZERO`, bei +20). Linux
  und Windows teilen sich den Code bis auf diese beiden Fälle (Makro `gt_code_aarch64!`); `t_guard.rs` erwartet +20 auf
  Windows ARM64 und +40 auf Linux ARM64. Der Plan nannte `brk #0xF003`: Das ist `__fastfail`, der erste Lauf auf
  `windows-11-arm` endete dort mit `0xC0000409` (`STATUS_STACK_BUFFER_OVERRUN`), ohne dass ein Handler lief.
- **Crash-Berichte** (`win_crash.rs`): `CrashInfo::regs` hat `x0` bis `x15` und `pc` wie auf Linux, die Aufrufkette kommt aus
  `.pdata`/`.xdata` über `RtlLookupFunctionEntry` und `RtlVirtualUnwind`. Wie auf x64 wird jeder Schritt vorher geprüft:
  `unwind_reads_ok` will jede Stelle, die die Codes lesen, im Stack des Threads sehen, bei gepackten Daten bis zur
  Rahmengröße über `sp` (und über `x29`, wenn sie einen Rahmenzeiger anlegen), bei `.xdata` von jedem Code an, an dem der
  Unwinder beginnen kann (Prolog, Epiloge, jede Stelle dazwischen). In `plattest`, `gallery` und `coretest` (13 800
  Funktionen) kommen nur Codes vor, die er kennt; ein unbekannter beendet die Kette. Code ohne Unwind-Daten hängt am Fehler
  über `lr` am Aufrufer (`crash_test`, ein Sprung ins Leere), weiter oben über das erste Stack-Wort nach einem `bl` oder
  `blr` in ihn. Bei einem Stack-Überlauf folgt der Scan der Kette `[x29]`, `[x29 + 8]` wie auf x64 der von `rbp`.
- **`cpu.rs`, `lib.rs`:** `stack_aligned` und `avx2_probe` wie auf Linux ARM64, `cpu_brand` aus der Registry
  (`ProcessorNameString`, sonst „ARM64“), `crash_test` und `crash_test_caller` wie auf Linux und Apple.
- **PE-Loader:** `PE_MACHINE` und `other_machine` gibt es seit ARM4. `FlushInstructionCache` braucht er nicht: `plat` schreibt
  keinen Code. Abbilden und Relozieren macht Windows' eigener Lader (bei `/DYNAMICBASE`, dem Standard von `lld-link`, schon der
  Speicher-Manager beim Einlesen der Seiten), derselbe Weg, den jede relozierte DLL jedes ARM64-Prozesses nimmt.
- **`win_clr.rs`:** Eine CoreCLR der anderen Architektur wird vor dem Laden abgelehnt: „… ist für x64 gebaut, dieses Programm
  läuft auf ARM64: Die Anwendung braucht ihre ARM64-Fassung“ statt „ließ sich nicht laden (Fehler 193)“.
- **Werkzeuge:** `tools/host_exec.py` fragt unter Windows `IsWow64Process2` nach dem Prozessor; ein Python unter der
  x64-Emulation meldet sonst AMD64 und lehnte die ARM64-Programme ab. `tools/winarm_imports.py` prüft jeden Import gegen die DLLs
  des Rechners oder gegen die Import-Bibliotheken des SDK, denn eine fehlende Funktion verhindert den Start ohne Meldung; für
  die vier Programme ist hier alles da (`combase.dll` ohne Import-Bibliothek gegen die DLL selbst). `tools/winarm_check.py`
  lässt auf dem Gerät die Skripte von `coretest` und `plattest`, `gallery/basic.uis`, `plattest --test crash`, `guardcrash`
  und `panic` und das Modul `jxlenc` gegen den gelinkten Writer laufen (dazu das x64-Modul, das `LIBE_ARCH` ergeben muss).
  `.github/workflows/arm64-windows.yml` baut auf `windows-latest` und prüft auf `windows-11-arm`, per Hand oder nach einem Push
  auf einen Zweig `arm64-test/…` (`workflow_dispatch` braucht die Datei auf `main`).

Ergebnis auf `windows-11-arm` (Cobalt 100, Python für ARM64), erster Lauf (`38640a75`): 52 von 54 Prüfungen grün. Alle
Importe sind da, `plattest --test crash`, `guardcrash` und `panic` enden im Crash-Handler mit Exit 3 und allen Prüfungen (darunter
`access` = Schreiben, `x0` = 16, `pc` an der Schreibstelle, `crash_test_caller` + 4 in der Aufrufkette), `jxlenc` gibt dieselben
Dateien wie der gelinkte Writer, Panik und Fehler im Modul enden mit Bericht („crash … in jxlenc.dll at offset …“), das x64-Modul
ergibt `LIBE_ARCH`; `coretest` grün, `gallery/basic.uis` grün und richtig gezeichnet (`gal_script.png`), von `plattest` 40 von 42
Skripten. Rot: `screen.uis` wie bei ARM0 (die Windows-Einrichtung liegt über dem Bildschirm, `desktop.png`) und `guard.uis`, das
nach `int3` an `brk #0xF003` endete (siehe oben, jetzt `#0xF004`).

Zweiter Lauf (`76be8084`, Run 43088592521): 53 von 54. Jetzt ist auch `guard.uis` grün, also die Division durch null als
`GK_ARITH`, 64 Fehler nach dem Überschreiben von `x19`–`x29`, `d8`–`d15` und `FPCR`, die verschachtelten Guards, die Fehler auf
den Workern des Pools und der Stack-Überlauf auf einem eigenen Thread (`GK_STACK`). Damit sind `coretest`, `plattest` und der
Start der `gallery` auf `windows-11-arm` grün bis auf `screen.uis`, das am Runner scheitert, nicht an ARM64: Die Windows-Einrichtung
(„Choose privacy settings“) liegt über dem ganzen Bildschirm (`desktop.png` beider Läufe), die Aufnahme sieht ihr Grau
(`8a898a`) statt des Testfensters; unter der x64-Emulation auf demselben Runner scheiterte es bei ARM0 genauso. Offen bleiben ein
echtes Gerät mit eigener Anzeige (Surface, Modell unbekannt) und mit ARM8 die übrigen Skripte der `gallery`.

Hier geprüft: `build_rs.py test coretest` und `test plattest` für Windows und Linux auf x86-64 (84 von 84 Skripten), `test
coretest --target linux --arch aarch64` unter `qemu-aarch64`; `cargo check -p jflib` mit und ohne `std` für Windows, Linux,
wasm32, Android, Linux ARM64 und Windows ARM64 ohne Meldung. `tools/winarm_check.py` selbst lief auf den x64-Programmen (dort
muss umgekehrt das ARM64-Modul `LIBE_ARCH` ergeben): Crash-Teil 3 von 3, Modul-Teil 7 von 7.

**x86-64 unverändert:** Release-Bau von `coretest`, `plattest`, `gallery` und `codectest` mit `jxlenc` für Windows und Linux,
Basis `d6f5b137` und dieser Stand nacheinander aus demselben Verzeichnis: alle 174 Dateien Byte für Byte gleich, auch die
`.map`, unter Windows bis auf den Zeitstempel des Linkers. Jede geänderte x86-Zeile behält dafür ihre Nummer.

### ARM6: NEON für `lib/simd` (erledigt 2026-11-03)

- `lib/simd/neon.rs` nach dem Muster von `wasm.rs`: `Neon128 as Sse2`, `Scalar256 as Avx2`, ohne
  Erkennung zur Laufzeit. Die Ergebnisse sind Bit für Bit die von SSE2, auch bei NaN, Unendlich und
  Überlauf. Am Anfang der Datei steht, wo das mehr braucht als den naheliegenden Befehl.
- Der Preis der NaN-Regel: Jede Float-Rechnung prüft ihr Ergebnis (`fmaxv`, `fcmp`, `b.vs`), ein NaN nimmt
  einen kalten Pfad. Ohne das wäre `sqrtf(-1)` auf ARM `7fc00000` statt `ffc00000`.
- `portabletest` läuft von `adb shell` (`--target android`, `tests/android.py`) und prüft jede Operation
  gegen den skalaren Code, jetzt auch mit Grenzwerten: Sättigung, alle Schiebeweiten, Float-Operationen auf
  rohen Bits mit jedem Paar aus signierten Nullen, denormalen Zahlen, Unendlich und NaN. Derselbe Digest
  auf dem SM-A566B, unter Windows und Linux (SSE2, AVX2) und im Browser (Chromium, Firefox, Node).
- `copy_stream` und `stream_fence` bekommen nichts Eigenes: `stnp` ist nur ein Hinweis und bräuchte wegen
  seiner lockeren Ordnung eine Barriere, ein gewöhnliches Kopieren ganzer Zeilen erkennen ARM-Kerne selbst
  und legen sie dann nicht mehr im Cache ab (Write Streaming). Nur `render_par` ruft sie, und das läuft auf Android nicht
  (kein Pool). Übergeben wird über `SpinLock` und `parallel_for`, also mit Release und Acquire. Ob sich das
  mit Threads auf ARM auszahlt, lässt sich erst mit ARM3 messen.

Gemessen auf dem SM-A566B (Android 16, 120 Hz, Bitmap 768 × 1496), Entwicklungsbau, je drei Durchgänge
abwechselnd mit `apps/androidGallery/tests/android_perf.py`, Median der Durchgänge. Android Studio spiegelte
dabei den Bildschirm; `nativeRender` stört das kaum (vorher 5,7 ms wie ohne Spiegelung am 01.11.), die Werte von
`gfxinfo` taugen damit nur zum Vergleich untereinander:

| | Startseite vorher | nachher | „Werte & Farben“ vorher | nachher |
|---|---|---|---|---|
| `nativeRender` Median | 5,72 ms | 5,22 ms | 6,88 ms | 6,31 ms |
| `nativeRender` Mittel | 5,84 ms | 5,30 ms | 7,17 ms | 6,53 ms |
| `nativeRender` 95 % | 6,84 ms | 6,33 ms | 9,47 ms | 7,95 ms |
| davon Darstellen (Mittel) | 2,13 ms | 2,25 ms | 2,00 ms | 2,04 ms |
| ruckelnd (`gfxinfo`) | 2,6 % | 2,0 % | 17 % | 6 % |
| Bildzeit Median / 95 % | 11 / 13 ms | 11 / 13 ms | 13 / 17 ms | 11 / 15 ms |
| verpasste Vsyncs | 0 | 0 | 2 | 0 |

Alle zehn Seiten aus `GalleryPresentInstrumentation -e page NAME` haben vorher und nachher denselben
Bitmap-Hash. `coretest` und `gallery` sind für x86-64 im Release-Bau Byte für Byte gleich, unter Windows
bis auf den Zeitstempel des Linkers. Das gilt nur für Bauten aus demselben Verzeichnis: Die Metadaten der
von Cargo gebauten Abhängigkeiten von `text_shape` hängen vom Pfad ab, und das verschiebt `gallery`.

Das Rechnen ohne Darstellen wird also 18 % schneller (3,71 auf 3,05 ms), viel weniger, als die Roadmap
erwartet hatte: `simpleperf` (alle Threads der App, Startseite) zeigt, dass `gfx::blend::fill_over` von
12,2 auf 3,2 % fällt und `mask_over` von 3,4 auf 1,9 %, der Rest liegt nicht in `lib/simd`: `memmove` 32 %,
`plat::web::windows::to_rgba` 17 % (im Entwicklungsbau nicht vektorisiert, `plat` hat Stufe 1),
`rt::fx::sqrt_bits` und `rt::fx::nearest` zusammen 6 % (portabler Code, wo ARM `fsqrt` und `fcvtns` hat).

Diese letzten 6 % sind seitdem weg: `rt::fx` hat auf ARM64 eine eigene Datei mit den Befehlen der CPU
(`lib/rt/aarch64/fx.rs`, die Ergebnisse von SSE), `portabletest` vergleicht sie Wert für Wert mit
`portable/fx.rs`, auch um die Grenzen von `i32` und `i64` und bei exakten Halben. Gegen den Stand nur mit
NEON, gleiche Messung wie oben (die Zahlen schwanken von Tag zu Tag, deshalb immer im Wechsel):

| | Startseite vorher | nachher | „Werte & Farben“ vorher | nachher |
|---|---|---|---|---|
| `nativeRender` Median | 5,02 ms | 4,53 ms | 6,20 ms | 5,75 ms |
| `nativeRender` Mittel | 5,15 ms | 4,65 ms | 6,46 ms | 5,84 ms |
| `nativeRender` 95 % | 6,30 ms | 5,85 ms | 7,55 ms | 6,75 ms |
| ruckelnd (`gfxinfo`) | 2,2 % | 1,9 % | 4,8 % | 2,6 % |
| Bildzeit Median / 95 % | 11 / 13 ms | 10 / 13 ms | 11 / 14 ms | 11 / 13 ms |
| verpasste Vsyncs | 0 | 0 | 2 | 0 |

### ARM7: Atomics-Prüfung auf echter Hardware (M)

- Rund 280-mal `Ordering::Relaxed` in `lib/` durchsehen, zuerst `rt/sync.rs`, `plat/pool.rs`,
  `plat/sync.rs`, den Heap in `rt/mem.rs`, dann die Codecs und `gpu`.
- Stresstests mit `asynctest` und dem Pool auf einem ARM-Runner und dem A56.
- Beide Wege der Outline-Atomics: LSE, wo die CPU es hat (seit ARM2 auch ohne libc), LL/SC auf ARMv8.0.

**Fertig, wenn:** die Prüfung abgeschlossen ist und die Stresstests auf echter Hardware stabil laufen.
QEMU reicht dafür nicht, siehe Fallen.

**Umgesetzt** (2026-11-17).

**Durchsicht.** In `lib/` stand `Relaxed` 349-mal in 341 Zeilen und 98 Dateien (der Plan schätzte 280; ein weiterer Treffer ist
SPIR-V's `RelaxedPrecision`), 13 davon als Failure-Ordnung eines `compare_exchange` oder `try_update`. Jede Stelle ist gelesen,
dazu jede `fence`, die Failure-Ordnungen und der Assembler in `rt` und `plat`. 32 Stellen sind jetzt Acquire oder Release, der Rest
bleibt mit Grund Relaxed:

| Gruppe | Stellen | Urteil |
|---|---|---|
| **Funktionszeiger aus `GetProcAddress`** in `win_clip`, `win_touch`, `win_pen`, `win_tray`, `win_screen` | 26 geändert | **Fehler:** Relaxed veröffentlicht. In `win_clip` kommen drei Zeiger nacheinander, `P_DFIN` als letzter: Ein anderer Thread, der `P_DFIN` schon sieht, durfte auf ARM für `P_DQF` noch 0 lesen und null aufrufen. Jetzt Release beim Speichern, Acquire beim Lesen, wie schon in `win_dnd`, `win_uia`, `win_shell` (und in std für `dlsym`). Auf x86-64 dieselben Befehle |
| **`web_pool.rs`** (Browser, Android ohne Worker): Ende-Flag und Zähler eines `Job` | 6 geändert | **Vorsorge:** Die Items laufen auf dem einen Thread des Hosts (Android: UI-Thread, `android/bridge.c`). Fragt ein Thread der App `done()` oder `items_done()` ab, sieht er die Ergebnisse jetzt sicher: Release in `step`, Acquire beim Lesen |
| Sperren: `rt::sync::SpinLock`, der Heap (`rt/mem.rs`), `plat::sync::Mutex` und `Condvar` | 4 und 7 Failure-Ordnungen | Acquire beim Nehmen, Release beim Freigeben. Relaxed nur für einen fehlgeschlagenen Versuch (er liest nichts), beim Spinnen und für den Zähler der `Condvar` – das sind die Futex-Algorithmen von std: Die Daten ordnet der Mutex, den Vergleich macht der Kernel. Jeder Zustand des Heaps liegt unter einer Sperre, auch ein Block, den ein anderer Thread freigibt. `RwLock` und `channel` bauen darauf |
| `plat/pool.rs`, Linux-`Sem`, Weckflag (`linux_thread.rs`), `rt/crash.rs` | kein Relaxed | durchgehend SeqCst. Das Warten auf einen Job (`dwait.fetch_add` + `state.load` gegen `state.swap` + `dwait.swap`) ist ein Dekker-Muster und braucht es. Die Ergebnisse der Items erreichen den Aufrufer über `q_unlock` → `q_lock` des letzten Teilnehmers → `state.swap(DONE)` → `state.load` |
| Ringe | 5 | Audio-Ring (`audio_dsp.rs`, ein Schreiber, ein Leser): die Samples Relaxed zwischen einem Acquire-Load und einem Release-Store der Indizes. Ereignis-Ring (`evq.rs`) und Log-Ring liegen unter `SpinLock` |
| Ergebnisse von `parallel_for`-Items, nach der Schleife gelesen (`img_pdn`, `img_heif`, `img_dds`) | 18 | `parallel_for` ordnet sie (Zeile darüber) |
| Abbruch- und Stopp-Flags ohne abhängige Daten (alle Codecs, `fx`, `netio` Server, `instance`, `web_pool`, `vk_dev` „lost“) | rund 30 | Relaxed reicht; ein Abbruch wird nur etwas später gesehen |
| Zähler und Statistik (Audio: Unterläufe, gespielte Samples, Gerätewechsel; `present_time`; Meldungen der Validierung; Metal-Speicher; Budgets in `img_heif`, `img_svg`) | rund 50 | reine Zähler, niemand liest Daten über sie |
| Kennungen und Namen (`TEMP_SEQ`, Portal-Tokens, `NEXT_ID`, Versionen in `ui`) | 17 | `fetch_add` gibt jedem Aufrufer eine eigene Zahl, mehr braucht es nicht |
| Einstellungen und Flags, deren Wert die ganze Information ist (Log-Stufen, Probeläufe, Sprache, IME, Stift, dunkles Design, Lautstärke, Zeitlimits, Fähigkeiten des Hosts); Caches von Werten (Seitengröße, CPU-Merkmale, Auxiliary Vector vor dem ersten Thread, Clipboard-Formate, X11-Atome, Portal-Versionen, Fenstergrößen); Werte unter einer Sperre oder nach einem Acquire (`vk_dev` `submitted`, `win_shell` `SH_EXEC`, `a11y` `ACTIVE`, `policy` `ACTIVE` mit den Daten unter `POLICY`) | rund 175 | Relaxed reicht: Es hängen keine anderen Daten daran, oder eine Sperre ordnet sie |

Fences und Assembler: In `lib/` gibt es kein handgeschriebenes `ldxr`/`stxr` und kein `dmb`. `sync_icache` im ELF-Loader nimmt die
Folge des Arm ARM (`dc cvau`, `dsb ish`, `ic ivau`, `dsb ish`, `isb`), `crypto` nutzt `compiler_fence` (konstante Zeit), `simd` ein
`sfence` nur auf x86-64. Keine Failure-Ordnung ist stärker als nötig oder zu schwach: Ein gescheiterter Versuch veröffentlicht nie
etwas.

**Beide Wege der Atomics.** Wie sie gebaut werden und wie der andere Weg auf derselben Hardware läuft:

| Programm | wie gebaut | der andere Weg |
|---|---|---|
| Linux ARM64, statisch (ohne libc) | Outline-Atomics von compiler-rt: Im statischen `plattest` laufen alle 3080 Read-Modify-Writes über 21 Helfer, jeder fragt `__aarch64_have_lse_atomics` und hat beide Fassungen (21-mal LSE, 21 LL/SC-Schleifen, sonst keine solchen Befehle im Programm). Den Merker setzt ihr Konstruktor aus `AT_HWCAP` (seit ARM2) | **`jfgui_ARM_LLSC=1`** in der Umgebung: `rt::os::process_start` merkt es sich, `getauxval(AT_HWCAP)` antwortet ohne `HWCAP_ATOMICS`, alle Helfer nehmen LL/SC. Dasselbe Programm, nur der Weg der Helfer ist anders; `rt::outline_lse()` sagt, welchen sie nahmen. Unter `qemu-aarch64 -cpu max` übersetzt QEMU ohne den Schalter 17 LSE-Befehle und keinen LL/SC, mit ihm keinen LSE und 51 LL/SC (`-d in_asm`, Zählung wie bei ARM2) |
| Linux ARM64 gegen glibc oder mit std | Outline-Atomics, den Merker setzt die libc | nicht nötig für die Tests (`plattest` ist statisch); ginge mit `-C target-feature=-outline-atomics` (LL/SC inline) |
| Windows ARM64 | keine Outline-Atomics: LL/SC inline (ARMv8.0) | **`+lse`** gebaut: `JFLIB_EXTRA_RUSTFLAGS="-C target-feature=+lse"` (neu in `build_rs.py`, mit eigenem `--out`): LSE inline |
| macOS ARM64 | `apple-m1`: LSE inline (3110 LSE, kein LL/SC in `plattest`) | **`-lse`** gebaut: 3144 LL/SC-Schleifen, kein LSE |

Loads und Stores (`ldar`, `stlr`, auf Apple für Acquire `ldapr`) sind in beiden Wegen dieselben.

**Stresstests:** `plattest --test atomics` (`apps/plattest/t_atomics.rs`), in der Suite als `tests/atomics.uis` (ein kurzer Durchgang,
1 bis 3 s), lang mit `--secs N` (Durchgänge, bis N Sekunden um sind), `--threads N` (Standard: die CPUs, 2 bis 16, auch die Worker des
Pools) und `--scale N`. Daten gehen in Relaxed-Atomics hin und her, nur das geprüfte Primitiv ordnet sie. Ein verlorenes Wecken zeigt
sich als Wartezeit von 10 s, die abläuft. Geprüft wird:

- `SpinLock`, `Mutex` (mit `try_lock`) und `RwLock`: 32 Wörter auf vier Cache-Zeilen unter der Sperre, jeder Zugriff prüft, dass alle
  gleich sind, und zählt sie hoch; am Ende die Summe.
- `Mutex` und zwei `Condvar` als Warteschlange (Erzeuger, Verbraucher), `channel` (Absender auf allen Threads außer einem, Nachrichten
  mit Heap-Block, Reihenfolge pro Absender), `Sem` (Ping-Pong mit Übergabe eines Werts).
- Der Pool: `parallel_for` mit 1 bis 256 Items, die Daten des Aufrufers lesen und Ergebnisse schreiben, verschachtelte Schleifen; ein
  `Job`, mit `done()` abgefragt oder mit `wait()`.
- Der Heap: jeder Thread schickt dem nächsten Blöcke jeder Größenklasse, Page-Runs bis 1 MB, 64-, 128- und 4096-fach ausgerichtete;
  der Empfänger prüft Inhalt und Ausrichtung und gibt frei (ein anderer Shard); dazu eigene kleine Blöcke, außer der Reihe freigegeben.
- Der Ereignis-Ring (`evq_push` von vielen Threads, ein Leser) und der Audio-Ring (`audio::ring_check` mit Schreib-Thread, jetzt auch
  auf Apple).
- Die asynchronen Teile (`plat::task`, `plat::aio`, der blockierende Pool, Wecken aus anderen Threads) prüft `plattest --test async`,
  auf den Geräten 5-mal wiederholt, dazu `--test threads` 20-mal; `asynctest` selbst braucht ein Fenster (Skripte, `--selftest`) und
  läuft deshalb in der Suite, nicht auf dem Telefon.
- Litmus-Tests mit zwei Threads, die jede Runde zusammen beginnen: Store Buffering mit SeqCst-Stores und -Loads, Store Buffering so,
  wie der Pool auf einen Job wartet (`fetch_add` + `load` gegen `swap` + `swap`), Message Passing mit Release/Acquire, ein Seqlock mit
  Fences. **Kontrollen** (gezählt, nie ein Fehler): dieselben Muster mit Relaxed und ein Seqlock ohne Fences. Sie zeigen, ob die
  CPU überhaupt umordnet und der Test es sehen kann.

**Ergebnisse auf echter Hardware** (`plattest --test atomics --secs N`, je Weg; Fehler = Summe aller 15 Prüfungen; dazu
`--test threads --repeat 20` und `--test async --repeat 5` in beiden Wegen):

| Gerät | Weg | Dauer | Durchgänge | Fehler | `threads` ×20, `async` ×5 | Kontrollen: SB Relaxed, MP Relaxed, Seqlock ohne Fences |
|---|---|---|---|---|---|---|
| Mac mini M2 (macOS 27.2, 8 Kerne), `--scale 4` | LSE (inline, wie gebaut) | 20 min | 1114 | 0 | 660 + 450 Prüfungen, 0 Fehler | 89 054 742 / 32 von 89 Mio. Runden, 1 131 751 von 223 Mio. Kopien |
| | LL/SC (`-lse` gebaut) | 20 min | 1388 | 0 | 660 + 450, 0 Fehler | 35 924 024 / 73 von 111 Mio., 1 404 209 von 278 Mio. |
| `ubuntu-24.04-arm` (Neoverse N2, 4 Kerne, Kernel 7.0) | LSE (Outline-Atomics, `AT_HWCAP`) | 15 min | 2445 | 0 | 660 + 455, 0 Fehler | 25 836 952 / 531 749 von 48,9 Mio., 94 310 009 von 122 Mio. |
| | LL/SC (`jfgui_ARM_LLSC=1`) | 15 min | 2209 | 0 | 660 + 455, 0 Fehler | 8 003 693 / 517 050 von 44,2 Mio., 85 424 769 von 110 Mio. |
| `windows-11-arm` (Cobalt 100, 4 Kerne) | LL/SC (inline, wie gebaut) | 15 min | 3572 | 0 | 660 + 450, 0 Fehler | 18 078 404 / 921 537 von 71,4 Mio., 135 878 573 von 179 Mio. |
| | LSE (`+lse` gebaut) | 15 min | 3676 | 0 | 654 von 660 (eine Zeitprüfung, unten) + 450 | 44 418 054 / 951 657 von 73,5 Mio., 139 757 050 von 184 Mio. |
| A56 (SM-A566B, Cortex-A720/A520, 8 Kerne, Android 16, Kernel 6.6), `adb` | LSE (Outline-Atomics, `AT_HWCAP`) | 20 min | 986 | 0 | 660 + 455 (dazu unten) | 4 084 321 / 9 742 von 19,7 Mio., 1 127 479 von 49,3 Mio. |
| | LL/SC (`jfgui_ARM_LLSC=1`) | 20 min | 872 | 0 | 660 + 455 | 5 127 602 / 9 485 von 17,4 Mio., 1 084 532 von 43,6 Mio. |
Was ein Durchgang auf dem M2 in 20 min mit LSE bewegte: 713 Mio. Sperren je mit `SpinLock` und `Mutex`, 232 Mio. mit `RwLock`, 89 Mio.
Items durch die Condvar-Warteschlange, 125 Mio. Nachrichten über `channel`, 22 Mio. Übergaben per `Sem`, 859 Mio. Items von
`parallel_for` und 229 Mio. eines `Job`, 53 Mio. Heap-Blöcke zwischen Threads, 624 Mio. Ereignisse, 3,6 Mrd. Audio-Samples, je 89 Mio.
Litmus-Runden und 223 Mio. Seqlock-Kopien. Die Kontrollen zeigen, dass die Hardware umordnet und der Test es sieht: Store Buffering mit
Relaxed in 32 bis 100 % der Runden, mit Release/Acquire in 5 bis 40 % (das erlaubt das Modell; der Mac liest Acquire mit `ldapr`), Message Passing
mit Relaxed selten (32 und 73 Runden), zerrissene Kopien eines Seqlocks ohne Fences in 0,5 %. Mit den Ordnungen der Bibliothek blieb
alles bei 0. Nebenbei: Auf dem M2 war LL/SC nicht langsamer, mit LL/SC liefen 25 % mehr Durchgänge (die `SpinLock` doppelt so schnell,
`Mutex` langsamer); ob Windows ARM64 `+lse` bekommen soll, entscheidet das nicht.

Die Runner (Workflow `arm64-atomics.yml`, Run 43977942938, Programme mit rustc 1.98.1 auf `windows-latest` gebaut) ordnen noch stärker um:
Message Passing mit Relaxed in gut 1 % der Runden, zerrissene Seqlock-Kopien ohne Fences in 77 %. Store Buffering mit Release/Acquire
sahen sie nie: Für ARMv8.0 übersetzt Rust einen Acquire-Load als `ldar`, und `stlr` → `ldar` bleibt in Ordnung; der Mac nimmt `ldapr`
(RCpc), dort ist es erlaubt und kommt vor. Rot war nur `plattest --test threads` mit dem `+lse`-Bau unter Windows, 6-mal von 20 dieselbe
Zeitprüfung: `Sem::wait(50)` muss nach 40 ms bis 3 s enden. Das ist `WaitForSingleObject` gegen `QueryPerformanceCounter`, keine
Atomics; Windows darf ein Warten um bis zu einen Timer-Tick zu früh beenden (15,6 ms beim Standardtakt, auf dem Entwicklungsrechner
dauerte es 61,6 ms). Die Grenze ist jetzt 33 ms, und ein Fehlschlag nennt die Zeit. Derselbe Push ließ auch `arm64-windows.yml` laufen
(Run 43977942326): 56 von 57, darunter `atomics.uis` (0,3 s), `pen.uis`, `touch.uis` und `guard.uis`; rot nur `screen.uis`, wie seit ARM0
am Runner (die Windows-Einrichtung, Grau `8a898a`, liegt über dem Bildschirm).

Das A56 (2026-11-17, statisches `plattest` aus `/data/local/tmp`, über `adb shell` gestartet; vorher geprüft, dass das Telefon seit zwei
Minuten unbedient war, keine Eingaben, der Ordner danach gelöscht) bestätigt den Weg aus dem Merker selbst: „LSE (outline atomics,
AT_HWCAP)“ ohne, „LL/SC“ mit `jfgui_ARM_LLSC=1`. Auch dort ordnet die Hardware sichtbar um (Message Passing mit Relaxed in 0,05 %, zerrissene
Seqlock-Kopien in 2,3 bis 2,5 %), Store Buffering mit Release/Acquire nie (`ldar`). `--test async` ×5 war im ersten Lauf in beiden Wegen gleich rot:
Das Kind „async-policy“ las eine Datei, die sein Manifest verweigern sollte. Unter einem Manifest ist der Ordner des Programms immer
lesbar (`plat::policy`), und auf dem Telefon lag das Programm im Arbeitsordner, unter dem der Test seine Dateien anlegt; mit dem Programm
in einem eigenen Unterordner ist `async` je Weg dreimal grün (91 von 91). Kein Fehler der Bibliothek, nur der Aufbau des Laufs.

Unter x86-64 (Windows, Linux in WSL) ist `--test atomics` in 1,5 bis 15 s grün (je nach Last); die SB-Kontrolle mit Relaxed sieht auch
dort Umordnungen (136 bis 526 von 20 000 Runden), MP und der Seqlock ohne Fences nicht (TSO).

Offen: die neue Grenze von 33 ms in `plattest --test threads` auf `windows-11-arm` (die volle Suite prüft sie unter Windows
x86-64).

**QEMU ordnet `stlr` → `ldar` nicht:** Unter `qemu-aarch64` (8.2, TCG auf x86-64) scheitert Store Buffering mit SeqCst, 1 bis 2 von
20 000 Runden sehen beide den alten Wert, mit LSE wie mit LL/SC und mit `-cpu cortex-a53`. Rust übersetzt einen SeqCst-Store als
`stlr`, einen SeqCst-Load als `ldar`; ARMv8 verbietet, dass das `ldar` vor dem `stlr` wirkt, QEMU setzt dazwischen keine
Store→Load-Barriere. Das ist ein Fehler von QEMU, kein Fehler im Code (auf echter Hardware 0, siehe oben); die Variante mit
Read-Modify-Writes, die der Pool nutzt, besteht auch unter QEMU. Unter „Fallen“ nachgetragen.

**x86-64:** Auf x86-64 sind Acquire-Loads und Release-Stores dieselben `mov` wie Relaxed, SeqCst ist nirgends dazugekommen. Release-Bau
für Windows, Basis `7c44e9cf` und dieser Stand nacheinander aus demselben Ordner: `coretest` Byte für Byte gleich bis auf den
Zeitstempel. In `gallery` ordnet LLVM genau eine Funktion anders an, die Liste der Monitore mit dem eingebetteten `monitor_dpi`, dessen
Zeiger auf `GetDpiForMonitor` jetzt mit Acquire gelesen wird; ihr seltener Rückweg (`GetDC`, `GetDeviceCaps`) liegt nun im Rumpf,
`.text` ist 32 Bytes kürzer. Sonst ist das Programm gleich (Disassembly mit herausgerechneten Adressen verglichen).

Hier geprüft: `cargo check -p jflib` mit und ohne `std` für Windows, Linux, wasm32, Android, Linux ARM64 und Windows ARM64 (unter rustc
1.100 warnt Android mit `std` vor den Deklarationen von `read` und `write` in `plat/android_host.rs`, schon vor ARM7);
`build_rs.py check` mit Clippy, `gendoc --check --api`; `build_rs.py test asynctest` (4 von 4), `test coretest` für Windows, Linux
und unter `qemu-aarch64`, `test plattest` für Windows und Linux 89 von 90 (rot `screen.uis` unter Windows in der Suite, allein 93 von 93
grün: andere Fenster auf dem Desktop).

### ARM8: Fenster und GPU (M)

- Wayland und X11 in der VM, `.uis`-Skripte der wichtigen Apps (`gallery`, `jfWord`; JFPainter in seinem Repository).
- `gputest` und `uigputest` mit lavapipe in der VM, Treiber auf echtem Gerät, sobald eines da ist.
- Windows: Verhalten, wenn `vulkan-1.dll` fehlt oder kein Treiber da ist, der Software-Renderer bleibt
  der Rückfall.

**Fertig, wenn:** die Skripte in der VM und auf `windows-11-arm` grün sind, soweit dort Fenster möglich
sind, und ein echtes Gerät von Hand geprüft ist.

**Umgesetzt** (2026-11-17). Für ARM64 musste die Bibliothek nichts lernen: Alle Skripte von `gallery` und `jfWord` laufen in der VM
unter Wayland und X11, auf `ubuntu-24.04-arm` und auf `windows-11-arm`, die GPU-Tests dort auch mit lavapipe. Rot waren nur drei Tests,
die auf x86-64 nie auffielen, und eine fehlende Meldung:

- **`lib/ui`, Meldung:** Bleibt die Ausgabe einer Sitzung für immer auf dem CPU-Weg (kein Vulkan-Loader, kein brauchbarer Adapter,
  ein Display ohne dma-bufs …), war das bisher ganz still. Jetzt steht der Grund in einer Zeile des Logs auf Stufe Info, etwa
  `gpu: output: none in this run (the display takes no dma-bufs): the windows go through the CPU path`. Damit landet er im Ring für
  Absturzberichte (`plat::log_recent`) und in der Log-Datei, auf stderr nur mit `jfgui_LOG=info`. Der Bildschirm bleibt still wie bisher.
  Unter Linux heißt der Grund in `GpuOutput::error` jetzt so statt „no child window“.
- **`gputest --test glibc`** prüfte den Absturzbericht mit den Abständen von x86-64 (`crash_test + 5`). Auf ARM64 sind `mov` und `bl`
  4 Bytes lang, wie `plattest` es schon rechnet.
- **`uigputest --test viewcpu`** scheiterte ohne brauchbare GPU, statt wie die anderen Tests ein SKIP zu geben.
- **`uigputest --test canvasoff`** prüfte das erste Bild der Leinwand nach 50 ms und zwei Durchläufen. Unter Xvfb (ohne Bildtakt) in der
  langsamen VM kam das CPU-Bild später: 0 von 3 grün, mit Warten (höchstens 3 s) 3 von 3.
- **Werkzeuge:** `tools/winarm_check.py --scripts APP[/SKRIPT.uis],…` (beliebige Skripte), `--only gpu` (`gputest --info`, dazu der
  Start der UI-Ausgabe mit `jfgui_GPU_TRACE=1`) und `--target linux` (die Linux-Programme auf einem ARM64-Linux, Runner oder VM).
  `.github/workflows/arm64-windows.yml` baut zusätzlich `jfWord`, `gputest`, `uigputest` und die Linux-Programme und lässt sie auf
  `windows-11-arm` in drei Runden laufen (der Runner, wie er ist; ein eigener Loader; lavapipe), auf `ubuntu-24.04-arm` unter Weston und
  Xvfb mit Ubuntus lavapipe. `arm64-atomics.yml` startet nur noch bei einem Push auf `arm64-test/atomics…`, nicht bei jedem Test-Zweig.

**In der VM** (wie ARM3: `qemu-system-aarch64` 8.2 mit TCG in WSL, 8 Kerne, 6 GB, Ubuntu 24.04 arm64, Weston 13 headless, Xvfb 21.1,
XWayland 23.2; `libvulkan1` 1.3.275 ohne Treiber, also der Fall „kein Treiber“; Programme mit rustc 1.100 gebaut, die drei Fixes oben
schon drin, außer in der ersten Runde):

| Runde | `gallery` | `jfWord` | `plattest` | `gputest` | `uigputest` |
|---|---|---|---|---|---|
| 64 KB, Wayland (vor den Fixes) | 44 von 44 | 53 von 53 | 45 von 46 | 19 von 21 | 30 von 31 |
| 64 KB, X11 (Xvfb) | 44 von 44 | 53 von 53 | 44 von 46 | 21 von 21 | 30 von 31 (`canvasoff`, danach 3 von 3) |
| 64 KB, XWayland | 4 von 4 (die GPU-Skripte, `popup_edges`) | – | 43 von 46 | – | 31 von 31 |
| 4 KB, Wayland | 44 von 44 | – | 44 von 46 | 21 von 21 | 31 von 31 |

Was dort rot blieb, liegt an der VM, nicht an ARM64:

- **`plattest/atomics.uis`** in jeder Runde: Store Buffering mit SeqCst, die bekannte Lücke von QEMU (siehe „Fallen“, ARM7). Auf echter
  Hardware ist es grün.
- **`plattest/screen.uis`**: unter Xvfb fehlt RandR die Bildwiederholrate, dem randlosen XWayland das Root-Bild und XTEST (wie ARM3). Unter
  Weston grün.
- **`plattest/audio.uis`** zweimal (XWayland, 4 KB): Der Ringpuffer-Test hat 20 s für 2 Millionen Samples in Stücken zu 3, der Vorbis-Test
  eine Zeitgrenze. Die rote Runde dauerte 58 bis 84 s statt 17 bis 32 s; allein danach 3 von 4 grün. Auf echter Hardware lief derselbe Ring
  bei ARM7 Milliarden Samples ohne Fehler.
- Die Fehler von `gputest` und `uigputest` in der ersten Runde sind die Testfehler oben.

**GPU in der VM.** Die Ausgabe der UI braucht unter Linux ein Display, das dma-bufs nimmt (`plat::win_gpu_child`). Weston headless (mit
pixman) und Xvfb nehmen keine, die Ausgabe bleibt also vor jedem Gerät auf dem CPU-Weg, mit oder ohne Treiber. `uigputest` gibt dort für
jeden Test der Ausgabe ein SKIP (23 bis 24 von 31), die Tests ohne Ausgabe laufen (`off`, `noloader`, `nodmabuf`, `refused`, `canvasoff`,
`viewoff`, `shaders`). Ohne Treiber sagt `gputest --info` „SKIP: no usable GPU“ mit Exit-Code 0, der Rest von `gputest` ebenso; `noloader`
(Loader fehlt, Datei kein Loader) und `glibc` laufen.

**Mit lavapipe** (Ubuntus `mesa-vulkan-drivers` 25.2.8, in der VM `llvmpipe (LLVM 20.1.2, 128 bits)`, Vulkan 1.4.318, Stufe Voll, unter Weston):

| Kernel | `gputest` | `uigputest` | GPU-Skripte der `gallery` |
|---|---|---|---|
| 4 KB (erster Lauf, Mesas Shader-Cache leer) | 18 von 21 | 30 von 31 | 3 von 3 |
| 64 KB (Cache gefüllt) | 19 von 21 | 31 von 31 | 3 von 3 |

`gputest` rechnet damit alles auf dem Gerät, was ohne Fenster geht, auch `wgsl`, `scene`, `msl`, `bench_smoke` und `--validate` (ohne
Validierungsschicht). Die 3D-Ansichten von `uigputest` laufen mit eigenem Gerät auf lavapipe (`viewcpu`, 114 s); die Tests der Ausgabe geben
weiter ein SKIP (siehe oben). Rot:

- **`textures`** (und damit `validate`) in beiden Runden gleich: Bilinear bei LOD 0 weicht bis 4,41e-3 ab, trilinear bei LOD 1,5 bis 4,66e-3, die
  Toleranz ist 3,91e-3 (1/256). lavapipe derselben Mesa- und LLVM-Version auf x86-64 (WSL) bleibt bei 1,47e-3 und 3,19e-3, auch mit 128-Bit-Vektoren
  (`LP_NATIVE_VECTOR_WIDTH=128`). Auf `ubuntu-24.04-arm` (echte Hardware, dasselbe Paket) kommen dieselben Werte, auf `windows-11-arm` mit
  Mesa 26.3.0 (LLVM 23.1.5) ist `textures` grün. Es ist also der ARM64-Code von llvmpipe 25.2 (LLVM 20), nicht QEMU und nicht die
  Bibliothek: Die CPU-Referenz rechnet reines f32 ohne Funktionen der Bibliothek, `lib/gpu` lädt die Textur nur hoch und liest zurück.
- **`scene`** („GPU did not finish within 10 s“) und **`viewcpu`** (404 s) nur im ersten Lauf: Mesa übersetzte die Shader unter TCG zum ersten Mal.
  Mit gefülltem Cache grün.

**Auf echter Hardware unter Linux** (`ubuntu-24.04-arm`, Neoverse N2, 4 Kerne, Kernel mit 4-KB-Seiten; Workflow `arm64-windows.yml`, Job `linux`,
Lauf 44178514471 auf `1a8da312`; Ubuntus `mesa-vulkan-drivers` 25.2.8, Weston und Xvfb per apt nur auf dem Runner):

| Display | `gallery` | `jfWord` | `plattest` | `gputest` (lavapipe) | `uigputest` | dazu |
|---|---|---|---|---|---|---|
| Weston headless | 44 von 44 | 53 von 53 | 46 von 46 | 19 von 21 (`textures`, `validate`) | 31 von 31 | Crash-Handler 3 von 3, `--only gpu` 2 von 2 |
| Xvfb | 3 von 3 (GPU-Skripte) | – | 45 von 46 (`screen.uis`, RandR) | – | 31 von 31 | |

`jfWord`s eigenes `check.py` ist dort grün (529 Prozess-Prüfungen). Auf echter Hardware sind also auch `atomics.uis` (0,4 s), `audio.uis` (0,6 s),
`scene` (1,4 s) und `viewcpu` (11 s) grün; was in der VM daran rot war, lag an QEMU.

**Windows ARM64** (`windows-11-arm`, Cobalt 100, 4 Kerne; Grafik „Microsoft Hyper-V Video“, 1024 × 768; `d3d12.dll` und WARP sind da,
JFLib spricht aber kein D3D12). Anders als bei ARM5 vermutet, liegt dort eine `vulkan-1.dll` in System32 (2 499 544 Bytes), aber kein
Treiber ist eingetragen. Gleicher Lauf, Job `check`:

| Runde | Was | Ergebnis |
|---|---|---|
| A | der Runner, wie er ist: Loader ohne Treiber | 207 von 208: `coretest` 1/1, `plattest` 45/46, `gallery` 44/44, `jfWord` 53/53, `gputest` 21/21 (ohne Treiber meist SKIP), `uigputest` 31/31 (SKIP), Crash-Handler 3/3, Modul `jxlenc` 7/7, `--only gpu` 2/2; `jfWord check.py` grün (528) |
| B | der Khronos-Loader `vulkan-sdk-1.4.363.0`, auf dem Runner für ARM64 gebaut und an die Stelle der vorhandenen DLL gesetzt, kein Treiber | 55 von 55: `gputest` 21/21, `uigputest` 31/31, GPU-Skripte der `gallery` 3/3, `--only gpu` 2/2 |
| C | lavapipe für ARM64: `mesa-lavapipe-arm64-26.3.0.7z` aus `mmozeiko/build-mesa` (Release 26.3.0, 10 302 751 Bytes, SHA256 `D476EAAF98895FDABC9D0D64E0DD2CBE512E04ADD677587C4B9FFA7D56CEA1AE`), in `HKLM\SOFTWARE\Khronos\Vulkan\Drivers` eingetragen; `llvmpipe (LLVM 23.1.5, 128 bits)`, Vulkan 1.4.363, Stufe Voll | 52 von 55: `gputest` 18/21, `uigputest` 31/31 (SKIP: ein CPU-Adapter zeigt nie Fenster), `gallery` 3/3 |
| C mit `jfgui_GPU_ADAPTER=llvmpipe` | die UI-Ausgabe über die Swapchain von lavapipe | 33 von 34: `uigputest` 30/31, `gallery` 3/3; `uigputest --test switch`: „device ready: llvmpipe (Basis)“, „window 0: switched to the swapchain“ |

Was rot blieb:

- **`plattest/screen.uis`** wie seit ARM0: Die Windows-Einrichtung („Choose privacy settings“) liegt über dem Bildschirm (`desktop.png`).
- **`gputest` mit lavapipe:** `window` („FIFO frame interval plausible (vsync: 2 .. 50 ms)“: 0,39 ms) und `upload` („the adapter of the
  window's display“; „try_acquire: … NotReady instead of waiting for the display“), damit auch `validate_window`. lavapipe zeigt unter
  Windows ohne Bildtakt und ist nicht der Adapter des Bildschirms; Swapchain, Present und das Zurücklesen der Bilder gehen.
- **`uigputest --test viewsize`** mit lavapipe: Bei 150 % wäre das Fenster 1140 Pixel breit, der Bildschirm des Runners hat 1024; Windows
  verkleinert es, zurück bei 100 % ist das Bild der UI 680 statt 760 Pixel breit („100 %: the frame is 680 wide“). Alle Bildvergleiche davor waren gleich.

**Wenn Vulkan fehlt.** Kein Absturz auf keinem Weg, die Programme starten und zeichnen über den CPU-Weg:

| Fall | `gputest --info` (Exit 0) | UI (`uigputest`, Log mit `jfgui_LOG=info`) | geprüft |
|---|---|---|---|
| keine `vulkan-1.dll` / `libvulkan.so.1` | „SKIP: no GPU API installed (Vulkan loader missing)“ | CPU-Weg für immer, Grund im Log | `noloader` von `gputest` (fehlender Name, fehlender Pfad, eine DLL ohne Loader, ein Kind mit `--info`) und `uigputest` überall grün; Windows x64 mit `jfgui_GPU_DLL` auf eine fehlende Datei |
| Loader ohne Treiber | „SKIP: no usable GPU“ | „no device: no usable GPU“, CPU-Weg | Runner Runden A und B, VM ohne `mesa-vulkan-drivers`, Windows x64 mit `VK_DRIVER_FILES` auf eine fehlende Datei |
| nur ein CPU-Treiber (lavapipe) | Gerät auf Stufe Voll | CPU-Weg (ein CPU-Adapter zeigt keine Fenster), mit `jfgui_GPU_ADAPTER` die Swapchain | Runde C, VM |
| Linux-Display ohne dma-bufs | wie mit Treiber | „the display takes no dma-bufs“, CPU-Weg | VM (Weston headless, Xvfb), Runner |

Eine fehlende `vulkan-1.dll` gab es auf dem Runner nicht; sie zu löschen hätte nichts anderes geprüft als `jfgui_GPU_DLL`, denn beide enden
im selben `LoadLibraryExW`, das scheitert.

**Echtes Gerät:** steht aus (offene Fragen 1 und 2). Ein Paket für das Surface liegt außerhalb des Repositories bereit (`start.cmd` mit
`arm8_surface.ps1`: das Modell, `gputest --info` und seine Tests, die Tests von `uigputest`, der Crash-Handler, `atomics`, zum Schluss die
`gallery` zum Ansehen; Ergebnis in `arm8_surface.txt`). Ist das Surface kein ARM-Gerät, bleibt der Punkt offen, bis eines da ist.

Hier geprüft: `cargo check -p jflib` für Windows, Linux, wasm32, Android, Linux ARM64 und Windows ARM64; `build_rs.py check` (Lint,
Clippy), `gendoc --check --api`; auf x86-64 `build_rs.py test gputest` 42/42, `test uigputest` 62/62, `test gallery` 88/88 (Windows und Linux).

### ARM9: Pakete, Updates, CI, Dokumentation (M)

- `.deb` `arm64`, RPM und AppImage `aarch64`, MSIX `arm64`, Flatpak `--arch=aarch64`, Setup pro
  Architektur, `apps/appimagert` für ARM, Agent-Ordner von BackupCraft, Update-Kanäle.
- `.github/workflows/arm64.yml`: Bauen auf einem x86-Runner wie lokal, Tests auf `ubuntu-24.04-arm` und
  `windows-11-arm`. Start nur per Hand (`workflow_dispatch`), bis der Lauf stabil ist.
- Erst jetzt README, [PACKAGING.md](PACKAGING.md), GUIDE und Website anpassen.

**Fertig, wenn:** `pkg_check.py` grün ist, ein Update auf ARM durchläuft und die Website nur beschreibt,
was getestet ist.

**Umgesetzt** (2026-11-19). Nach Entscheidung 5 eine Datei pro Architektur, die x86-64-Pakete bleiben, wie sie waren:

- **`tools/package.py --arch aarch64`** baut die ARM64-Programme (`build_rs.py --arch aarch64`, auf dem PC wie bisher) und packt sie
  in eigene Dateien: `<App>_Setup_arm64.exe` (der Setup-Stub selbst für ARM64), `<deb>_<ver>_arm64.deb`,
  `<App>-<ver>-<style>-aarch64.AppImage` hinter `apps/appimagert` für ARM64, `rpm-aarch64/` mit `ExclusiveArch: aarch64` und
  `rpmbuild --target aarch64`, `flatpak-aarch64/` (dasselbe Manifest, `flatpak-builder --arch=aarch64`, dasselbe Repository
  `flatpak/repo`, Bundle `<app id>-aarch64.flatpak`), `<App>-<ver>-arm64.msix` mit `ProcessorArchitecture="arm64"` und
  `<App>-arm64.appinstaller`. Die Arbeitsdateien liegen in `<out>/<App>-arm64/`. Die Namen stehen an einer Stelle
  (`pkgmeta.arch_name`, `setup_name`), `linux_task.py` kennt `--arch`. [PACKAGING.md](PACKAGING.md) „ARM64“ beschreibt es.
- **Vorschaubilder des Setups:** Ein ARM64-Programm startet auf dem x86-PC nicht; das Bild kommt vom x86-64-Programm desselben
  Stils, das `package.py` dafür mitbaut (es sieht gleich aus).
- **Update-Kanäle:** `--update DIR` schreibt `windows-aarch64` (Programm `<App>-<ver>-<style>-arm64.exe`) und `linux-aarch64` in
  den Kanal, den der x86-64-Lauf derselben Version dort geschrieben hat, und behält dessen Einträge
  (`update_manifest.other_targets`, nur wenn die Dateien wie gelistet daliegen); umgekehrt ebenso. Ein `update.json` dient also
  beiden Prozessoren, eine neue Version beginnt frisch. `lib/update/manifest.rs` kannte die Namen schon.
- **Agent-Ordner (BackupCraft, `cross_bins=`):** Die ARM64-Pakete tragen die Agenten des anderen Systems für beide Prozessoren,
  `agents/linux-x86_64/` und `agents/linux-aarch64/` im Setup, `agents/windows-*/` im `.deb`; die x86-64-Pakete bleiben bei
  `x86_64`. BackupCraft selbst ist unverändert: `ssh_push.rs` schiebt `agents/linux-x86_64/bc-agent` (auch von einem
  ARM64-Server), einen ARM64-Agenten für einen ARM64-Host wählt es noch nicht; `bcctl release manifest` ordnet nur `*.exe` und
  `*_amd64.deb` zu.
- **Prüfungen:** `pkg_check.py --quick` (in jeder Suite) prüft die ARM64-Namen jedes Formats neben den unveränderten, `.spec`
  und AppxManifest beider Prozessoren (sie unterscheiden sich nur in `ExclusiveArch` und `ProcessorArchitecture`), die
  `.appinstaller`, die Agenten pro Prozessor, eine fehlende aarch64-Runtime und QEMU ohne Flag F (Flatpak übersprungen mit
  Grund) und einen Kanal aus einem x86-64- und einem ARM64-Lauf. Ohne `--quick` prüft `--arch aarch64` die gebauten Pakete
  (Prozessor der Programme in AppImage, `.rpm`-Tarball, Flatpak-Dateien und MSIX), auf einem ARM64-Rechner laufen AppImage und
  entpacktes `.deb` mit den Skripten der App. `--install-packages` installiert dort die Pakete kurz (Setup im Testmodus, MSIX,
  `apt`, `dnf` in einem Fedora-Container, Flatpak), startet sie mit den Skripten und entfernt sie wieder.
  `winarm_check.py --only update` lässt `updatetest --test update` und `--test apply` laufen; `updatetest` nennt jetzt am Ende
  `update::target()`.
- **CI:** `.github/workflows/arm64.yml` ersetzt `arm64-windows.yml` und behält dessen Prüfungen (ARM5, ARM8). Neu: `template`s
  Pakete für ARM64, Setup und MSIX auf `windows-latest` (mit einem im Lauf erzeugten Testzertifikat signiert), `.deb`, AppImage,
  `.rpm` und das Flatpak-Manifest auf `ubuntu-latest`; auf `windows-11-arm` und `ubuntu-24.04-arm` installiert, gestartet und
  entfernt, dazu `lib/update`. Start per Hand (`workflow_dispatch`, `parts`: `all`, `checks` = ARM5 und ARM8, `packages` = ARM9)
  oder durch einen Push auf `arm64-test/…` (offene Frage 3), dort wählt `[arm64 parts=packages]` oder `[arm64 parts=checks]` in der
  Commit-Nachricht die Teile (die Nachricht sucht der Workflow ganz ab: nur die gewünschte Markierung hineinschreiben; ein Commit, der
  beide zitierte, ließ in Lauf 44564502467 den Linux-Paketjob aus); `arm64-atomics.yml` und `arm64-emulation.yml` bleiben eigene Läufe.

**x86-64 unverändert:** `package.py template --formats all --update` mit der Basis `3d251d39` und mit diesem Stand nacheinander in
denselben Ordner (`SOURCE_DATE_EPOCH` fest, der Bau aus dem Cache): Setup Byte für Byte gleich, MSIX mit denselben Einträgen
(MakeAppx schreibt Zeiten), `.deb`, AppImage und RPM-Tarball inhaltsgleich (Dateien, Rechte, Besitzer, Links; anders sind nur Zeiten:
`SOURCE_DATE_EPOCH` erreicht WSL nicht, `tar_gz` schreibt die Uhrzeit in den gzip-Kopf, beides schon vorher), `.spec`,
Flatpak-Manifest und -Dateien gleich, der Kanal gleich bis auf `date`. Die Namen der x86-64-Dateien sind dieselben.

**Getestet**, mit `template` (ein Stil) als App:

| Wo | Was | Ergebnis |
| --- | --- | --- |
| PC (x86-64) | `package.py template --arch aarch64 --formats all --update` in denselben Ordner wie die x86-64-Pakete | Setup (Stub und Programm ARM64, Vorschau vom x86-64-Programm), MSIX, `.deb`, AppImage gebaut; `.rpm` nur Spec und Tarball (kein `rpmbuild`), Flatpak nur Manifest (keine aarch64-Runtime, WSLs QEMU ohne Flag F, beides mit Grund gemeldet); der Kanal listet danach `windows-x86_64`, `linux-x86_64`, `windows-aarch64`, `linux-aarch64` |
| PC | `package.py BackupCraft --arch aarch64 --formats setup,deb` (Agent-Ordner) | `BackupCraft_Setup_arm64.exe`: Stub, Programm, `bc-server.exe`, `bc-agent.exe`, `bcctl.exe` ARM64, dazu `agents/linux-x86_64/bc-agent` (x86-64) und `agents/linux-aarch64/bc-agent` (ARM64); `backupcraft_0.1.0_arm64.deb`: Programm und die drei Programme ARM64, `agents/windows-x86_64/` und `agents/windows-aarch64/bc-agent.exe`; gelesen aus Payload und Tarball (`arm9-files/bc_agents.py` der Übergabenotizen), nicht gestartet |
| PC | `pkg_check.py --no-build --arch aarch64` | grün: die Programme in AppImage, RPM-Tarball, Flatpak-Dateien und MSIX sind ARM64, `ExclusiveArch`, `ProcessorArchitecture`, MSIX entpackt (MakeAppx) und mit einem Testzertifikat signiert; Starten SKIP (WSL ist x86-64). Die x86-64-Pakete ebenso grün, ihr `.deb` jetzt auch entpackt mit `smoke.uis` |
| VM, 64-KB-Kernel (`6.8.0-149-generic-64k`) | `pkg_check.py --no-build --arch aarch64 --runtime appimagert`, nichts installiert | grün: `appimagert` für ARM64 gegen Abbilder von mksquashfs (zstd mit 4-KB-Blöcken, lz4, Links, Cache, ein abgeschnittenes Abbild, `--appimage-mount` abgelehnt), die AppImage (`--appimage-extract`, `unsquashfs` am Versatz, `smoke.uis` durch die AppImage), das `.deb` (`Architecture: arm64`, entpackt läuft `smoke.uis`) |
| VM, 64-KB-Kernel | `winarm_check.py --target linux --only update` | `updatetest --test update` 175 PASS, `--test apply` 27 PASS, 0 SKIP, Ziel `linux-aarch64`: Prüfen, Laden mit Abbruch und Range, Signatur, Staging, Einsetzen, Neustart, Rollback, auch als echte AppImage mit `appimagert` |
| `windows-11-arm` (`arm64.yml`, Lauf 44558068236 auf `8dbb4b58`) | `pkg_check.py --no-build --arch aarch64 --install-packages` mit Setup und MSIX vom Job `build` (auf `windows-latest` gebaut, mit einem im Lauf erzeugten Testzertifikat `CN=JFLib` signiert, das nur dieser Runner vertraut) | grün, in Lauf 44564502467 (`873878b3`) mit jeder Zeile im Log: das Setup im Testmodus installiert, Setup und installiertes `template.exe` ARM64, `smoke.uis` mit dem installierten Programm, `uninstall.exe` entfernt es; die MSIX mit `Add-AppxPackage` installiert (`Arm64`, in `WindowsApps\org.jflib.Template_0.1.0.0_arm64__…`), über `shell:AppsFolder` gestartet (`template.exe` läuft aus dem Paket), mit `Remove-AppxPackage` entfernt; dazu die MSIX entpackt und testweise signiert (MakeAppx und signtool des Runners, ein Zertifikat eines anderen Antragstellers abgelehnt) |
| `windows-11-arm`, beide Läufe | `winarm_check.py --only update` | `updatetest --test update` 132 PASS, `--test apply` 18 PASS, 0 SKIP, Ziel `windows-aarch64` |
| `ubuntu-latest` (x86-64), Lauf 44573711000 (`7dde3d5e`, Inhalt `873878b3`) | `package.py template --arch aarch64 --no-win --formats deb,appimage,rpm,flatpak` auf einem Linux-Rechner, dann `pkg_check.py --no-build --arch aarch64` | grün: `.deb`, AppImage, `jfgui-template-0.1.0-1.aarch64.rpm` (`rpmbuild --target aarch64` auf x86-64), Flatpak-Manifest; `build_rs.py` baut dafür auf dem Linux-Rechner selbst nach ARM64 |
| `ubuntu-24.04-arm`, Lauf 44573711000 | `pkg_check.py --no-build --arch aarch64 --install-packages --runtime appimagert` mit den Paketen von `ubuntu-latest` | grün: Runtime wie in der VM, AppImage mit `smoke.uis`, `.deb` entpackt mit `smoke.uis`; das `.deb` mit `apt-get` installiert (`arm64 install ok installed`, `/usr/bin/jfgui-template` → `/usr/lib/jfgui-template/template-winui` über `update-alternatives`), `smoke.uis` mit dem installierten Programm, `apt-get remove --purge` lässt nichts zurück; das `.rpm` mit `dnf` in `fedora:latest` (aarch64) installiert, `/usr/bin/jfgui-template` über `alternatives`, `smoke.uis` im Container, `dnf remove`; Flatpak übersprungen (eine fehlerhafte Abfrage der Runtime, behoben in `98502977`) |
| `ubuntu-24.04-arm`, Läufe 44581549632 und 44584637295 | dasselbe, jetzt mit Flatpak (Runtime und SDK 26.08 für aarch64 von Flathub) | `.deb`, `.rpm`, AppImage und `lib/update` wieder grün. Flatpak: `flatpak-builder --arch=aarch64` baut nativ aus dem Manifest, die Build-Befehle laufen in der aarch64-SDK, dann bricht es beim Strippen ab: `eu-strip` fehlt (`elfutils` ist bei Ubuntu nur eine Empfehlung von `flatpak-builder`, der Workflow installiert ohne Empfehlungen; lokal ist es da). Der Workflow installiert jetzt `elfutils` |
| beide Runner, Lauf 44588727142 (`3091f0fe`, Baum des Endstands `837f1981`, nur Paketteil) | alles oben noch einmal | alles grün: Windows Setup und MSIX installiert, gestartet, entfernt, `updatetest` 132/18; Linux `.deb`, `.rpm`, AppImage wie oben, dazu das Flatpak: Bundle für aarch64 nativ aus dem Manifest gebaut, `flatpak install --user --bundle`, installiert für `aarch64`, `flatpak run org.jflib.Template` mit `smoke.uis`, `flatpak uninstall`; `updatetest` 175/27 |
| `ubuntu-24.04-arm`, Läufe 44558068236 und 44573711000 | `winarm_check.py --target linux --only update` | `updatetest --test update` 175 PASS, `--test apply` 27 PASS, 0 SKIP, Ziel `linux-aarch64`, auf echter Hardware (Neoverse N2, 4-KB-Seiten) |
| beide Runner, derselbe Lauf | die Prüfungen von ARM5 und ARM8 im zusammengeführten Workflow | wie bei ARM8: Windows Runde A 208 von 209 (`screen.uis`), B 55 von 55, C 52 von 55 und 33 von 34 (lavapipe ohne Bildtakt, `viewsize`); Linux 199 von 201 (`textures`, `validate` mit lavapipe 25.2) und 80 von 81 (`screen.uis` unter Xvfb) |

## Reihenfolge

```text
ARM0 -> ARM1 -> ARM2 -> ARM3 -> ARM4 -> ARM5 -> ARM7 -> ARM8 -> ARM9
ARM6 (NEON): erledigt
```

ARM1 lässt sich sofort und ohne ARM-Hardware erledigen. ARM2 und ARM3 sind der Kern. ARM5 kann nach ARM2
parallel zu ARM3 laufen, wenn ARM4 vorher festlegt, wie das Makro aussieht.

## Fallen, die der Compiler nicht findet

- **Falsche Syscall-Nummern kompilieren:** `SYS_FORK = 57` ist auf ARM64 `close`, die x86-Nummer 80
  (`chdir`) ist dort `fstat`. Deshalb die Lint-Regel in ARM1.
- **`O_NOFOLLOW` verschwindet still:** Die x86-Werte `O_DIRECTORY = 0x10000` und `O_NOFOLLOW = 0x20000`
  bedeuten auf ARM64 `O_DIRECT` und `O_LARGEFILE`. Auf ARM64 sind es `0x4000` und `0x8000`. Das wäre
  eine Sicherheitslücke ohne jede Fehlermeldung.
- **`struct stat`:** 144 Bytes auf x86-64, 128 auf ARM64, `st_mode` liegt bei 24 und 16. `st_size` und
  `st_mtim` bleiben gleich, `android_files.rs` beschreibt das schon. `linux_sys.rs` und
  `linux_sandbox.rs` rechnen mit festen Stellen.
- **`clone`:** x86-64 hat `child_tid, tls`, ARM64 `tls, child_tid`.
- **`dup3`:** Anders als `dup2` lehnt es `old == new` mit `EINVAL` ab. `process::launch` kann dorthin kommen,
  wenn Standardeingabe geschlossen war. `rt::os::dup2` fängt das ab.
- **Sandbox offen statt zu:** Eine falsche Nummer in der Sperrliste sperrt still den falschen Aufruf.
- **Befehlscache:** ARM hält ihn nicht von selbst aktuell. Der ELF-Loader leert ihn seit ARM3 (`sync_icache`); unter Windows
  schreibt nur Windows' eigener Lader den Code, `plat` braucht dort kein `FlushInstructionCache` (ARM5). Geladene Plugins können
  sonst zufällig abstürzen; QEMU zeigt das nicht.
- **Speichermodell:** x86 verzeiht falsche `Relaxed`-Zugriffe. QEMU auf einem x86-Rechner verzeiht sie
  meist genauso, solche Fehler zeigen sich erst auf echter Hardware.
- **QEMU und SeqCst:** `qemu-aarch64` (TCG auf x86-64) setzt zwischen `stlr` und ein folgendes `ldar` keine
  Store→Load-Barriere: Store Buffering mit SeqCst-Stores und -Loads, auf ARMv8 verboten, kommt dort vor (ARM7).
  Ein roter Litmus-Test unter QEMU heißt also nicht, dass der Code falsch ist; grün auf QEMU heißt nicht, dass er stimmt.
- **Funktionszeiger aus `GetProcAddress` oder `dlsym`:** in einem Atomic mit Release speichern und mit Acquire lesen
  (ARM7). Relaxed reicht auf x86-64 und fällt dort nie auf.
- **Stack:** Auf ARM64 muss `sp` bei Speicherzugriffen 16-Byte-ausgerichtet sein, das betrifft jeden
  handgeschriebenen Einstieg.
- **Seitengröße:** `4096` stand an 20 Stellen in 11 Linux-Dateien von `plat`, nicht alles davon meint Seiten. Seiten
  meinten nur die Guards der Threads, der ELF-Loader und der Heap in `rt` (ARM3). Asahi Linux läuft mit 16 KB.
- **glibc auf ARM64:** `pthread_attr_t` hat 64 Bytes, `PTHREAD_STACK_MIN` ist 128 KB, die TLS ist Variante I
  (`TPIDR_EL0` zeigt auf den TCB über `struct pthread`, nicht auf `pthread_self()`). Ein zu kleines `pthread_attr_t`
  überschreibt still den Stack.
- **Relocations:** `R_AARCH64_GLOB_DAT` und `JUMP_SLOT` addieren den Addend, `R_X86_64_GLOB_DAT` nicht.
- **QEMU im User-Mode:** kein ESR-Eintrag im Signal-Frame, `CLONE_PARENT_SETTID` nur beim Kind, seccomp und Landlock
  gar nicht. Ein grüner Lauf dort sagt über Signale und Sandbox wenig.
- **`c_char`:** auf Linux ARM64 `u8`, auf Windows ARM64 `i8`, das meldet der Compiler aber. Beim Stand von ARM0
  meldet er dazu nichts.
- **Outline-Atomics in Bibliotheken ohne libc:** Der erste Atomic-Helfer von `compiler_builtins` (`__aarch64_cas4_acq` usw.)
  zieht `getauxval` und einen Konstruktor in `.init_array` herein. Programme erledigen das seit ARM2 selbst, ein Plugin oder
  Modul darf aber nichts importieren und keinen Code beim Laden haben: `getauxval` fehlt beim Linken, sonst lehnt der Loader
  `DT_INIT_ARRAY` ab. Sie bauen mit `-C target-feature=-outline-atomics` (LL/SC inline, läuft auf jedem ARMv8.0).
- **Tests in der VM:** Unter TCG ist alles vielfach langsamer, ohne Bildtakt (Xvfb) erst recht: Zeitgrenzen von Tests reißen dort
  (`audio.uis`, der erste Lauf von lavapipe mit leerem Shader-Cache), und ein Test, der „zwei Durchläufe“ als „gezeichnet“ nimmt, sieht das
  Bild noch nicht (`canvasoff`, ARM8). Vor einer Suche nach dem Fehler auf echter Hardware gegenprüfen (`ubuntu-24.04-arm`).
- **lavapipe ist nicht überall gleich:** llvmpipe 25.2 (LLVM 20) filtert Texturen auf ARM64 ungenauer als auf x86-64 (bis 4,66e-3 statt
  3,19e-3), Mesa 26.3 nicht mehr (ARM8). Ein CPU-Adapter zeigt nie Fenster (`adapters_low_power`), nur mit `jfgui_GPU_ADAPTER`.
- **Division durch null:** Die ganzzahlige Division von ARM64 hat keinen Trap. Tests, die `GK_ARITH` erwarten, schicken sich
  unter Linux `SIGFPE` mit `tgkill`; unter Windows erzeugt `brk #0xF004` `STATUS_INTEGER_DIVIDE_BY_ZERO` (so macht es MSVC).
  `brk #0xF003` ist dort `__fastfail`: `STATUS_STACK_BUFFER_OVERRUN`, der Prozess endet sofort, kein VEH sieht es (ARM5).

## Testen

| Was | Wo | Grenze |
|---|---|---|
| `coretest`, `portabletest`, Logik | `qemu-aarch64` in WSL: `build_rs.py test NAME --target linux --arch aarch64` | kein echtes Speichermodell, nur statische Programme; `-cpu cortex-a53` prüft ARMv8.0 ohne LSE |
| Signale, Sandbox, Crash, glibc, Fenster, Plugins | `qemu-system-aarch64` in WSL: Ubuntu 24.04 arm64, Kernel mit 4- und 64-KB-Seiten (ARM3; Skripte in den Übergabenotizen von ARM3, ARM4 und ARM8), lavapipe installiert (ARM8) | TCG, etwa so schnell wie `qemu-aarch64`, Start 5 Minuten; kein echtes Speichermodell, kein Befehlscache; Weston und Xvfb ohne volles RandR und ohne dma-bufs (die UI-Ausgabe bleibt auf dem CPU-Weg); Zeitgrenzen unter Last |
| Echte ARM-CPU unter Linux | `ubuntu-24.04-arm` (seit ARM8 auch mit Weston, Xvfb und lavapipe: `arm64.yml`, Job `linux`, `tools/winarm_check.py --target linux`), statische Programme per `adb` auf dem A56 | keine dma-bufs im Display; das Telefon steckt nur auf Zuruf |
| Speichermodell (ARM7) | `plattest --test atomics --secs N` auf A56, Mac mini (M2) und den Runnern: `.github/workflows/arm64-atomics.yml` (beide Wege: `jfgui_ARM_LLSC=1`, `JFLIB_EXTRA_RUSTFLAGS`) | nicht unter QEMU (siehe Fallen); ein Lauf beweist keine Freiheit von Fehlern |
| Plugins | JFPainters Test-Plugins (`plugins/` in dessen Repository) für jede Architektur gebaut, `plattest --test lib --dir DIR`; für ARM64 bis zum Patch in JFPainter eine portierte Kopie (Notizen von ARM4) | JFLib lässt `--test lib` in keinem Skript laufen |
| Windows ARM64 | `windows-11-arm`: `.github/workflows/arm64.yml` (bis ARM9 `arm64-windows.yml`) mit `tools/winarm_check.py` (ARM5; seit ARM8 alle Skripte von `gallery`, `jfWord`, `gputest`, `uigputest`, dazu Loader und lavapipe für ARM64; seit ARM9 Pakete und Updates); lokal nur bauen und `tools/winarm_imports.py --libs` | Fenster-Skripte laufen, die Windows-Einrichtung verdeckt aber den Bildschirm (ARM0), 1024 × 768; eine `vulkan-1.dll` ohne Treiber; lokal kein Start möglich |
| Android und NEON | A56, Emulator | Emulator ist x86-64 |
| Echte GPU auf ARM | noch kein Gerät (Paket für das Surface bereit, ARM8) | Vulkan sonst nur mit lavapipe (VM, beide Runner); lavapipe 25.2 rechnet den Texturfilter auf ARM64 ungenauer (ARM8) |
| Pakete und Updates (ARM9) | lokal `tools/package.py APP --arch aarch64` und `tools/pkg_check.py --no-build --arch aarch64` (Namen, Felder, Prozessor der Programme; `--quick` prüft die Namen und den gemeinsamen Kanal in jeder Suite); VM: `arm9-files/vm/vm9.sh` der Übergabenotizen (AppImage, entpacktes `.deb`, Runtime, `winarm_check.py --target linux --only update`); Runner: `arm64.yml` mit `pkg_check.py --install-packages` und `winarm_check.py --only update` | installiert wird nur auf den Runnern (in der VM wäre es eine Installation); Flatpak und `.rpm` für aarch64 lokal nur als Manifest und Spec (Runtime, QEMU mit Flag F und `rpmbuild` fehlen) |

Die Regel gegen Fenster-Fluten gilt auch hier: dieselben Fenster-Tests nicht wiederholt laufen lassen,
höchstens drei Runden pro Variante. Die Runner von GitHub sind für öffentliche Repositories kostenlos.

## Offene Fragen

1. **Surface:** Welches Modell ist es? Ein Snapdragon-Gerät wäre ein echtes Testgerät für ARM5 und ARM8. Für ARM8 liegt ein Paket bereit
   (ARM8 „Umgesetzt“, „Echtes Gerät“).
2. **Echtes ARM-Gerät für Linux:** Ein Raspberry Pi 5 oder Ähnliches wird spätestens für ARM8 nötig. Das
   kann bis dahin warten.
3. **CI:** Sollen die ARM-Läufe später auch automatisch bei jedem Push laufen? Vorschlag: nur bei Releases
   und per Hand. Bis zur Entscheidung startet `arm64.yml` (ARM9) nur per Hand (`workflow_dispatch`, mit `parts`: alles, nur
   ARM5/ARM8 oder nur die Pakete) oder durch einen Push auf einen Testzweig `arm64-test/…`; ein Lauf bei Releases ist nicht
   eingerichtet.
4. **64-KB-Seiten:** Nur für manche Server-Kernel relevant, nach Entscheidung 7 zunächst nicht unterstützt. Seit ARM3
   laufen `rt` und `plat` dort (VM mit Ubuntus Kernel `generic-64k`), seit ARM4 auch Module und Plugins (gelinkt mit
   `-z max-page-size=65536`), seit ARM9 die ARM64-Pakete von `template` (AppImage samt Runtime, entpacktes `.deb`) und
   `lib/update` in derselben VM; offen ist, ob die Pakete das zusagen sollen. Bis dahin sagen PACKAGING.md und README nichts
   dazu.
