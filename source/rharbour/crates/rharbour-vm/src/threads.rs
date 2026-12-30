//! Threads: `hb_thread*()` and `hb_mutex*()` of Harbour (interface and
//! behaviour of `src/vm/thread.c`) and the functions of xHarbour
//! (`source/vm/thread.c`), such as `StartThread()` and `Subscribe()`.
//!
//! Every thread runs on a thread of the operating system, but only one at
//! a time runs the program (see [`rharbour_runtime::threads`]). There is
//! one virtual machine; what belongs to a thread is in [`ThreadState`] and
//! is exchanged with the state of the machine when another thread goes on.
//! A program that starts no thread never does any of this.

use crate::db::DbFn;
use crate::exec::upper;
use crate::{db, natives, stack_address, term};
use crate::{Action, Fault, Frame, Handler, HandlerKind, Pending, StackEnd, Target, Unwind, Vm};
use rharbour_runtime::error::gen;
use rharbour_runtime::pointer::Pointer;
use rharbour_runtime::threads::{self, Scheduler};
use rharbour_runtime::{BlockRef, CellRef, RtError, Settings, Value};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, VecDeque};
use std::io::Write;
use std::rc::{Rc, Weak};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub(crate) const FUNCTIONS: &[(&str, DbFn)] = &[
    ("HB_THREADSTART", Vm::thread_start),
    ("HB_THREADSELF", Vm::thread_self),
    ("HB_THREADID", Vm::thread_id),
    ("HB_THREADISMAIN", Vm::thread_is_main),
    ("HB_THREADJOIN", Vm::thread_join),
    ("HB_THREADDETACH", Vm::thread_detach),
    ("HB_THREADQUITREQUEST", Vm::thread_quit_request),
    ("HB_THREADWAIT", Vm::thread_wait),
    ("HB_THREADWAITFORALL", Vm::thread_wait_for_all),
    ("HB_THREADTERMINATEALL", Vm::thread_terminate_all),
    ("HB_THREADONCE", Vm::thread_once),
    ("HB_THREADONCEINIT", Vm::thread_once_init),
    ("HB_MUTEXCREATE", Vm::mutex_create),
    ("HB_MUTEXEXISTS", Vm::mutex_exists),
    ("HB_MUTEXLOCK", Vm::mutex_lock),
    ("HB_MUTEXTRYLOCK", Vm::mutex_try_lock),
    ("HB_MUTEXTIMEOUTLOCK", Vm::mutex_timeout_lock),
    ("HB_MUTEXUNLOCK", Vm::mutex_unlock),
    ("HB_MUTEXNOTIFY", Vm::mutex_notify),
    ("HB_MUTEXNOTIFYALL", Vm::mutex_notify_all),
    ("HB_MUTEXSUBSCRIBE", Vm::mutex_subscribe),
    ("HB_MUTEXSUBSCRIBENOW", Vm::mutex_subscribe_now),
    ("HB_MUTEXEVAL", Vm::mutex_eval),
    ("HB_MUTEXQUEUEINFO", Vm::mutex_queue_info),
    ("HB_MTVM", Vm::mt_vm),
    ("HB_MULTITHREAD", Vm::mt_vm),
    ("HB_MT", Vm::nothing),
    ("__VMCOUNTTHREADS", Vm::thread_count),
    ("__CRITICAL", Vm::critical),
    // xHarbour
    ("STARTTHREAD", Vm::start_thread),
    ("JOINTHREAD", Vm::join_thread),
    ("STOPTHREAD", Vm::stop_thread),
    ("KILLTHREAD", Vm::kill_thread),
    ("KILLALLTHREADS", Vm::thread_terminate_all),
    ("WAITFORTHREADS", Vm::thread_wait_for_all),
    ("GETCURRENTTHREAD", Vm::thread_self),
    ("GETTHREADID", Vm::thread_id),
    ("GETSYSTEMTHREADID", Vm::system_thread_id),
    ("THREADGETCURRENT", Vm::system_thread_id),
    ("THREADGETCURRENTINTERNAL", Vm::thread_id),
    ("ISSAMETHREAD", Vm::is_same_thread),
    ("ISVALIDTHREAD", Vm::is_valid_thread),
    ("HB_THREADCOUNTSTACKS", Vm::thread_count),
    ("THREADINSPECT", Vm::thread_inspect),
    ("THREADINSPECTEND", Vm::thread_inspect_end),
    ("THREADISINSPECTOR", Vm::thread_is_inspector),
    ("THREADIDLEFENCE", Vm::thread_idle_fence),
    ("SUBSCRIBE", Vm::subscribe),
    ("SUBSCRIBENOW", Vm::subscribe_now),
    ("NOTIFY", Vm::notify),
    ("NOTIFYALL", Vm::notify_all),
    ("DESTROYMUTEX", Vm::nothing),
];

/// `HB_THREAD_INHERIT_*` and `HB_THREAD_MEMVARS_COPY` of hbthread.ch.
mod attribute {
    pub const INHERIT_PUBLIC: i64 = 1;
    pub const INHERIT_PRIVATE: i64 = 2;
    pub const MEMVARS_COPY: i64 = 4;
}

/// Native stack of a thread.
const THREAD_STACK: usize = 16 * 1024 * 1024;

/// How long a thread runs while others are ready.
const TURN: Duration = Duration::from_millis(5);

/// Loops and calls between two looks at the other threads.
const TURN_POLLS: u16 = 1000;

/// Turns of [`TURN_POLLS`] between two looks at the keyboard.
const KEYBOARD_ROUNDS: u8 = 64;

/// Longest wait of the main thread, which also watches Alt+C.
const MAIN_SLICE: Duration = Duration::from_millis(100);

/// A thread of the program.
pub(crate) struct Thread {
    /// `hb_threadID()`, 1 for the main thread.
    pub(crate) id: u32,
    /// The thread was asked to end.
    quit: Arc<AtomicBool>,
    active: Cell<bool>,
    /// Neither joined nor detached yet.
    joinable: Cell<bool>,
    /// What the function of the thread returned, until a join takes it.
    result: RefCell<Value>,
    /// The event that ended a wait of the thread.
    event: RefCell<Option<Value>>,
    system_id: Cell<u64>,
}

impl Thread {
    fn new(id: u32) -> Rc<Self> {
        Rc::new(Thread {
            id,
            quit: Arc::default(),
            active: Cell::new(true),
            joinable: Cell::new(id != MAIN),
            result: RefCell::new(Value::Nil),
            event: RefCell::new(None),
            system_id: Cell::new(0),
        })
    }

    fn handle(self: &Rc<Self>) -> Value {
        Value::Pointer(Rc::new(Pointer::owning(Rc::as_ptr(self) as usize, Rc::clone(self))))
    }

    fn of(value: Option<&Value>) -> Option<Rc<Self>> {
        match value {
            Some(Value::Pointer(p)) => p.with::<Rc<Thread>, _>(Rc::clone),
            _ => None,
        }
    }
}

const MAIN: u32 = 1;

/// A mutex, which is also a queue of events.
#[derive(Default)]
pub(crate) struct Mutex {
    /// The thread that holds the lock.
    owner: Cell<Option<u32>>,
    /// How many times it locked it.
    count: Cell<u32>,
    lockers: RefCell<VecDeque<Locker>>,
    /// Threads waiting for an event.
    waiters: RefCell<VecDeque<Rc<Thread>>>,
    events: RefCell<VecDeque<Value>>,
}

