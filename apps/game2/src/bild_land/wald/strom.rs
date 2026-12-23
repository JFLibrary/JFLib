// bild_land/wald/strom -- squares that are worked out on the pool's threads, some at a time, and wait until the picture takes them

use alloc::sync::Arc;
use alloc::vec::Vec;

use rt::sync::SpinLock;

pub type Nr = (i32, i32);

pub struct Strom<T: Send + 'static> {
    arbeit: plat::Job,
    im_bau: Vec<Nr>,
    fertig: Arc<SpinLock<Vec<(Nr, T)>>>,
    pub warten: Vec<(Nr, T)>,
}

impl<T: Send + 'static> Default for Strom<T> {
    fn default() -> Strom<T> {
        Strom { arbeit: plat::Job::new(), im_bau: Vec::new(), fertig: Arc::new(SpinLock::new(Vec::new())), warten: Vec::new() }
    }
}

impl<T: Send + 'static> Strom<T> {
    /// it is on its way
    pub fn hat(&self, n: Nr) -> bool {
        self.im_bau.contains(&n) || self.warten.iter().any(|w| w.0 == n)
    }

    pub fn wartet(&self) -> usize {
        self.im_bau.len() + self.warten.len()
    }

    /// when the last ones are done, the next: the first `je` of `soll`; `sofort`: all of them, now
    pub fn weiter(&mut self, soll: &[Nr], je: usize, sofort: bool, f: impl Fn(Nr) -> T + Send + Sync + 'static) {
        if sofort {
            if !self.im_bau.is_empty() {
                while !self.arbeit.done() {
                    plat::sleep_ms(1);
                }
                self.im_bau.clear();
                self.warten.append(&mut self.fertig.lock());
            }
            let soll: Vec<Nr> = soll.iter().copied().filter(|n| !self.hat(*n)).collect();
            let fertig = &self.fertig;
            let _ = plat::parallel_for(soll.len(), &|n, _| {
                let t = f(soll[n]);
                fertig.lock().push((soll[n], t));
            });
            self.warten.append(&mut self.fertig.lock());
            return;
        }
        if !(self.arbeit.done() || self.im_bau.is_empty()) {
            return;
        }
        self.im_bau.clear();
        self.warten.append(&mut self.fertig.lock());
        let v: Vec<Nr> = soll.iter().copied().filter(|n| !self.hat(*n)).take(je).collect();
        if v.is_empty() {
            return;
        }
        let (b, a) = (self.fertig.clone(), v.clone());
        self.arbeit.set(v.len() as u64, move |n, _| {
            let t = f(a[n]);
            b.lock().push((a[n], t));
        });
        if self.arbeit.start() {
            self.im_bau = v;
        }
    }
}
