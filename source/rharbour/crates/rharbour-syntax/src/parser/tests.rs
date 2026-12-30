use super::*;
use rharbour_source::SourceMap;

fn preprocess(
    map: &mut SourceMap,
    text: &str,
    diags: &mut Diagnostics,
) -> rharbour_lexer::TokenStream {
    let id = map.add("test.prg", text);
    rharbour_pp::preprocess(map, id, &rharbour_pp::Options::default(), diags).stream
}

fn parse_ok(text: &str) -> Module {
    let mut map = SourceMap::new();
    let mut diags = Diagnostics::new();
    let stream = preprocess(&mut map, text, &mut diags);
    let module = parse(&map, &stream, "test", &mut diags);
    assert!(diags.is_empty(), "{}", diags.render(&map));
    module
}

fn parse_err(text: &str) -> String {
    let mut map = SourceMap::new();
    let mut diags = Diagnostics::new();
    let stream = preprocess(&mut map, text, &mut diags);
    parse(&map, &stream, "test", &mut diags);
    assert!(diags.has_errors());
    diags.render(&map)
}

fn show_target(target: &Target) -> String {
    match target {
        Target::Var(name) => name.name.clone(),
        Target::Memvar(name) => format!("M->{}", name.name),
        Target::Index { base, index } => format!("{}[{}]", show(base), show(index)),
        Target::Send { object, message } => format!("{}:{}", show(object), message.name),
        Target::Macro(name) => format!("&({})", show(name)),
        Target::Field { alias, name } => format!("{}{}", show_alias(alias.as_ref()), name.name),
    }
}

fn show_alias(alias: Option<&Alias>) -> String {
    match alias {
        None => "FIELD->".into(),
        Some(Alias::Name(name)) => format!("{}->", name.name),
        Some(Alias::Expr(expr)) => format!("({})->", show(expr)),
    }
}

/// Renders an expression with explicit parentheses to check precedence.
fn show(expr: &Expr) -> String {
    match &expr.kind {
        ExprKind::Nil => "NIL".into(),
        ExprKind::Params => "...".into(),
        ExprKind::With => "WITH".into(),
        ExprKind::Logical(v) => if *v { ".T." } else { ".F." }.into(),
        ExprKind::Number(n) => n.clone(),
        ExprKind::String(s) => format!("{:?}", String::from_utf8_lossy(s)),
        ExprKind::Date { year, month, day } => format!("{{^{year}/{month}/{day}}}"),
        ExprKind::Var(i) => i.name.clone(),
        ExprKind::Memvar(i) => format!("M->{}", i.name),
        ExprKind::Ref(i) => format!("@{}", i.name),
        ExprKind::RefIndex { base, index } => format!("@{}[{}]", show(base), show(index)),
        ExprKind::RefTarget(target) => format!("@{}", show(target)),
        ExprKind::FuncRef(i) => format!("@{}()", i.name),
        ExprKind::Block { params, body, .. } => format!(
            "{{|{}| {}}}",
            params
                .iter()
                .map(|p| p.name.clone())
                .collect::<Vec<_>>()
                .join(","),
            match body {
                BlockBody::Exprs(body) => body.iter().map(show).collect::<Vec<_>>().join(","),
                BlockBody::Stmts(body) => format!("{} statements", body.len()),
            }
        ),
        ExprKind::Call { name, args } => format!(
            "{}({})",
            name.name,
            args.iter()
                .map(|a| a.as_ref().map_or(String::new(), show))
                .collect::<Vec<_>>()
                .join(",")
        ),
        ExprKind::IIf {
            cond,
            then_expr,
            else_expr,
        } => {
            let branch = |e: &Option<Box<Expr>>| e.as_deref().map_or(String::new(), show);
            format!(
                "IIF({},{},{})",
                show(cond),
                branch(then_expr),
                branch(else_expr)
            )
        }
        ExprKind::Unary { op, expr } => format!("({:?} {})", op, show(expr)),
        ExprKind::Binary { op, left, right } => {
            format!("({} {} {})", show(left), op.symbol(), show(right))
        }
        ExprKind::Array(items) => format!(
            "{{{}}}",
            items
                .iter()
                .map(|a| a.as_ref().map_or(String::new(), show))
                .collect::<Vec<_>>()
                .join(",")
        ),
        ExprKind::Index { base, index } => format!("{}[{}]", show(base), show(index)),
        ExprKind::Assign { target, op, value } => {
            format!(
                "({} {}= {})",
                show_target(target),
                op.map_or(":", |o| o.symbol()),
                show(value)
            )
        }
        ExprKind::IncDec {
            target,
            increment,
            prefix,
        } => {
            let sign = if *increment { "++" } else { "--" };
            if *prefix {
                format!("{sign}{}", show_target(target))
            } else {
                format!("{}{sign}", show_target(target))
            }
        }
        ExprKind::Macro(name) => format!("&({})", show(name)),
        ExprKind::MacroCall { name, args } => format!(
            "&({})({})",
            show(name),
            args.iter()
                .map(|a| a.as_ref().map_or(String::new(), show))
                .collect::<Vec<_>>()
                .join(",")
        ),
        ExprKind::Send {
            object,
            message,
            args,
        } => format!(
            "{}:{}({})",
            show(object),
            message.name,
            args.iter()
                .map(|a| a.as_ref().map_or(String::new(), show))
                .collect::<Vec<_>>()
                .join(",")
        ),
        ExprKind::List(items) => {
            format!("({})", items.iter().map(show).collect::<Vec<_>>().join(","))
        }
        ExprKind::Field { alias, name } => format!("{}{}", show_alias(alias.as_ref()), name.name),
        ExprKind::Aliased { alias, expr } => format!("{}[{}]", show_alias(Some(alias)), show(expr)),
    }
}

