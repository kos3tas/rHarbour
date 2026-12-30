//! Compiler entry points shared by the command line and the VM.
//!
//! [`compile_macro`] is the run-time macro compiler: the text of `&cVar`
//! becomes a small module whose function 0 evaluates the expression. Like
//! xHarbour's macro compiler (`source/macro/macro.y`) it knows no LOCAL or
//! STATIC variables: every name is a PRIVATE/PUBLIC variable or a
//! function.

mod dynamic;

pub use dynamic::compile_modules;

use rharbour_bytecode::{MacroKind, MacroUnit};
use rharbour_diagnostics::{Diagnostic, Diagnostics};
use rharbour_lexer::TokenStream;
use rharbour_source::{SourceMap, Span};
use rharbour_syntax::ast;

/// Name of the function of a compiled macro.
pub const MACRO_FUNCTION: &str = "(MACRO)";

/// Parameter that receives the assigned value; no source name can match it.
const VALUE_PARAM: &str = "(value)";

/// Compiles the UTF-8 text of a macro. For [`MacroKind::Assign`] the text
/// must be an assignable expression and the function takes the value to
/// store; for [`MacroKind::List`] the function returns an array.
pub fn compile_macro(text: &str, kind: MacroKind) -> Result<MacroUnit, String> {
    let mut sources = SourceMap::new();
    let file = sources.add("(macro)", text);
    let mut diagnostics = Diagnostics::new();
    let tokens = rharbour_lexer::lex(file, text, &mut diagnostics);
    let stream = TokenStream::from_tokens(tokens);
    let expr = if kind == MacroKind::List {
        rharbour_syntax::parse_macro_list(&sources, &stream, &mut diagnostics).map(|items| {
            ast::Expr {
                kind: ast::ExprKind::Array(items.into_iter().map(Some).collect()),
                span: Span::new(file, 0, text.len() as u32),
            }
        })
    } else {
        rharbour_syntax::parse_macro(&sources, &stream, &mut diagnostics)
    };
    let expr = match expr {
        Some(expr) if !diagnostics.has_errors() => expr,
        _ => return Err(diagnostics.render(&sources)),
    };
    let is_block = matches!(expr.kind, ast::ExprKind::Block { .. });
    let span = Span::new(file, 0, text.len() as u32);
    let ident = |name: &str| ast::Ident {
        name: name.to_string(),
        span,
    };
    let (params, value) = if kind == MacroKind::Assign {
        let target =
            ast::Target::from_expr(expr).map_err(|_| "the macro is not a variable".to_string())?;
        let value = ast::Expr {
            kind: ast::ExprKind::Assign {
                target,
                op: None,
                value: Box::new(ast::Expr {
                    kind: ast::ExprKind::Var(ident(VALUE_PARAM)),
                    span,
                }),
            },
            span,
        };
        (vec![ident(VALUE_PARAM)], value)
    } else {
        (Vec::new(), expr)
    };
    let module = ast::Module {
        functions: vec![ast::Function {
            kind: ast::FunctionKind::Function,
            is_static: true,
            phase: ast::Phase::Call,
            variadic: false,
            critical: false,
            name: ident(MACRO_FUNCTION),
            params,
            body: vec![ast::Stmt {
                kind: ast::StmtKind::Return(Some(value)),
                span,
            }],
            span,
        }],
    };
    let hir = rharbour_sema::analyze(&sources, &module, &mut diagnostics);
    if diagnostics.has_errors() {
        return Err(diagnostics.render(&sources));
    }
    let program = rharbour_ir::lower(&hir);
    for function in &program.functions {
        let problems = rharbour_ir::validate(function);
        if !problems.is_empty() {
            return Err(problems.join("\n"));
        }
    }
    let module = rharbour_bytecode::generate(&program, "");
    Ok(MacroUnit { module, is_block })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compiles_expressions_and_assignments() {
        let unit = compile_macro("a + Len( \"xy\" )", MacroKind::Value).unwrap();
        assert!(!unit.is_block);
        assert_eq!(unit.module.functions[0].name, MACRO_FUNCTION);
        assert!(unit.module.symbols.contains(&"A".to_string()));
        let unit = compile_macro("a[ 2 ]", MacroKind::Assign).unwrap();
        assert_eq!(unit.module.functions[0].param_count, 1);
        assert!(compile_macro("{|| 1 }", MacroKind::Value).unwrap().is_block);
        assert!(compile_macro("1, 2", MacroKind::List).is_ok());
    }

    #[test]
    fn rejects_bad_text() {
        assert!(compile_macro("1 +", MacroKind::Value).is_err());
        assert!(compile_macro("a b", MacroKind::Value).is_err());
        assert!(compile_macro("1 + 2", MacroKind::Assign).is_err());
        assert!(compile_macro("", MacroKind::Value).is_err());
        assert!(compile_macro("1, 2", MacroKind::Value).is_err());
        assert!(compile_macro("", MacroKind::List).is_err());
    }
}