struct Locker {
    thread: u32,
    /// It woke up when another thread had the lock again; the next unlock
    /// gives the lock to it.
    missed: bool,
}

impl Mutex {
    fn handle(self: &Rc<Self>) -> Value {
        Value::Pointer(Rc::new(Pointer::owning(Rc::as_ptr(self) as usize, Rc::clone(self))))
    }

    fn of(value: Option<&Value>) -> Option<Rc<Self>> {
        match value {
            Some(Value::Pointer(p)) => p.with::<Rc<Mutex>, _>(Rc::clone),
            _ => None,
        }
    }
}

/// What the virtual machine knows about the threads.
pub(crate) struct Threads {
    scheduler: Option<Arc<Scheduler>>,
    /// The running thread.
    pub(crate) current: Rc<Thread>,
    /// The threads that have not ended, the main one included.
    active: Vec<Rc<Thread>>,
    /// Ended threads somebody may still ask for the result.
    ended: Vec<Weak<Thread>>,
    /// The states of the threads that are not running.
    parked: Vec<(u32, Box<ThreadState>)>,
    /// Threads waiting for the end of another one or for a work area.
    watchers: Vec<u32>,
    /// All mutexes of the program.
    mutexes: Vec<Weak<Mutex>>,
    /// The lock of `hb_threadOnce()`.
    once: Option<Rc<Mutex>>,
    /// Locks of CRITICAL functions and of the classes with SYNC methods.
    critical: HashMap<(u32, u32), Rc<Mutex>>,
    classes: HashMap<u16, Rc<Mutex>>,
    last_id: u32,
    /// Symbols that have had a memvar since the thread runs.
    pub(crate) named: Vec<u32>,
    /// The THREAD STATIC variables and their initial values.
    statics: Vec<usize>,
    initial: Vec<Value>,
    /// Since when the running thread has its turn.
    turn: Instant,
    rounds: u8,
    /// An unrecoverable error of a thread, which ends the program.
    pub(crate) fatal: Option<String>,
    /// `ThreadInspect()`: only this thread runs.
    inspector: Option<threads::Hold>,
    idle_fence: bool,
    /// Work areas without a thread (`hb_dbDetach()`).
    pub(crate) detached: Vec<db::Detached>,
}

impl Threads {
    pub(crate) fn new() -> Self {
        let main = Thread::new(MAIN);
        Threads {
            scheduler: None,
            active: vec![Rc::clone(&main)],
            current: main,
            ended: Vec::new(),
            parked: Vec::new(),
            watchers: Vec::new(),
            mutexes: Vec::new(),
            once: None,
            critical: HashMap::new(),
            classes: HashMap::new(),
            last_id: MAIN,
            named: Vec::new(),
            statics: Vec::new(),
            initial: Vec::new(),
            turn: Instant::now(),
            rounds: 0,
            fatal: None,
            inspector: None,
            idle_fence: false,
            detached: Vec::new(),
        }
    }

    /// Values to keep alive in the garbage collection.
    pub(crate) fn values(&self) -> Vec<Value> {
        let mut values = self.initial.clone();
        for (_, state) in &self.parked {
            state.values(&mut values);
        }
        let ended = self.ended.iter().filter_map(Weak::upgrade);
        for thread in self.active.iter().cloned().chain(ended) {
            values.push(thread.result.borrow().clone());
            values.extend(thread.event.borrow().clone());
        }
        for mutex in self.mutexes.iter().filter_map(Weak::upgrade) {
            values.extend(mutex.events.borrow().iter().cloned());
        }
        for area in &self.detached {
            area.values(&mut values);
        }
        values
    }

    /// Work areas of the threads that are not running.
    pub(crate) fn other_areas(&self) -> impl Iterator<Item = &rharbour_rdd::Workareas> {
        self.parked.iter().map(|(_, state)| &state.areas)
    }

    /// Wakes the threads that wait for the end of a thread or for a work
    /// area; they look again.
    pub(crate) fn wake_watchers(&mut self) {
        if let Some(scheduler) = &self.scheduler {
            for id in self.watchers.drain(..) {
                scheduler.wake(id);
            }
        }
    }

    fn wake(&self, id: u32) {
        if let Some(scheduler) = &self.scheduler {
            scheduler.wake(id);
        }
    }

    fn request_quit(&self, thread: &Thread) {
        thread.quit.store(true, Ordering::Relaxed);
        self.wake(thread.id);
    }

    /// Whether another thread than the running one is active.
    pub(crate) fn others(&self) -> bool {
        self.active.len() > 1
    }
}

/// The part of the state of the virtual machine that every thread has for
/// itself.
pub(crate) struct ThreadState {
    ret: Value,
    stack: Vec<Value>,
    frames: Vec<Frame>,
    privates: Vec<u32>,
    handlers: Vec<Handler>,
    pending: Vec<Pending>,
    error_block: Value,
    stack_end: StackEnd,
    overflow: bool,
    overflowing: bool,
    keying: Vec<u16>,
    reporting: bool,
    launches: usize,
    probes: usize,
    settings: Settings,
    enums: Vec<natives::Enumeration>,
    areas: rharbour_rdd::Workareas,
    db_native: Option<Rc<str>>,
    db_args: (usize, usize),
    opening: Option<db::OpeningTrigger>,
    term: term::State,
    thread: Rc<Thread>,
    /// The cells of each memvar.
    memvars: Vec<(u32, Vec<CellRef>)>,
    /// The values of the THREAD STATIC variables.
    statics: Vec<Value>,
}

impl ThreadState {
    /// Exchanges the state with the one the virtual machine has.
    fn swap(&mut self, vm: &mut Vm) {
        use std::mem::swap;
        swap(&mut self.ret, &mut vm.ret);
        swap(&mut self.stack, &mut vm.stack);
        swap(&mut self.frames, &mut vm.frames);
        swap(&mut self.privates, &mut vm.privates);
        swap(&mut self.handlers, &mut vm.handlers);
        swap(&mut self.pending, &mut vm.pending);
        swap(&mut self.error_block, &mut vm.error_block);
        swap(&mut self.stack_end, &mut vm.stack_end);
        swap(&mut self.overflow, &mut vm.overflow);
        swap(&mut self.overflowing, &mut vm.overflowing);
        swap(&mut self.keying, &mut vm.keying);
        swap(&mut self.reporting, &mut vm.reporting);
        swap(&mut self.launches, &mut vm.launches);
        swap(&mut self.probes, &mut vm.probes);
        swap(&mut self.settings, &mut vm.settings);
        swap(&mut self.enums, &mut vm.enums);
        swap(&mut self.areas, &mut vm.areas);
        swap(&mut self.db_native, &mut vm.db_native);
        swap(&mut self.db_args, &mut vm.db_args);
        swap(&mut self.opening, &mut vm.opening);
        swap(&mut self.term, &mut vm.term);
        swap(&mut self.thread, &mut vm.threads.current);
        for (value, at) in self.statics.iter_mut().zip(&vm.threads.statics) {
            swap(value, &mut vm.statics[*at]);
        }
        let mut memvars = Vec::new();
        for symbol in std::mem::take(&mut vm.threads.named) {
            let entry = &mut vm.symbols[symbol as usize];
            entry.named = false;
            if !entry.memvar.is_empty() {
                memvars.push((symbol, std::mem::take(&mut entry.memvar)));
            }
        }
        for (symbol, cells) in std::mem::replace(&mut self.memvars, memvars) {
            vm.name_memvar(symbol).extend(cells);
        }
    }