fn expr_of(text: &str) -> String {
    let module = parse_ok(&format!("x := {text}\n"));
    let StmtKind::Expr(Expr {
        kind: ExprKind::Assign { value, .. },
        ..
    }) = &module.functions[0].body[0].kind
    else {
        panic!("not an assignment")
    };
    show(value)
}

#[test]
fn precedence_follows_xharbour() {
    assert_eq!(expr_of("1 + 2 * 3"), "(1 + (2 * 3))");
    assert_eq!(expr_of("10 - 5 - 2"), "((10 - 5) - 2)");
    assert_eq!(expr_of("2 ^ 3 ^ 2"), "((2 ^ 3) ^ 2)");
    assert_eq!(expr_of("-2 ^ 2"), "((Neg 2) ^ 2)");
    assert_eq!(expr_of("a = b < c"), "(a = (b < c))");
    assert_eq!(expr_of("!a == b .AND. c"), "((Not (a == b)) .AND. c)");
    assert_eq!(expr_of("a .OR. b .AND. c"), "(a .OR. (b .AND. c))");
    assert_eq!(expr_of("\"a\" $ s + t"), "(\"a\" $ (s + t))");
}

#[test]
fn assignments_and_increments() {
    assert_eq!(expr_of("y := 2"), "(y := 2)");
    assert_eq!(expr_of("y += 2 * 3"), "(y += (2 * 3))");
    assert_eq!(expr_of("y++ + ++z"), "(y++ + ++z)");
}

#[test]
fn date_literals() {
    assert_eq!(expr_of("{^ 2026/12/15 } + 1"), "({^2026/12/15} + 1)");
    assert_eq!(expr_of("{^0/0/0}"), "{^0/0/0}");
}

#[test]
fn expression_lists() {
    assert_eq!(expr_of("( a := 1, F(), b )"), "((a := 1),F(),b)");
    assert_eq!(expr_of("( 1 ) + 2"), "(1 + 2)");
}

#[test]
fn hash_literals_are_hash_calls() {
    assert_eq!(expr_of("{=>}"), "HASH()");
    assert_eq!(expr_of("{ \"a\" => 1, 2 => { 3 } }"), "HASH(\"a\",1,2,{3})");
    assert_eq!(expr_of("{ 1 => }"), "HASH(1,)");
    assert_eq!(expr_of("{ a = b, c }"), "{(a = b),c}");
    assert_eq!(expr_of("x IN h"), "(x $ h)");
}

