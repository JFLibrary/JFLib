// kerne -- work spread over every core of the processor (a module of its own: a script and a texture use it without what a cell's levels need,
// build.rs "a stage's mark")

use alloc::boxed::Box;
use alloc::sync::Arc;
use alloc::vec::Vec;
use core::sync::atomic::{AtomicUsize, Ordering};

use rt::sync::SpinLock;

/// f(0) .. f(n - 1) on every core, the results in their order: the same whatever the threads do
pub fn auf_allen_kernen<T: Send + 'static>(n: usize, f: impl Fn(usize) -> T + Send + Sync + 'static) -> Vec<T> {
    struct Arbeit<T, F> {
        f: F,
        next: AtomicUsize,
        out: SpinLock<Vec<Option<T>>>,
    }
    impl<T, F: Fn(usize) -> T> Arbeit<T, F> {
        fn run(&self, n: usize) {
            loop {
                let k = self.next.fetch_add(1, Ordering::Relaxed);
                if k >= n {
                    return;
                }
                let r = (self.f)(k);
                self.out.lock()[k] = Some(r);
            }
        }
    }
    let a = Arc::new(Arbeit { f, next: AtomicUsize::new(0), out: SpinLock::new((0..n).map(|_| None).collect()) });
    let threads: Vec<plat::Thread> = (1..(plat::cpu_count() as usize).min(n)).filter_map(|_| {
        let a = a.clone();
        plat::thread_spawn(8 << 20, Box::new(move || a.run(n)))
    }).collect();
    a.run(n);
    for t in threads {
        t.join();
    }
    let out = core::mem::take(&mut *a.out.lock());
    out.into_iter().flatten().collect()
}