    fn values(&self, values: &mut Vec<Value>) {
        values.extend(self.stack.iter().cloned());
        for frame in &self.frames {
            values.extend(frame.extra.iter().chain([&frame.this]).cloned());
        }
        for pending in &self.pending {
            if let Action::Break(v) | Action::Return(v) = &pending.action {
                values.push(v.clone());
            }
        }
        for handler in &self.handlers {
            if let HandlerKind::Seq { saved_block: Some(v), .. } = &handler.kind {
                values.push(v.clone());
            }
        }
        values.extend([self.ret.clone(), self.error_block.clone()]);
        values.extend(self.enums.iter().flat_map(|e| e.values()).cloned());
        values.extend(self.areas.values());
        values.extend(self.term.values().cloned());
        let cells = self.memvars.iter().flat_map(|(_, cells)| cells);
        values.extend(cells.map(|cell| Value::Ref(*cell)));
        values.extend(self.statics.iter().cloned());
    }
}

/// Another thread goes on: its state takes the place of the last one's.
fn switch(target: usize, from: u32, to: u32) {
    // SAFETY: the address of the machine whose `run()` waits for all its
    // threads; the program lock is held by this thread.
    let vm = unsafe { &mut *(target as *mut Vm) };
    let parked = &mut vm.threads.parked;
    let at = parked.iter().position(|(id, _)| *id == to).expect("the state of a thread");
    let (_, mut state) = parked.swap_remove(at);
    state.swap(vm);
    if state.thread.active.get() {
        vm.threads.parked.push((from, state));
    }
    vm.threads.turn = Instant::now();
    // The thread looks at once whether it was asked to end.
    vm.polls = 1;
}

/// What a new thread runs, below its arguments on the stack.
enum Start {
    Function(u32),
    Block,
    /// The method of the object.
    Method(String),
}

/// The addresses a new thread gets.
struct Addresses {
    vm: usize,
    out: usize,
    out_table: usize,
    tables: usize,
}

fn deadline(seconds: f64) -> Instant {
    let seconds = if seconds > 0.0 { seconds.min(1e9) } else { 0.0 };
    Instant::now() + Duration::from_secs_f64(seconds)
}

/// A timeout in seconds; no number waits for ever.
fn timeout(value: Option<&Value>) -> Option<Instant> {
    value.and_then(Value::as_f64).map(deadline)
}

fn bad_argument(name: &str, args: &[Value]) -> Fault {
    RtError::arg(3012, name, args).into()
}

fn system_thread() -> u64 {
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        extern "system" {
            fn GetCurrentThreadId() -> u32;
        }
        // SAFETY: no arguments.
        u64::from(unsafe { GetCurrentThreadId() })
    }
    #[cfg(unix)]
    {
        extern "C" {
            fn pthread_self() -> usize;
        }
        // SAFETY: no arguments.
        unsafe { pthread_self() as u64 }
    }
    #[cfg(not(any(windows, unix)))]
    0
}

impl Vm {
    // ----- switching -----------------------------------------------------
    /// Number of the running thread, 1 for the main one.
    pub fn debug_thread(&self) -> u32 {
        self.threads.current.id
    }

    /// The threads of the program with their names for a debugger.
    pub fn debug_threads(&mut self, out: &mut dyn Write) -> Vec<(u32, String)> {
        let ids: Vec<u32> = self.threads.active.iter().map(|thread| thread.id).collect();
        let mut list = Vec::new();
        for id in ids {
            let name = match id {
                MAIN => "Main".to_string(),
                _ => {
                    let first = self.debug_in_thread(id, out, |vm, _| vm.debug_frames().pop());
                    match first.flatten() {
                        Some(frame) => format!("Thread {id} {}", frame.name),
                        None => format!("Thread {id}"),
                    }
                }
            };
            list.push((id, name));
        }
        list
    }

    /// Lets a debugger that holds the program look at another thread; None
    /// when there is no such thread.
    pub fn debug_in_thread<R>(
        &mut self,
        id: u32,
        out: &mut dyn Write,
        look: impl FnOnce(&mut Vm, &mut dyn Write) -> R,
    ) -> Option<R> {
        let current = self.debug_thread();
        if id == current {
            return Some(look(self, out));
        }
        self.exchange(current, id)?;
        let result = look(self, out);
        self.exchange(id, current)?;
        Some(result)
    }

    /// Gives the machine the state of another thread, while this one still
    /// runs on its own native stack.
    fn exchange(&mut self, from: u32, to: u32) -> Option<()> {
        let parked = &mut self.threads.parked;
        let at = parked.iter().position(|(id, _)| *id == to)?;
        let (_, mut state) = parked.swap_remove(at);
        state.swap(self);
        std::mem::swap(&mut state.stack_end, &mut self.stack_end);
        self.threads.parked.push((from, state));
        Some(())
    }

    /// The cells of a memvar about to get a new one, remembered as a memvar
    /// of the running thread.
    pub(crate) fn name_memvar(&mut self, symbol: u32) -> &mut Vec<CellRef> {
        let entry = &mut self.symbols[symbol as usize];
        if !entry.named {
            entry.named = true;
            self.threads.named.push(symbol);
        }
        &mut entry.memvar
    }

    /// Lets the other threads run.
    #[inline(never)]
    pub(crate) fn pass(&mut self) {
        // The compiler has to expect that the others change the machine.
        std::hint::black_box(std::ptr::from_mut(self));
        threads::pass();
        self.threads.turn = Instant::now();
    }

    /// Waits until another thread wakes this one or the deadline; the main
    /// thread wakes now and then to look for Alt+C. False when the thread
    /// has to stop waiting.
    #[inline(never)]
    fn block(&mut self, until: Option<Instant>, out: &mut dyn Write) -> bool {
        std::hint::black_box(std::ptr::from_mut(self));
        let watch = self.threads.current.id == MAIN && self.settings.term.cancel && self.gt.has_device();
        if watch {
            let slice = Instant::now() + MAIN_SLICE;
            threads::block(Some(until.map_or(slice, |end| end.min(slice))));
            self.gt.cancel = true;
            self.gt.poll_device(out);
        } else {
            let _ = out.flush();
            threads::block(until);
        }
        !self.stopped()
    }

    /// Waits until a thread ends or a work area is detached.
    pub(crate) fn watch(&mut self, until: Option<Instant>, out: &mut dyn Write) -> bool {
        let id = self.threads.current.id;
        self.threads.watchers.push(id);
        self.block(until, out)
    }

    /// Whether a wait has to end because the thread or the program ends.
    fn stopped(&self) -> bool {
        self.gt.cancel_request || self.threads.current.quit.load(Ordering::Relaxed)
    }