#[test]
fn calls_with_omitted_arguments() {
    assert_eq!(expr_of("F( , 2, )"), "F(,2,)");
    assert_eq!(expr_of("F()"), "F()");
}

#[test]
fn statement_level_equals_assigns() {
    let module = parse_ok("x = 1\n");
    assert!(matches!(
        module.functions[0].body[0].kind,
        StmtKind::Expr(Expr {
            kind: ExprKind::Assign { op: None, .. },
            ..
        })
    ));
}

#[test]
fn implicit_procedure_and_functions() {
    let module = parse_ok(
        "? 1\nFUNCTION Add( a, b )\nRETURN a + b\nSTATIC PROCEDURE P\n   ? 2\n   RETURN\n",
    );
    let names: Vec<_> = module
        .functions
        .iter()
        .map(|f| (f.name.name.as_str(), f.kind, f.is_static))
        .collect();
    assert_eq!(
        names,
        vec![
            ("TEST", FunctionKind::Implicit, false),
            ("Add", FunctionKind::Function, false),
            ("P", FunctionKind::Procedure, true)
        ]
    );
    assert_eq!(module.functions[1].params.len(), 2);
    assert_eq!(module.functions[2].body.len(), 2);
}

#[test]
fn control_statements() {
    let module = parse_ok(
        "PROCEDURE Main\n\
         LOCAL i, n := 0\n\
         IF n > 1\n ? 1\nELSEIF n == 0\n ? 2\nELSE\n ? 3\nENDIF\n\
         DO WHILE n < 3\n n++\n IF n == 2\n LOOP\n END\n ENDDO\n\
         WHILE .T.\n EXIT\n END\n\
         FOR i := 10 TO 1 STEP -2\n ? i\n NEXT i\n\
         RETURN\n",
    );
    let kinds: Vec<_> = module.functions[0]
        .body
        .iter()
        .map(|s| match &s.kind {
            StmtKind::Local(d) => format!("local{}", d.len()),
            StmtKind::If {
                branches,
                else_branch,
            } => format!("if{}{}", branches.len(), else_branch.is_some()),
            StmtKind::While { body, .. } => format!("while{}", body.len()),
            StmtKind::For { step, .. } => format!("for{}", step.is_some()),
            StmtKind::Return(_) => "return".into(),
            other => format!("{other:?}"),
        })
        .collect();
    assert_eq!(
        kinds,
        vec!["local2", "if2true", "while2", "while1", "fortrue", "return"]
    );
}

#[test]
fn print_statements_become_calls() {
    let module = parse_ok("? \"a\", 1\n??\n");
    let shown: Vec<_> = module.functions[0]
        .body
        .iter()
        .map(|s| match &s.kind {
            StmtKind::Expr(e) => show(e),
            _ => unreachable!(),
        })
        .collect();
    assert_eq!(shown, vec!["QOut(\"a\",1)", "QQOut()"]);
}

#[test]
fn bit_operators_bind_as_in_xharbour() {
    let cases = [
        // The left operand is everything before, the right one the next value.
        ("x := a & b = c", "(x := ((a & b) = c))"),
        ("x := a = b & c", "(x := ((a = b) & c))"),
        ("x := a & b + c * d", "(x := ((a & b) + (c * d)))"),
        ("x := a + b | c", "(x := ((a + b) | c))"),
        ("x := a | ( b + c )", "(x := (a | (b + c)))"),
        ("x := a ^^ b | c & d", "(x := (((a ^^ b) | c) & d))"),
        ("x := a < b << c", "(x := (a < (b << c)))"),
        ("x := a >> b << c", "(x := (a >> (b << c)))"),
        ("x := a << b >> c", "(x := ((a << b) >> c))"),
        ("x := a & b .AND. c | d", "(x := ((a & b) .AND. (c | d)))"),
        // `&name` stays a macro and `**` the power.
        ("x := a ^ b & c", "(x := ((a ^ b) & c))"),
        ("F( &a )", "F(&(a))"),
        ("x := a ** b", "(x := (a ^ b))"),
        ("o:&c++", "(__OBJSENDMSG(o,(\"_\" + c),(__OBJSENDMSG(o,c) + 1)) - 1)"),
    ];
    for (source, expected) in cases {
        let module = parse_ok(&format!("PROCEDURE Main\n{source}\n"));
        let StmtKind::Expr(expr) = &module.functions[0].body[0].kind else {
            panic!("{source}")
        };
        assert_eq!(show(expr), expected, "{source}");
    }
    // Without a space this is a macro, not an operator.
    parse_err("PROCEDURE Main\nx := a &b\n");
    parse_err("PROCEDURE Main\nx := a < < b\n");
}

