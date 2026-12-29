# 9. Threads

The interface of your app is drawn on one thread, the UI thread. Work that takes long must not block it, or the
window freezes. This chapter shows how to move such work away and how to get its result back.

| You want to | Read |
|---|---|
| wait for files, the network or a timer | [Wait without blocking the window](#wait-without-blocking-the-window) |
| compute something on all cores | [Compute on all cores](#compute-on-all-cores) |
| run a computation in the background | [Run a job in the background](#run-a-job-in-the-background) |
| know what a worker thread may not do | [What belongs to the UI thread](#what-belongs-to-the-ui-thread) |
| test all this | [Threads in test scripts](#threads-in-test-scripts) |

## Wait without blocking the window

Hand an `async` block to `ui.spawn`. It runs on the UI thread between two passes. While it waits at an `.await`, the
window goes on. In `App::frame` you look whether it is done. You need no `UIC_WAKE` handler and no
shared place for the result.

> **Warning:** A blocking call inside the block blocks the window. Use the functions of `plat::aio`, or hand the call to
> `spawn_blocking` and `.await` it. Both work in a pool of threads of their own.
> Only in the browser without shared memory there are no threads, so a long call blocks the window there as well.

### Example: copy a file with progress

The app keeps the task and a `Ctl`. The `Ctl` reports the progress and carries the cancel token:

```rust
use plat::aio::{self, Ctl, IoError};
use plat::task::Task;

struct Copier {
    task: Option<Task<Result<u64, IoError>>>,
    ctl: Ctl, // progress (bytes) and cancel token, shared with the copy
    status: String,
}
```

Each frame first fetches the result, then shows the progress and the buttons:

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
            self.ctl.cancel.cancel(); // stops between two chunks; b.bin stays as it was
        }
    }
}
```

[`apps/asynctest`](../../apps/asynctest/main.rs) is a complete app of this kind, with the scripts that step through
it.

### The handle of a task

`ui.spawn(fut)` returns a `Task<T>`:

| Function | What it does |
|---|---|
| `is_done()`, `is_cancelled()` | tell the state |
| `take()` | gives the result, once |
| `cancel()` | drops the future at the next run, with everything it holds |
| `detach()` | lets the task run on without the handle |

> **Note:** Dropping the handle cancels the task. Keep it in your app, or call `detach()`.

The future need not be `Send`, so an `Rc<Cell<_>>` shared with the app works. Inside a task you can await another
`Task`, which gives `Result<T, Cancelled>`. `ui.spawner()` starts tasks from inside tasks.

After a task ran, the app gets another pass, so the frame sees what it changed. A `plat::task::Progress` report
wakes the event loop at most every 30 ms, and always at the end. That is why a progress bar moves while a job runs
on another thread.

### Building blocks in `plat::task`

| Function | What it does |
|---|---|
| `spawn_blocking(f)` | runs any blocking call: files, sockets, `parallel_for`. The pool has up to 8 threads, apart from the compute workers. |
| `spawn_cancellable(\|token\| ..)` | the same. The token says when nobody waits any more. A job not started yet is skipped. |
| `sleep(ms)` | waits |
| `join`, `join3`, `join_all` | wait for several futures |
| `select` | waits for the first of two |
| `yield_now` | lets the others run |
| `block_on(fut)` | runs the same code in console programs and tests |

A `CancelToken` stops work from outside. It has `cancel`, `is_cancelled`, `check()?`, `cancelled().await` and
`run(fut)`.

### Files with `plat::aio`

| Function | What it does |
|---|---|
| `read_file`, `write_file`, `copy_file` | work on a whole file. The `Ctl` holds the progress in bytes, the cancel token and the chunk size. |
| `Reader::open`, `read(max)` | read chunk by chunk |
| `Writer::create`, `write`, `commit` | write chunk by chunk |

Names, mounts and permissions are those of the blocking calls. Writes are atomic like `plat::write_file`, see
`plat::AtomicFile` in [VFS.md](../VFS.md). If a write is cancelled, fails or is dropped, the temporary file is removed
and the old file stays. An Android document (`content://`) is written in place at `commit`: until then it stays as it was,
but a `commit` that fails can leave a part. JFLib tries to complete it when the app uses
`content://` after its next start.

> **Warning:** Do not drop the future of a `Writer::write` before it ends. Its job may still be writing, so all
> later writes and the commit fail.

For HTTP, `netio::Client::request_async` and `download(url, headers, name, &ctl)` do the same, see
[chapter 17](17-network.md).

## Compute on all cores

`plat` has a pool of worker threads. `plat::parallel_for(count, &f)` calls `f(index, job)` for every item, on the
workers and on the calling thread. It returns when all items are done.

```rust
/// brighten every pixel of a straight-ARGB surface on all cores
fn brighten(sf: &mut gfx::Surface, add: u8) {
    let stride = sf.stride as usize;
    let w = sf.w as usize;
    // one item per band of 64 rows; each item locks only its own band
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
    let _ = plat::parallel_for(bands.len(), &item); // returns when every item is done
}
```

`SpinLock` is `rt::sync::SpinLock`. Loops inside loops are fine. `job.cancel()` skips the remaining items, and
`parallel_for` then returns `Err(Cancelled)`.

> **Note:** The result must not depend on the number of threads. Give every item a fixed piece of work, such as 64
> rows.

| To control the pool | Meaning |
|---|---|
| `thr_count()` | the number of workers |
| `thr_self()` | a slot index of the current thread |
| `--threads N` | the size of the pool, on the command line |

## Run a job in the background

`plat::Job` runs a computation while the window stays usable. Its closure must be `'static + Send + Sync`, so share
data through `alloc::sync::Arc`. When the job is done, the pool calls `plat::wake()`. It arrives as
`App::command(UIC_WAKE, 0)`.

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
        self.job.start(); // UIC_WAKE when it is done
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

| Function | What it does |
|---|---|
| `set(count, f)` | sets the number of items and the closure |
| `start()` | starts and returns at once |
| `done()`, `items_done()` | tell how far it is |
| `wait()` | waits for the end |
| `cancel()` | skips the remaining items |

## What belongs to the UI thread

The windows, the clipboard, the dialogs and the portals of `plat` belong to the UI thread. That is the first thread
that uses them, the one `ui::launch` runs on.

> **Warning:** On any other thread such a call panics before it touches anything. This holds on Windows, on Linux
> with X11 and the portals, on macOS and iOS.

Hand the work to the UI thread instead: put a message into a channel and call `plat::wake()`.

## Threads in test scripts

Scripts stay deterministic, also with threads. These commands matter, see
[chapter 12](12-testing.md):

| Command | Effect on background work |
|---|---|
| `sync` | waits until no task work is in flight: pool jobs and the wake-ups they send |
| `wait MS` | moves the task clock. `sleep` follows this virtual clock in runs without a window. |
| `wait real MS` | real time passes, for an app's own threads |

Wake-ups from other threads reach the tasks of such a run only at `sync` and in `wait real MS`.

For a `plat::Job`, tell `sync` what to wait for. Install `ui.sync_hook_set(Some(f))`. Your function returns `true`
while work is pending.

## Details

### Panics and the browser

A panic in a task or a blocking job ends the process like any panic, with exit code 3.

In the browser without shared memory there are no threads. Blocking jobs then run between frames on the UI thread,
one per run. Android has real threads, see docs/ANDROID.md.

### How the renderer uses the pool

Large redraws are cut into bands of rows that the workers draw into buffers of their own. The bytes are the same as
those one thread draws. The code is in `ui/render_par.rs`.

| Framebuffer | Parallel from this size of the redraw |
|---|---|
| up to 16 MB | about 3 million pixels, 1.5 times 1920 x 1080 |
| more than 16 MB (4K, 8K) | 750 000 pixels |

The UI thread and the workers share the work like this:

1. The UI thread places texts and font icons first (`Text::record_n`). The glyph masks go into the cache.
2. The workers draw their bands. They blend the glyphs read-only (`text::GlyphView`).
3. Some things only the UI thread draws: canvases (`Draw`), icons an icon hook or the style paints, and glyphs too
   large for the cache. A worker stops at the first of them, and the UI thread draws the rest.

Without workers everything stays on one thread, for example in the browser without shared memory.
`jfgui_RENDER_PAR=0` turns the bands off, see [chapter 12](12-testing.md).

The design of the pool is described in `legacy/ASMLIB/docs/modules/THREADS.md`. The Rust pool is the same.