    /// Called now and then between instructions: the end asked for by
    /// another thread, the turn of the others and Alt+C.
    #[cold]
    #[inline(never)]
    pub(crate) fn poll(&mut self, out: &mut dyn Write) -> Option<Unwind> {
        if self.threads.scheduler.is_some() {
            self.polls = TURN_POLLS;
            let ready = self.threads.scheduler.as_ref().is_some_and(|s| s.others_ready());
            if ready && self.threads.turn.elapsed() >= TURN {
                self.pass();
            }
            if self.threads.current.quit.swap(false, Ordering::Relaxed) {
                return Some(Unwind::Quit(self.error_level));
            }
            self.threads.rounds = self.threads.rounds.wrapping_add(1);
            if self.threads.rounds % KEYBOARD_ROUNDS != 0 {
                return None;
            }
        }
        if !self.settings.term.cancel {
            return None;
        }
        // `hb_inkeyPoll()` in hb_vmExecute().
        if self.settings.term.typeahead != 0 {
            self.gt.cancel = true;
            self.gt.poll_device(out);
        }
        self.gt.cancel_request.then(|| self.cancel(None, out))
    }

    /// Asks every thread to end.
    pub(crate) fn quit_all(&mut self) {
        if self.threads.scheduler.is_some() {
            for thread in &self.threads.active {
                if thread.id != self.threads.current.id {
                    self.threads.request_quit(thread);
                }
            }
        }
    }

    /// The THREAD STATIC variables keep their values for new threads.
    pub(crate) fn keep_thread_statics(&mut self) {
        let mut statics = Vec::new();
        for unit in &self.units {
            let slots = unit.module.thread_statics.iter();
            statics.extend(slots.map(|slot| unit.statics + *slot as usize));
        }
        self.threads.initial = Vec::with_capacity(statics.len());
        for at in &statics {
            let value = self.read(&self.statics[*at]);
            let value = self.clone_value(&value);
            self.threads.initial.push(value);
        }
        self.threads.statics = statics;
    }

    /// Adds the THREAD STATIC variables of a module loaded at run time; every
    /// thread starts with their values from now.
    pub(crate) fn add_thread_statics(&mut self, unit: u32) {
        let unit = &self.units[unit as usize];
        let slots = unit.module.thread_statics.iter();
        for at in slots.map(|slot| unit.statics + *slot as usize).collect::<Vec<_>>() {
            let value = self.read(&self.statics[at]);
            let value = self.clone_value(&value);
            match self.threads.statics.iter().position(|other| *other == at) {
                Some(index) => self.threads.initial[index] = value,
                None => {
                    for index in 0..self.threads.parked.len() {
                        let own = self.clone_value(&value);
                        self.threads.parked[index].1.statics.push(own);
                    }
                    self.threads.statics.push(at);
                    self.threads.initial.push(value);
                }
            }
        }
    }

    // ----- starting and ending -------------------------------------------

    /// The calling thread becomes the main one of several.
    fn become_threaded(&mut self) -> Arc<Scheduler> {
        if let Some(scheduler) = &self.threads.scheduler {
            return Arc::clone(scheduler);
        }
        let target = std::ptr::from_mut(self) as usize;
        let scheduler = Scheduler::new(MAIN, target, switch);
        threads::enter(&scheduler, MAIN, &self.threads.current.quit);
        self.threads.scheduler = Some(Arc::clone(&scheduler));
        self.polls = 1;
        scheduler
    }

    /// The memvars a new thread gets: public ones first.
    fn inherited(&mut self, attributes: i64) -> (Vec<(u32, Vec<CellRef>)>, Vec<u32>) {
        let mut memvars: Vec<(u32, Vec<CellRef>)> = Vec::new();
        let mut privates = Vec::new();
        for symbol in self.threads.named.clone() {
            let cells = &self.symbols[symbol as usize].memvar;
            let Some(&last) = cells.last() else {
                continue;
            };
            let hidden = self.privates.iter().filter(|p| **p == symbol).count();
            let public = (cells.len() > hidden).then(|| cells[0]);
            let mut given = Vec::new();
            if attributes & attribute::INHERIT_PUBLIC != 0 {
                given.extend(public);
            }
            if attributes & attribute::INHERIT_PRIVATE != 0 && hidden > 0 {
                given.push(last);
                privates.push(symbol);
            }
            if attributes & attribute::MEMVARS_COPY != 0 {
                for cell in &mut given {
                    let value = self.heap.cell(*cell).clone();
                    *cell = self.heap.new_cell(value);
                }
            }
            if !given.is_empty() {
                memvars.push((symbol, given));
            }
        }
        (memvars, privates)
    }

    /// Starts a thread; `stack` holds the block or the object, if any, and
    /// the arguments.
    fn spawn(
        &mut self,
        attributes: i64,
        start: Start,
        stack: Vec<Value>,
        out: &mut dyn Write,
    ) -> Value {
        let scheduler = self.become_threaded();
        self.threads.last_id += 1;
        let id = self.threads.last_id;
        let thread = Thread::new(id);
        let (memvars, privates) = self.inherited(attributes);
        let mut statics = Vec::with_capacity(self.threads.initial.len());
        for value in self.threads.initial.clone() {
            statics.push(self.clone_value(&value));
        }
        let state = ThreadState {
            ret: Value::Nil,
            stack,
            frames: Vec::new(),
            privates,
            handlers: Vec::new(),
            pending: Vec::new(),
            error_block: self.default_error_block.clone(),
            stack_end: StackEnd::default(),
            overflow: false,
            overflowing: false,
            keying: Vec::new(),
            reporting: false,
            launches: 0,
            probes: 0,
            settings: self.settings.clone(),
            enums: Vec::new(),
            areas: self.areas.for_new_thread(),
            db_native: None,
            db_args: (0, 0),
            opening: None,
            term: term::State::new(),
            thread: Rc::clone(&thread),
            memvars,
            statics,
        };
        self.threads.parked.push((id, Box::new(state)));
        self.threads.active.push(Rc::clone(&thread));

        // SAFETY: only taken apart to cross the thread; `run()`, which owns
        // both, waits for the thread.
        let [out, out_table] = unsafe { std::mem::transmute::<*mut dyn Write, [usize; 2]>(out) };
        let addresses = Addresses {
            vm: std::ptr::from_mut(self) as usize,
            out,
            out_table,
            tables: Rc::into_raw(threads::shared_tables()) as usize,
        };
        let tables = addresses.tables;
        let search = rharbour_runtime::fs::search_state();
        let quit = Arc::clone(&thread.quit);
        let started = std::thread::Builder::new()
            .name(format!("thread {id}"))
            .stack_size(THREAD_STACK)
            .spawn(move || {
                let body = std::panic::AssertUnwindSafe(|| {
                    rharbour_runtime::fs::set_search_state(search);
                    threads::enter(&scheduler, id, &quit);
                    run_thread(addresses, start);
                    threads::leave();
                });
                // The state of the program is unknown and the lock is held.
                if std::panic::catch_unwind(body).is_err() {
                    std::process::exit(101);
                }
            });
        match started {
            Ok(_) => thread.handle(),
            Err(_) => {
                // SAFETY: from `into_raw()` above, not used by a thread.
                drop(unsafe { Rc::from_raw(tables as *const threads::Tables) });
                self.threads.parked.retain(|(parked, _)| *parked != id);
                self.threads.active.retain(|active| active.id != id);
                thread.active.set(false);
                Value::Nil
            }
        }
    }