#[test]
fn type_declarations_generate_nothing() {
    let module = parse_ok(
        "DECLARE F( @a AS NUMERIC, OPTIONAL b ) AS LOGICAL\n\
         PROCEDURE Main\nDECLARE C New() AS CLASS C  x AS STRING\nDECLARE p := 1, q[ 2 ]\n",
    );
    let main = module.functions.last().expect("Main");
    assert_eq!(main.body.len(), 1);
    assert!(matches!(&main.body[0].kind, StmtKind::Private(names) if names.len() == 2));
}

#[test]
fn if_function_is_an_expression() {
    let module = parse_ok("IF( a, b, c )\nx := IIF( a, , 2 )\n");
    let shown: Vec<String> = module.functions[0]
        .body
        .iter()
        .map(|s| match &s.kind {
            StmtKind::Expr(e) => show(e),
            _ => unreachable!(),
        })
        .collect();
    assert_eq!(shown, vec!["IIF(a,b,c)", "(x := IIF(a,,2))"]);
    let text = parse_err("PROCEDURE Main\n? IIF( a, b )\n");
    assert!(text.contains("error[E2004]"), "{text}");
}

#[test]
fn reports_unclosed_if_and_stray_endif() {
    let text = parse_err("PROCEDURE Main\nIF .T.\n? 1\n");
    assert!(
        text.contains("error[E2003]: IF without ENDIF or END"),
        "{text}"
    );
    let text = parse_err("PROCEDURE Main\nENDIF\n? 1\n");
    assert!(
        text.contains("`ENDIF` without a matching opening statement"),
        "{text}"
    );
}

#[test]
fn reports_syntax_error_and_continues() {
    let text = parse_err("PROCEDURE Main\nx := * 2\ny := )\n");
    assert_eq!(text.matches("error[E2001]").count(), 2, "{text}");
}

#[test]
fn arrays_and_indexing() {
    let module = parse_ok(
        "a := { 1, , { 2 } }\na[1, 2] := a[3][1] + {}[1]\na[i] += 1\n++a[1]\na[2]--\na[1] = 5\nx := F()[2]\n",
    );
    let shown: Vec<String> = module.functions[0]
        .body
        .iter()
        .map(|s| match &s.kind {
            StmtKind::Expr(e) => show(e),
            _ => unreachable!(),
        })
        .collect();
    assert_eq!(
        shown,
        vec![
            "(a := {1,,{2}})",
            "(a[1][2] := (a[3][1] + {}[1]))",
            "(a[i] += 1)",
            "++a[1]",
            "a[2]--",
            "(a[1] := 5)",
            "(x := F()[2])",
        ]
    );
    let text = parse_err("PROCEDURE Main\nF() := 1\n");
    assert!(text.contains("error[E2005]"), "{text}");
}

#[test]
fn codeblocks_references_and_memvars() {
    assert_eq!(expr_of("{|| 1 }"), "{|| 1}");
    assert_eq!(expr_of("{| a, B | a + B, a }"), "{|a,B| (a + B),a}");
    assert_eq!(expr_of("{|x| {|y| x + y } }"), "{|x| {|y| (x + y)}}");
    assert_eq!(expr_of("F( @a, b )"), "F(@a,b)");
    assert_eq!(expr_of("M->a + MEMVAR->b"), "(M->a + M->b)");
    assert_eq!(expr_of("M->a := 1"), "(M->a := 1)");
}

