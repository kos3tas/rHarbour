//! Threads of the program (`hb_threadStart()`).
//!
//! Every thread is a thread of the operating system with its own native
//! stack, but only the one that holds the program lock runs. Values,
//! arrays and objects therefore need no locks of their own and a program
//! without threads pays nothing. A thread gives the lock away when it
//! waits ([`allow`], [`sleep`], [`block`]) and the virtual machine does so
//! now and then while others are ready ([`pass`]).
//!
//! What belongs to one thread (the call stack, the settings, the work
//! areas, …) is exchanged by a function of the virtual machine when
//! another thread gets the lock than the one that held it before.

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, VecDeque};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// Longest wait of an operation that cannot be interrupted, so that
/// another thread may end this one.
pub const SLICE: Duration = Duration::from_millis(50);

/// Exchanges the state of the threads: the address given to
/// [`Scheduler::new`], the thread whose state is loaded and the one that
/// goes on now.
pub type Switch = fn(usize, u32, u32);

struct Inner {
    /// The thread that holds the program lock.
    owner: Option<u32>,
    /// Threads that wait for the lock, in order.
    queue: VecDeque<u32>,
    /// Threads in [`block`].
    blocked: Vec<u32>,
    /// The thread whose state the virtual machine holds.
    loaded: u32,
    signals: HashMap<u32, Arc<Condvar>>,
}

/// The program lock and the threads that wait for it.
pub struct Scheduler {
    inner: Mutex<Inner>,
    /// Length of the queue, read without the mutex.
    ready: AtomicUsize,
    target: usize,
    switch: Switch,
}

impl Scheduler {
    /// A scheduler whose lock is held by thread `first`, the calling one.
    pub fn new(first: u32, target: usize, switch: Switch) -> Arc<Self> {
        Arc::new(Scheduler {
            inner: Mutex::new(Inner {
                owner: Some(first),
                queue: VecDeque::new(),
                blocked: Vec::new(),
                loaded: first,
                signals: HashMap::from([(first, Arc::default())]),
            }),
            ready: AtomicUsize::new(0),
            target,
            switch,
        })
    }