    /// The life of a thread, with its state loaded.
    fn thread_body(&mut self, start: Start, out: &mut dyn Write) {
        let thread = Rc::clone(&self.threads.current);
        thread.system_id.set(system_thread());
        self.set_stack_end(THREAD_STACK);
        self.public_getlist();
        let result = self.start_error_system(out).map_err(Fault::from).and_then(|()| {
            let args = self.stack.clone();
            match start {
                Start::Function(symbol) => {
                    let stop = self.frames.len();
                    self.call(symbol, args.len(), out)?;
                    if self.frames.len() > stop {
                        Ok(self.execute(out, stop)?)
                    } else {
                        Ok(self.pop())
                    }
                }
                Start::Block => match args.first() {
                    Some(Value::Block(block)) => Ok(self.call_block(None, *block, &args[1..], out)?),
                    _ => Ok(Value::Nil),
                },
                Start::Method(name) => self.send_message(args[0].clone(), &name, &args[1..], out),
            }
        });
        let result = match result {
            Err(Fault::Error(error, level)) => match self.launch_error(*error, level, out) {
                Ok(_) => Ok(Value::Nil),
                Err(unwind) => Err(Fault::Unwind(unwind)),
            },
            result => result,
        };
        match result {
            Ok(value) => {
                let value = self.read(&value);
                thread.result.replace(value);
            }
            Err(Fault::Unwind(Unwind::Fatal(message))) => {
                self.threads.fatal.get_or_insert(message);
                self.quit_all();
            }
            // QUIT and BREAK end the thread only.
            Err(_) => {}
        }
        // The areas close even if the thread was asked to end meanwhile.
        self.frames.clear();
        self.stack.clear();
        if !self.handlers.is_empty() {
            self.pop_handlers(0);
        }
        self.pending.clear();
        self.threads.inspector = None;
        self.close_databases();
        self.unlock_all();
        let _ = out.flush();
        thread.active.set(false);
        self.threads.active.retain(|other| other.id != thread.id);
        self.threads.ended.retain(|ended| ended.strong_count() > 0);
        self.threads.ended.push(Rc::downgrade(&thread));
        self.threads.wake_watchers();
    }

    /// Asks the other threads to end and waits for them, before the EXIT
    /// procedures of the program (`hb_vmTerminateThreads()`).
    pub(crate) fn end_threads(&mut self, out: &mut dyn Write) {
        self.threads.inspector = None;
        while self.threads.others() {
            self.quit_all();
            self.threads.watchers.push(MAIN);
            // A thread may start another one meanwhile.
            let slice = Instant::now() + MAIN_SLICE;
            self.gt.cancel_request = false;
            self.block(Some(slice), out);
        }
        if self.threads.scheduler.take().is_some() {
            threads::leave();
            self.threads.current.quit.store(false, Ordering::Relaxed);
            self.polls = 1;
        }
    }

    // ----- threads -------------------------------------------------------

    /// hb_threadStart( [nAttributes, …] @Function() | bBlock | cFunction,
    /// [xParam, …] ): the new thread. Variables passed by reference are
    /// shared with it.
    fn thread_start(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let skip = args.iter().take_while(|v| v.is_numeric()).count();
        let attributes =
            args[..skip].iter().filter_map(Value::as_f64).fold(0, |all, n| all | n as i64);
        let raw = self.raw_args();
        let start = match args.get(skip) {
            Some(Value::Block(_)) => Start::Block,
            Some(Value::String(..) | Value::Func(_)) => {
                Start::Function(self.start_function(&args[skip])?)
            }
            _ => return Err(bad_argument("HB_THREADSTART", args)),
        };
        let mut stack = Vec::new();
        if let Start::Block = start {
            stack.push(args[skip].clone());
        }
        stack.extend_from_slice(&raw[skip + 1..]);
        Ok(self.spawn(attributes, start, stack, out))
    }

    /// The symbol of a function given by its name or as `@Name()`; error
    /// 1001 when there is none.
    fn start_function(&mut self, target: &Value) -> Result<u32, Fault> {
        let (symbol, name) = match target {
            Value::Func(id) => (Some(*id), self.symbols[*id as usize].name.to_string()),
            Value::String(name, _) => {
                let upper = upper(name);
                let symbol = self.callable(&upper).then(|| self.symbol(&upper));
                (symbol, String::from_utf8_lossy(name).into_owned())
            }
            _ => (None, String::new()),
        };
        match symbol {
            Some(id) if !matches!(self.symbols[id as usize].target, Target::Undefined) => Ok(id),
            _ => Err(RtError::subst(gen::NOFUNC, 1001, name, &[]).into()),
        }
    }

    /// StartThread( @Function() | bBlock | cFunction, [xParam, …] ) or
    /// StartThread( oObject, cMethod, [xParam, …] ).
    fn start_thread(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let raw = self.raw_args();
        match args {
            [Value::Object(_), method, ..] => {
                let name = match method {
                    Value::String(name, _) => upper(name),
                    Value::Func(id) => self.symbols[*id as usize].name.to_string(),
                    _ => return Err(RtError::arg(1099, "StartThread", &args[..2]).into()),
                };
                let mut stack = vec![args[0].clone()];
                stack.extend_from_slice(&raw[2..]);
                Ok(self.spawn(0, Start::Method(name), stack, out))
            }
            [Value::Block(_), ..] => {
                let mut stack = raw;
                stack[0] = args[0].clone();
                Ok(self.spawn(0, Start::Block, stack, out))
            }
            [target @ (Value::String(..) | Value::Func(_)), ..] => {
                let symbol = self.start_function(target)?;
                Ok(self.spawn(0, Start::Function(symbol), raw[1..].to_vec(), out))
            }
            _ => Err(bad_argument("STARTTHREAD", args)),
        }
    }

    /// The thread given as the first argument.
    fn thread_arg(&self, args: &[Value]) -> Result<Rc<Thread>, Fault> {
        Thread::of(args.first()).ok_or_else(|| {
            let name = self.db_native.as_deref().unwrap_or_default();
            bad_argument(name, args)
        })
    }

    fn thread_or_self(&self, args: &[Value]) -> Result<Rc<Thread>, Fault> {
        match args.first() {
            None => Ok(Rc::clone(&self.threads.current)),
            _ => self.thread_arg(args),
        }
    }

    /// hb_threadSelf(): the running thread.
    fn thread_self(&mut self, _: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        Ok(self.threads.current.handle())
    }

    /// hb_threadID( [pThread] ): its number, 1 for the main thread.
    fn thread_id(&mut self, args: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        Ok(Value::int_put(i64::from(self.thread_or_self(args)?.id)))
    }

    /// hb_threadIsMain( [pThread] ).
    fn thread_is_main(&mut self, args: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        Ok(Value::Logical(self.thread_or_self(args)?.id == MAIN))
    }

    /// GetSystemThreadId( [pThread] ): its number in the operating system.
    fn system_thread_id(&mut self, args: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        let thread = self.thread_or_self(args)?;
        if thread.id == self.threads.current.id {
            thread.system_id.set(system_thread());
        }
        Ok(Value::int_put(thread.system_id.get() as i64))
    }

