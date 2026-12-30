use super::*;
use rharbour_bytecode::{verify, Function};

fn module(functions: Vec<Function>, symbols: &[&str]) -> Module {
    let module = Module {
        source_name: "t.prg".into(),
        codepage: None,
        strings: vec![b"x".to_vec()],
        symbols: symbols.iter().map(|s| s.to_string()).collect(),
        static_count: 0,
        globals: Vec::new(),
        thread_statics: Vec::new(),
        init: None,
        functions,
        debug: None,
    };
    verify(&module).unwrap();
    module
}

fn function(name: &str, params: u16, slots: u16, code: Vec<Op>) -> Function {
    Function {
        name: name.into(),
        is_static: false,
        phase: Phase::Call,
        captures: Vec::new(),
        param_count: params,
        slot_count: slots,
        line: 1,
        code,
    }
}

fn run(module: &Module) -> (Exit, String) {
    let mut out = Vec::new();
    let exit = Vm::new(module).run(&mut out);
    (exit, String::from_utf8(out).unwrap())
}

#[test]
fn calls_user_functions_and_builtins() {
    // MAIN: QQOut( TWICE( 21 ) ); TWICE( n ): RETURN n + n
    let main = function(
        "MAIN",
        0,
        0,
        vec![
            Op::PushInt(21),
            Op::Call { symbol: 1, argc: 1 },
            Op::Call { symbol: 0, argc: 1 },
            Op::Pop,
            Op::PushNil,
            Op::Return,
        ],
    );
    let twice = function(
        "TWICE",
        1,
        1,
        vec![Op::LoadLocal(0), Op::LoadLocal(0), Op::Add, Op::Return],
    );
    let (exit, out) = run(&module(vec![main, twice], &["QQOUT", "TWICE"]));
    assert_eq!(exit.code, 0);
    assert_eq!(out, "        42");
}

#[test]
fn missing_arguments_are_nil_and_extra_ones_dropped() {
    let main = function(
        "MAIN",
        0,
        0,
        vec![
            Op::Call { symbol: 1, argc: 0 },
            Op::PushInt(1),
            Op::PushInt(2),
            Op::Call { symbol: 1, argc: 2 },
            Op::Call { symbol: 0, argc: 2 },
            Op::Pop,
            Op::PushNil,
            Op::Return,
        ],
    );
    let first = function(
        "FIRST",
        1,
        2,
        vec![Op::LoadLocal(1), Op::Pop, Op::LoadLocal(0), Op::Return],
    );
    let (_, out) = run(&module(vec![main, first], &["QQOUT", "FIRST"]));
    assert_eq!(out, "NIL          1");
}

#[test]
fn errors_carry_the_call_stack() {
    let main = function(
        "MAIN",
        0,
        0,
        vec![Op::Line(3), Op::Call { symbol: 0, argc: 0 }, Op::Return],
    );
    let inner = function(
        "INNER",
        0,
        0,
        vec![
            Op::Line(7),
            Op::PushInt(1),
            Op::PushString(0),
            Op::Add,
            Op::Return,
        ],
    );
    let (exit, out) = run(&module(vec![main, inner], &["INNER"]));
    assert_eq!(exit.code, 1);
    assert!(out.contains("Error BASE/1081  Argument error: +"), "{out}");
    assert!(
        out.contains("Error at ...: INNER(7) in Module: t.prg"),
        "{out}"
    );
    assert!(
        out.contains("Called from : MAIN(3) in Module: t.prg"),
        "{out}"
    );
}

#[test]
fn zero_division_yields_zero_and_undefined_functions_fail() {
    let main = function(
        "MAIN",
        0,
        0,
        vec![
            Op::PushInt(1),
            Op::PushInt(0),
            Op::Div,
            Op::Call { symbol: 0, argc: 1 },
            Op::Pop,
            Op::Call { symbol: 1, argc: 0 },
            Op::Return,
        ],
    );
    let (exit, out) = run(&module(vec![main], &["QQOUT", "NOPE"]));
    assert!(out.starts_with("         0"), "{out}");
    assert!(
        out.contains("Error BASE/1001  Undefined function: NOPE"),
        "{out}"
    );
    assert_eq!(exit.code, 1);
}

#[test]
fn garbage_is_collected_while_running() {
    // FOR-like loop: slot 0 counts down from 5000; every pass builds a
    // two-element cycle that becomes garbage at once.
    let main = function(
        "MAIN",
        0,
        2,
        vec![
            Op::PushInt(5000),
            Op::StoreLocal(0),
            // 2: loop test
            Op::LoadLocal(0),
            Op::PushInt(0),
            Op::Greater,
            Op::JumpFalse(20),
            Op::PushNil,
            Op::ArrayNew(1),
            Op::StoreLocal(1),
            // slot1[1] := { slot1 }  (a cycle)
            Op::LoadLocal(1),
            Op::ArrayNew(1),
            Op::LoadLocal(1),
            Op::PushInt(1),
            Op::IndexStore,
            Op::LoadLocal(0),
            Op::PushInt(1),
            Op::Sub,
            Op::StoreLocal(0),
            Op::Jump(2),
            Op::PushNil,
            // 20:
            Op::PushNil,
            Op::Return,
        ],
    );
    let module = module(vec![main], &[]);
    let mut vm = Vm::new(&module);
    assert_eq!(vm.run(&mut Vec::new()).code, 0);
    assert!(vm.heap.live() < 3000, "live arrays: {}", vm.heap.live());
}

#[test]
fn runaway_recursion_stops() {
    let main = function(
        "MAIN",
        0,
        0,
        vec![Op::Call { symbol: 0, argc: 0 }, Op::Return],
    );
    let (exit, out) = run(&module(vec![main], &["MAIN"]));
    assert_eq!((exit.code, exit.message), (1, None));
    assert!(out.contains("Error BASE/1900  Call stack overflow"), "{out}");
    let shown = SHOWN_LEVELS - 1;
    assert_eq!(out.matches("Called from : MAIN(").count(), shown);
    assert!(out.contains(&format!("... and {} more", MAX_CALL_DEPTH + 1 - SHOWN_LEVELS)), "{out}");
}