/// Sources of the PRG library bundled with rHarbour: name and text.
const LIBRARY: &[(&str, &str)] = &[
    ("class.prg", include_str!("../lib/class.prg")),
    ("object.prg", include_str!("../lib/object.prg")),
    ("get.prg", include_str!("../lib/get.prg")),
    ("getsys.prg", include_str!("../lib/getsys.prg")),
    ("tbrowse.prg", include_str!("../lib/tbrowse.prg")),
    ("dbedit.prg", include_str!("../lib/dbedit.prg")),
    ("browse.prg", include_str!("../lib/browse.prg")),
    ("dbcmds.prg", include_str!("../lib/dbcmds.prg")),
    ("memoedit.prg", include_str!("../lib/memoedit.prg")),
    ("guictrl.prg", include_str!("../lib/guictrl.prg")),
    ("listbox.prg", include_str!("../lib/listbox.prg")),
    ("menusys.prg", include_str!("../lib/menusys.prg")),
    ("ziparc.prg", include_str!("../lib/ziparc.prg")),
    ("ole.prg", include_str!("../lib/ole.prg")),
    ("clip53.prg", include_str!("../lib/clip53.prg")),
    ("mvsave.prg", include_str!("../lib/mvsave.prg")),
    ("hbsix.prg", include_str!("../lib/hbsix.prg")),
    ("sixmore.prg", include_str!("../lib/sixmore.prg")),
    ("ctget.prg", include_str!("../lib/ctget.prg")),
    ("cttools.prg", include_str!("../lib/cttools.prg")),
    ("pscript.prg", include_str!("../lib/pscript.prg")),
    ("tip.prg", include_str!("../lib/tip.prg")),
    ("tipcli.prg", include_str!("../lib/tipcli.prg")),
    ("clipcmd.prg", include_str!("../lib/clipcmd.prg")),
    ("convert.prg", include_str!("../lib/convert.prg")),
    ("ini.prg", include_str!("../lib/ini.prg")),
    ("frmlbl.prg", include_str!("../lib/frmlbl.prg")),
    ("nfdate.prg", include_str!("../lib/nfdate.prg")),
    ("nfmisc.prg", include_str!("../lib/nfmisc.prg")),
    ("xhbfunc.prg", include_str!("../lib/xhbfunc.prg")),
    ("xhbstream.prg", include_str!("../lib/xhbstream.prg")),
    ("xhblog.prg", include_str!("../lib/xhblog.prg")),
    ("xhbtable.prg", include_str!("../lib/xhbtable.prg")),
    ("xhbhtml.prg", include_str!("../lib/xhbhtml.prg")),
    ("xhbform.prg", include_str!("../lib/xhbform.prg")),
    ("xhbjs.prg", include_str!("../lib/xhbjs.prg")),
    ("xhbcgi.prg", include_str!("../lib/xhbcgi.prg")),
    ("nfscreen.prg", include_str!("../lib/nfscreen.prg")),
    ("nfadder.prg", include_str!("../lib/nfadder.prg")),
    ("nfclrsel.prg", include_str!("../lib/nfclrsel.prg")),
    ("errorsys.prg", include_str!("../lib/errorsys.prg")),
];

/// Names and texts of the bundled PRG library, for tools.
pub fn library_sources() -> &'static [(&'static str, &'static str)] {
    LIBRARY
}

