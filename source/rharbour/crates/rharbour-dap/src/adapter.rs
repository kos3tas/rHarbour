//! `rharbour dap`: the side of the editor. It starts the program and passes
//! messages between the editor and the program.

use crate::json::Json;
use crate::object;
use crate::protocol::{read_message, Sender};
use crate::session::HELLO;
use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::io::{self, BufReader, Read};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// How long the program may take to start before the user learns that the
/// adapter waits for it.
const START_TIME: Duration = Duration::from_secs(20);

/// How long a program may take to end after the editor has gone.
const END_TIME: Duration = Duration::from_secs(6);

#[derive(Default)]
struct State {
    initialize: Json,
    /// The launch request until it is answered.
    launch: Option<Json>,
    /// Number of the `runInTerminal` request.
    terminal_request: Option<i64>,
    program: Option<Arc<Sender>>,
    stream: Option<TcpStream>,
    process: Option<Child>,
    /// Threads that pass on the output of the process.
    outputs: Vec<JoinHandle<()>>,
    ended: bool,
}

struct Adapter {
    editor: Sender,
    state: Mutex<State>,
    /// The editor closed the session: nobody will connect any more.
    closing: AtomicBool,
}

/// Windows gives a new process every inheritable handle of its parent, and
/// the handles of the editor's pipes came inherited. The program would hold
/// them too: the editor would not see the adapter end while it runs, and
/// programs of other sessions would hold them as well.
#[cfg(windows)]
fn keep_standard_handles() {
    use std::os::windows::io::AsRawHandle;
    #[link(name = "kernel32")]
    extern "system" {
        fn SetHandleInformation(handle: *mut std::ffi::c_void, mask: u32, flags: u32) -> i32;
    }
    const HANDLE_FLAG_INHERIT: u32 = 1;
    for handle in [
        io::stdin().as_raw_handle(),
        io::stdout().as_raw_handle(),
        io::stderr().as_raw_handle(),
    ] {
        if !handle.is_null() {
            // SAFETY: the handle is one of our own standard handles; a
            // failure leaves it as it was.
            unsafe { SetHandleInformation(handle, HANDLE_FLAG_INHERIT, 0) };
        }
    }
}

#[cfg(not(windows))]
fn keep_standard_handles() {}

/// Runs the adapter on the standard input and output until the editor
/// closes it.
pub fn run() -> io::Result<()> {
    keep_standard_handles();
    let adapter = Arc::new(Adapter {
        editor: Sender::new(io::stdout()),
        state: Mutex::default(),
        closing: AtomicBool::new(false),
    });
    let mut input = BufReader::new(io::stdin());
    let result = loop {
        match read_message(&mut input) {
            Ok(Some(message)) => {
                if !adapter.receive(message) {
                    break Ok(());
                }
            }
            Ok(None) => break Ok(()),
            Err(e) => break Err(e),
        }
    };
    adapter.close();
    result
}

fn capabilities() -> Json {
    let filter = |id: &str, label: &str, description: &str, on: bool| {
        object! { "filter": id, "label": label, "description": description, "default": on }
    };
    object! {
        "supportsConfigurationDoneRequest": true,
        "supportsConditionalBreakpoints": true,
        "supportsHitConditionalBreakpoints": true,
        "supportsLogPoints": true,
        "supportsFunctionBreakpoints": true,
        "supportsEvaluateForHovers": true,
        "supportsSetVariable": true,
        "supportsSetExpression": true,
        "supportsClipboardContext": true,
        "supportsExceptionInfoRequest": true,
        "supportsTerminateRequest": true,
        "exceptionBreakpointFilters": vec![
            filter("all", "All runtime errors", "Also errors that the program handles itself", false),
            filter("unhandled", "Unhandled runtime errors", "Errors that end the program", true),
        ],
    }
}

/// A text nobody else can guess, so that only our program connects.
fn token() -> String {
    let part = || RandomState::new().build_hasher().finish();
    format!("{:016x}{:016x}", part(), part())
}

/// Texts of an array, or the words of one text.
fn words(json: &Json) -> Vec<String> {
    match json {
        Json::String(text) => text.split_whitespace().map(str::to_string).collect(),
        _ => json.items().iter().filter_map(Json::str).map(str::to_string).collect(),
    }
}

/// The command line that runs the program of a launch request.
fn command_line(arguments: &Json, address: &str) -> Result<Vec<String>, String> {
    let program = arguments.get("program").str().unwrap_or("");
    if program.is_empty() {
        return Err("The launch configuration has no \"program\" (a .prg file or a .hbp project).".into());
    }
    let own = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut line = vec![own.to_string_lossy().into_owned(), "run".into(), program.into()];
    for (name, option) in [
        ("codepage", "--codepage"),
        ("sourceCodepage", "--source-codepage"),
        ("gt", "--gt"),
    ] {
        if let Some(value) = arguments.get(name).str().filter(|v| !v.is_empty()) {
            line.extend([option.to_string(), value.to_string()]);
        }
    }
    line.extend(words(arguments.get("options")));
    line.extend(["--debug-connect".to_string(), address.to_string()]);
    let args = words(arguments.get("args"));
    if !args.is_empty() {
        line.push("--".into());
        line.extend(args);
    }
    Ok(line)
}

