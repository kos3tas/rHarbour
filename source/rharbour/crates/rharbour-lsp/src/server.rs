//! The connection to the editor: messages, open files and when to check
//! them.

use crate::check::{self, Problem};
use crate::features::{self, Locator, Texts};
use crate::query::Query;
use crate::scan;
use crate::text::{path_uri, uri_path, Lines, Range};
use crate::workspace::{self, has_extension, Found, Host, Settings, Workspace};
use crate::complete;
use rharbour_dap::json::Json;
use rharbour_dap::object;
use rharbour_dap::protocol::read_message;
use rharbour_diagnostics::Severity;
use rharbour_lexer::Token;
use rharbour_source::path_key;
use std::collections::{HashMap, HashSet};
use std::io::{self, BufReader, Write};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

/// How long the editor must be quiet before a changed file is checked.
const QUIET: Duration = Duration::from_millis(300);

/// Stack for the compiler: deeply nested sources need it.
const STACK: usize = 256 << 20;

enum Event {
    Message(Json),
    Found { found: Found, whole: bool },
    End,
}

struct Document {
    uri: String,
    path: PathBuf,
    text: String,
    version: Json,
    lines: Lines,
    tokens: Vec<Token>,
}

#[derive(Default)]
struct Documents(HashMap<PathBuf, Document>);

impl Texts for Documents {
    fn open(&self, key: &Path) -> Option<(&str, &str)> {
        self.0.get(key).map(|d| (d.uri.as_str(), d.text.as_str()))
    }
}

struct Server {
    host: Host,
    events: Sender<Event>,
    output: Box<dyn Write>,
    workspace: Workspace,
    documents: Documents,
    /// Files to check and when.
    due: HashMap<PathBuf, Instant>,
    snippets: bool,
    watch: bool,
    next_id: i64,
    shutdown: bool,
}

/// Runs the server on the standard input and output until the editor ends
/// it. Returns whether it ended as the protocol asks.
pub fn run(host: Host) -> io::Result<bool> {
    let thread = std::thread::Builder::new().stack_size(STACK);
    let thread = thread.spawn(move || {
        let (events, incoming) = channel();
        let sender = events.clone();
        std::thread::spawn(move || {
            let mut input = BufReader::new(io::stdin());
            loop {
                let event = match read_message(&mut input) {
                    Ok(Some(message)) => Event::Message(message),
                    Ok(None) => Event::End,
                    Err(e) => {
                        eprintln!("rharbour lsp: {e}");
                        Event::End
                    }
                };
                let end = matches!(event, Event::End);
                if sender.send(event).is_err() || end {
                    break;
                }
            }
        });
        Server::new(host, events, Box::new(io::stdout())).serve(&incoming)
    })?;
    thread.join().map_err(|_| io::Error::other("the language server failed"))
}

/// The answer to a request: a result, or an error code and text.
type Answer = Result<Json, (i64, String)>;

impl Server {
    fn new(host: Host, events: Sender<Event>, output: Box<dyn Write>) -> Self {
        Self {
            host,
            events,
            output,
            workspace: Workspace::default(),
            documents: Documents::default(),
            due: HashMap::new(),
            snippets: false,
            watch: false,
            next_id: 0,
            shutdown: false,
        }
    }

    fn serve(mut self, incoming: &Receiver<Event>) -> bool {
        loop {
            let next = self.due.iter().min_by_key(|(_, at)| **at).map(|(key, at)| (key.clone(), *at));
            let event = match next {
                None => incoming.recv().unwrap_or(Event::End),
                Some((key, at)) => match incoming.recv_timeout(at.saturating_duration_since(Instant::now())) {
                    Ok(event) => event,
                    Err(RecvTimeoutError::Timeout) => {
                        self.due.remove(&key);
                        self.check(&key);
                        continue;
                    }
                    Err(RecvTimeoutError::Disconnected) => Event::End,
                },
            };
            match event {
                Event::End => return self.shutdown,
                Event::Found { found, whole } => self.found(found, whole),
                Event::Message(message) => {
                    if message.get("method").str() == Some("exit") {
                        return self.shutdown;
                    }
                    self.message(&message);
                }
            }
        }
    }

    // ----- messages -----------------------------------------------------

    fn send(&mut self, mut message: Json) {
        message.set("jsonrpc", "2.0");
        let body = message.to_string();
        // A lost connection is noticed by the reading side.
        let _ = write!(self.output, "Content-Length: {}\r\n\r\n{body}", body.len());
        let _ = self.output.flush();
    }