#[test]
fn variable_declarations() {
    let module = parse_ok(
        "STATIC s := 1\nPROCEDURE P\nSTATIC t, u := { 1 }\nMEMVAR m\nPRIVATE a := 1, b\nPUBLIC c\nPARAMETERS x, y\n",
    );
    assert!(matches!(&module.functions[0].body[0].kind, StmtKind::Static(d) if d.len() == 1));
    let body = &module.functions[1].body;
    assert!(matches!(&body[0].kind, StmtKind::Static(d) if d.len() == 2 && d[1].init.is_some()));
    assert!(matches!(&body[1].kind, StmtKind::Memvar(n) if n.len() == 1));
    assert!(matches!(&body[2].kind, StmtKind::Private(d) if d.len() == 2));
    assert!(matches!(&body[3].kind, StmtKind::Public(d) if d.len() == 1));
    assert!(matches!(&body[4].kind, StmtKind::Parameters(n) if n.len() == 2));
}

#[test]
fn fields_and_aliases() {
    assert_eq!(expr_of("CUSTOMER->NAME"), "CUSTOMER->NAME");
    assert_eq!(expr_of("FIELD->NAME"), "FIELD->NAME");
    assert_eq!(expr_of("_FIELD->NAME"), "FIELD->NAME");
    assert_eq!(expr_of("_FIELD->CUST->NAME"), "CUST->NAME");
    assert_eq!(expr_of("_FIELD->FIELD->NAME"), "FIELD->NAME");
    assert_eq!(expr_of("_FIELD->(cAlias)->NAME := 1"), "((cAlias)->NAME := 1)");
    assert_eq!(expr_of("M->NAME"), "M->NAME");
    assert_eq!(expr_of("MEMVAR->NAME"), "M->NAME");
    assert_eq!(expr_of("(cAlias)->NAME"), "(cAlias)->NAME");
    assert_eq!(expr_of("2->NAME"), "(2)->NAME");
    assert_eq!(expr_of("CUST->( RecNo() )"), "CUST->[RecNo()]");
    assert_eq!(expr_of("( n )->( RecNo(), Eof() )"), "(n)->[(RecNo(),Eof())]");
    assert_eq!(expr_of("CUST->NAME := 1"), "(CUST->NAME := 1)");
    assert_eq!(expr_of("(c)->AGE++"), "(c)->AGE++");
    let module = parse_ok("PROCEDURE P\nFIELD a, b IN cust\nFIELD c\n");
    let body = &module.functions[0].body;
    assert!(
        matches!(&body[0].kind, StmtKind::Field { names, alias: Some(a) } if names.len() == 2 && a.name.eq_ignore_ascii_case("CUST"))
    );
    assert!(matches!(&body[1].kind, StmtKind::Field { names, alias: None } if names.len() == 1));
}

#[test]
fn macros_and_sends() {
    assert_eq!(expr_of("&cVar"), "&(cVar)");
    assert_eq!(expr_of("&cVar."), "&(cVar)");
    assert_eq!(expr_of("&(c + \"x\")"), "&((c + \"x\"))");
    assert_eq!(expr_of("&a.b"), "&((a + \"b\"))");
    assert_eq!(expr_of("x&y.z"), "&(((\"x\" + y) + \"z\"))");
    assert_eq!(expr_of("&cFun(1, 2)"), "&(cFun)(1,2)");
    assert_eq!(expr_of("o:Name"), "o:Name()");
    assert_eq!(expr_of("o:Eval(1):x[2]"), "o:Eval(1):x()[2]");
}

#[test]
fn macro_blocks_keep_their_text() {
    let module = parse_ok("x := {|| &cVar + 1 }\ny := {|| 1 }\n");
    let texts: Vec<_> = module.functions[0]
        .body
        .iter()
        .map(|stmt| match &stmt.kind {
            StmtKind::Expr(Expr {
                kind: ExprKind::Assign { value, .. },
                ..
            }) => match &value.kind {
                ExprKind::Block { macro_text, .. } => macro_text.clone(),
                _ => panic!("not a block"),
            },
            _ => panic!("not an assignment"),
        })
        .collect();
    assert_eq!(texts, vec![Some("{ | | &cVar + 1 }".to_string()), None]);
}