impl Adapter {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Handles a message of the editor; `false` ends the adapter.
    fn receive(self: &Arc<Self>, message: Json) -> bool {
        if message.get("type").str() == Some("response") {
            let mut state = self.state();
            let asked = message.get("request_seq").int();
            if asked.is_some() && asked == state.terminal_request {
                state.terminal_request = None;
                if !message.get("success").is_true() {
                    drop(state);
                    let why = message.get("message").str().unwrap_or("unknown reason");
                    self.fail(&format!("The editor could not open a terminal: {why}"));
                }
            }
            return true;
        }
        let command = message.get("command").str().unwrap_or("").to_string();
        match command.as_str() {
            "initialize" => {
                self.state().initialize = message.get("arguments").clone();
                self.editor.respond(&message, Ok(capabilities()));
                return true;
            }
            "launch" => {
                let busy = {
                    let state = self.state();
                    state.launch.is_some() || state.program.is_some()
                };
                if busy {
                    self.editor.respond(&message, Err("a program is running already".into()));
                    return true;
                }
                self.state().launch = Some(message.clone());
                if let Err(error) = self.launch(message.get("arguments")) {
                    self.fail(&error);
                }
                return true;
            }
            "attach" => {
                let text = "Only \"request\": \"launch\" is supported.";
                self.editor.respond(&message, Err(text.into()));
                return true;
            }
            _ => {}
        }
        let program = {
            let state = self.state();
            state.program.clone().filter(|_| !state.ended)
        };
        if let Some(program) = program {
            // The program answers with the number of the request, so it has
            // to keep it.
            let mut wrapped = message;
            let seq = wrapped.get("seq").clone();
            wrapped.set("editorSeq", seq);
            program.send(wrapped);
            if command != "disconnect" {
                return true;
            }
            // The last request: the program answers it and ends.
            let start = Instant::now();
            while !self.state().ended && start.elapsed() < END_TIME {
                std::thread::sleep(Duration::from_millis(10));
            }
            return false;
        }
        let answer = match command.as_str() {
            "threads" => Ok(object! { "threads": Vec::<Json>::new() }),
            "disconnect" | "terminate" | "configurationDone" | "setExceptionBreakpoints" => {
                Ok(Json::Null)
            }
            _ => Err("the program is not running".to_string()),
        };
        self.editor.respond(&message, answer);
        if command == "terminate" {
            self.end();
        }
        command != "disconnect"
    }

    /// Starts the program of a launch request.
    fn launch(self: &Arc<Self>, arguments: &Json) -> Result<(), String> {
        let listener = TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
        listener.set_nonblocking(true).map_err(|e| e.to_string())?;
        let port = listener.local_addr().map_err(|e| e.to_string())?.port();
        let token = token();
        let line = command_line(arguments, &format!("127.0.0.1:{port}/{token}"))?;
        let program = arguments.get("program").str().unwrap_or("");
        let folder = match arguments.get("cwd").str().filter(|cwd| !cwd.is_empty()) {
            Some(folder) => folder.to_string(),
            None => {
                let folder = rharbour_source::absolute_path(Path::new(program));
                let folder = folder.parent().unwrap_or(Path::new("."));
                folder.to_string_lossy().into_owned()
            }
        };
        let can_open = self
            .state()
            .initialize
            .get("supportsRunInTerminalRequest")
            .is_true();
        let console = arguments.get("console").str().unwrap_or("integratedTerminal");
        match console {
            "integratedTerminal" | "externalTerminal" if can_open => {
                let kind = console.trim_end_matches("Terminal");
                let mut request = object! {
                    "kind": kind, "title": "rHarbour", "cwd": folder,
                    "args": line.into_iter().map(Json::from).collect::<Vec<Json>>(),
                };
                if let env @ Json::Object(_) = arguments.get("env") {
                    request.set("env", env.clone());
                }
                // The answer must not come before its number is known.
                let mut state = self.state();
                state.terminal_request = Some(self.editor.request("runInTerminal", request));
            }
            "integratedTerminal" | "externalTerminal" | "internalConsole" => {
                if console != "internalConsole" {
                    self.editor.output(
                        "console",
                        "The editor cannot open a terminal; the output goes to this console and the program has no keyboard.\n",
                    );
                }
                self.start_process(&line, &folder, arguments.get("env"))?;
            }
            other => return Err(format!("Unknown \"console\": \"{other}\".")),
        }
        let adapter = self.clone();
        std::thread::spawn(move || adapter.accept(&listener, &token));
        Ok(())
    }

