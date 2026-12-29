# 9. Threads

Die Oberfläche deiner App wird in einem einzigen Thread gezeichnet, dem UI-Thread. Arbeit, die lange dauert, darf ihn
nicht blockieren, sonst friert das Fenster ein. Dieses Kapitel zeigt, wie du solche Arbeit auslagerst und wie du an
ihr Ergebnis kommst.

| Du möchtest | Lies |
|---|---|
| auf Dateien, das Netzwerk oder einen Timer warten | [Warten, ohne das Fenster zu blockieren](#warten-ohne-das-fenster-zu-blockieren) |
| etwas auf allen Kernen berechnen | [Auf allen Kernen rechnen](#auf-allen-kernen-rechnen) |
| eine Berechnung im Hintergrund laufen lassen | [Einen Job im Hintergrund ausführen](#einen-job-im-hintergrund-ausführen) |
| wissen, was ein Worker-Thread nicht darf | [Was dem UI-Thread gehört](#was-dem-ui-thread-gehört) |
| all das testen | [Threads in Testskripten](#threads-in-testskripten) |

## Warten, ohne das Fenster zu blockieren

Gib `ui.spawn` einen `async`-Block. Er läuft im UI-Thread zwischen zwei Durchläufen. Während er an einem
`.await` wartet, läuft das Fenster weiter. In `App::frame` schaust du nach, ob er fertig ist. Du brauchst weder einen
Handler für `UIC_WAKE` noch einen gemeinsamen Platz für das Ergebnis.

> **Achtung:** Ein blockierender Aufruf im Block blockiert das Fenster. Nimm die Funktionen von `plat::aio`, oder gib den
> Aufruf an `spawn_blocking` und warte mit `.await` darauf. Beide arbeiten in einem eigenen Thread-Pool.
> Nur im Browser ohne Shared Memory gibt es keine Threads, dort blockiert ein langer Aufruf das Fenster trotzdem.

### Beispiel: eine Datei mit Fortschritt kopieren

Die App merkt sich den Task und ein `Ctl`. Das `Ctl` meldet den Fortschritt und trägt das Abbruch-Token:

```rust
use plat::aio::{self, Ctl, IoError};
use plat::task::Task;

struct Copier {
    task: Option<Task<Result<u64, IoError>>>,
    ctl: Ctl, // Fortschritt (Bytes) und Abbruch-Token, gemeinsam mit dem Kopieren
    status: String,
}
```

Jeder Frame holt zuerst das Ergebnis ab und zeigt dann den Fortschritt und die Schaltflächen:

```rust
impl App for Copier {
    fn frame(&mut self, ui: &mut Ui) {
        if let Some(t) = self.task.as_ref().filter(|t| t.is_done()) {
            self.status = match t.take() {
                Some(Ok(n)) => format!("{n} Bytes kopiert"),
                Some(Err(IoError::Cancelled)) | None => String::from("abgebrochen"),
                Some(Err(e)) => format!("Fehler: {e}"),
            };
            self.task = None;
        }
        ui.progress(1, self.ctl.progress.permille() as i32, 1000);
        ui.text(TS_BODY, &self.status);
        if ui.button(2, "Kopieren") & EV_ACT != 0 && self.task.is_none() {
            self.ctl = Ctl::new();
            self.task = Some(ui.spawn(aio::copy_file("documents://a.bin", "documents://b.bin", &self.ctl)));
        }
        if ui.button(3, "Abbrechen") & EV_ACT != 0 {
            self.ctl.cancel.cancel(); // hält zwischen zwei Blöcken an; b.bin bleibt, wie sie war
        }
    }
}
```

[`apps/asynctest`](../../../apps/asynctest/main.rs) ist eine vollständige App dieser Art, samt den Skripten, die sie
Schritt für Schritt durchgehen.

### Das Handle eines Tasks

`ui.spawn(fut)` liefert einen `Task<T>`:

| Funktion | Was sie tut |
|---|---|
| `is_done()`, `is_cancelled()` | nennen den Zustand |
| `take()` | gibt das Ergebnis heraus, einmal |
| `cancel()` | verwirft das Future beim nächsten Lauf, mit allem, was es hält |
| `detach()` | lässt den Task ohne das Handle weiterlaufen |

> **Hinweis:** Wird das Handle verworfen, ist der Task abgebrochen. Behalte es in deiner App oder rufe `detach()` auf.

Das Future muss nicht `Send` sein. Ein `Rc<Cell<_>>`, das es sich mit der App teilt, funktioniert also. In einem Task
kannst du auf einen anderen `Task` warten, das ergibt `Result<T, Cancelled>`. `ui.spawner()` startet Tasks aus
Tasks heraus.

Ist ein Task gelaufen, bekommt die App einen weiteren Durchlauf. So sieht der Frame, was sich geändert hat. Eine
Meldung an `plat::task::Progress` weckt die Ereignisschleife höchstens alle 30 ms und immer am Ende. Deshalb bewegt
sich ein Fortschrittsbalken, während ein Job in einem anderen Thread läuft.

### Bausteine in `plat::task`

| Funktion | Was sie tut |
|---|---|
| `spawn_blocking(f)` | führt einen beliebigen blockierenden Aufruf aus: Dateien, Sockets, `parallel_for`. Der Pool hat bis zu 8 Threads, getrennt von den Rechen-Workern. |
| `spawn_cancellable(\|token\| ..)` | dasselbe. Das Token sagt, wenn niemand mehr wartet. Ein noch nicht gestarteter Job wird übersprungen. |
| `sleep(ms)` | wartet |
| `join`, `join3`, `join_all` | warten auf mehrere Futures |
| `select` | wartet auf das erste von zweien |
| `yield_now` | lässt die anderen laufen |
| `block_on(fut)` | führt denselben Code in Konsolenprogrammen und Tests aus |

Ein `CancelToken` hält Arbeit von außen an. Es hat `cancel`, `is_cancelled`, `check()?`, `cancelled().await` und
`run(fut)`.

### Dateien mit `plat::aio`

| Funktion | Was sie tut |
|---|---|
| `read_file`, `write_file`, `copy_file` | arbeiten mit einer ganzen Datei. Das `Ctl` enthält den Fortschritt in Bytes, das Abbruch-Token und die Blockgröße. |
| `Reader::open`, `read(max)` | lesen Block für Block |
| `Writer::create`, `write`, `commit` | schreiben Block für Block |

Namen, Mounts und Berechtigungen sind die der blockierenden Aufrufe. Geschrieben wird atomar wie mit
`plat::write_file`, siehe `plat::AtomicFile` in [VFS.md](../../VFS.md). Wird das Schreiben abgebrochen, scheitert es oder
wird es verworfen, verschwindet die temporäre Datei, und die alte Datei bleibt. Ein Android-Dokument (`content://`) wird beim
`commit` direkt beschrieben: Bis dahin bleibt es, wie es war. Ein `commit`, der scheitert, kann aber einen Teil hinterlassen. JFLib
versucht ihn zu vervollständigen, sobald die App nach dem nächsten Start `content://` benutzt.

> **Achtung:** Verwirf das Future eines `Writer::write` nicht, bevor es fertig ist. Sein Job schreibt vielleicht noch,
> deshalb scheitern alle weiteren Schreibvorgänge und das Commit.

Für HTTP tun `netio::Client::request_async` und `download(url, headers, name, &ctl)` dasselbe, siehe
[Kapitel 17](17-network.md).

## Auf allen Kernen rechnen

`plat` hat einen Pool aus Worker-Threads. `plat::parallel_for(count, &f)` ruft `f(index, job)` für jedes Element auf,
in den Workern und im aufrufenden Thread. Es kehrt zurück, wenn alle Elemente fertig sind.

```rust
/// hellt jedes Pixel eines Surface mit geradem ARGB auf, auf allen Kernen
fn brighten(sf: &mut gfx::Surface, add: u8) {
    let stride = sf.stride as usize;
    let w = sf.w as usize;
    // ein Element pro Band aus 64 Zeilen; jedes Element sperrt nur sein eigenes Band
    let bands: Vec<SpinLock<&mut [u8]>> = sf.px.chunks_mut(stride * 64).map(SpinLock::new).collect();
    let item = |i: usize, job: &plat::JobCtl| {
        let mut band = bands[i].lock();
        for row in band.chunks_mut(stride) {
            if job.cancelled() {
                return;
            }
            for px in row[..w * 4].chunks_exact_mut(4) {
                for c in &mut px[..3] {
                    *c = c.saturating_add(add);
                }
            }
        }
    };
    let _ = plat::parallel_for(bands.len(), &item); // kehrt zurück, wenn jedes Element fertig ist
}
```

`SpinLock` ist `rt::sync::SpinLock`. Schleifen in Schleifen sind erlaubt. `job.cancel()` überspringt die restlichen
Elemente, und `parallel_for` liefert dann `Err(Cancelled)`.

> **Hinweis:** Das Ergebnis darf nicht von der Zahl der Threads abhängen. Gib jedem Element ein festes Stück Arbeit,
> zum Beispiel 64 Zeilen.

| Um den Pool zu steuern | Bedeutung |
|---|---|
| `thr_count()` | die Zahl der Worker |
| `thr_self()` | ein Platzindex des aktuellen Threads |
| `--threads N` | die Größe des Pools, auf der Kommandozeile |

## Einen Job im Hintergrund ausführen

`plat::Job` rechnet, während das Fenster bedienbar bleibt. Seine Closure muss `'static + Send + Sync` sein, teile
Daten also über `alloc::sync::Arc`. Ist der Job fertig, ruft der Pool `plat::wake()` auf. Das kommt als
`App::command(UIC_WAKE, 0)` an.

```rust
struct Loader {
    job: plat::Job,
    result: Arc<SpinLock<Option<Result<gfx::Surface, i32>>>>,
}

impl Loader {
    fn start(&mut self, path: String) {
        let slot = self.result.clone();
        self.job.set(1, move |_, _| {
            let r = img_core::io::load_ex(&path, None, None);
            *slot.lock() = Some(r);
        });
        self.job.start(); // UIC_WAKE, wenn er fertig ist
    }
    // in App::command(UIC_WAKE)
    fn poll(&mut self) -> Option<Result<gfx::Surface, i32>> {
        if !self.job.done() {
            return None;
        }
        self.result.lock().take()
    }
}
```

| Funktion | Was sie tut |
|---|---|
| `set(count, f)` | setzt die Zahl der Elemente und die Closure |
| `start()` | startet und kehrt sofort zurück |
| `done()`, `items_done()` | sagen, wie weit er ist |
| `wait()` | wartet auf das Ende |
| `cancel()` | überspringt die restlichen Elemente |

## Was dem UI-Thread gehört

Die Fenster, die Zwischenablage, die Dialoge und die Portale von `plat` gehören dem UI-Thread. Das ist der erste
Thread, der sie benutzt, also der, in dem `ui::launch` läuft.

> **Achtung:** In jedem anderen Thread endet ein solcher Aufruf mit einem Panic, bevor er etwas anrührt. Das gilt
> unter Windows, unter Linux mit X11 und den Portalen, unter macOS und iOS.

Gib die Arbeit stattdessen an den UI-Thread ab: Schick eine Nachricht durch einen Channel und rufe `plat::wake()` auf.

## Threads in Testskripten

Skripte bleiben auch mit Threads deterministisch. Diese Befehle sind wichtig, siehe
[Kapitel 12](12-testing.md):

| Befehl | Wirkung auf Arbeit im Hintergrund |
|---|---|
| `sync` | wartet, bis keine Arbeit von Tasks mehr unterwegs ist: Jobs des Pools und das Aufwecken danach |
| `wait MS` | stellt die Uhr der Tasks weiter. `sleep` folgt in Läufen ohne Fenster dieser virtuellen Uhr. |
| `wait real MS` | echte Zeit vergeht, für eigene Threads einer App |

Das Aufwecken aus anderen Threads erreicht die Tasks eines solchen Laufs nur bei `sync` und in `wait real MS`.

Bei einem `plat::Job` musst du `sync` sagen, worauf es warten soll. Setz dafür `ui.sync_hook_set(Some(f))`. Deine
Funktion liefert `true`, solange Arbeit aussteht.

## Einzelheiten

### Panics und der Browser

Ein Panic in einem Task oder in einem blockierenden Job beendet den Prozess wie jeder Panic, mit dem Exit-Code 3.

Im Browser ohne Shared Memory gibt es keine Threads. Blockierende Jobs laufen dort zwischen den Frames im UI-Thread,
einer pro Lauf. Android hat echte Threads, siehe docs/ANDROID.md.

### Wie der Renderer den Pool nutzt

Großes Neuzeichnen wird in Bänder aus Zeilen geteilt, die die Worker in eigene Puffer zeichnen. Heraus kommen
dieselben Bytes wie bei einem einzigen Thread. Der Code steht in `ui/render_par.rs`.

| Framebuffer | Parallel ab dieser Größe des Neuzeichnens |
|---|---|
| bis 16 MB | etwa 3 Millionen Pixel, das 1,5-Fache von 1920 x 1080 |
| mehr als 16 MB (4K, 8K) | 750 000 Pixel |

UI-Thread und Worker teilen sich die Arbeit so:

1. Der UI-Thread platziert zuerst Texte und Font-Icons (`Text::record_n`). Die Glyphenmasken kommen in den Cache.
2. Die Worker zeichnen ihre Bänder. Die Glyphen lesen sie nur (`text::GlyphView`).
3. Manches zeichnet nur der UI-Thread: Canvas-Flächen (`Draw`), Icons, die ein Icon-Hook oder der Style zeichnet, und
   Glyphen, die zu groß für den Cache sind. Ein Worker hält beim ersten davon an, den Rest zeichnet der UI-Thread.

Ohne Worker bleibt alles in einem Thread, zum Beispiel im Browser ohne Shared Memory. `jfgui_RENDER_PAR=0` schaltet
die Bänder ab, siehe [Kapitel 12](12-testing.md).

Den Entwurf des Pools beschreibt `legacy/ASMLIB/docs/modules/THREADS.md`. Der Pool in Rust ist derselbe.