#[test]
fn sequences_and_try() {
    let module = parse_ok(
        "BEGIN SEQUENCE\n x := 1\n BREAK\nRECOVER USING e\n ? e\nEND SEQUENCE\n\
         TRY\n x := 2\nCATCH oErr\n x := 3\nFINALLY\n x := 4\nEND\n",
    );
    let body = &module.functions[0].body;
    let StmtKind::Sequence { body: seq, recover, .. } = &body[0].kind else {
        panic!("not a sequence: {:?}", body[0].kind);
    };
    assert_eq!(seq.len(), 2);
    let recover = recover.as_ref().expect("recover");
    assert_eq!(recover.var.as_ref().map(|v| v.name.as_str()), Some("e"));
    let StmtKind::Try { catch, finally, .. } = &body[1].kind else {
        panic!("not a try");
    };
    assert_eq!(
        catch
            .as_ref()
            .and_then(|c| c.var.as_ref())
            .map(|v| v.name.as_str()),
        Some("oErr")
    );
    assert_eq!(finally.as_ref().map(Vec::len), Some(1));
}

#[test]
fn try_needs_a_handler() {
    let text = parse_err("TRY\n x := 1\nEND\n");
    assert!(
        text.contains("TRY section requires a CATCH or FINALLY handler"),
        "{text}"
    );
}

#[test]
fn macro_declarations() {
    let module = parse_ok("PRIVATE &cName, &cOther.x\n");
    let StmtKind::MacroDecl { public, names } = &module.functions[0].body[0].kind else {
        panic!("not a macro declaration");
    };
    assert!(!public);
    assert_eq!(names.len(), 2);
}

#[test]
fn do_case_sections() {
    let module = parse_ok(
        "PROCEDURE Main\nDO CASE\nCASE a\n? 1\nCASE b\nOTHERWISE\n? 2\nEND\nDO CASE\nENDCASE\n",
    );
    let body = &module.functions[0].body;
    let StmtKind::Case {
        branches,
        otherwise,
    } = &body[0].kind
    else {
        panic!("expected DO CASE, got {:?}", body[0].kind);
    };
    assert_eq!(branches.len(), 2);
    assert_eq!(show(&branches[0].0), "a");
    assert_eq!(branches[0].1.len(), 1);
    assert!(branches[1].1.is_empty());
    assert_eq!(otherwise.as_ref().map(Vec::len), Some(1));
    assert!(matches!(
        &body[1].kind,
        StmtKind::Case { branches, otherwise: None } if branches.is_empty()
    ));
}

#[test]
fn do_case_errors() {
    let errors = parse_err("PROCEDURE Main\nDO CASE\n? 0\nCASE a\nENDCASE\n");
    assert!(errors.contains("Mayhem in CASE handler"), "{errors}");
    let errors = parse_err("PROCEDURE Main\nDO CASE\nOTHERWISE\nCASE a\nENDCASE\n? 1\n");
    assert!(errors.contains("CASE or OTHERWISE does not match DO CASE"), "{errors}");
    assert!(!errors.contains("without a matching"), "{errors}");
    let errors = parse_err("PROCEDURE Main\nDO CASE\nCASE a\n");
    assert!(errors.contains("DO CASE without ENDCASE or END"), "{errors}");
}

#[test]
fn switch_sections() {
    let module = parse_ok(
        "PROCEDURE Main\nSWITCH n\nCASE 1\nCASE -2\n? 1\nEXIT\nCASE \"A\"\nCASE 7 - 1 + 1\n\
         CASE ( 7 - 1 ) + 1\nCASE 0x10\nDEFAULT\n? 2\nEND\nSWIT n\nCASE 1\nENDS\n",
    );
    let body = &module.functions[0].body;
    let StmtKind::Switch {
        value,
        cases,
        default,
    } = &body[0].kind
    else {
        panic!("expected SWITCH, got {:?}", body[0].kind);
    };
    assert_eq!(show(value), "n");
    let values: Vec<i64> = cases.iter().map(|c| c.value).collect();
    // The constant rules bind to the right as in xHarbour.
    assert_eq!(values, [1, -2, 65, 5, 7, 16]);
    assert!(cases[0].body.is_empty());
    assert_eq!(cases[1].body.len(), 2);
    assert_eq!(default.as_ref().map(Vec::len), Some(1));
    assert!(matches!(&body[1].kind, StmtKind::Switch { default: None, .. }));
}

