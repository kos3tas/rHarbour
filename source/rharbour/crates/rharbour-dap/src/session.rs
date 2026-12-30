//! The debugged side: breakpoints, stepping and the answers to the editor.
//!
//! Requests arrive in a thread of their own. It sets breakpoints and asks
//! for a pause at any time; everything that needs the VM waits until the
//! program stands still and is answered by the program's thread.

use crate::json::Json;
use crate::object;
use crate::protocol::{read_message, Sender};
use rharbour_source::absolute_path;
use rharbour_vm::debug::{Arrival, Container, Debugger, Flow, Position, Step, Steps, Variable};
use rharbour_vm::Vm;
use std::collections::{BTreeSet, HashMap};
use std::io::{self, BufReader, Write};
use std::net::TcpStream;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

/// The first event of the program tells the adapter who connected.
pub(crate) const HELLO: &str = "rharbour/hello";

/// Frame numbers of the editor: those of thread 2 start above this one.
const FRAMES: i64 = 1_000_000;

/// How long a program that should end may take to notice it.
const END_TIME: Duration = Duration::from_secs(5);

/// Arrays with more items are given to the editor in parts.
const PAGED_ITEMS: usize = 100;

#[derive(Clone, Debug, Default, PartialEq)]
struct Breakpoint {
    id: i64,
    condition: Option<String>,
    /// `hitCondition`.
    hits_wanted: Option<String>,
    log: Option<String>,
    hits: u64,
}

/// What the editor asked for.
#[derive(Clone, Debug, Default)]
struct Wishes {
    /// Breakpoints of each source file by line.
    lines: Vec<HashMap<u32, Vec<Breakpoint>>>,
    functions: Vec<(String, Breakpoint)>,
    on_error: bool,
    on_unhandled: bool,
    pause: bool,
    quit: bool,
    last_id: i64,
}

struct Shared {
    sender: Sender,
    wishes: Mutex<Wishes>,
    /// The wishes changed.
    attention: Arc<AtomicBool>,
    /// The program stands still and answers requests.
    stopped: AtomicBool,
    /// The threads with their names at the last stop.
    threads: Mutex<Vec<(u32, String)>>,
}