    /// Waits until `count` of the threads have ended; how many have, or
    /// the position of the first one when only one is waited for.
    fn wait_threads(
        &mut self,
        wanted: &[Rc<Thread>],
        all: bool,
        until: Option<Instant>,
        out: &mut dyn Write,
    ) -> usize {
        loop {
            let ended = wanted.iter().filter(|t| !t.active.get()).count();
            if all && (ended == wanted.len()) {
                return ended;
            }
            let first = wanted.iter().position(|t| !t.active.get()).map_or(0, |i| i + 1);
            let result = if all { ended } else { first };
            if (!all && first > 0) || until.is_some_and(|end| Instant::now() >= end) {
                return result;
            }
            if !self.watch(until, out) {
                return result;
            }
        }
    }

    /// hb_threadJoin( pThread, [@xResult] ): waits for the end of the
    /// thread and takes what its function returned. False for a thread
    /// joined or detached before.
    fn thread_join(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let thread = self.thread_arg(args)?;
        if !thread.joinable.get() || thread.id == self.threads.current.id {
            return Ok(Value::Logical(false));
        }
        self.wait_threads(std::slice::from_ref(&thread), true, None, out);
        if thread.active.get() {
            return Ok(Value::Logical(false));
        }
        let joined = thread.joinable.replace(false);
        if joined {
            let result = thread.result.replace(Value::Nil);
            self.set_ref_arg(1, result);
        }
        Ok(Value::Logical(joined))
    }

    /// JoinThread( pThread ) of xHarbour; the result of the function goes
    /// into a second argument passed by reference, as in Harbour.
    fn join_thread(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        self.thread_join(args, out)
    }

    /// hb_threadDetach( pThread ): nobody will wait for the thread.
    fn thread_detach(&mut self, args: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        Ok(Value::Logical(self.thread_arg(args)?.joinable.replace(false)))
    }

    /// hb_threadQuitRequest( pThread ): asks the thread to QUIT; false when
    /// it has ended.
    fn thread_quit_request(&mut self, args: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        let thread = self.thread_arg(args)?;
        let active = thread.active.get();
        if active {
            self.threads.request_quit(&thread);
            self.polls = 1;
        }
        Ok(Value::Logical(active))
    }

    /// KillThread( pThread ).
    fn kill_thread(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        self.thread_quit_request(args, out)?;
        Ok(Value::Nil)
    }

    /// StopThread( pThread ): asks the thread to end and waits for it.
    fn stop_thread(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        self.thread_quit_request(args, out)?;
        self.thread_join(args, out)?;
        Ok(Value::Nil)
    }

    /// hb_threadWait( pThread | aThreads, [nTimeOut], [lAll] ): waits until
    /// one of the threads ends and gives its position, or with `lAll`
    /// until all do and gives how many have; 0 after the timeout.
    fn thread_wait(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let wanted = match args.first() {
            Some(Value::Array(list)) => {
                let items = self.heap.items(*list).to_vec();
                let threads: Option<Vec<_>> = items.iter().map(|v| Thread::of(Some(v))).collect();
                threads.ok_or_else(|| bad_argument("HB_THREADWAIT", args))?
            }
            _ => vec![self.thread_arg(args)?],
        };
        if wanted.is_empty() {
            return Ok(Value::int_put(0));
        }
        let all = matches!(args.get(2), Some(Value::Logical(true)));
        let count = self.wait_threads(&wanted, all, timeout(args.get(1)), out);
        Ok(Value::int_put(count as i64))
    }

    /// hb_threadWaitForAll(): the main thread waits for all others.
    fn thread_wait_for_all(&mut self, _: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        while self.threads.current.id == MAIN && self.threads.others() {
            if !self.watch(None, out) {
                break;
            }
        }
        Ok(Value::Nil)
    }

    /// hb_threadTerminateAll(): the main thread asks all others to end and
    /// waits for them.
    fn thread_terminate_all(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        if self.threads.current.id == MAIN {
            self.quit_all();
        }
        self.thread_wait_for_all(args, out)
    }

    /// `__vmCountThreads()`: threads that have not ended.
    fn thread_count(&mut self, _: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        Ok(Value::int_put(self.threads.active.len() as i64))
    }

    /// IsSameThread( pThread1, [pThread2] ): the running thread without the
    /// second one; false for ended threads.
    fn is_same_thread(&mut self, args: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        let first = self.thread_arg(args)?;
        let second = match args.get(1) {
            None | Some(Value::Nil) => Rc::clone(&self.threads.current),
            other => Thread::of(other).ok_or_else(|| bad_argument("ISSAMETHREAD", args))?,
        };
        Ok(Value::Logical(first.id == second.id && first.active.get()))
    }

    /// IsValidThread( xValue ): whether it is a thread that has not ended.
    fn is_valid_thread(&mut self, args: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        Ok(Value::Logical(Thread::of(args.first()).is_some_and(|t| t.active.get())))
    }

    /// ThreadInspect(): the other threads stand still.
    fn thread_inspect(&mut self, _: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        if self.threads.scheduler.is_some() && self.threads.inspector.is_none() {
            self.threads.inspector = Some(threads::Hold::new());
        }
        Ok(Value::Nil)
    }

    /// ThreadInspectEnd(): the other threads go on.
    fn thread_inspect_end(&mut self, _: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        self.threads.inspector = None;
        Ok(Value::Nil)
    }

    fn thread_is_inspector(&mut self, _: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        Ok(Value::Logical(self.threads.inspector.is_some()))
    }

    /// ThreadIdleFence( [lNew] ): the old value, which is only kept.
    fn thread_idle_fence(&mut self, args: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        let old = self.threads.idle_fence;
        if let [Value::Logical(new)] = args {
            self.threads.idle_fence = *new;
        }
        Ok(Value::Logical(old))
    }

    fn nothing(&mut self, _: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        Ok(Value::Nil)
    }

    /// hb_mtvm(): threads are available.
    fn mt_vm(&mut self, _: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        Ok(Value::Logical(true))
    }

    /// hb_threadOnce( @xOnce, [bAction] ): when `xOnce` is NIL, evaluates the
    /// block and sets it to .T.; tells whether this was the first call.
    /// Another thread waits until the block has ended.
    fn thread_once(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let raw = self.raw_args();
        let state = args.first().unwrap_or(&Value::Nil);
        if !matches!(raw.first(), Some(Value::Ref(_))) || !matches!(state, Value::Nil | Value::Logical(_)) {
            return Err(bad_argument("HB_THREADONCE", args));
        }
        if matches!(state, Value::Logical(true)) {
            return Ok(Value::Logical(false));
        }
        let once = match &self.threads.once {
            Some(once) => Rc::clone(once),
            None => {
                let once = self.new_mutex();
                self.threads.once = Some(Rc::clone(&once));
                once
            }
        };
        if !self.take_mutex(&once, None, out) {
            return Ok(Value::Logical(false));
        }
        let first = self.read(&raw[0]) == Value::Nil;
        let mut result = Ok(Value::Nil);
        if first {
            if let Some(Value::Block(block)) = args.get(1) {
                self.set_ref_arg(0, Value::Logical(false));
                result = self.call_block(None, *block, &[], out);
            }
            if result.is_ok() {
                self.set_ref_arg(0, Value::Logical(true));
            }
        }
        self.release_mutex(&once);
        result?;
        Ok(Value::Logical(first))
    }