#[test]
fn switch_errors() {
    let errors = parse_err("PROCEDURE Main\nSWITCH n\n? 0\nCASE 1\nEND\n");
    assert!(errors.contains("statements before the first CASE of SWITCH"), "{errors}");
    let errors = parse_err("PROCEDURE Main\nSWITCH n\nCASE \"ab\"\nCASE x\nCASE 1.5\nEND\n");
    // Strings of any length are valid CASE constants (Harbour).
    assert!(!errors.contains("'\"ab\"'"), "{errors}");
    assert!(errors.contains("Invalid SWITCH constant 'x'"), "{errors}");
    assert!(errors.contains("Invalid SWITCH constant '1.5'"), "{errors}");
    let errors = parse_err("PROCEDURE Main\nSWITCH n\nCASE 1\nDEFAULT\nCASE 2\nEND\n");
    assert!(errors.contains("CASE or DEFAULT does not match SWITCH"), "{errors}");
    let errors = parse_err("PROCEDURE Main\nSWITCH n\nEND\n");
    assert!(errors.contains("SWITCH needs a CASE"), "{errors}");
    let errors = parse_err("PROCEDURE Main\nSWITCH n\nCASE 1\n");
    assert!(errors.contains("SWITCH without ENDSWITCH or END"), "{errors}");
}

#[test]
fn keywords_abbreviate_to_four_letters() {
    let module = parse_ok(
        "PROC Main\nLOCA a\nPRIVAT b\nIF a\nELSEI b\nENDI\nDO WHIL a\nENDD\n\
         DO CASE\nCASE a\nOTHE\nENDC\nRETU\nSTAT FUNC Foo\nLOCAL Retur\nRetur += 1\nRETU Retur\n",
    );
    assert_eq!(module.functions.len(), 2);
    let main = &module.functions[0].body;
    assert!(matches!(main[0].kind, StmtKind::Local(_)));
    assert!(matches!(main[1].kind, StmtKind::Private(_)));
    assert!(matches!(main[2].kind, StmtKind::If { .. }));
    assert!(matches!(main[3].kind, StmtKind::While { .. }));
    assert!(matches!(main[4].kind, StmtKind::Case { .. }));
    assert!(matches!(main[5].kind, StmtKind::Return(None)));
    let foo = &module.functions[1];
    assert!(foo.is_static);
    // A word that abbreviates a keyword stays a variable before `+=`.
    assert!(matches!(foo.body[1].kind, StmtKind::Expr(_)));
    // Three letters are not enough.
    parse_err("PROCEDURE Main\nLOC a\n");
}

#[test]
fn harbour_declarations_and_references() {
    // LOCAL name[dims] starts as Array( dims ); @a[i] passes an element.
    assert_eq!(expr_of("Foo( @a[ 1, 2 ], @b )"), "Foo(@a[1][2],@b)");
    let module = parse_ok("PROCEDURE Main\nLOCAL a[ 3 ], b[ 2, n ][ 4 ]\n");
    let StmtKind::Local(decls) = &module.functions[0].body[0].kind else {
        panic!("expected LOCAL");
    };
    let inits: Vec<String> = decls.iter().map(|d| show(d.init.as_ref().unwrap())).collect();
    assert_eq!(inits, ["ARRAY(3)", "ARRAY(2,n,4)"]);
    assert_eq!(expr_of("Foo( @::b, @&c )"), "Foo(@Self:b(),@&(c))");
    let errors = parse_err("PROCEDURE Main\nFoo( @o:b( 1 ) )\n");
    assert!(errors.contains("E2013"), "{errors}");
    // BEGIN SEQUENCE WITH starts with __SEQBLOCK( block ).
    let module = parse_ok("PROCEDURE Main\nBEGIN SEQUENCE WITH b\n? 1\nEND\n");
    let StmtKind::Sequence { body, .. } = &module.functions[0].body[0].kind else {
        panic!("expected a sequence");
    };
    let StmtKind::Expr(call) = &body[0].kind else {
        panic!("expected __SEQBLOCK");
    };
    assert_eq!(show(call), "__SEQBLOCK(b)");
    // SWITCH takes strings of any length and OTHERWISE (Harbour).
    let module = parse_ok(
        "PROCEDURE Main\nSWITCH x\nCASE \".htm\"\nCASE \"a\"\nOTHERWISE\n? 1\nENDSWITCH\n",
    );
    let StmtKind::Switch { cases, default, .. } = &module.functions[0].body[0].kind else {
        panic!("expected SWITCH");
    };
    assert_eq!(cases[0].text.as_deref(), Some(&b".htm"[..]));
    assert_eq!((cases[1].value, cases[1].text.as_deref()), (97, Some(&b"a"[..])));
    assert_eq!(default.as_ref().map(Vec::len), Some(1));
}

