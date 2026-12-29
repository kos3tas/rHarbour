//! The language server as an editor uses it: `rharbour lsp` over pipes.

use rharbour_dap::json::Json;
use rharbour_dap::object;
use rharbour_dap::protocol::read_message;
use rharbour_lsp::text::path_uri;
use std::collections::HashMap;
use std::io::{BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

struct Editor {
    server: Child,
    input: BufReader<ChildStdout>,
    output: ChildStdin,
    folder: PathBuf,
    next_id: i64,
    /// Diagnostics by the name of the file, the last ones.
    problems: HashMap<String, Vec<Json>>,
}

const MAIN: &str = "\
#include \"app.ch\"

PROCEDURE Main( cFile )
   LOCAL oList := MakeList( MAX_ROWS ), nRow
   nRow := oList:Add( \"č\", 1 )
   ? cFile, nRow
RETURN
";

const LIB: &str = "\
#include \"hbclass.ch\"

CREATE CLASS RowList
   VAR aRows INIT {}
   METHOD Add( cText, nKind )
ENDCLASS

METHOD Add( cText, nKind ) CLASS RowList
   AAdd( ::aRows, { cText, nKind } )
RETURN Len( ::aRows )

/* Makes an empty list. */
FUNCTION MakeList( nMax )
RETURN RowList():New()

STATIC FUNCTION Hidden()
RETURN NIL
";

impl Editor {
    fn new(name: &str, options: Json) -> Self {
        let folder = std::env::temp_dir().join(format!("rharbour-lsp-{name}-{}", std::process::id()));
        std::fs::create_dir_all(folder.join("inc")).unwrap();
        let write = |file: &str, text: &str| std::fs::write(folder.join(file), text).unwrap();
        write("app.hbp", "-oapp\n-iinc\nmain.prg\nlib.prg\n");
        write("inc/app.ch", "#define MAX_ROWS 10\n#xcommand PRINTROW <x> [AT <n>] => QOut( <x>, <n> )\n");
        write("main.prg", MAIN);
        write("lib.prg", LIB);
        let mut server = Command::new(env!("CARGO_BIN_EXE_rharbour"))
            .arg("lsp")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut editor = Editor {
            output: server.stdin.take().unwrap(),
            input: BufReader::new(server.stdout.take().unwrap()),
            server,
            folder,
            next_id: 0,
            problems: HashMap::new(),
        };
        let item = object! { "completionItem": object! { "snippetSupport": true } };
        let root = path_uri(&editor.folder);
        let answer = editor.ask(
            "initialize",
            object! {
                "processId": Json::Null,
                "rootUri": root,
                "initializationOptions": options,
                "capabilities": object! { "textDocument": object! { "completion": item } },
            },
        );
        assert!(answer.get("capabilities").get("definitionProvider").is_true());
        editor.tell("initialized", object! {});
        // The folders are read in the background.
        while editor.ask("workspace/symbol", object! { "query": "MakeList" }).items().is_empty() {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        editor
    }

    fn uri(&self, file: &str) -> String {
        path_uri(&self.folder.join(file))
    }

    fn send(&mut self, message: Json) {
        let body = message.to_string();
        write!(self.output, "Content-Length: {}\r\n\r\n{body}", body.len()).unwrap();
        self.output.flush().unwrap();
    }

    fn tell(&mut self, method: &str, params: Json) {
        self.send(object! { "jsonrpc": "2.0", "method": method, "params": params });
    }

    fn read(&mut self) -> Json {
        let message = read_message(&mut self.input).unwrap().expect("the server is alive");
        if message.get("method").str() == Some("textDocument/publishDiagnostics") {
            let params = message.get("params");
            let uri = params.get("uri").str().unwrap();
            let name = uri.rsplit('/').next().unwrap().to_string();
            self.problems.insert(name, params.get("diagnostics").items().to_vec());
        }
        message
    }

    fn try_ask(&mut self, method: &str, params: Json) -> Result<Json, Json> {
        self.next_id += 1;
        let id = self.next_id;
        self.send(object! { "jsonrpc": "2.0", "id": id, "method": method, "params": params });
        loop {
            let message = self.read();
            if message.get("id").int() == Some(id) {
                return match message.get("error") {
                    Json::Null => Ok(message.get("result").clone()),
                    error => Err(error.clone()),
                };
            }
        }
    }

    fn ask(&mut self, method: &str, params: Json) -> Json {
        self.try_ask(method, params).unwrap_or_else(|e| panic!("{method}: {e}"))
    }

    fn open(&mut self, file: &str, text: &str) {
        let item = object! { "uri": self.uri(file), "languageId": "rharbour", "version": 1, "text": text };
        self.tell("textDocument/didOpen", object! { "textDocument": item });
    }

    /// Opens or changes a file and waits for its messages: line, code and
    /// text of each.
    fn check(&mut self, file: &str, text: &str) -> Vec<(i64, String, String)> {
        self.open(file, text);
        let name = file.rsplit('/').next().unwrap();
        self.problems.remove(name);
        while !self.problems.contains_key(name) {
            self.read();
        }
        self.problems[name]
            .iter()
            .map(|p| {
                let line = p.get("range").get("start").get("line").int().unwrap();
                let text = |name: &str| p.get(name).str().unwrap().to_string();
                (line, text("code"), text("message"))
            })
            .collect()
    }

    /// Asks about the place marked `|` in a text of a file.
    fn at(&mut self, method: &str, file: &str, marked: &str) -> Json {
        let offset = marked.find('|').expect("a mark");
        let text = marked.replacen('|', "", 1);
        self.open(file, &text);
        let line = text[..offset].matches('\n').count();
        let start = text[..offset].rfind('\n').map_or(0, |i| i + 1);
        let position = object! { "line": line, "character": text[start..offset].encode_utf16().count() };
        let document = object! { "uri": self.uri(file) };
        self.ask(method, object! { "textDocument": document, "position": position })
    }

    /// Names offered at the mark in a line of Main().
    fn offered(&mut self, line: &str) -> Vec<String> {
        let text = MAIN.replace("   ? cFile, nRow\n", &format!("   {line}\n"));
        let list = self.at("textDocument/completion", "main.prg", &text);
        let mut items: Vec<(String, String)> = list
            .get("items")
            .items()
            .iter()
            .map(|i| (i.get("sortText").str().unwrap().into(), i.get("label").str().unwrap().into()))
            .collect();
        items.sort();
        items.into_iter().map(|(_, label)| label).collect()
    }

    /// `file:line` of the definitions at the mark.
    fn defined(&mut self, file: &str, marked: &str) -> Vec<String> {
        let found = self.at("textDocument/definition", file, marked);
        places(&found)
    }
}

fn places(found: &Json) -> Vec<String> {
    let place = |l: &Json| {
        let line = l.get("range").get("start").get("line").int().unwrap() + 1;
        format!("{}:{line}", l.get("uri").str().unwrap().rsplit('/').next().unwrap())
    };
    found.items().iter().map(place).collect()
}

impl Drop for Editor {
    fn drop(&mut self) {
        let _ = self.server.kill();
        let _ = self.server.wait();
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

#[test]
fn messages_of_the_compiler() {
    let mut editor = Editor::new("check", object! {});
    assert_eq!(editor.check("main.prg", MAIN), []);
    // The text of the editor counts, not the file.
    let wrong = MAIN.replace("? cFile, nRow", "IF nRow >\n   Misssing( 1 )");
    let problems = editor.check("main.prg", &wrong);
    assert_eq!((problems[0].0, problems[0].1.as_str()), (5, "E2001"));
    assert!(problems.iter().any(|p| p.0 == 6 && p.1 == "W0004" && p.2.contains("`Misssing`")), "{problems:?}");
    // A static function of another file cannot be called.
    let hidden = editor.check("main.prg", &MAIN.replace("? cFile, nRow", "Hidden()"));
    assert_eq!(hidden.len(), 1);
    assert_eq!(editor.check("main.prg", MAIN), []);
    // An error in a header shows at the #include that reads it.
    editor.open("inc/app.ch", "#define MAX_ROWS 10\n#bad\n");
    let problems = editor.check("main.prg", MAIN);
    assert_eq!((problems[0].0, problems[0].1.as_str()), (0, "E4022"));
    assert!(problems[0].2.starts_with("app.ch:2:"), "{problems:?}");
    let related = editor.problems["main.prg"][0].get("relatedInformation").items()[0].clone();
    assert!(related.get("location").get("uri").str().unwrap().ends_with("/inc/app.ch"));
    // A header alone is not a program.
    assert_eq!(editor.check("inc/app.ch", "#define MAX_ROWS 10\n#xtranslate A( <x> ) => B( <x> )\n"), []);
}

#[test]
fn settings_of_files_without_project() {
    let options = object! {
        "includePaths": vec![Json::from("inc")], "defines": vec![Json::from("TEST=2")], "unknownFunctions": false,
    };
    let mut editor = Editor::new("settings", options);
    let text = "#include \"app.ch\"\nPROCEDURE Other()\n#if TEST == 2\n   Nowhere( MAX_ROWS )\n#else\n   (\n#endif\nRETURN\n";
    assert_eq!(editor.check("other.prg", text), []);
    let settings = object! { "rharbour": object! { "unknownFunctions": true } };
    editor.tell("workspace/didChangeConfiguration", object! { "settings": settings });
    let problems = editor.check("other.prg", text);
    assert_eq!(problems[0].1, "E4019");
}

#[test]
fn completion() {
    let mut editor = Editor::new("complete", object! {});
    assert_eq!(editor.offered("? nR|"), ["nRow"]);
    let first = editor.offered("Ma|");
    assert_eq!(first[..2], ["Main", "MakeList"]);
    assert!(first.contains(&"MaxRow".to_string()));
    assert_eq!(editor.offered("? oList:|")[..2], ["Add", "aRows"]);
    assert_eq!(editor.offered("? MAX_|"), ["MAX_ROWS"]);
    assert_eq!(editor.offered("PRINT|")[0], "PRINTROW");
    assert_eq!(editor.offered("SET DELETED OF|")[0], "OFF");
    for nothing in ["? \"nR|\"", "// nR|", "LOCAL nR|", "/* nR| */"] {
        assert!(editor.offered(nothing).is_empty(), "{nothing}");
    }
    let text = MAIN.replace("app.ch", "ap|");
    let list = editor.at("textDocument/completion", "main.prg", &text);
    assert_eq!(list.get("items").items()[0].get("label").str(), Some("app.ch"));
    // Keywords follow the case of what is written, parameters get a place.
    let list = editor.at("textDocument/completion", "main.prg", &MAIN.replace("? cFile", "retu|"));
    let item = &list.get("items").items()[0];
    assert_eq!(item.get("textEdit").get("newText").str(), Some("return"));
    let list = editor.at("textDocument/completion", "main.prg", &MAIN.replace("? cFile", "? SubSt|"));
    let item = &list.get("items").items()[0];
    assert_eq!(item.get("textEdit").get("newText").str(), Some("SubStr( $0 )"));
}

#[test]
fn definitions_and_references() {
    let mut editor = Editor::new("define", object! {});
    let mark = |from: &str, to: &str| MAIN.replacen(from, to, 1);
    assert_eq!(editor.defined("main.prg", &mark("MakeList", "Make|List")), ["lib.prg:13"]);
    assert_eq!(editor.defined("main.prg", &mark(":Add", ":A|dd")), ["lib.prg:8"]);
    assert_eq!(editor.defined("main.prg", &mark("MAX_ROWS", "MAX_ROWS|")), ["app.ch:1"]);
    assert_eq!(editor.defined("main.prg", &mark("app.ch", "app|.ch")), ["app.ch:1"]);
    assert_eq!(editor.defined("main.prg", &mark("? cFile", "? c|File")), ["main.prg:3"]);
    // Between a method and its declaration.
    assert_eq!(editor.defined("lib.prg", &LIB.replacen("METHOD Add", "METHOD A|dd", 1)), ["lib.prg:8"]);
    let written = LIB.replace("METHOD Add( cText, nKind ) CLASS", "METHOD A|dd( cText, nKind ) CLASS");
    assert_eq!(editor.defined("lib.prg", &written), ["lib.prg:5"]);
    editor.open("main.prg", MAIN);
    let found = editor.at("textDocument/references", "lib.prg", &LIB.replace("FUNCTION MakeList", "FUNCTION Make|List"));
    assert_eq!(places(&found), ["lib.prg:13", "main.prg:4"]);
    let found = editor.at("textDocument/documentHighlight", "main.prg", &mark("nRow :=", "nR|ow :="));
    assert_eq!(found.items().len(), 3);
}

#[test]
fn hover_signatures_and_symbols() {
    let mut editor = Editor::new("hover", object! {});
    let mark = |from: &str, to: &str| MAIN.replacen(from, to, 1);
    let hover = editor.at("textDocument/hover", "main.prg", &mark("MakeList", "Make|List"));
    let text = hover.get("contents").get("value").str().unwrap().to_string();
    assert!(text.contains("FUNCTION MakeList( nMax )") && text.contains("Makes an empty list."), "{text}");
    let help = editor.at("textDocument/signatureHelp", "main.prg", &mark("\"č\", 1", "\"č\", |1"));
    let signature = &help.get("signatures").items()[0];
    assert_eq!(signature.get("label").str(), Some("Add( cText, nKind )"));
    assert_eq!(help.get("activeParameter").int(), Some(1));
    let help = editor.at("textDocument/signatureHelp", "main.prg", &mark("? cFile", "? Str( Max( 1, 2 ), |"));
    assert!(help.get("signatures").items()[0].get("label").str().unwrap().starts_with("Str( "));
    assert_eq!(help.get("activeParameter").int(), Some(1));
    editor.open("lib.prg", LIB);
    let document = object! { "textDocument": object! { "uri": editor.uri("lib.prg") } };
    let symbols = editor.ask("textDocument/documentSymbol", document);
    let names: Vec<_> = symbols.items().iter().map(|s| s.get("name").str().unwrap().to_string()).collect();
    assert_eq!(names, ["RowList", "RowList:Add", "MakeList", "Hidden"]);
    assert_eq!(symbols.items()[0].get("children").items().len(), 2);
}

#[test]
fn the_protocol_ends_cleanly() {
    let mut editor = Editor::new("end", object! {});
    let error = editor.try_ask("textDocument/nothing", object! {}).unwrap_err();
    assert_eq!(error.get("code").int(), Some(-32601));
    // A file that is not open has no answer.
    let document = object! { "uri": editor.uri("lib.prg") };
    let start = object! { "line": 0, "character": 0 };
    let hover = editor.ask("textDocument/hover", object! { "textDocument": document, "position": start });
    assert_eq!(hover, Json::Null);
    assert_eq!(editor.ask("shutdown", Json::Null), Json::Null);
    editor.tell("exit", Json::Null);
    assert!(editor.server.wait().unwrap().success());
}