impl Shared {
    fn wishes(&self) -> MutexGuard<'_, Wishes> {
        self.wishes.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// A program connected to the adapter that is not running yet.
pub struct Link {
    shared: Arc<Shared>,
    reader: BufReader<TcpStream>,
    launch: Json,
    invalidates: bool,
}

/// Connects to the adapter; `address` is `host:port/token`.
pub fn connect(address: &str) -> io::Result<Link> {
    let (address, token) = address.split_once('/').unwrap_or((address, ""));
    let stream = TcpStream::connect(address)?;
    stream.set_nodelay(true)?;
    let mut reader = BufReader::new(stream.try_clone()?);
    let sender = Sender::new(stream);
    sender.event(HELLO, object! { "token": token, "process": std::process::id() });
    let first = read_message(&mut reader)?
        .ok_or_else(|| io::Error::other("the debug adapter closed the connection"))?;
    Ok(Link {
        shared: Arc::new(Shared {
            sender,
            wishes: Mutex::default(),
            attention: Arc::default(),
            stopped: AtomicBool::new(false),
            threads: Mutex::new(vec![(1, "Main".to_string())]),
        }),
        reader,
        launch: first.get("launch").clone(),
        invalidates: first
            .get("initialize")
            .get("supportsInvalidatedEvent")
            .is_true(),
    })
}

/// A path as it is compared: links resolved, letter case ignored on
/// Windows.
fn path_key(path: &str) -> String {
    let path = Path::new(path);
    let path = path.canonicalize().unwrap_or_else(|_| absolute_path(path));
    let text = path.to_string_lossy().into_owned();
    if cfg!(windows) {
        let text = text.strip_prefix(r"\\?\").unwrap_or(&text);
        text.replace('/', "\\").to_lowercase()
    } else {
        text
    }
}

/// Tells the adapter how the program ended.
pub struct Ending(Arc<Shared>);

impl Ending {
    pub fn exited(&self, code: i32) {
        self.0.sender.event("exited", object! { "exitCode": code });
    }
}

impl Link {
    /// Waits until the editor has set its breakpoints and connects the
    /// debugger to the VM. `None` when the program should not start.
    pub fn start(self, vm: &mut Vm) -> Option<Ending> {
        let shared = self.shared;
        let (forward, requests) = channel();
        let session = Session {
            shared: shared.clone(),
            requests,
            wishes: Wishes::default(),
            steps: Steps::new(match self.launch.get("stopOnEntry").is_true() {
                true => Step::Entry,
                false => Step::None,
            }),
            inside: Vec::new(),
            error_shown: None,
            error: None,
            invalidates: self.invalidates,
        };
        vm.set_debugger(Box::new(NoDebugger), shared.attention.clone());
        let files: Vec<(String, BTreeSet<u32>)> = vm
            .debug_files()
            .iter()
            .map(|path| path_key(path))
            .zip(vm.debug_lines())
            .collect();
        shared.wishes().lines = vec![HashMap::new(); files.len()];
        let mut receiver = Receiving {
            shared: shared.clone(),
            files,
        };
        let mut reader = self.reader;
        std::thread::spawn(move || {
            while let Ok(Some(mut request)) = read_message(&mut reader) {
                // The adapter keeps the editor's number of the request here.
                let seq = request.get("editorSeq").clone();
                request.set("seq", seq);
                if receiver.receive(&request) && forward.send(request).is_err() {
                    break;
                }
            }
            // The editor is gone.
            receiver.end();
        });
        shared.sender.event("initialized", object! {});
        loop {
            let request = session.requests.recv().ok()?;
            if shared.wishes().quit {
                return None;
            }
            let ready = request.get("command").str() == Some("configurationDone");
            let answer = match ready {
                true => Ok(Json::Null),
                false => Err("the program is not running yet".to_string()),
            };
            shared.sender.respond(&request, answer);
            if ready {
                break;
            }
        }
        // The first line looks at the wishes.
        shared.attention.store(true, Ordering::Relaxed);
        vm.set_debugger(Box::new(session), shared.attention.clone());
        Some(Ending(shared))
    }
}

/// Stands in while the files of the program are asked for.
struct NoDebugger;

impl Debugger for NoDebugger {
    fn line(&mut self, _: &mut Vm, _: Position, _: bool, _: &mut dyn Write) -> Flow {
        Flow::Continue
    }
    fn error(&mut self, _: &mut Vm, _: &str, _: bool, _: &mut dyn Write) -> Flow {
        Flow::Continue
    }
    fn waiting(&mut self, _: &mut Vm, _: bool, _: &mut dyn Write) -> Flow {
        Flow::Continue
    }
}

/// The thread that receives requests.
struct Receiving {
    shared: Arc<Shared>,
    /// Compared path and lines with statements of each source file.
    files: Vec<(String, BTreeSet<u32>)>,
}

impl Receiving {
    /// Handles a request that does not need the VM; `true` hands it over
    /// to the program's thread.
    fn receive(&mut self, request: &Json) -> bool {
        if request.get("type").str() != Some("request") {
            return false;
        }
        let shared = self.shared.clone();
        let arguments = request.get("arguments");
        let answer = match request.get("command").str().unwrap_or("") {
            "setBreakpoints" => Ok(self.set_breakpoints(arguments)),
            "setFunctionBreakpoints" => Ok(self.set_function_breakpoints(arguments)),
            "setExceptionBreakpoints" => {
                let options = arguments.get("filterOptions").items().iter();
                let options = options.map(|option| option.get("filterId"));
                let filters = arguments.get("filters").items().iter().chain(options);
                let filters: Vec<&str> = filters.filter_map(Json::str).collect();
                let mut wishes = shared.wishes();
                wishes.on_error = filters.contains(&"all");
                wishes.on_unhandled = filters.contains(&"unhandled");
                Ok(Json::Null)
            }
            "threads" => {
                let threads = shared.threads.lock().unwrap_or_else(|e| e.into_inner());
                let list = threads.iter().map(|(id, name)| {
                    object! { "id": i64::from(*id), "name": name.as_str() }
                });
                Ok(object! { "threads": list.collect::<Vec<Json>>() })
            }
            "pause" => {
                shared.wishes().pause = !shared.stopped.load(Ordering::SeqCst);
                Ok(Json::Null)
            }
            "terminate" | "disconnect" => {
                shared.sender.respond(request, Ok(Json::Null));
                self.end();
                // Wakes a program that stands still.
                return true;
            }
            "configurationDone" => return true,
            "continue" | "next" | "stepIn" | "stepOut"
                if shared.stopped.swap(false, Ordering::SeqCst) =>
            {
                return true
            }
            _ if shared.stopped.load(Ordering::SeqCst) => return true,
            _ => Err("the program is running".to_string()),
        };
        shared.attention.store(true, Ordering::Relaxed);
        shared.sender.respond(request, answer);
        false
    }

    /// Asks the program to end, and ends it when it does not listen.
    fn end(&self) {
        self.shared.wishes().quit = true;
        self.shared.attention.store(true, Ordering::Relaxed);
        std::thread::spawn(|| {
            std::thread::sleep(END_TIME);
            std::process::exit(1);
        });
    }

    fn breakpoint(wishes: &mut Wishes, wanted: &Json) -> Breakpoint {
        wishes.last_id += 1;
        let text = |name: &str| {
            let text = wanted.get(name).str().map(str::trim);
            text.filter(|t| !t.is_empty()).map(str::to_string)
        };
        Breakpoint {
            id: wishes.last_id,
            condition: text("condition"),
            hits_wanted: text("hitCondition"),
            log: text("logMessage"),
            hits: 0,
        }
    }

    fn set_breakpoints(&mut self, arguments: &Json) -> Json {
        let path = arguments.get("source").get("path").str().unwrap_or("");
        let key = path_key(path);
        let file = self.files.iter().position(|(path, _)| *path == key);
        let mut wishes = self.shared.wishes();
        let mut of_file: HashMap<u32, Vec<Breakpoint>> = HashMap::new();
        let mut answers = Vec::new();
        for wanted in arguments.get("breakpoints").items() {
            let mut breakpoint = Self::breakpoint(&mut wishes, wanted);
            let asked = wanted.get("line").int().unwrap_or(0).max(0) as u32;
            // A line without a statement stands for the next one with one.
            let line = file.and_then(|i| self.files[i].1.range(asked..).next().copied());
            answers.push(match (file, line) {
                (Some(index), Some(line)) => {
                    // The editor sends all breakpoints of a file with every
                    // change; those that stay keep their count of hits.
                    let before = wishes.lines[index].get(&line);
                    let same = before.and_then(|list| {
                        list.iter().find(|b| {
                            (&b.condition, &b.hits_wanted, &b.log)
                                == (&breakpoint.condition, &breakpoint.hits_wanted, &breakpoint.log)
                        })
                    });
                    if let Some(same) = same {
                        breakpoint.id = same.id;
                    }
                    let id = breakpoint.id;
                    of_file.entry(line).or_default().push(breakpoint);
                    object! { "id": id, "verified": true, "line": line }
                }
                (Some(_), None) => object! {
                    "id": breakpoint.id, "verified": false,
                    "message": "There is no statement on this line or below it.",
                },
                (None, _) => object! {
                    "id": breakpoint.id, "verified": false,
                    "message": "The running program does not contain this file.",
                },
            });
        }
        if let Some(index) = file {
            wishes.lines[index] = of_file;
        }
        object! { "breakpoints": answers }
    }

    fn set_function_breakpoints(&mut self, arguments: &Json) -> Json {
        let mut wishes = self.shared.wishes();
        let mut functions = Vec::new();
        let mut answers = Vec::new();
        for wanted in arguments.get("breakpoints").items() {
            let breakpoint = Self::breakpoint(&mut wishes, wanted);
            let name = wanted.get("name").str().unwrap_or("").trim();
            let name = name.trim_end_matches("()").to_ascii_uppercase();
            answers.push(object! { "id": breakpoint.id, "verified": true });
            functions.push((name, breakpoint));
        }
        wishes.functions = functions;
        object! { "breakpoints": answers }
    }
}

/// Why the program stands still.
struct Stop {
    reason: &'static str,
    description: String,
    text: Option<String>,
    breakpoints: Vec<i64>,
}

impl Stop {
    fn new(reason: &'static str, description: &str) -> Self {
        Self {
            reason,
            description: description.to_string(),
            text: None,
            breakpoints: Vec::new(),
        }
    }
}

/// The debugger of the program's thread.
struct Session {
    shared: Arc<Shared>,
    requests: Receiver<Json>,
    /// Copy of the shared wishes.
    wishes: Wishes,
    steps: Steps,
    /// What the `variablesReference` numbers of this stop mean.
    inside: Vec<(u32, Container)>,
    /// The thread whose current error has stopped the program already.
    error_shown: Option<u32>,
    /// Message of the error the program stands at and whether it is
    /// unhandled.
    error: Option<(String, bool)>,
    /// The editor reads the variables again when told so.
    invalidates: bool,
}

/// Whether hit number `hits` satisfies a hit condition: `5` (only the
/// fifth), `>= 5`, `> 5`, `< 5`, `<= 5`, `% 5` (every fifth).
fn hit_matches(condition: &str, hits: u64) -> Option<bool> {
    let digits = condition.find(|c: char| c.is_ascii_digit())?;
    let (operator, number) = condition.split_at(digits);
    let number: u64 = number.trim().parse().ok()?;
    Some(match operator.trim() {
        "" | "=" | "==" => hits == number,
        ">=" => hits >= number,
        ">" => hits > number,
        "<" => hits < number,
        "<=" => hits <= number,
        "%" => number != 0 && hits % number == 0,
        _ => return None,
    })
}

impl Session {
    /// Takes over what the editor asked for; `true` when it wants a pause.
    fn update(&mut self) -> bool {
        if !self.shared.attention.swap(false, Ordering::Relaxed) {
            return false;
        }
        let mut wishes = self.shared.wishes();
        let pause = std::mem::take(&mut wishes.pause);
        let old = std::mem::replace(&mut self.wishes, wishes.clone());
        drop(wishes);
        let hits: HashMap<i64, u64> = old
            .lines
            .iter()
            .flat_map(HashMap::values)
            .flatten()
            .map(|b| (b.id, b.hits))
            .collect();
        let lines = self.wishes.lines.iter_mut().flat_map(HashMap::values_mut);
        for breakpoint in lines.flatten() {
            breakpoint.hits = hits.get(&breakpoint.id).copied().unwrap_or(0);
        }
        pause
    }

    /// Whether the program stops at a breakpoint it has reached.
    fn reached(
        &mut self,
        breakpoint: &mut Breakpoint,
        at: Position,
        vm: &mut Vm,
        out: &mut dyn Write,
    ) -> bool {
        if let Some(condition) = &breakpoint.condition {
            match vm.debug_condition(condition, out) {
                Ok(false) => return false,
                Ok(true) => {}
                Err(error) => {
                    let text = format!("Breakpoint condition `{condition}`: {error}\n");
                    self.shared.sender.output("stderr", &text);
                    return true;
                }
            }
        }
        breakpoint.hits += 1;
        if let Some(condition) = &breakpoint.hits_wanted {
            match hit_matches(condition, breakpoint.hits) {
                Some(true) => {}
                Some(false) => return false,
                None => {
                    let text = format!("Hit condition `{condition}` is not a number with =, >, >=, <, <= or %\n");
                    self.shared.sender.output("stderr", &text);
                }
            }
        }
        let Some(log) = &breakpoint.log else {
            return true;
        };
        let mut text = String::new();
        let mut rest = log.as_str();
        while let Some((before, after)) = rest.split_once('{') {
            text.push_str(before);
            let Some((expression, after)) = after.split_once('}') else {
                text.push('{');
                rest = after;
                break;
            };
            match vm.debug_evaluate(None, expression, false, true, out) {
                Ok(value) if value.kind == "Character" || value.kind == "Memo" => {
                    text.push_str(value.text.trim_matches('"'));
                }
                Ok(value) => text.push_str(&value.text),
                Err(error) => text.push_str(&format!("<{error}>")),
            }
            rest = after;
        }
        text.push_str(rest);
        text.push('\n');
        let path = vm.debug_files()[at.file as usize].clone();
        self.shared.sender.event(
            "output",
            object! {
                "category": "console", "output": text,
                "source": source(&path), "line": at.line,
            },
        );
        false
    }

    /// Numbers of the breakpoints at a line that stop the program.
    fn breakpoints(&mut self, at: Position, vm: &mut Vm, out: &mut dyn Write) -> Vec<i64> {
        let mut stopping = Vec::new();
        let file = at.file as usize;
        let at_line = self.wishes.lines.get_mut(file).and_then(|l| l.remove(&at.line));
        if let Some(mut list) = at_line {
            for breakpoint in &mut list {
                if self.reached(breakpoint, at, vm, out) {
                    stopping.push(breakpoint.id);
                }
            }
            self.wishes.lines[file].insert(at.line, list);
        }
        if !self.wishes.functions.is_empty() {
            if let Some(names) = vm.debug_entered(at) {
                let mut functions = std::mem::take(&mut self.wishes.functions);
                for (name, breakpoint) in &mut functions {
                    if names.contains(name) && self.reached(breakpoint, at, vm, out) {
                        stopping.push(breakpoint.id);
                    }
                }
                self.wishes.functions = functions;
            }
        }
        stopping
    }

    /// Holds the program and answers requests until it goes on.
    fn stop(&mut self, stop: Stop, vm: &mut Vm, out: &mut dyn Write) -> Flow {
        let thread = vm.debug_thread();
        self.steps.go(Step::None, thread);
        self.inside.clear();
        let threads = vm.debug_threads(out);
        *self.shared.threads.lock().unwrap_or_else(|e| e.into_inner()) = threads;
        vm.debug_show_screen(out);
        self.shared.stopped.store(true, Ordering::SeqCst);
        let ids: Vec<Json> = stop.breakpoints.into_iter().map(Json::from).collect();
        let mut body = object! {
            "reason": stop.reason,
            "description": stop.description,
            "threadId": i64::from(thread),
            "allThreadsStopped": true,
        };
        if let Some(text) = stop.text {
            body.set("text", text);
        }
        if !ids.is_empty() {
            body.set("hitBreakpointIds", ids);
        }
        self.shared.sender.event("stopped", body);
        loop {
            let Ok(request) = self.requests.recv() else {
                return Flow::Quit;
            };
            if self.shared.wishes().quit {
                return Flow::Quit;
            }
            // The thread the request is about.
            let about = self.thread_of(&request).unwrap_or(thread);
            let depth = vm.debug_in_thread(about, out, |vm, _| vm.debug_depth()).unwrap_or(0);
            let step = match request.get("command").str().unwrap_or("") {
                "continue" => Some(Step::None),
                "next" => Some(Step::Over(depth)),
                "stepIn" => Some(Step::In),
                "stepOut" => Some(Step::Out(depth)),
                _ => None,
            };
            if let Some(step) = step {
                self.steps.go(step, about);
                self.error = None;
                let body = object! { "allThreadsContinued": true };
                self.shared.sender.respond(&request, Ok(body));
                return Flow::Continue;
            }
            let answer = vm.debug_in_thread(about, out, |vm, out| self.answer(&request, vm, out));
            let answer = answer.unwrap_or_else(|| Err("the thread has ended".to_string()));
            self.shared.sender.respond(&request, answer);
            // An evaluated function may have drawn something.
            vm.debug_show_screen(out);
        }
    }

    fn thread_of(&self, request: &Json) -> Option<u32> {
        let arguments = request.get("arguments");
        let number = |name: &str| arguments.get(name).int().filter(|id| *id > 0);
        if let Some(frame) = number("frameId") {
            return u32::try_from((frame - 1) / FRAMES + 1).ok();
        }
        if let Some(reference) = number("variablesReference") {
            let index = usize::try_from(reference - 1).ok()?;
            return self.inside.get(index).map(|(thread, _)| *thread);
        }
        number("threadId").and_then(|id| u32::try_from(id).ok())
    }

    fn answer(
        &mut self,
        request: &Json,
        vm: &mut Vm,
        out: &mut dyn Write,
    ) -> Result<Json, String> {
        let arguments = request.get("arguments");
        // Frame numbers start at 1: 0 may mean none.
        let frame_of = |json: &Json| {
            let id = json.get("frameId").int()?;
            usize::try_from((id - 1) % FRAMES).ok()
        };
        match request.get("command").str().unwrap_or("") {
            "stackTrace" => Ok(stack_trace(vm, arguments)),
            "scopes" => {
                let frame = frame_of(arguments).ok_or("no such frame")?;
                Ok(self.scopes(frame, vm))
            }
            "variables" => {
                let container = self.container(arguments)?;
                let start = arguments.get("start").int().unwrap_or(0).max(0) as usize;
                let count = arguments.get("count").int().unwrap_or(0);
                let count = usize::try_from(count).ok().filter(|n| *n > 0);
                // Only arrays have numbered items.
                let list = match arguments.get("filter").str() {
                    Some("named") if vm.debug_is_array(&container) => Vec::new(),
                    _ => vm.debug_inside(&container, start, count, out),
                };
                let list = list.into_iter().map(|v| {
                    let mut json = self.value(&v, "value", vm);
                    json.set("name", v.name);
                    json.set("evaluateName", v.expression);
                    json
                });
                Ok(object! { "variables": list.collect::<Vec<Json>>() })
            }
            "setVariable" => {
                let container = self.container(arguments)?;
                let name = arguments.get("name").str().unwrap_or("");
                let text = arguments.get("value").str().unwrap_or("");
                let frame = match &container {
                    Container::Locals(frame) | Container::Statics(frame) => Some(*frame),
                    _ => None,
                };
                let value = vm.debug_assign(&container, name, frame, text, out)?;
                Ok(self.value(&value, "value", vm))
            }
            "evaluate" | "setExpression" => {
                let mut text = arguments.get("expression").str().unwrap_or("").trim().to_string();
                let setting = arguments.get("value").str();
                if let Some(value) = setting {
                    text = format!("{text} := {value}");
                }
                // `? expression` and `:= ` habits of the old debuggers.
                let text = text.trim_start_matches('?').trim();
                if text.is_empty() {
                    return Ok(object! { "result": "", "variablesReference": 0 });
                }
                let context = arguments.get("context").str().unwrap_or("");
                let full = matches!(context, "repl" | "clipboard");
                let frame = frame_of(arguments);
                let value = vm.debug_evaluate(frame, text, context == "hover", full, out)?;
                if self.invalidates && context == "repl" {
                    let areas = vec![Json::from("variables")];
                    let thread = i64::from(vm.debug_thread());
                    let body = object! { "areas": areas, "threadId": thread };
                    self.shared.sender.event("invalidated", body);
                }
                let name = if setting.is_some() { "value" } else { "result" };
                Ok(self.value(&value, name, vm))
            }
            "exceptionInfo" => {
                let (text, unhandled) = self.error.clone().ok_or("there is no error")?;
                let id = text
                    .strip_prefix("Error ")
                    .and_then(|t| t.split_whitespace().next())
                    .unwrap_or("Error");
                Ok(object! {
                    "exceptionId": id, "description": text.as_str(),
                    "breakMode": if unhandled { "unhandled" } else { "always" },
                })
            }
            other => Err(format!("`{other}` is not supported")),
        }
    }

    fn container(&self, arguments: &Json) -> Result<Container, String> {
        let number = arguments.get("variablesReference").int().unwrap_or(0);
        usize::try_from(number - 1)
            .ok()
            .and_then(|i| self.inside.get(i))
            .map(|(_, container)| container.clone())
            .ok_or_else(|| "the value is not available any more".to_string())
    }

    fn reference(&mut self, container: Container, vm: &Vm) -> usize {
        self.inside.push((vm.debug_thread(), container));
        self.inside.len()
    }

    /// A value for the editor with its text in member `name`.
    fn value(&mut self, variable: &Variable, name: &str, vm: &Vm) -> Json {
        let reference = match &variable.inside {
            Some(container) => self.reference(container.clone(), vm),
            None => 0,
        };
        let mut json = object! {
            "type": variable.kind.as_str(), "variablesReference": reference,
        };
        json.set(name, variable.text.as_str());
        if let Some(items) = variable.items.filter(|items| *items > PAGED_ITEMS) {
            json.set("indexedVariables", items);
        }
        json
    }

    fn scopes(&mut self, frame: usize, vm: &Vm) -> Json {
        let mut scopes = Vec::new();
        let mut add = |session: &mut Self, name: &str, hint: &str, container: Container| {
            let expensive = matches!(container, Container::Publics | Container::Areas);
            let mut scope = object! {
                "name": name, "expensive": expensive,
                "variablesReference": session.reference(container, vm),
            };
            if !hint.is_empty() {
                scope.set("presentationHint", hint);
            }
            scopes.push(scope);
        };
        add(self, "Locals", "locals", Container::Locals(frame));
        add(self, "Statics", "", Container::Statics(frame));
        add(self, "Privates", "", Container::Privates);
        add(self, "Publics", "", Container::Publics);
        if let Some((number, alias)) = vm.debug_current_area() {
            add(self, &format!("Fields of {alias}"), "", Container::Area(number));
        }
        add(self, "Work areas", "", Container::Areas);
        object! { "scopes": scopes }
    }
}

fn source(path: &str) -> Json {
    let name = Path::new(path).file_name().map(|n| n.to_string_lossy().into_owned());
    object! { "name": name.unwrap_or_else(|| path.to_string()), "path": path }
}

fn stack_trace(vm: &Vm, arguments: &Json) -> Json {
    let frames = vm.debug_frames();
    let start = arguments.get("startFrame").int().unwrap_or(0).max(0) as usize;
    let levels = match arguments.get("levels").int().unwrap_or(0) {
        n if n > 0 => n as usize,
        _ => usize::MAX,
    };
    let first = i64::from(vm.debug_thread() - 1) * FRAMES + 1;
    let shown = frames.iter().skip(start).take(levels).map(|frame| {
        let mut json = object! {
            "id": first + frame.index as i64, "name": frame.name.as_str(),
            "line": frame.line, "column": 1,
        };
        match &frame.path {
            Some(path) => json.set("source", source(path)),
            // The PRG library of rHarbour.
            None => {
                json.set("name", format!("{} [{}]", frame.name, frame.module));
                json.set("presentationHint", "subtle");
            }
        }
        json
    });
    object! { "stackFrames": shown.collect::<Vec<Json>>(), "totalFrames": frames.len() }
}

impl Debugger for Session {
    fn line(&mut self, vm: &mut Vm, at: Position, requested: bool, out: &mut dyn Write) -> Flow {
        let pause = self.update();
        if self.wishes.quit {
            return Flow::Quit;
        }
        if self.error_shown == Some(at.thread) {
            self.error_shown = None;
        }
        let Arrival { same, stepped } = self.steps.arrive(vm, at);
        let breakpoints = match same {
            true => Vec::new(),
            false => self.breakpoints(at, vm, out),
        };
        let stop = if !breakpoints.is_empty() {
            Stop {
                breakpoints,
                ..Stop::new("breakpoint", "Paused on breakpoint")
            }
        } else if self.steps.step == Step::Entry {
            Stop::new("entry", "Paused on entry")
        } else if stepped {
            Stop::new("step", "Paused after a step")
        } else if requested {
            Stop::new("pause", "Paused by AltD()")
        } else if pause {
            Stop::new("pause", "Paused")
        } else {
            return Flow::Continue;
        };
        self.stop(stop, vm, out)
    }

    fn error(&mut self, vm: &mut Vm, message: &str, unhandled: bool, out: &mut dyn Write) -> Flow {
        self.update();
        if self.wishes.quit {
            return Flow::Quit;
        }
        let wanted = match unhandled {
            true => self.wishes.on_unhandled && self.error_shown != Some(vm.debug_thread()),
            false => self.wishes.on_error,
        };
        if !wanted {
            return Flow::Continue;
        }
        self.error_shown = Some(vm.debug_thread());
        self.error = Some((message.to_string(), unhandled));
        let what = if unhandled { "Unhandled error" } else { "Runtime error" };
        let stop = Stop {
            text: Some(message.to_string()),
            ..Stop::new("exception", what)
        };
        self.stop(stop, vm, out)
    }

    fn waiting(&mut self, vm: &mut Vm, requested: bool, out: &mut dyn Write) -> Flow {
        let pause = self.update();
        if self.wishes.quit {
            return Flow::Quit;
        }
        if !pause && !requested {
            return Flow::Continue;
        }
        self.stop(Stop::new("pause", "Paused while waiting for a key"), vm, out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hit_conditions() {
        assert_eq!(hit_matches("3", 3), Some(true));
        assert_eq!(hit_matches("== 3", 4), Some(false));
        assert_eq!(hit_matches(">= 3", 4), Some(true));
        assert_eq!(hit_matches("%2", 4), Some(true));
        assert_eq!(hit_matches("< 2", 2), Some(false));
        assert_eq!(hit_matches("x", 1), None);
        assert_eq!(hit_matches("3x", 3), None);
    }
}