    fn notify(&mut self, method: &str, params: Json) {
        self.send(object! { "jsonrpc": "2.0", "method": method, "params": params });
    }

    fn log(&mut self, text: &str) {
        self.notify("window/logMessage", object! { "type": 2, "message": text });
    }

    fn message(&mut self, message: &Json) {
        let Some(method) = message.get("method").str() else {
            return; // an answer to a request of ours
        };
        let params = message.get("params");
        let id = message.get("id").clone();
        if id == Json::Null {
            let done = catch_unwind(AssertUnwindSafe(|| self.notification(method, params)));
            if done.is_err() {
                self.log(&format!("internal error in {method}"));
            }
            return;
        }
        let answer = catch_unwind(AssertUnwindSafe(|| self.request(method, params)))
            .unwrap_or_else(|_| Err((-32603, format!("internal error in {method}"))));
        self.send(match answer {
            Ok(result) => object! { "jsonrpc": "2.0", "id": id, "result": result },
            Err((code, text)) => {
                object! { "jsonrpc": "2.0", "id": id, "error": object! { "code": code, "message": text } }
            }
        });
    }

    fn request(&mut self, method: &str, params: &Json) -> Answer {
        if self.shutdown {
            return Err((-32600, "the server is shutting down".into()));
        }
        match method {
            "initialize" => return Ok(self.initialize(params)),
            "shutdown" => {
                self.shutdown = true;
                return Ok(Json::Null);
            }
            "workspace/symbol" => {
                let text = params.get("query").str().unwrap_or("");
                let mut locator = Locator::new(&self.workspace, &self.documents);
                return Ok(features::workspace_symbols(text, &mut locator).into());
            }
            "textDocument/completion"
            | "textDocument/hover"
            | "textDocument/signatureHelp"
            | "textDocument/definition"
            | "textDocument/references"
            | "textDocument/documentHighlight"
            | "textDocument/documentSymbol" => {}
            _ => return Err((-32601, format!("unknown method {method}"))),
        }
        let uri = params.get("textDocument").get("uri").str().unwrap_or("");
        let Some(key) = document_path(uri).map(|path| path_key(&path)) else {
            return Ok(Json::Null);
        };
        let (Some(document), Some(info)) = (self.documents.0.get(&key), self.workspace.file(&key)) else {
            return Ok(Json::Null);
        };
        let query = Query {
            workspace: &self.workspace,
            key: &key,
            info,
            text: &document.text,
            tokens: &document.tokens,
        };
        let offset = document.lines.offset(&document.text, params.get("position"));
        let range_of = |range: Range| document.lines.range(&document.text, range);
        let mut locator = Locator::new(&self.workspace, &self.documents);
        Ok(match method {
            "textDocument/completion" => complete::complete(&query, &range_of, offset, self.snippets),
            "textDocument/hover" => match features::hover(&query, offset) {
                Some(text) => {
                    let contents = object! { "kind": "markdown", "value": text };
                    let mut hover = object! { "contents": contents };
                    if let Some((_, range)) = query.ident(offset) {
                        hover.set("range", range_of(range));
                    }
                    hover
                }
                None => Json::Null,
            },
            "textDocument/signatureHelp" => features::signature_help(&query, offset).into(),
            "textDocument/definition" => features::definition(&query, offset, &mut locator).into(),
            "textDocument/references" => {
                let found = features::references(&query, offset, false, &mut locator);
                let found = found.into_iter().map(|(path, range)| locator.location(&path, range));
                found.collect::<Vec<_>>().into()
            }
            "textDocument/documentHighlight" => {
                let found = features::references(&query, offset, true, &mut locator);
                let found = found.into_iter().map(|(_, range)| object! { "range": range_of(range) });
                found.collect::<Vec<_>>().into()
            }
            _ => features::document_symbols(info, &document.text, &document.lines).into(),
        })
    }

    fn initialize(&mut self, params: &Json) -> Json {
        let client = params.get("capabilities");
        let item = client.get("textDocument").get("completion").get("completionItem");
        self.snippets = item.get("snippetSupport").is_true();
        let watched = client.get("workspace").get("didChangeWatchedFiles");
        self.watch = watched.get("dynamicRegistration").is_true();
        self.workspace.roots = workspace::roots(params);
        self.configure(params.get("initializationOptions"));
        let words = |list: &[&str]| list.iter().map(|w| Json::from(*w)).collect::<Vec<_>>();
        object! {
            "serverInfo": object! { "name": "rharbour", "version": env!("CARGO_PKG_VERSION") },
            "capabilities": object! {
                "positionEncoding": "utf-16",
                "textDocumentSync": object! { "openClose": true, "change": 1, "save": true },
                "completionProvider": object! { "triggerCharacters": words(&[":", ">", "#", "\""]) },
                "signatureHelpProvider": object! { "triggerCharacters": words(&["(", ","]) },
                "hoverProvider": true,
                "definitionProvider": true,
                "referencesProvider": true,
                "documentHighlightProvider": true,
                "documentSymbolProvider": true,
                "workspaceSymbolProvider": true,
            },
        }
    }