    /// hb_threadOnceInit( @xItem, xValue ): sets a variable that is NIL.
    fn thread_once_init(&mut self, args: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        match (self.raw_args().as_slice(), args) {
            ([Value::Ref(_), given, ..], [old, new, ..]) if !matches!(given, Value::Ref(_)) => {
                let first = *old == Value::Nil && *new != Value::Nil;
                if first {
                    self.set_ref_arg(0, new.clone());
                }
                Ok(Value::Logical(first))
            }
            _ => Err(bad_argument("HB_THREADONCEINIT", args)),
        }
    }

    // ----- mutexes -------------------------------------------------------

    pub(crate) fn new_mutex(&mut self) -> Rc<Mutex> {
        let mutex = Rc::<Mutex>::default();
        // Ended ones leave the list as it grows.
        if self.threads.mutexes.len() == self.threads.mutexes.capacity() {
            self.threads.mutexes.retain(|m| m.strong_count() > 0);
        }
        self.threads.mutexes.push(Rc::downgrade(&mutex));
        mutex
    }

    /// Locks a mutex, waiting while another thread has it. False after the
    /// deadline or when the thread has to end.
    pub(crate) fn take_mutex(&mut self, mutex: &Mutex, until: Option<Instant>, out: &mut dyn Write) -> bool {
        let me = self.threads.current.id;
        if mutex.owner.get() == Some(me) {
            mutex.count.set(mutex.count.get() + 1);
            return true;
        }
        let mut waiting = false;
        loop {
            // An unlock may have given it to this thread already.
            if mutex.owner.get() == Some(me) {
                return true;
            }
            if mutex.owner.get().is_none() {
                mutex.owner.set(Some(me));
                mutex.count.set(1);
                break;
            }
            let expired = until.is_some_and(|end| Instant::now() >= end);
            if expired || self.stopped() {
                mutex.lockers.borrow_mut().retain(|l| l.thread != me);
                return false;
            }
            let mut lockers = mutex.lockers.borrow_mut();
            if waiting {
                lockers.iter_mut().filter(|l| l.thread == me).for_each(|l| l.missed = true);
            } else {
                lockers.push_back(Locker { thread: me, missed: false });
                waiting = true;
            }
            drop(lockers);
            self.block(until, out);
        }
        if waiting {
            mutex.lockers.borrow_mut().retain(|l| l.thread != me);
        }
        true
    }

    /// Unlocks a mutex once; false when the running thread does not have
    /// it.
    pub(crate) fn release_mutex(&mut self, mutex: &Mutex) -> bool {
        if mutex.owner.get() != Some(self.threads.current.id) {
            return false;
        }
        mutex.count.set(mutex.count.get() - 1);
        if mutex.count.get() == 0 {
            self.set_free(mutex);
        }
        true
    }

    fn set_free(&mut self, mutex: &Mutex) {
        mutex.owner.set(None);
        let mut lockers = mutex.lockers.borrow_mut();
        let Some(next) = lockers.front() else {
            return;
        };
        let thread = next.thread;
        if next.missed {
            lockers.pop_front();
            mutex.owner.set(Some(thread));
            mutex.count.set(1);
        }
        self.threads.wake(thread);
    }

    /// Unlocks all mutexes of the thread, which ends.
    fn unlock_all(&mut self) {
        let me = Some(self.threads.current.id);
        let held: Vec<_> = self.threads.mutexes.iter().filter_map(Weak::upgrade).collect();
        for mutex in held.iter().filter(|m| m.owner.get() == me) {
            mutex.count.set(0);
            self.set_free(mutex);
        }
    }

    fn mutex_arg(&self, args: &[Value]) -> Result<Rc<Mutex>, Fault> {
        Mutex::of(args.first()).ok_or_else(|| {
            let name = self.db_native.as_deref().unwrap_or_default();
            bad_argument(name, args)
        })
    }

    /// hb_mutexCreate().
    fn mutex_create(&mut self, _: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        Ok(self.new_mutex().handle())
    }

    /// hb_mutexExists( xValue ): whether it is a mutex.
    fn mutex_exists(&mut self, args: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        Ok(Value::Logical(Mutex::of(args.first()).is_some()))
    }

    /// hb_mutexLock( pMutex, [nTimeOut] ): the timeout is in seconds; the
    /// thread that has the mutex may lock it again.
    fn mutex_lock(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let mutex = self.mutex_arg(args)?;
        Ok(Value::Logical(self.take_mutex(&mutex, timeout(args.get(1)), out)))
    }

    /// hb_mutexTryLock( pMutex ): does not wait.
    fn mutex_try_lock(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let mutex = self.mutex_arg(args)?;
        Ok(Value::Logical(self.take_mutex(&mutex, Some(Instant::now()), out)))
    }

    /// hb_mutexTimeOutLock( pMutex, nTimeOut ): in milliseconds.
    fn mutex_timeout_lock(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let mutex = self.mutex_arg(args)?;
        let wait = args.get(1).and_then(Value::as_f64).unwrap_or(0.0);
        Ok(Value::Logical(self.take_mutex(&mutex, Some(deadline(wait / 1000.0)), out)))
    }

    /// hb_mutexUnlock( pMutex ): false when the thread does not have it.
    fn mutex_unlock(&mut self, args: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        let mutex = self.mutex_arg(args)?;
        Ok(Value::Logical(self.release_mutex(&mutex)))
    }

    /// Gives an event to the first thread that waits for one, else to the
    /// queue.
    fn post(&mut self, mutex: &Mutex, value: Value) {
        let waiter = mutex.waiters.borrow_mut().pop_front();
        match waiter {
            Some(thread) => {
                thread.event.replace(Some(value));
                self.threads.wake(thread.id);
            }
            None => mutex.events.borrow_mut().push_back(value),
        }
    }

    /// hb_mutexNotify( pMutex, [xValue] ): one waiting thread gets the
    /// value, or the next one that waits.
    fn mutex_notify(&mut self, args: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        let mutex = self.mutex_arg(args)?;
        self.post(&mutex, args.get(1).cloned().unwrap_or(Value::Nil));
        Ok(Value::Nil)
    }

    /// hb_mutexNotifyAll( pMutex, [xValue] ): all threads waiting now get
    /// the value.
    fn mutex_notify_all(&mut self, args: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        let mutex = self.mutex_arg(args)?;
        let waiting = mutex.waiters.borrow().len();
        for _ in 0..waiting {
            self.post(&mutex, args.get(1).cloned().unwrap_or(Value::Nil));
        }
        Ok(Value::Nil)
    }

    fn notify(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        self.mutex_notify(args, out)
    }

    fn notify_all(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        self.mutex_notify_all(args, out)
    }

