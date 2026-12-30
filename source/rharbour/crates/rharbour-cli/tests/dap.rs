//! The debugger as an editor uses it: `rharbour dap` over pipes.

use rharbour_dap::json::Json;
use rharbour_dap::object;
use rharbour_dap::protocol::{read_message, Sender};
use std::collections::VecDeque;
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

/// The sessions run one after another: several programs under the debugger
/// at once made the tests stall on Windows.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

/// Longest wait for a message of the adapter, so that a stalled session
/// fails with what it was doing instead of hanging.
const PATIENCE: Duration = Duration::from_secs(120);

struct Editor {
    adapter: Child,
    sender: Sender,
    /// Messages of the adapter, read by a thread of their own.
    input: Receiver<Json>,
    events: VecDeque<Json>,
    output: String,
    program: PathBuf,
    /// Programs started for `runInTerminal`.
    terminal: Option<Child>,
    /// The thread that stopped last.
    thread: i64,
    /// The last request, for the message of a stalled session.
    last: String,
    /// Kept until the session has ended.
    _turn: MutexGuard<'static, ()>,
}

impl Editor {
    fn new(name: &str, text: &str) -> Self {
        let turn = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
        let folder = std::env::temp_dir().join(format!("rharbour-dap-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let program = folder.join("test.prg");
        std::fs::write(&program, text).unwrap();
        let mut adapter = Command::new(env!("CARGO_BIN_EXE_rharbour"))
            .arg("dap")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut output = BufReader::new(adapter.stdout.take().unwrap());
        let (forward, input) = channel();
        std::thread::spawn(move || {
            while let Ok(Some(message)) = read_message(&mut output) {
                if forward.send(message).is_err() {
                    break;
                }
            }
        });
        let mut editor = Editor {
            sender: Sender::new(adapter.stdin.take().unwrap()),
            input,
            adapter,
            events: VecDeque::new(),
            output: String::new(),
            program,
            terminal: None,
            thread: 1,
            last: String::new(),
            _turn: turn,
        };
        let abilities = editor.ask(
            "initialize",
            object! { "adapterID": "rharbour", "supportsRunInTerminalRequest": true },
        );
        assert!(abilities.get("supportsLogPoints").is_true());
        editor
    }

    /// Starts the program with breakpoints at lines and runs to the first
    /// stop.
    fn launch(&mut self, console: &str, breakpoints: Vec<Json>) -> Json {
        let answer = self.ask(
            "launch",
            object! { "program": path(&self.program), "console": console, "args": vec![Json::from("a b")] },
        );
        assert_eq!(answer, Json::Null);
        self.wait("initialized");
        let set = self.break_at(breakpoints);
        self.ask(
            "setExceptionBreakpoints",
            object! { "filters": vec![Json::from("unhandled")] },
        );
        self.ask("configurationDone", object! {});
        set
    }

    fn break_at(&mut self, breakpoints: Vec<Json>) -> Json {
        self.ask(
            "setBreakpoints",
            object! {
                "source": object! { "path": path(&self.program) },
                "breakpoints": breakpoints,
            },
        )
    }

    /// Reads one message; events are kept, `runInTerminal` is carried out.
    fn read(&mut self) -> Option<Json> {
        let message = self.input.recv_timeout(PATIENCE).unwrap_or_else(|e| {
            panic!(
                "no message from the adapter within {PATIENCE:?} ({e:?}) after {}; events: {:?}; output: {:?}",
                self.last, self.events, self.output
            )
        });
        match message.get("type").str() {
            Some("event") if message.get("event").str() == Some("output") => {
                self.output.push_str(message.get("body").get("output").str().unwrap());
            }
            Some("event") => self.events.push_back(message),
            Some("request") => {
                assert_eq!(message.get("command").str(), Some("runInTerminal"));
                let args: Vec<&str> =
                    message.get("arguments").get("args").items().iter().filter_map(Json::str).collect();
                let mut program = Command::new(args[0]);
                program.args(&args[1..]).stdin(Stdio::null()).stdout(Stdio::piped());
                self.terminal = Some(program.spawn().unwrap());
                self.sender.respond(&message, Ok(object! {}));
            }
            _ => return Some(message),
        }
        None
    }

    fn try_ask(&mut self, command: &str, arguments: Json) -> Result<Json, String> {
        self.last = format!("{command} {arguments}");
        let seq = self.sender.request(command, arguments);
        loop {
            if let Some(answer) = self.read() {
                assert_eq!(answer.get("request_seq").int(), Some(seq), "{answer}");
                return match answer.get("success").is_true() {
                    true => Ok(answer.get("body").clone()),
                    false => Err(answer.get("message").str().unwrap().to_string()),
                };
            }
        }
    }

    fn ask(&mut self, command: &str, arguments: Json) -> Json {
        self.try_ask(command, arguments).unwrap_or_else(|e| panic!("{command}: {e}"))
    }

    fn wait(&mut self, event: &str) -> Json {
        if !self.last.ends_with(event) {
            self.last = format!("{}, waiting for {event}", self.last);
        }
        loop {
            while let Some(found) = self.events.pop_front() {
                if found.get("event").str() == Some(event) {
                    return found.get("body").clone();
                }
                assert_ne!(found.get("event").str(), Some("terminated"), "waiting for {event}");
            }
            assert!(self.read().is_none());
        }
    }

    /// Waits for a stop; its reason, function and line.
    fn stopped(&mut self) -> (String, String, i64) {
        let body = self.wait("stopped");
        self.thread = body.get("threadId").int().unwrap();
        let trace = self.ask("stackTrace", object! { "threadId": self.thread });
        let top = &trace.get("stackFrames").items()[0];
        (
            body.get("reason").str().unwrap().to_string(),
            top.get("name").str().unwrap().to_string(),
            top.get("line").int().unwrap(),
        )
    }

    fn go(&mut self, command: &str) -> (String, String, i64) {
        self.ask(command, object! { "threadId": self.thread });
        self.stopped()
    }

    fn frame(&mut self, level: usize) -> i64 {
        let trace = self.ask("stackTrace", object! { "threadId": self.thread });
        trace.get("stackFrames").items()[level].get("id").int().unwrap()
    }

    fn eval(&mut self, text: &str) -> Result<String, String> {
        self.eval_in(0, text, "repl")
    }

    fn eval_in(&mut self, level: usize, text: &str, context: &str) -> Result<String, String> {
        let frame = self.frame(level);
        let arguments = object! { "expression": text, "frameId": frame, "context": context };
        let body = self.try_ask("evaluate", arguments)?;
        Ok(body.get("result").str().unwrap().to_string())
    }

    fn scope(&mut self, level: usize, name: &str) -> i64 {
        let frame = self.frame(level);
        let scopes = self.ask("scopes", object! { "frameId": frame });
        let mut scopes = scopes.get("scopes").items().iter();
        let scope = scopes.find(|s| s.get("name").str().unwrap().starts_with(name));
        scope.unwrap().get("variablesReference").int().unwrap()
    }

    /// `name=value` of everything inside a variable, and its references.
    fn inside(&mut self, reference: i64) -> Vec<(String, i64)> {
        let body = self.ask("variables", object! { "variablesReference": reference });
        let list = body.get("variables").items().iter();
        list.map(|v| {
            let name = v.get("name").str().unwrap();
            let value = v.get("value").str().unwrap();
            (format!("{name}={value}"), v.get("variablesReference").int().unwrap())
        })
        .collect()
    }

    fn names(&mut self, reference: i64) -> Vec<String> {
        self.inside(reference).into_iter().map(|(text, _)| text).collect()
    }

    /// Lets the program end; its exit code.
    fn finish(mut self) -> (i64, String) {
        self.ask("continue", object! { "threadId": 1 });
        self.end()
    }

    fn end(&mut self) -> (i64, String) {
        let code = self.wait("exited").get("exitCode").int().unwrap();
        self.wait("terminated");
        self.ask("disconnect", object! {});
        if let Some(terminal) = self.terminal.take() {
            let output = terminal.wait_with_output().unwrap();
            self.output.push_str(&String::from_utf8_lossy(&output.stdout));
        }
        assert!(self.adapter.wait().unwrap().success());
        (code, std::mem::take(&mut self.output).replace("\r\n", "\n"))
    }
}

impl Drop for Editor {
    fn drop(&mut self) {
        let _ = self.adapter.kill();
        let _ = self.adapter.wait();
        if let Some(mut terminal) = self.terminal.take() {
            let _ = terminal.kill();
            let _ = terminal.wait();
        }
        if let Some(folder) = self.program.parent() {
            let _ = std::fs::remove_dir_all(folder);
        }
    }
}

fn path(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn line(line: i64) -> Json {
    object! { "line": line }
}

fn at(reason: &str, function: &str, line: i64) -> (String, String, i64) {
    (reason.to_string(), function.to_string(), line)
}

const STEPS: &str = "\
STATIC s_nCount := 5
PROCEDURE Main( cArg )
   LOCAL n := 1, aList := { 1, \"two\", { 3 } }
   LOCAL hData := { \"key\" => .T. }

   PRIVATE cSeen := \"private\"
   n := Twice( n )
   n := Twice( n ) + Twice( 1 )
   AEval( aList, {|x| n := Look( x, n ) } )
   ? cArg, n, s_nCount
   RETURN

FUNCTION Twice( nValue )
   STATIC s_nCalls := 0
   s_nCalls++
   RETURN nValue * 2

FUNCTION Look( x, n )
   IF ValType( x ) == \"N\"
      n += x
   ENDIF
   RETURN n
";

#[test]
fn breakpoints_stepping_and_variables() {
    let mut editor = Editor::new("steps", STEPS);
    // Line 5 is empty, line 99 is behind the end.
    let set = editor.launch("internalConsole", vec![line(5), line(99)]);
    let set = set.get("breakpoints").items();
    assert_eq!(set[0].get("line").int(), Some(6));
    assert!(set[0].get("verified").is_true());
    assert_eq!(set[1].get("verified"), &Json::Bool(false));

    assert_eq!(editor.stopped(), at("breakpoint", "MAIN", 6));
    let locals = editor.scope(0, "Locals");
    let inside = editor.inside(locals);
    let texts: Vec<&str> = inside.iter().map(|(text, _)| text.as_str()).collect();
    assert_eq!(texts, ["CARG=\"a b\"", "N=1", "ALIST=Array(3)", "HDATA=Hash(1)"]);
    let list = editor.inside(inside[2].1);
    assert_eq!(list[1].0, "[2]=\"two\"");
    assert_eq!(editor.names(list[2].1), ["[1]=3"]);
    assert_eq!(editor.names(inside[3].1), ["[\"key\"]=.T."]);
    let statics = editor.scope(0, "Statics");
    assert_eq!(editor.names(statics), ["S_NCOUNT=5"]);

    assert_eq!(editor.go("next"), at("step", "MAIN", 7));
    let privates = editor.scope(0, "Privates");
    assert!(editor.names(privates).contains(&"CSEEN=\"private\"".to_string()));
    assert_eq!(editor.go("stepIn"), at("step", "TWICE", 15));
    let statics = editor.scope(0, "Statics");
    assert_eq!(editor.names(statics), ["S_NCOUNT=5", "S_NCALLS=0"]);
    assert_eq!(editor.go("stepOut"), at("step", "MAIN", 8));
    assert_eq!(editor.go("next"), at("step", "MAIN", 9));
    // A codeblock evaluated by the runtime, and a function it calls.
    assert_eq!(editor.go("stepIn"), at("step", "(b)MAIN", 9));
    assert_eq!(editor.go("stepIn"), at("step", "LOOK", 19));
    let locals = editor.scope(1, "Locals");
    assert_eq!(editor.names(locals), ["X=1", "N=6"]);

    // Changes reach the program.
    let main = editor.scope(2, "Locals");
    let changed = editor.ask(
        "setVariable",
        object! { "variablesReference": main, "name": "N", "value": "n * 100" },
    );
    assert_eq!(changed.get("value").str(), Some("600"));
    assert_eq!(editor.eval_in(2, "s_nCount := 7", "repl").unwrap(), "7");
    editor.break_at(vec![line(10)]);
    assert_eq!(editor.go("continue"), at("breakpoint", "MAIN", 10));
    let (code, output) = editor.finish();
    assert_eq!(code, 0);
    // Look( 1, 6 ) had its own copy of n.
    assert_eq!(output, "\na b          7          7");
}

#[test]
fn expressions() {
    let mut editor = Editor::new("eval", STEPS);
    editor.launch("internalConsole", vec![line(20)]);
    assert_eq!(editor.stopped(), at("breakpoint", "LOOK", 20));
    assert_eq!(editor.eval("x + n").unwrap(), "7");
    assert_eq!(editor.eval_in(2, "aList[ 3, 1 ] + Len( aList )", "watch").unwrap(), "6");
    assert_eq!(editor.eval("Twice( n )").unwrap(), "12");
    assert_eq!(editor.eval("cSeen + \"!\"").unwrap(), "\"private!\"");
    assert_eq!(editor.eval("&( \"cSeen\" )").unwrap(), "\"private\"");
    // Errors do not reach the program.
    let error = editor.eval("x + \"a\"").unwrap_err();
    assert!(error.contains("BASE/1081"), "{error}");
    let error = editor.eval("nMissing").unwrap_err();
    assert!(error.contains("NMISSING"), "{error}");
    assert!(editor.eval("1 +").is_err());
    assert!(editor.eval("Break( 1 )").unwrap_err().contains("BREAK"));
    assert!(editor.eval("__Quit()").unwrap_err().contains("QUIT"));
    // Under the mouse nothing runs.
    assert_eq!(editor.eval_in(0, "n", "hover").unwrap(), "6");
    assert!(editor.eval_in(0, "Twice( n )", "hover").is_err());
    editor.break_at(vec![]);
    let (code, output) = editor.finish();
    assert_eq!((code, output.as_str()), (0, "\na b          7          5"));
}

#[test]
fn conditions_hits_and_log_points() {
    let text = "\
PROCEDURE Main()
   LOCAL i, n := 0
   FOR i := 1 TO 10
      n += i
      n += 0 ; n += 0
   NEXT
   ? n
   RETURN
";
    let mut editor = Editor::new("hits", text);
    editor.launch(
        "internalConsole",
        vec![
            object! { "line": 4, "condition": "i == 3" },
            object! { "line": 5, "hitCondition": "5" },
            object! { "line": 4, "logMessage": "i={i} {Str( n, 3 )}" },
            object! { "line": 7, "condition": "n" },
        ],
    );
    assert_eq!(editor.stopped(), at("breakpoint", "MAIN", 4));
    assert_eq!(editor.eval("i").unwrap(), "3");
    assert_eq!(editor.go("continue"), at("breakpoint", "MAIN", 5));
    assert_eq!(editor.eval("i").unwrap(), "5");
    // The second statement of the line is no new line, NEXT is none.
    assert_eq!(editor.go("next"), at("step", "MAIN", 4));
    assert_eq!(editor.go("continue"), at("breakpoint", "MAIN", 7));
    assert!(editor.output.contains("i=2   1\n"), "{}", editor.output);
    assert!(editor.output.contains("not a logical value"), "{}", editor.output);
    editor.finish();
}

const ERRORS: &str = "\
PROCEDURE Main()
   LOCAL o
   TRY
      Fails( 1 )
   CATCH o
      ? o:SubCode
   END
   AltD()
   ? \"after\"
   Fails( 2 )
   RETURN

FUNCTION Fails( n )
   RETURN n + \"x\"
";

#[test]
fn errors_and_altd() {
    let mut editor = Editor::new("errors", ERRORS);
    editor.launch("internalConsole", vec![]);
    // The handled error passes, AltD() stops at the next line.
    assert_eq!(editor.stopped(), at("pause", "MAIN", 9));
    let locals = editor.scope(0, "Locals");
    let o = editor.inside(locals)[0].1;
    assert!(editor.names(o).contains(&"SUBCODE=1081".to_string()));
    assert_eq!(editor.go("continue"), at("exception", "FAILS", 14));
    let info = editor.ask("exceptionInfo", object! { "threadId": 1 });
    assert_eq!(info.get("exceptionId").str(), Some("BASE/1081"));
    assert_eq!(editor.eval("n").unwrap(), "2");
    let (code, output) = editor.finish();
    assert_eq!(code, 1);
    assert!(output.contains("Error BASE/1081"), "{output}");
}

#[test]
fn all_errors_stop_once() {
    let mut editor = Editor::new("allerrors", ERRORS);
    editor.launch("internalConsole", vec![line(3)]);
    editor.stopped();
    editor.ask(
        "setExceptionBreakpoints",
        object! { "filters": vec![Json::from("all"), Json::from("unhandled")] },
    );
    assert_eq!(editor.go("continue"), at("exception", "FAILS", 14));
    assert_eq!(editor.go("continue"), at("pause", "MAIN", 9));
    assert_eq!(editor.go("continue"), at("exception", "FAILS", 14));
    assert_eq!(editor.finish().0, 1);
}

#[test]
fn objects_and_methods() {
    let text = "\
#include \"hbclass.ch\"
PROCEDURE Main()
   LOCAL o := Person():New( \"Eva\" )
   ? o:Greet()
   RETURN
CLASS Person
   DATA cName
   CLASSDATA nMade INIT 0
   METHOD New( cName )
   METHOD Greet()
HIDDEN:
   DATA nSecret INIT 7
ENDCLASS
METHOD New( cName ) CLASS Person
   ::cName := cName
   RETURN Self
METHOD Greet() CLASS Person
   LOCAL cText := \"Hi \" + ::cName
   RETURN cText
";
    let mut editor = Editor::new("objects", text);
    editor.launch("internalConsole", vec![line(19)]);
    assert_eq!(editor.stopped(), at("breakpoint", "PERSON:GREET", 19));
    assert_eq!(editor.eval("::cName").unwrap(), "\"Eva\"");
    assert_eq!(editor.eval("::nSecret").unwrap(), "7");
    assert_eq!(editor.eval_in(0, "Self:cName", "hover").unwrap(), "\"Eva\"");
    assert!(editor.eval_in(0, "Self:Greet", "hover").is_err());
    let locals = editor.scope(1, "Locals");
    let o = editor.inside(locals)[0].clone();
    assert_eq!(o.0, "O=PERSON");
    let names = editor.names(o.1);
    assert!(names.contains(&"CNAME=\"Eva\"".to_string()), "{names:?}");
    assert!(names.contains(&"NSECRET=7".to_string()), "{names:?}");
    assert!(names.contains(&"NMADE=0".to_string()), "{names:?}");
    let changed = object! { "variablesReference": o.1, "name": "CNAME", "value": "\"Jan\"" };
    editor.ask("setVariable", changed);
    assert_eq!(editor.eval("::cName").unwrap(), "\"Jan\"");
    editor.finish();
}

#[test]
fn tables() {
    let text = "\
PROCEDURE Main()
   DbCreate( \"debug_t\", { { \"NAME\", \"C\", 5, 0 }, { \"N\", \"N\", 5, 2 } } )
   USE debug_t ALIAS items
   APPEND BLANK
   REPLACE name WITH \"abc\", n WITH 1.5
   ? name
   ? name
   USE
   RETURN
";
    let mut editor = Editor::new("tables", text);
    editor.launch("internalConsole", vec![line(6)]);
    editor.stopped();
    let fields = editor.scope(0, "Fields of ITEMS");
    assert_eq!(editor.names(fields), ["NAME=\"abc  \"", "N=1.50"]);
    let areas = editor.scope(0, "Work areas");
    assert_eq!(editor.names(areas), ["1: ITEMS=record 1 of 1"]);
    let change = object! { "variablesReference": fields, "name": "NAME", "value": "\"xyz\"" };
    let changed = editor.ask("setVariable", change);
    assert_eq!(changed.get("value").str(), Some("\"xyz  \""));
    assert_eq!(editor.eval("items->n * 2").unwrap(), "3.00");
    assert_eq!(editor.finish().1, "\nxyz  \nxyz  ");
}

#[test]
fn program_in_a_terminal() {
    let mut editor = Editor::new("terminal", STEPS);
    editor.launch("integratedTerminal", vec![line(10)]);
    assert_eq!(editor.stopped(), at("breakpoint", "MAIN", 10));
    let (code, output) = editor.finish();
    assert_eq!((code, output.as_str()), (0, "\na b          7          5"));
}

#[test]
fn pause_and_disconnect() {
    let text = "\
PROCEDURE Main()
   LOCAL n := 0
   DO WHILE .T.
      n++
   ENDDO
   RETURN
";
    let mut editor = Editor::new("pause", text);
    editor.launch("internalConsole", vec![]);
    assert!(editor.eval_in_running());
    editor.ask("pause", object! { "threadId": 1 });
    assert_eq!(editor.stopped().0, "pause");
    // A breakpoint set while the program runs.
    editor.ask("continue", object! { "threadId": 1 });
    editor.break_at(vec![line(4)]);
    assert_eq!(editor.stopped(), at("breakpoint", "MAIN", 4));
    editor.ask("disconnect", object! {});
    assert!(editor.adapter.wait().unwrap().success());
}

impl Editor {
    /// While the program runs, expressions are refused.
    fn eval_in_running(&mut self) -> bool {
        let answer = self.try_ask("evaluate", object! { "expression": "1", "context": "repl" });
        answer.is_err()
    }
}

#[test]
fn threads() {
    let text = "\
PROCEDURE Main()
   LOCAL nMain := 7, pThread, hMutex := hb_mutexCreate()
   PRIVATE cWho := \"main\"
   pThread := hb_threadStart( @Work(), hMutex, 5 )
   hb_mutexSubscribe( hMutex )
   hb_mutexNotify( hMutex, 1 )
   hb_threadJoin( pThread )
   ? nMain
   RETURN

PROCEDURE Work( hMutex, nWork )
   PRIVATE cWho := \"work\"
   hb_mutexNotify( hMutex, 1 )
   nWork++
   nWork := Twice( nWork )
   ? nWork
   RETURN

FUNCTION Twice( n )
   RETURN n * 2
";
    let mut editor = Editor::new("threads", text);
    editor.launch("internalConsole", vec![line(14)]);
    assert_eq!(editor.stopped(), at("breakpoint", "WORK", 14));
    assert_eq!(editor.thread, 2);
    let list = editor.ask("threads", object! {});
    let list = list.get("threads").items();
    let names: Vec<&str> = list.iter().map(|t| t.get("name").str().unwrap()).collect();
    assert_eq!(names, ["Main", "Thread 2 WORK"]);
    assert_eq!(editor.eval("cWho").unwrap(), "\"work\"");

    // The main thread waits; its variables can be read and changed.
    editor.thread = 1;
    assert_eq!(editor.eval("cWho + hb_ntos( nMain )").unwrap(), "\"main7\"");
    let locals = editor.scope(0, "Locals");
    assert_eq!(editor.names(locals)[0], "NMAIN=7");
    editor.ask(
        "setVariable",
        object! { "variablesReference": locals, "name": "NMAIN", "value": "nMain + 1" },
    );
    editor.thread = 2;
    assert_eq!(editor.eval("nWork").unwrap(), "5");

    // Steps stay in the thread.
    assert_eq!(editor.go("next"), at("step", "WORK", 15));
    assert_eq!(editor.go("stepIn"), at("step", "TWICE", 20));
    assert_eq!(editor.go("stepOut"), at("step", "WORK", 16));
    assert_eq!(editor.thread, 2);
    editor.break_at(vec![line(8)]);
    assert_eq!(editor.go("continue"), at("breakpoint", "MAIN", 8));
    assert_eq!(editor.thread, 1);
    let (code, output) = editor.finish();
    assert_eq!((code, output.as_str()), (0, "\n        12\n         8"));
}

#[test]
fn compile_errors_end_the_session() {
    let mut editor = Editor::new("compile", "PROCEDURE Main()\n   LOCAL x, x\n   RETURN\n");
    let arguments = object! { "program": path(&editor.program), "console": "internalConsole" };
    let error = editor.try_ask("launch", arguments).unwrap_err();
    assert!(error.contains("not compiled"), "{error}");
    editor.wait("terminated");
    assert!(editor.output.contains("error[E3002]"), "{}", editor.output);
    let error = editor.try_ask("launch", object! {}).unwrap_err();
    assert!(error.contains("program"), "{error}");
}

/// The program stops on its own first line, not in its `ErrorSys()`.
#[test]
fn error_sys_is_not_the_entry() {
    let text = "PROCEDURE ErrorSys()\n   ErrorBlock( {| e | Break( e ) } )\n   RETURN\n\nPROCEDURE Main()\n   ? 1\n   RETURN\n";
    let mut editor = Editor::new("errorsys", text);
    let arguments = object! {
        "program": path(&editor.program), "console": "internalConsole", "stopOnEntry": true,
    };
    editor.ask("launch", arguments);
    editor.wait("initialized");
    editor.ask("configurationDone", object! {});
    assert_eq!(editor.stopped(), at("entry", "MAIN", 6));
    editor.ask("disconnect", object! {});
}