    fn configure(&mut self, json: &Json) {
        // Editors send either the settings or `{ "rharbour": settings }`.
        let own = json.get("rharbour");
        let json = if *own == Json::Null { json } else { own };
        let page = json.get("sourceCodepage").str().unwrap_or("");
        if !page.is_empty() && (self.host.encoding)(page).is_none() {
            self.log(&format!("unknown code page `{page}` in sourceCodepage"));
        }
        let root = self.workspace.roots.first().map(PathBuf::as_path);
        self.workspace.settings = Settings::read(json, root, &self.host);
    }

    fn notification(&mut self, method: &str, params: &Json) {
        let uri = params.get("textDocument").get("uri").str().unwrap_or("");
        match method {
            "initialized" => {
                if self.watch {
                    self.watch_files();
                }
                self.read_folders(self.workspace.roots.clone(), true);
            }
            "textDocument/didOpen" => {
                let item = params.get("textDocument");
                let text = item.get("text").str().unwrap_or("");
                self.open(uri, text.to_string(), item.get("version").clone());
            }
            "textDocument/didChange" => {
                // Every change holds the whole text; the last one counts.
                if let Some(text) = params.get("contentChanges").items().last().and_then(|c| c.get("text").str()) {
                    let version = params.get("textDocument").get("version").clone();
                    self.open(uri, text.to_string(), version);
                }
            }
            "textDocument/didSave" => self.check_all(),
            "textDocument/didClose" => {
                let Some(path) = document_path(uri) else {
                    return;
                };
                let key = path_key(&path);
                self.due.remove(&key);
                if self.documents.0.remove(&key).is_some() {
                    // What was not saved is gone.
                    self.workspace.reload(&path);
                    self.notify(
                        "textDocument/publishDiagnostics",
                        object! { "uri": uri, "diagnostics": Vec::new() },
                    );
                }
            }
            "workspace/didChangeConfiguration" => {
                let settings = params.get("settings");
                // Some editors send all their settings, or none.
                let own = ["rharbour", "includePaths", "defines", "sourceCodepage", "unknownFunctions"];
                if own.iter().any(|name| *settings.get(name) != Json::Null) {
                    self.configure(settings);
                    self.read_folders(self.workspace.roots.clone(), true);
                }
            }
            "workspace/didChangeWatchedFiles" => self.files_changed(params.get("changes").items()),
            _ => {}
        }
    }

    fn watch_files(&mut self) {
        self.next_id += 1;
        let watcher = object! { "globPattern": "**/*.{prg,PRG,ch,CH,hbp,hbm,hbc}" };
        let registration = object! {
            "id": "files",
            "method": "workspace/didChangeWatchedFiles",
            "registerOptions": object! { "watchers": vec![watcher] },
        };
        let id = self.next_id;
        self.send(object! {
            "jsonrpc": "2.0",
            "id": id,
            "method": "client/registerCapability",
            "params": object! { "registrations": vec![registration] },
        });
    }

    // ----- files --------------------------------------------------------

    /// Reads folders in the background; the result comes as an event.
    fn read_folders(&mut self, folders: Vec<PathBuf>, whole: bool) {
        let events = self.events.clone();
        let settings = self.workspace.settings.clone();
        let host = self.host;
        std::thread::spawn(move || {
            let found = workspace::read_folders(&folders, whole, &settings, &host);
            let _ = events.send(Event::Found { found, whole });
        });
    }

    fn found(&mut self, found: Found, whole: bool) {
        for problem in &found.problems {
            self.log(problem);
        }
        self.workspace.add(found, whole);
        // Open files are newer than those on the disk.
        let open: Vec<PathBuf> = self.documents.0.keys().cloned().collect();
        for key in &open {
            let document = &self.documents.0[key];
            let outline = scan::outline(&document.text, &document.tokens);
            let path = document.path.clone();
            self.workspace.set_file(&path, outline);
            self.workspace.load_includes(key);
        }
        self.check_all();
    }

