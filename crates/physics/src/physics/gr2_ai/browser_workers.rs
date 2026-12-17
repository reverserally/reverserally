//! Forecast workers for a browser's shared-memory runtime. The host page runs
//! Web Workers that call [`work`] whenever its wake hook fires.
//!
//! The browser's window thread cannot sleep on a mutex or condition variable.
//! It spins on the pool's short critical sections instead, and spins to join
//! forecasts that workers are still running, so no forecast outlives its
//! answer and workers are free for the next request.
use super::{Evaluation, Job};
use std::sync::{
    Arc, Mutex, MutexGuard, TryLockError, Weak,
    atomic::{AtomicBool, AtomicU32, Ordering},
};

pub(super) struct Pool(Mutex<Shared>);
struct Shared {
    job: Weak<Job>,
    wake: Option<fn()>,
}
static POOL: Pool = Pool(Mutex::new(Shared {
    job: Weak::new(),
    wake: None,
}));
static ENABLED: AtomicBool = AtomicBool::new(false);
static STOPPED: AtomicBool = AtomicBool::new(false);
static USED: AtomicU32 = AtomicU32::new(0);

/// Plan with workers from now on. `wake` must make every worker call [`work`]
/// after it returns, even a worker that is busy at that moment.
pub fn enable(wake: fn()) {
    spin_lock(&POOL.0).wake = Some(wake);
    ENABLED.store(!STOPPED.load(Ordering::Acquire), Ordering::Release);
}

/// Plan serially from now on.
pub fn disable() {
    ENABLED.store(false, Ordering::Release);
}

/// A worker failed and may never finish a forecast it claimed. Requests
/// already made evaluate those candidates on the window thread, and later
/// requests plan serially.
pub fn stopped() {
    STOPPED.store(true, Ordering::Release);
    disable();
}

/// Forecasts read from workers, for checking that they contributed.
pub fn results_used() -> u32 {
    USED.load(Ordering::Relaxed)
}

/// Evaluate candidates of the latest request until none is left. The worker
/// returns to the latest request after each candidate, so it leaves a request
/// that has been replaced.
pub fn work() {
    loop {
        let Some(job) = POOL.0.lock().unwrap().job.upgrade() else {
            return;
        };
        let Some(policy) = job.claim() else {
            return;
        };
        job.run(policy);
    }
}

pub(super) fn pool() -> Option<&'static Pool> {
    ENABLED.load(Ordering::Acquire).then_some(&POOL)
}

/// Lock without sleeping. Every holder releases the lock after a few
/// instructions; nobody evaluates a forecast while holding it.
fn spin_lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    loop {
        match mutex.try_lock() {
            Ok(guard) => return guard,
            Err(TryLockError::WouldBlock) => std::hint::spin_loop(),
            Err(TryLockError::Poisoned(_)) => panic!("GR2 forecast state poisoned"),
        }
    }
}

impl Pool {
    pub(super) fn submit(&self, job: &Arc<Job>) {
        let wake = {
            let mut shared = spin_lock(&self.0);
            shared.job = Arc::downgrade(job);
            shared.wake
        };
        if let Some(wake) = wake {
            wake();
        }
    }
}

impl Job {
    /// Workers started when the request was made. The window runs whatever is
    /// still unclaimed and joins the rest, as the native caller does.
    pub(super) fn pooled_results(&self) -> [Evaluation; 5] {
        let mut mine = [false; 5];
        loop {
            let next = spin_lock(&self.progress).claim(&self.first);
            let Some(i) = next else { break };
            let result = self.evaluate(i, 0);
            let mut progress = spin_lock(&self.progress);
            progress.results[i] = Some(result);
            progress.unfinished -= 1;
            mine[i] = true;
        }
        let mut results = loop {
            let progress = spin_lock(&self.progress);
            if progress.unfinished == 0 || STOPPED.load(Ordering::Acquire) {
                break progress.results;
            }
            drop(progress);
            for _ in 0..64 {
                std::hint::spin_loop();
            }
        };
        for i in 0..results.len() {
            if self.first[i] != i {
                continue;
            }
            match results[i] {
                Some(_) if !mine[i] => {
                    USED.fetch_add(1, Ordering::Relaxed);
                }
                Some(_) => {}
                // Only a stopped worker leaves a claimed candidate unfinished.
                None => results[i] = Some(self.evaluate(i, 0)),
            }
        }
        std::array::from_fn(|i| {
            let first = results[self.first[i]].expect("GR2 forecast result missing");
            if self.first[i] == i {
                first
            } else {
                Evaluation { steps: 0, ..first }
            }
        })
    }
}