    fn inner(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Gives the free lock to the first thread in the queue.
    fn hand_over(&self, inner: &mut Inner) {
        if inner.owner.is_none() {
            if let Some(next) = inner.queue.pop_front() {
                inner.owner = Some(next);
                inner.signals[&next].notify_one();
            }
        }
        self.ready.store(inner.queue.len(), Ordering::Relaxed);
    }

    /// Waits for the turn of thread `id`, which is in the queue.
    fn turn(&self, mut inner: MutexGuard<'_, Inner>, id: u32) {
        let signal = Arc::clone(&inner.signals[&id]);
        while inner.owner != Some(id) {
            inner = signal.wait(inner).unwrap_or_else(|e| e.into_inner());
        }
        let loaded = std::mem::replace(&mut inner.loaded, id);
        drop(inner);
        if loaded != id {
            (self.switch)(self.target, loaded, id);
        }
    }

    fn enqueue(&self, inner: &mut Inner, id: u32) {
        inner.queue.push_back(id);
        self.hand_over(inner);
    }

    fn acquire(&self, id: u32) {
        let mut inner = self.inner();
        self.enqueue(&mut inner, id);
        self.turn(inner, id);
    }

    fn release(&self) {
        let mut inner = self.inner();
        inner.owner = None;
        self.hand_over(&mut inner);
    }

    fn pass(&self, id: u32) {
        let mut inner = self.inner();
        if inner.queue.is_empty() {
            return;
        }
        inner.owner = None;
        self.enqueue(&mut inner, id);
        self.turn(inner, id);
    }

    fn block(&self, id: u32, deadline: Option<Instant>) {
        let mut inner = self.inner();
        inner.owner = None;
        inner.blocked.push(id);
        self.hand_over(&mut inner);
        let signal = Arc::clone(&inner.signals[&id]);
        while inner.blocked.contains(&id) {
            inner = match deadline {
                None => signal.wait(inner).unwrap_or_else(|e| e.into_inner()),
                Some(end) => {
                    let left = end.saturating_duration_since(Instant::now());
                    if left.is_zero() {
                        inner.blocked.retain(|t| *t != id);
                        self.enqueue(&mut inner, id);
                        break;
                    }
                    let waited = signal.wait_timeout(inner, left);
                    waited.unwrap_or_else(|e| e.into_inner()).0
                }
            };
        }
        self.turn(inner, id);
    }

    /// Ends the [`block`] of a thread; nothing when it does not wait.
    pub fn wake(&self, id: u32) {
        let mut inner = self.inner();
        if let Some(at) = inner.blocked.iter().position(|t| *t == id) {
            inner.blocked.swap_remove(at);
            self.enqueue(&mut inner, id);
        }
    }

    /// Whether another thread waits for the lock.
    pub fn others_ready(&self) -> bool {
        self.ready.load(Ordering::Relaxed) > 0
    }
}

/// The calling thread of the operating system as a thread of a program.
struct Current {
    scheduler: Arc<Scheduler>,
    id: u32,
    quit: Arc<AtomicBool>,
}

thread_local! {
    static CURRENT: RefCell<Option<Current>> = const { RefCell::new(None) };
    static HELD: Cell<u32> = const { Cell::new(0) };
    static SHARED: RefCell<Shared> = RefCell::default();
}

fn current() -> Option<(Arc<Scheduler>, u32)> {
    if HELD.get() > 0 {
        return None;
    }
    CURRENT.with_borrow(|c| c.as_ref().map(|c| (Arc::clone(&c.scheduler), c.id)))
}

/// Makes the calling thread the one with number `id`. The first one holds
/// the lock already, the others wait for it here. `quit` asks the thread
/// to end.
pub fn enter(scheduler: &Arc<Scheduler>, id: u32, quit: &Arc<AtomicBool>) {
    let first = {
        let mut inner = scheduler.inner();
        inner.signals.entry(id).or_default();
        inner.owner == Some(id)
    };
    CURRENT.set(Some(Current {
        scheduler: Arc::clone(scheduler),
        id,
        quit: Arc::clone(quit),
    }));
    if !first {
        scheduler.acquire(id);
    }
}

/// The calling thread belongs to the program no more; gives its lock away.
pub fn leave() {
    if let Some(current) = CURRENT.take() {
        let mut inner = current.scheduler.inner();
        inner.signals.remove(&current.id);
        inner.owner = None;
        current.scheduler.hand_over(&mut inner);
    }
}

/// Whether the program has started a thread.
pub fn threaded() -> bool {
    CURRENT.with_borrow(Option::is_some)
}

/// Whether the calling thread was asked to end; its waits stop.
pub fn interrupted() -> bool {
    CURRENT.with_borrow(|c| c.as_ref().is_some_and(|c| c.quit.load(Ordering::Relaxed)))
}

/// Runs `f` while other threads run. It must not touch anything of the
/// virtual machine.
pub fn allow<R>(f: impl FnOnce() -> R) -> R {
    let Some((scheduler, id)) = current() else {
        return f();
    };
    scheduler.release();
    let result = f();
    scheduler.acquire(id);
    result
}

/// [`allow`] in a function that goes on using `data`, which the other
/// threads may change meanwhile.
#[inline(never)]
pub fn allow_with<T: ?Sized, R>(data: &mut T, f: impl FnOnce() -> R) -> R {
    // The compiler has to expect that the address is used elsewhere.
    std::hint::black_box(std::ptr::from_mut(data));
    allow(f)
}

/// Lets the other threads that are ready run first.
pub fn pass() {
    if let Some((scheduler, id)) = current() {
        scheduler.pass(id);
    }
}

/// Waits until [`Scheduler::wake`] or the deadline. The caller looks again
/// whether what it waits for has happened.
pub fn block(deadline: Option<Instant>) {
    match current() {
        Some((scheduler, id)) => scheduler.block(id, deadline),
        None => {
            let left = deadline.map_or(SLICE, |end| end.saturating_duration_since(Instant::now()));
            std::thread::sleep(left);
        }
    }
}

/// Sleeps while other threads run; ends early when the thread is asked to
/// end.
pub fn sleep(time: Duration) {
    match current() {
        None => std::thread::sleep(time),
        Some(_) if interrupted() => {}
        Some((scheduler, id)) => {
            // Something else than the end of the time may wake a thread.
            let deadline = Instant::now() + time;
            while !interrupted() && Instant::now() < deadline {
                scheduler.block(id, Some(deadline));
            }
        }
    }
}

/// Keeps the lock during the life of the value: a debugger looks at the
/// program, which has to stand still.
pub struct Hold(());

impl Hold {
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        HELD.set(HELD.get() + 1);
        Hold(())
    }
}