    /// Waits for an event of the mutex. The thread gives up its lock of the
    /// mutex meanwhile, and those of SYNC methods.
    fn next_event(
        &mut self,
        mutex: &Rc<Mutex>,
        now: bool,
        until: Option<Instant>,
        out: &mut dyn Write,
    ) -> Option<Value> {
        if now {
            mutex.events.borrow_mut().clear();
        }
        if let Some(value) = mutex.events.borrow_mut().pop_front() {
            return Some(value);
        }
        let me = Rc::clone(&self.threads.current);
        let mut held: Vec<(Rc<Mutex>, u32)> = Vec::new();
        let sync = self.handlers.iter().filter_map(|h| match &h.kind {
            HandlerKind::Sync { lock, class: true } => Some(Rc::clone(lock)),
            _ => None,
        });
        for lock in std::iter::once(Rc::clone(mutex)).chain(sync.collect::<Vec<_>>()) {
            if lock.owner.get() == Some(me.id) {
                held.push((Rc::clone(&lock), lock.count.replace(0)));
                self.set_free(&lock);
            }
        }
        me.event.replace(None);
        mutex.waiters.borrow_mut().push_back(Rc::clone(&me));
        let value = loop {
            if let Some(value) = me.event.take() {
                break Some(value);
            }
            if until.is_some_and(|end| Instant::now() >= end) || self.stopped() {
                mutex.waiters.borrow_mut().retain(|w| w.id != me.id);
                break None;
            }
            self.block(until, out);
        };
        // The value stays rooted while the locks are taken back.
        me.event.replace(value);
        for (lock, count) in held {
            if self.take_mutex(&lock, None, out) {
                lock.count.set(count);
            }
        }
        me.event.take()
    }

    fn subscribe_value(&mut self, args: &[Value], now: bool, out: &mut dyn Write) -> Result<Value, Fault> {
        let mutex = self.mutex_arg(args)?;
        let event = self.next_event(&mutex, now, timeout(args.get(1)), out);
        let found = event.is_some();
        if let Some(value) = event {
            self.set_ref_arg(2, value);
        }
        Ok(Value::Logical(found))
    }

    /// hb_mutexSubscribe( pMutex, [nTimeOut], [@xValue] ): waits for an
    /// event, at most `nTimeOut` seconds.
    fn mutex_subscribe(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        self.subscribe_value(args, false, out)
    }

    /// hb_mutexSubscribeNow(): the same without the events queued before.
    fn mutex_subscribe_now(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        self.subscribe_value(args, true, out)
    }

    fn subscribe_xharbour(&mut self, args: &[Value], now: bool, out: &mut dyn Write) -> Result<Value, Fault> {
        let mutex = Mutex::of(args.first())
            .filter(|_| args.len() <= 3)
            .ok_or_else(|| bad_argument("SUBSCRIBE", &args[..args.len().min(3)]))?;
        let wait = args.get(1).and_then(Value::as_f64).map(|ms| deadline(ms / 1000.0));
        let event = self.next_event(&mutex, now, wait, out);
        self.set_ref_arg(2, Value::Logical(event.is_some()));
        Ok(event.unwrap_or(Value::Nil))
    }

    /// Subscribe( pMutex, [nTimeOut], [@lSubscribed] ) of xHarbour: gives
    /// the value; the timeout is in milliseconds.
    fn subscribe(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        self.subscribe_xharbour(args, false, out)
    }

    fn subscribe_now(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        self.subscribe_xharbour(args, true, out)
    }

    /// hb_mutexEval( pMutex, bBlock | @Function(), [xParam, …] ): calls it
    /// with the mutex locked.
    fn mutex_eval(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let mutex = self.mutex_arg(args)?;
        let raw = self.raw_args();
        let target = args.get(1);
        if !matches!(target, Some(Value::Block(_) | Value::Func(_))) {
            return Err(bad_argument("HB_MUTEXEVAL", args));
        }
        if !self.take_mutex(&mutex, None, out) {
            return Ok(Value::Nil);
        }
        let result = match target {
            Some(Value::Block(block)) => {
                self.call_block(None, *block, &raw[2..], out).map_err(Fault::from)
            }
            Some(Value::Func(id)) => {
                let name = self.symbols[*id as usize].name.clone();
                self.call_named(&name, &raw[2..], out)
            }
            _ => Ok(Value::Nil),
        };
        self.release_mutex(&mutex);
        result
    }

    /// hb_mutexQueueInfo( pMutex, [@nWaiters], [@nEvents] ).
    fn mutex_queue_info(&mut self, args: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        let mutex = self.mutex_arg(args)?;
        let (waiters, events) = (mutex.waiters.borrow().len(), mutex.events.borrow().len());
        self.set_ref_arg(1, Value::int_put(waiters as i64));
        self.set_ref_arg(2, Value::int_put(events as i64));
        Ok(Value::Logical(true))
    }

    // ----- CRITICAL functions and SYNC methods ---------------------------

    /// Locks `lock` until the running function ends.
    fn lock_frame(&mut self, lock: Rc<Mutex>, class: bool, out: &mut dyn Write) {
        if self.take_mutex(&lock, None, out) {
            self.handlers.push(Handler {
                depth: self.frames.len(),
                stack: self.stack.len(),
                kind: HandlerKind::Sync { lock, class },
            });
        }
    }

    /// The first statement of a CRITICAL function: one thread at a time
    /// runs it.
    fn critical(&mut self, _: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let frame = self.frames.last().expect("frame");
        let key = (frame.unit, frame.func);
        let lock = match self.threads.critical.get(&key) {
            Some(lock) => Rc::clone(lock),
            None => {
                let lock = self.new_mutex();
                self.threads.critical.insert(key, Rc::clone(&lock));
                lock
            }
        };
        self.lock_frame(lock, false, out);
        Ok(Value::Nil)
    }

    /// A SYNC method was entered: one thread at a time runs the SYNC
    /// methods of a class.
    pub(crate) fn enter_sync(&mut self, class: u16, out: &mut dyn Write) {
        let lock = self.class_lock(class);
        self.lock_frame(lock, true, out);
    }

    /// Evaluates the block of an INLINE SYNC method.
    pub(crate) fn sync_block(
        &mut self,
        class: u16,
        name: Option<Rc<str>>,
        block: BlockRef,
        args: &[Value],
        out: &mut dyn Write,
    ) -> Result<Value, Unwind> {
        let lock = self.class_lock(class);
        let locked = self.take_mutex(&lock, None, out);
        let result = self.call_block(name, block, args, out);
        if locked {
            self.release_mutex(&lock);
        }
        result
    }

    fn class_lock(&mut self, class: u16) -> Rc<Mutex> {
        match self.threads.classes.get(&class) {
            Some(lock) => Rc::clone(lock),
            None => {
                let lock = self.new_mutex();
                self.threads.classes.insert(class, Rc::clone(&lock));
                lock
            }
        }
    }

    /// Sets where the native stack of the calling thread ends.
    pub(crate) fn set_stack_end(&mut self, size: usize) {
        let left = |part| stack_address().saturating_sub(size - size / part);
        self.stack_end = StackEnd { soft: left(4), hard: left(16) };
    }
}

/// Runs a new thread, which has the program lock and its state loaded.
fn run_thread(addresses: Addresses, start: Start) {
    // SAFETY: `run()` owns the machine and the output and waits for this
    // thread; the program lock keeps the others out.
    let vm = unsafe { &mut *(addresses.vm as *mut Vm) };
    let out: &mut dyn Write = unsafe {
        &mut *std::mem::transmute::<[usize; 2], *mut dyn Write>([addresses.out, addresses.out_table])
    };
    // SAFETY: from `Rc::into_raw()` in `spawn()`.
    let tables = unsafe { Rc::from_raw(addresses.tables as *const threads::Tables) };
    threads::set_shared_tables(tables);
    vm.thread_body(start, out);
    threads::set_shared_tables(threads::Shared::default());
}