    /// Starts the program without a terminal: its output goes to the debug
    /// console.
    fn start_process(self: &Arc<Self>, line: &[String], folder: &str, env: &Json) -> Result<(), String> {
        let mut command = Command::new(&line[0]);
        command
            .args(&line[1..])
            .current_dir(folder)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if let Json::Object(members) = env {
            for (name, value) in members {
                match value {
                    Json::Null => command.env_remove(name),
                    Json::String(text) => command.env(name, text),
                    other => command.env(name, other.to_string()),
                };
            }
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            command.creation_flags(CREATE_NO_WINDOW);
        }
        let mut process = command
            .spawn()
            .map_err(|e| format!("Cannot start {} in {folder}: {e}", line[0]))?;
        let mut state = self.state();
        if let Some(output) = process.stdout.take() {
            state.outputs.push(self.pass_output(output, "stdout"));
        }
        if let Some(output) = process.stderr.take() {
            state.outputs.push(self.pass_output(output, "stderr"));
        }
        state.process = Some(process);
        Ok(())
    }

    fn pass_output(
        self: &Arc<Self>,
        mut output: impl Read + Send + 'static,
        category: &'static str,
    ) -> JoinHandle<()> {
        let adapter = self.clone();
        std::thread::spawn(move || {
            let mut buffer = [0; 8192];
            let mut text = Vec::new();
            loop {
                let count = output.read(&mut buffer).unwrap_or(0);
                text.extend_from_slice(&buffer[..count]);
                // A character may be cut at the end of the buffer.
                let whole = match std::str::from_utf8(&text) {
                    Err(e) if e.error_len().is_none() && count > 0 => e.valid_up_to(),
                    _ => text.len(),
                };
                if whole > 0 {
                    let ready: Vec<u8> = text.drain(..whole).collect();
                    adapter.editor.output(category, &String::from_utf8_lossy(&ready));
                }
                if count == 0 {
                    break;
                }
            }
        })
    }

    /// Waits for the program and passes its messages to the editor.
    fn accept(self: Arc<Self>, listener: &TcpListener, token: &str) {
        let start = Instant::now();
        let mut told = false;
        let mut reader = loop {
            if !told && start.elapsed() > START_TIME {
                told = true;
                self.editor.output(
                    "console",
                    "The program has not connected to the debugger yet, still waiting.\n",
                );
            }
            match listener.accept() {
                Ok((stream, _)) => {
                    if let Some(reader) = self.greet(stream, token) {
                        break reader;
                    }
                }
                Err(_) => {
                    if self.closing.load(Ordering::Relaxed) {
                        return;
                    }
                    let gone = self.state().process.as_mut().is_some_and(|process| {
                        !matches!(process.try_wait(), Ok(None))
                    });
                    if gone {
                        return self.fail("The program did not start.");
                    }
                    std::thread::sleep(Duration::from_millis(20));
                }
            }
        };
        while let Ok(Some(message)) = read_message(&mut reader) {
            if message.get("event").str() == Some("initialized") {
                if let Some(launch) = self.state().launch.take() {
                    self.editor.respond(&launch, Ok(Json::Null));
                }
            }
            self.editor.send(message);
        }
        if self.state().launch.is_some() {
            return self.fail(
                "The program was not compiled. The terminal or the debug console shows the errors.",
            );
        }
        self.end();
    }

    /// Checks who connected and hands over the launch request.
    fn greet(&self, stream: TcpStream, token: &str) -> Option<BufReader<TcpStream>> {
        stream.set_nonblocking(false).ok()?;
        stream.set_nodelay(true).ok()?;
        stream.set_read_timeout(Some(Duration::from_secs(5))).ok()?;
        let mut reader = BufReader::new(stream.try_clone().ok()?);
        let hello = read_message(&mut reader).ok()??;
        if hello.get("event").str() != Some(HELLO)
            || hello.get("body").get("token").str() != Some(token)
        {
            return None;
        }
        stream.set_read_timeout(None).ok()?;
        let mut state = self.state();
        let program = Arc::new(Sender::new(stream.try_clone().ok()?));
        let launch = state.launch.as_ref().map(|l| l.get("arguments").clone());
        program.send(object! {
            "seq": 0, "initialize": state.initialize.clone(), "launch": launch,
        });
        state.program = Some(program);
        state.stream = Some(stream);
        Some(reader)
    }

    /// The program did not start.
    fn fail(&self, text: &str) {
        self.finish_output();
        if let Some(launch) = self.state().launch.take() {
            self.editor.respond(&launch, Err(text.to_string()));
        }
        self.end();
    }

    fn finish_output(&self) {
        let outputs = std::mem::take(&mut self.state().outputs);
        for output in outputs {
            let _ = output.join();
        }
    }

    /// Tells the editor once that the session has ended.
    fn end(&self) {
        self.finish_output();
        let ended = std::mem::replace(&mut self.state().ended, true);
        if !ended {
            self.editor.event("terminated", object! {});
        }
    }

    /// The editor has gone: the program ends too.
    fn close(&self) {
        self.closing.store(true, Ordering::Relaxed);
        let (stream, process) = {
            let mut state = self.state();
            (state.stream.take(), state.process.take())
        };
        if let Some(stream) = stream {
            // The program ends itself when the connection does.
            let _ = stream.shutdown(Shutdown::Both);
        }
        if let Some(mut process) = process {
            let start = Instant::now();
            while matches!(process.try_wait(), Ok(None)) {
                if start.elapsed() > END_TIME {
                    let _ = process.kill();
                    let _ = process.wait();
                    break;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
        }
    }
}