impl Drop for Hold {
    fn drop(&mut self) {
        HELD.set(HELD.get() - 1);
    }
}

// ----- tables of the program ----------------------------------------------

/// Tables of the runtime that all threads of a program share, by their
/// names.
pub type Tables = RefCell<HashMap<&'static str, Rc<dyn Any>>>;
pub type Shared = Rc<Tables>;

/// One of the [`Tables`], such as the sockets of the program; used like a
/// `thread_local!` static.
pub struct Table<T: 'static> {
    name: &'static str,
    new: fn() -> T,
}

impl<T: 'static> Table<T> {
    pub const fn new(name: &'static str, new: fn() -> T) -> Self {
        Table { name, new }
    }

    pub fn with<R>(&self, f: impl FnOnce(&T) -> R) -> R {
        let table = SHARED.with_borrow(|tables| {
            let mut tables = tables.borrow_mut();
            Rc::clone(tables.entry(self.name).or_insert_with(|| Rc::new((self.new)())))
        });
        f(table.downcast_ref::<T>().expect("each table has a name of its own"))
    }
}

/// All tables of the calling thread.
pub fn shared_tables() -> Shared {
    SHARED.with_borrow(Rc::clone)
}

/// Gives the calling thread the tables of the thread that started it; an
/// empty set before it ends.
pub fn set_shared_tables(tables: Shared) {
    SHARED.set(tables);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn no_switch(_: usize, _: u32, _: u32) {}

    /// Two threads take turns; the lock keeps them apart.
    #[test]
    fn one_thread_runs_at_a_time() {
        let scheduler = Scheduler::new(1, 0, no_switch);
        enter(&scheduler, 1, &Arc::default());
        let running = Arc::new(AtomicUsize::new(0));
        let count = Arc::new(AtomicUsize::new(0));
        let work = |running: &AtomicUsize, count: &AtomicUsize| {
            for _ in 0..200 {
                assert_eq!(running.fetch_add(1, Ordering::SeqCst), 0);
                count.fetch_add(1, Ordering::SeqCst);
                assert_eq!(running.fetch_sub(1, Ordering::SeqCst), 1);
                pass();
            }
        };
        let others: Vec<_> = (2..5)
            .map(|id| {
                let (scheduler, running, count) =
                    (Arc::clone(&scheduler), Arc::clone(&running), Arc::clone(&count));
                std::thread::spawn(move || {
                    enter(&scheduler, id, &Arc::default());
                    work(&running, &count);
                    leave();
                })
            })
            .collect();
        work(&running, &count);
        allow(|| others.into_iter().for_each(|t| t.join().unwrap()));
        assert_eq!(count.load(Ordering::SeqCst), 800);
        leave();
        assert!(!threaded());
    }

    #[test]
    fn a_blocked_thread_wakes() {
        let scheduler = Scheduler::new(1, 0, no_switch);
        enter(&scheduler, 1, &Arc::default());
        let start = Instant::now();
        block(Some(start + Duration::from_millis(20)));
        assert!(start.elapsed() >= Duration::from_millis(20));
        let other = {
            let scheduler = Arc::clone(&scheduler);
            std::thread::spawn(move || {
                enter(&scheduler, 2, &Arc::default());
                scheduler.wake(1);
                leave();
            })
        };
        block(None);
        allow(|| other.join().unwrap());
        leave();
    }

    #[test]
    fn a_table_is_shared() {
        static NUMBER: Table<Cell<i32>> = Table::new("number", || Cell::new(1));
        assert_eq!(NUMBER.with(|n| n.replace(5)), 1);
        let tables = shared_tables();
        assert_eq!(NUMBER.with(Cell::get), 5);
        set_shared_tables(Shared::default());
        assert_eq!(NUMBER.with(Cell::get), 1);
        set_shared_tables(tables);
        assert_eq!(NUMBER.with(Cell::get), 5);
    }
}
