//! Keeps the threads of the pool awake for the length of a run.
//!
//! A tick has hundreds of parallel steps, many of them shorter than the time a sleeping thread takes to wake. Between two
//! steps the pool puts its threads to sleep, so the next one starts on fewer cores.

use std::hint::spin_loop;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

/// Set for as long as an [`awake`] runs.
static ON: AtomicBool = AtomicBool::new(false);

/// How many times a thread without work pauses before it looks again.
const PAUSES: usize = 32;

/// Runs `f` on a thread of the pool, while the pool's other threads look for work without pause until it returns. They use
/// their cores in full for that time, so this is for a run that has the machine to itself, not for one that waits for a user.
/// Within another call it only runs `f` on the pool. What `f` returns doesn't depend on it.
pub fn awake<R: Send>(f: impl FnOnce() -> R + Send) -> R {
    if ON.swap(true, Ordering::AcqRel) {
        return rayon::scope(|_| f());
    }
    let (up, done) = (AtomicUsize::new(0), AtomicBool::new(false));
    let others = rayon::current_num_threads() - 1;
    // Every thread takes its part before `f` starts. Later, a thread that waits for its share of a step could pick one up
    // and never come back to that step.
    let all_up = || {
        while up.load(Ordering::Acquire) < others {
            std::thread::yield_now();
        }
    };
    rayon::scope(|s| {
        // also when `f` panics, or the scope would wait for ever
        let _end = End(&done);
        for _ in 0..others {
            s.spawn(|_| {
                up.fetch_add(1, Ordering::AcqRel);
                all_up();
                while !done.load(Ordering::Acquire) {
                    if rayon::yield_now() != Some(rayon::Yield::Executed) {
                        (0..PAUSES).for_each(|_| spin_loop());
                        // to another program or thread that waits for this core; back at once if none does
                        std::thread::yield_now();
                    }
                }
            });
        }
        all_up();
        f()
    })
}

struct End<'a>(&'a AtomicBool);

impl Drop for End<'_> {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Release);
        ON.store(false, Ordering::Release);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rayon::prelude::*;

    fn squares() -> Vec<Vec<u64>> {
        (0..200)
            .map(|k| (0..k).into_par_iter().map(|x| x * x).collect())
            .collect()
    }

    #[test]
    fn a_run_gives_what_it_gives_on_a_sleeping_pool() {
        for threads in [1, 2, 5] {
            let pool = rayon::ThreadPoolBuilder::new()
                .num_threads(threads)
                .build()
                .unwrap();
            assert_eq!(pool.install(|| awake(squares)), squares());
            assert_eq!(pool.install(|| awake(|| awake(squares))), squares());
        }
        assert_eq!(awake(squares), squares());
    }

    #[test]
    fn a_panic_lets_the_pool_go() {
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(3)
            .build()
            .unwrap();
        let broke = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            pool.install(|| awake(|| panic!("a broken run")))
        }));
        assert!(broke.is_err());
        assert_eq!(pool.install(|| awake(squares)), squares());
    }
}