/// Compiles the bundled PRG library (HBClass, HBObject, ...). Each source
/// becomes one module for `Vm::add_library`. The sources are part of
/// rHarbour, so an error in them is a bug and panics. The sources do not
/// depend on each other, so several threads share the work; the order of the
/// modules is always that of `LIBRARY`.
pub fn library() -> Vec<rharbour_bytecode::Module> {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get().min(8));
    // The longest sources first, so that no thread ends up with a long one.
    let mut order: Vec<usize> = (0..LIBRARY.len()).collect();
    order.sort_by_key(|&i| std::cmp::Reverse(LIBRARY[i].1.len()));
    let next = AtomicUsize::new(0);
    let work = || {
        let mut done = Vec::new();
        while let Some(&i) = order.get(next.fetch_add(1, Ordering::Relaxed)) {
            let (name, text) = LIBRARY[i];
            done.push((i, compile_library_source(name, text)));
        }
        done
    };
    let mut modules = std::thread::scope(|scope| {
        let helpers: Vec<_> = (1..threads)
            .filter_map(|_| {
                std::thread::Builder::new()
                    .stack_size(8 << 20)
                    .spawn_scoped(scope, work)
                    .ok()
            })
            .collect();
        let mut modules = work();
        for helper in helpers {
            match helper.join() {
                Ok(done) => modules.extend(done),
                Err(panic) => std::panic::resume_unwind(panic),
            }
        }
        modules
    });
    modules.sort_by_key(|(i, _)| *i);
    modules.into_iter().map(|(_, module)| module).collect()
}

fn compile_library_source(name: &str, text: &str) -> rharbour_bytecode::Module {
    let mut sources = SourceMap::new();
    let mut diagnostics = Diagnostics::new();
    let id = sources.add(name, text);
    let options = rharbour_pp::Options::default();
    let output = rharbour_pp::preprocess(&mut sources, id, &options, &mut diagnostics);
    let stem = name.trim_end_matches(".prg").to_ascii_uppercase();
    let ast = rharbour_syntax::parse(&sources, &output.stream, &stem, &mut diagnostics);
    let hir = rharbour_sema::analyze(&sources, &ast, &mut diagnostics);
    assert!(
        !diagnostics.has_errors(),
        "library {name}:\n{}",
        diagnostics.render(&sources)
    );
    let program = rharbour_ir::lower(&hir);
    let module = rharbour_bytecode::generate(&program, name);
    if let Err(e) = rharbour_bytecode::verify(&module) {
        panic!("library {name}: {e}");
    }
    module
}

/// Compiles preprocessed source text. `None` when there are errors, which are
/// among the diagnostics; the second value is for [`debug_info`].
pub fn compile_tokens(
    sources: &SourceMap,
    stream: &TokenStream,
    stem: &str,
    file_name: &str,
    diagnostics: &mut Diagnostics,
) -> Option<(rharbour_bytecode::Module, rharbour_sema::hir::Program)> {
    let ast = rharbour_syntax::parse(sources, stream, stem, diagnostics);
    let hir = rharbour_sema::analyze(sources, &ast, diagnostics);
    if diagnostics.has_errors() {
        return None;
    }
    let program = rharbour_ir::lower(&hir);
    for function in &program.functions {
        let problems = rharbour_ir::validate(function);
        if !problems.is_empty() {
            let mut diagnostic = Diagnostic::error(
                "E9001",
                format!("internal compiler error: invalid IR in {}", function.name),
            );
            for problem in problems {
                diagnostic = diagnostic.with_note(problem);
            }
            diagnostics.push(diagnostic);
            return None;
        }
    }
    let module = rharbour_bytecode::generate(&program, file_name);
    if let Err(e) = rharbour_bytecode::verify(&module) {
        let message = format!("internal compiler error: {e}");
        diagnostics.push(Diagnostic::error("E9002", message));
        return None;
    }
    Some((module, hir))
}

/// What a debugger needs to know about a module compiled from `program`.
pub fn debug_info(
    program: &rharbour_sema::hir::Program,
    sources: &SourceMap,
) -> rharbour_bytecode::DebugInfo {
    use rharbour_bytecode::{DebugInfo, FunctionDebug, StaticDebug};
    let mut info = DebugInfo::default();
    let mut ids = Vec::new();
    for function in &program.functions {
        let id = function.span.file;
        let file = ids.iter().position(|f| *f == id).unwrap_or_else(|| {
            let path = rharbour_source::absolute_path(sources.file(id).path());
            info.files.push(path.to_string_lossy().into_owned());
            ids.push(id);
            ids.len() - 1
        });
        info.functions.push(FunctionDebug {
            file: file as u32,
            slots: function
                .slots
                .iter()
                .map(|slot| slot.to_ascii_uppercase())
                .collect(),
            hidden: function.kind == rharbour_sema::hir::FunctionKind::Init,
        });
    }
    info.statics = program
        .statics
        .iter()
        .map(|(name, function)| StaticDebug {
            name: name.clone(),
            function: function.clone(),
        })
        .collect();
    info
}

#[cfg(test)]
mod library_tests {
    #[test]
    fn library_compiles() {
        assert_eq!(super::library().len(), super::LIBRARY.len());
    }
}
