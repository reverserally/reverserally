//! Bounded fan-out of independent load-time work on the calling thread.

/// Run `job` for every index on up to one thread per CPU, returning the
/// results in index order.
pub fn indexed<T: Send>(count: usize, job: impl Fn(usize) -> T + Sync) -> Vec<T> {
    indexed_at_most(count, usize::MAX, job)
}

/// [`indexed`] on at most `limit` threads, for jobs that each hold a lot of memory.
pub fn indexed_at_most<T: Send>(
    count: usize,
    limit: usize,
    job: impl Fn(usize) -> T + Sync,
) -> Vec<T> {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let workers = std::thread::available_parallelism()
        .map_or(1, |n| n.get())
        .min(limit)
        .min(count)
        .max(1);
    // One worker runs inline: browser builds cannot start threads.
    if workers == 1 {
        return (0..count).map(job).collect();
    }
    let mut done: Vec<(usize, T)> = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..workers)
            .map(|_| {
                scope.spawn(|| {
                    let mut done = Vec::new();
                    loop {
                        let index = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        if index >= count {
                            break done;
                        }
                        done.push((index, job(index)));
                    }
                })
            })
            .collect();
        handles
            .into_iter()
            .flat_map(|h| match h.join() {
                Ok(done) => done,
                Err(panic) => std::panic::resume_unwind(panic),
            })
            .collect()
    });
    done.sort_by_key(|(index, _)| *index);
    done.into_iter().map(|(_, value)| value).collect()
}
