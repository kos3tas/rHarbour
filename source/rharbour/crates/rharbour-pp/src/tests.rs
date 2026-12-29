use super::*;

/// Preprocesses `text` and renders the statements, one per line, with the
/// tokens separated by single spaces.
fn pp_with(text: &str, files: &[(&str, &str)]) -> (String, Diagnostics, Vec<String>) {
    // A directory of its own for every call: tests run in parallel, and
    // creating one directory from two threads can fail on Windows.
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("rharbour-pp-test-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for (name, content) in files {
        std::fs::write(dir.join(name), content).unwrap();
    }
    let mut map = SourceMap::new();
    let id = map.add(dir.join("t.prg"), text);
    let mut diags = Diagnostics::new();
    let out = preprocess(&mut map, id, &Options::default(), &mut diags);
    let mut rendered = String::new();
    let mut line = Vec::new();
    for token in &out.stream.tokens {
        match token.kind {
            TokenKind::Newline => {
                rendered.push_str(&line.join(" "));
                rendered.push('\n');
                line.clear();
            }
            TokenKind::Eof => {}
            _ => line.push(out.stream.text(&map, *token).to_string()),
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    (rendered, diags, out.messages)
}

fn pp(text: &str) -> String {
    let (out, diags, _) = pp_with(text, &[]);
    assert!(!diags.has_errors(), "{diags:?}");
    out
}

fn pp_errors(text: &str) -> Vec<&'static str> {
    let (_, diags, _) = pp_with(text, &[]);
    diags.iter().map(|d| d.code).collect()
}

#[test]
fn print_commands_become_calls() {
    assert_eq!(pp("? 1, 'a'\n??\n"), "QOut ( 1 , 'a' )\nQQOut ( )\n");
}

#[test]
fn defines_and_function_like_defines() {
    assert_eq!(
        pp("#define N 10\n#define SQ(x) ((x)*(x))\nx := SQ(N+1)\n"),
        "x := ( ( N + 1 ) * ( N + 1 ) )\n"
            .replace("N", "10")
            .as_str()
    );
    // A define name is case-sensitive; `(` must follow the name directly.
    assert_eq!(pp("#define n 1\nx := N + n\n"), "x := N + 1\n");
    assert_eq!(pp("#define F (1)\nx := F\n"), "x := ( 1 )\n");
    assert_eq!(
        pp("#define A B\n#define B 2\nx := A\n#undef B\ny := A\n"),
        "x := 2\ny := B\n"
    );
}

#[test]
fn conditional_compilation() {
    let text = "#define DEBUG\n#ifdef DEBUG\na()\n#else\nb()\n#endif\n#ifndef DEBUG\nc()\n#endif\n\
                #if 0\nd()\n#elif defined( DEBUG ) .AND. 2 * 3 == 6\ne()\n#else\nf()\n#endif\n\
                #if 0\n#if 1\ng()\n#else\nh()\n#endif\n#endif\n";
    assert_eq!(pp(text), "a ( )\ne ( )\n");
    assert_eq!(
        pp("#define V 3\n#if V > 2 .and. ! ( V == 4 )\nok()\n#endif\n"),
        "ok ( )\n"
    );
    assert_eq!(pp_errors("#if 1 +\n#endif\n"), vec!["E4018"]);
    assert_eq!(pp_errors("#endif\n"), vec!["E4011"]);
    assert_eq!(pp_errors("#error stop here\n"), vec!["E4014"]);
}

#[test]
fn include_files() {
    let (out, diags, messages) = pp_with(
        "#include \"defs.ch\"\n#stdout hello  world\n? ANSWER\n",
        &[("defs.ch", "#define ANSWER 42\n")],
    );
    assert!(!diags.has_errors(), "{diags:?}");
    assert_eq!(out, "QOut ( 42 )\n");
    assert_eq!(messages, vec!["hello  world"]);
    assert_eq!(pp_errors("#include \"missing.ch\"\n"), vec!["E4019"]);
}

#[test]
fn commands_with_optional_and_list_markers() {
    let rules = "#command SAY <x> [AT <r>, <c>] [COLOR <clr>] => DevSay( <x>, <r>, <c>, <clr> )\n";
    assert_eq!(
        pp(&format!("{rules}SAY 'a' COLOR 'W' AT 1, 2\nsay 'b'\n")),
        "DevSay ( 'a' , 1 , 2 , 'W' )\nDevSay ( 'b' , , , )\n"
    );
    // dBASE abbreviation to four letters for #command, not #xcommand.
    let rules =
        "#command DISPLAY <x> => ShowDisp( <x> )\n#xcommand XDISPLAY <x> => ShowXDisp( <x> )\n";
    assert_eq!(
        pp(&format!("{rules}DISP 1\nXDISP 2\n")),
        "ShowDisp ( 1 )\nXDISP 2\n"
    );
    assert_eq!(pp("STORE 0 TO a, b, c\n"), "a := b := c := 0\n");
}

#[test]
fn stringify_and_blockify_markers() {
    let rules = "#xcommand SHOW <x,...> => ShowIt( #<x>, <\"x\">, <(x)>, <{x}>, <.x.>, <.y.> )\n";
    let rules = rules.replace("=>", "[TO <y>] =>");
    assert_eq!(
        pp(&format!("{rules}SHOW a+1, (b), \"c\"\n")),
        "ShowIt ( 'a+1, (b), \"c\"' , \"a+1\" , \"(b)\" , '\"c\"' , \"a+1\" , ( b ) , \"c\" , \
         { | | a + 1 } , { | | ( b ) } , { | | \"c\" } , .T. , .F. )\n"
    );
}

#[test]
fn translates_apply_anywhere() {
    assert_eq!(
        pp("#xtranslate Twice( <x> ) => ( <x> * 2 )\ny := 1 + Twice( 3 )\n"),
        "y := 1 + ( 3 * 2 )\n"
    );
}

#[test]
fn command_results_split_statements() {
    assert_eq!(
        pp("#command BOTH <a> <b> => Q( <a> ) ; Q( <b> )\nBOTH 1 2\n"),
        "Q ( 1 )\nQ ( 2 )\n"
    );
}

#[test]
fn restricted_and_wild_markers() {
    let rules =
        "#command SW <x:ON,OFF> => Sw( <(x)> )\n#command NOTICE <*text*> => ShowNote( #<text> )\n";
    assert_eq!(
        pp(&format!("{rules}SW on\nNOTICE any (text) here\n")),
        "Sw ( \"on\" )\nShowNote ( \"any (text) here\" )\n"
    );
    assert_eq!(
        pp("SET EXACT ON\nSET DECIMALS TO 4\n"),
        "Set ( 1 , \"ON\" )\nSet ( 3 , 4 )\n"
    );
}

#[test]
fn cyclic_define_is_an_error() {
    assert_eq!(pp_errors("#define A A + 1\nx := A\n"), vec!["E4015"]);
}

#[test]
fn bad_rules_are_reported() {
    assert_eq!(pp_errors("#command FOO <x\n"), vec!["E4004"]);
    assert_eq!(pp_errors("#command FOO <x> => Bar( <y> )\n"), vec!["E4005"]);
    assert_eq!(
        pp_errors("#command FOO [<x> => Bar( <x> )\n"),
        vec!["E4009"]
    );
    assert_eq!(pp_errors("#define F(a,\n"), vec!["E4002"]);
    assert_eq!(pp_errors("#bogus\n"), vec!["E4022"]);
}

#[test]
fn optional_clauses_with_keywords_go_first() {
    // `hb_pp_matchPatternNew()`: `ADDITIVE` is not taken as an index name.
    assert_eq!(
        pp("SET INDEX TO second ADDITIVE\n"),
        "IF ! .T.\nordListClear ( )\nENDIF\nordListAdd ( \"second\" )\n"
    );
    let rules = "#command BAZ [<(x)> [, <(y)>]] [TO <t>] [<a:ADDITIVE>] => Qq( <(x)>, <(y)>, <t>, <.a.> )\n";
    assert_eq!(
        pp(&format!("{rules}BAZ p ADDITIVE TO q\nBAZ ADDITIVE\nBAZ p, r TO q\n")),
        "Qq ( \"p\" , , q , .T. )\nQq ( , , , .T. )\nQq ( \"p\" , \"r\" , q , .F. )\n"
    );
    assert_eq!(
        pp_errors("#command FOO [<x>] [<y>] => Bar( <x>, <y> )\n"),
        vec!["E4024"]
    );
}

#[test]
fn optional_result_clause_is_spaced_by_its_bracket() {
    // `<a> [<b>]` keeps the words apart; `<a>[<b>]` joins them.
    assert_eq!(
        pp("#xcommand FOO <a> [<*b*>] => BAR <a> [<b>] END\nFOO x INIT 0\n"),
        "BAR x INIT 0 END\n"
    );
    assert_eq!(
        pp("#xcommand FOO <a> [<b>] => BAR <a>[<b>]\nFOO x y\n"),
        "BAR xy\n"
    );
}

#[test]
fn directives_in_results_are_run() {
    assert_eq!(
        pp("#xcommand DEF <n> => #define <n> 5\nDEF FIVE\n? FIVE\n"),
        "QOut ( 5 )\n"
    );
}

#[test]
fn rules_can_be_removed() {
    // The newest rule with the pattern goes, the names of markers do not matter.
    let text = "#xcommand A <x> => one( <x> )\n#xcommand A <x> => two( <x> )\nA 1\n\
        #xuncommand A <y>\nA 1\n#xuncommand A <y> =>\n#ifndef X\nA( 1 )\n#endif\n";
    assert_eq!(pp(text), "two ( 1 )\none ( 1 )\nA ( 1 )\n");
    // One word removes every rule that starts with it, of the same kind.
    let text = "#translate F( <x> ) => 1\n#translate F( <x>, <y> ) => 2\n#xtranslate F{} => 3\n\
        #untranslate F\nx := F( 1 ) + F( 1, 2 )\n";
    assert_eq!(pp(text), "x := F ( 1 ) + F ( 1 , 2 )\n");
}

#[test]
fn statements_of_codeblocks_are_preprocessed() {
    let text = "#command RUN2 <x> WITH <b> => r( <b>, <x> )\n#define N 5\nRUN2 1 WITH {|x|\n\
        ? N\n#ifdef N\n? x\n#else\n? 3\n#endif\n}\ny := 1\n";
    assert_eq!(
        pp(text),
        "r ( { | x |\nQOut ( 5 )\nQOut ( x )\n} , 1 )\ny := 1\n"
    );
}

#[test]
fn strings_with_a_prefix_stay_whole() {
    assert_eq!(pp("? e\"a\\\"b\", d\"2026-01-02\"\n"), "QOut ( e\"a\\\"b\" , d\"2026-01-02\" )\n");
}