    fn files_changed(&mut self, changes: &[Json]) {
        let paths: Vec<PathBuf> = changes.iter().filter_map(|c| c.get("uri").str()).filter_map(uri_path).collect();
        if paths.iter().any(|p| has_extension(p, &["hbp", "hbm", "hbc"])) {
            self.read_folders(self.workspace.roots.clone(), true);
            return;
        }
        let mut any = false;
        for path in paths.iter().filter(|p| has_extension(p, &["prg", "ch"])) {
            if !self.documents.0.contains_key(&path_key(path)) {
                self.workspace.reload(path);
                any = true;
            }
        }
        if any {
            self.check_all();
        }
    }

    fn open(&mut self, uri: &str, text: String, version: Json) {
        let Some(path) = document_path(uri) else {
            return;
        };
        let key = path_key(&path);
        let is_new = !self.documents.0.contains_key(&key);
        let tokens = scan::tokens(&text);
        self.workspace.set_file(&path, scan::outline(&text, &tokens));
        let lines = Lines::new(&text);
        let document = Document { uri: uri.to_string(), path: path.clone(), text, version, lines, tokens };
        self.documents.0.insert(key.clone(), document);
        self.workspace.load_includes(&key);
        if is_new && !self.is_known_place(&key) {
            if let Some(folder) = path.parent() {
                self.read_folders(vec![folder.to_path_buf()], false);
            }
        }
        let wait = if is_new { Duration::ZERO } else { QUIET };
        self.due.insert(key, Instant::now() + wait);
    }

    /// Whether the folder of a file was read or will be.
    fn is_known_place(&self, key: &Path) -> bool {
        self.workspace.roots.iter().any(|root| key.starts_with(path_key(root)))
    }

    fn check_all(&mut self) {
        let now = Instant::now();
        self.due.extend(self.documents.0.keys().map(|key| (key.clone(), now)));
    }

    /// Compiles an open file and sends its messages.
    fn check(&mut self, key: &Path) {
        let Some(document) = self.documents.0.get(key) else {
            return;
        };
        // Which functions exist is known when the folders are read.
        let know = self.workspace.ready && self.workspace.settings.unknown_functions;
        let callable: Option<HashSet<String>> = know.then(|| self.workspace.callable(key));
        let overlay = self.documents.0.iter().filter(|(k, _)| *k != key);
        let options = self.workspace.options(key);
        let input = check::Input {
            path: &document.path,
            text: &document.text,
            options: &options,
            encoding: self.workspace.encoding(key),
            overlay: overlay.map(|(k, d)| (k.clone(), d.text.clone())).collect(),
            callable: callable.as_ref(),
        };
        let problems = catch_unwind(AssertUnwindSafe(|| check::check(input)));
        let uri = document.uri.clone();
        let version = document.version.clone();
        let Ok(problems) = problems else {
            self.log(&format!("internal error of the compiler in {uri}"));
            return;
        };
        let diagnostics: Vec<Json> = problems.iter().map(|p| diagnostic(p, document)).collect();
        let mut params = object! { "uri": uri, "diagnostics": diagnostics };
        if version != Json::Null {
            params.set("version", version);
        }
        self.notify("textDocument/publishDiagnostics", params);
    }
}

/// The path of a document; one that is not saved yet has a made-up path.
fn document_path(uri: &str) -> Option<PathBuf> {
    uri_path(uri).or_else(|| {
        let name = uri.rsplit([':', '/']).next().filter(|n| !n.is_empty())?;
        Some(std::env::temp_dir().join("rharbour-unsaved").join(name))
    })
}

fn diagnostic(problem: &Problem, document: &Document) -> Json {
    let severity = match problem.severity {
        Severity::Error => 1,
        Severity::Warning => 2,
        Severity::Note => 3,
    };
    let mut range = problem.range;
    if range.start == range.end {
        // An empty range is hard to see: take the character before.
        let line = document.lines.start(document.lines.line(range.start)).unwrap_or(0);
        let before = document.text[line..range.start].trim_end().len();
        let last = document.text[line..line + before].chars().next_back();
        range = Range::new(line + before - last.map_or(0, char::len_utf8), line + before);
    }
    let mut item = object! {
        "range": document.lines.range(&document.text, range),
        "severity": severity,
        "code": problem.code,
        "source": "rharbour",
        "message": problem.message.as_str(),
    };
    if let Some((path, line, column)) = &problem.elsewhere {
        if path.is_file() {
            let start = object! { "line": *line, "character": *column };
            let range = object! { "start": start.clone(), "end": start };
            let location = object! { "uri": path_uri(path), "range": range };
            let related = object! { "location": location, "message": problem.message.as_str() };
            item.set("relatedInformation", vec![related]);
        }
    }
    item
}