/// The expression of `? <text>` in a function that may use `...`.
fn shown(text: &str) -> String {
    let module = parse_ok(&format!("PROCEDURE Main( ... )\nx := {text}\n"));
    let StmtKind::Expr(expr) = &module.functions[0].body[0].kind else {
        panic!("expected an expression");
    };
    let ExprKind::Assign { value, .. } = &expr.kind else {
        panic!("expected an assignment");
    };
    show(value)
}

#[test]
fn literals_with_a_prefix() {
    assert_eq!(shown("0d20261231"), "{^2026/12/31}");
    assert_eq!(shown("d\"2026-12-31\""), "{^2026/12/31}");
    assert_eq!(shown("0d0"), "{^0/0/0}");
    assert_eq!(shown(r#"e"a\tb\x41\"\101""#), r#""a\tbA\"A""#);
    assert!(shown("t\"2026-12-31 10:11:12.5\"").contains("2026,12,31,10,11,12,500"));
    for bad in ["0d20261301", "0d2026", "d\"2026-02-30\"", "t\"25:00\""] {
        let errors = parse_err(&format!("PROCEDURE Main\nx := {bad}\n"));
        assert!(errors.contains("E2015"), "{bad}: {errors}");
    }
}

#[test]
fn arguments_and_blocks_of_any_length() {
    assert_eq!(shown("F( 1, ... )"), "F(1,...)");
    let module = parse_ok(
        "FUNCTION F( a AS NUMERIC, ... )\nLOCAL b := {|x, ...|\n   LOCAL y := x\n   RETURN y\n}\nRETURN b\n",
    );
    let function = &module.functions[0];
    assert!(function.variadic);
    assert_eq!(function.params.len(), 1);
    let StmtKind::Local(decls) = &function.body[0].kind else {
        panic!("expected LOCAL");
    };
    let ExprKind::Block { body: BlockBody::Stmts(body), variadic, .. } =
        &decls[0].init.as_ref().unwrap().kind
    else {
        panic!("expected a codeblock with statements");
    };
    assert!(variadic);
    assert_eq!(body.len(), 2);
}

#[test]
fn init_and_exit_procedures() {
    let module = parse_ok("PROCEDURE Main\nINIT PROCEDURE A\nEXIT PROCEDURE B\n");
    let functions: Vec<_> = module.functions.iter().map(|f| (f.name.name.as_str(), f.phase)).collect();
    assert_eq!(
        functions,
        [("Main", Phase::Call), ("A$", Phase::Init), ("B$", Phase::Exit)]
    );
}

#[test]
fn with_object_and_globals() {
    let module = parse_ok("GLOBAL g := 1\nPROCEDURE Main\nWITH OBJECT o\n:a := :b\nEND\n");
    assert!(matches!(module.functions[0].body[0].kind, StmtKind::Global(_)));
    let StmtKind::WithObject { body, .. } = &module.functions[1].body[0].kind else {
        panic!("expected WITH OBJECT");
    };
    assert_eq!(body.len(), 1);
}
