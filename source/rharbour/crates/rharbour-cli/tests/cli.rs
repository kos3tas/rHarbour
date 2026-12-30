//! Command line behaviour beyond the golden programs.

use std::path::{Path, PathBuf};
use std::process::Command;

fn bin() -> Command {
    Command::new(env!("CARGO_BIN_EXE_rharbour"))
}

fn golden(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../../tests/golden")
        .join(name)
}

#[test]
fn build_then_run_bytecode() {
    let out = std::env::temp_dir().join(format!("rharbour-cli-test-{}.rbc", std::process::id()));
    let status = bin()
        .arg("build")
        .arg(golden("hello.prg"))
        .arg("-o")
        .arg(&out)
        .status()
        .unwrap();
    assert!(status.success());
    let output = bin().arg("run").arg(&out).output().unwrap();
    std::fs::remove_file(&out).ok();
    assert!(output.status.success());
    let expected = std::fs::read_to_string(golden("hello.out")).unwrap();
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).replace("\r\n", "\n"),
        expected.replace("\r\n", "\n")
    );
}

#[test]
fn damaged_bytecode_is_rejected() {
    let path = std::env::temp_dir().join(format!("rharbour-cli-bad-{}.rbc", std::process::id()));
    std::fs::write(&path, b"RHBC\x01\x00garbage").unwrap();
    let output = bin().arg("run").arg(&path).output().unwrap();
    std::fs::remove_file(&path).ok();
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("error[E0002]"));
}

#[test]
fn compile_errors_go_to_stderr() {
    let path = std::env::temp_dir().join(format!("rharbour-cli-err-{}.prg", std::process::id()));
    std::fs::write(&path, "PROCEDURE Main()\n   LOCAL x, x\n   RETURN\n").unwrap();
    let output = bin().arg("run").arg(&path).output().unwrap();
    std::fs::remove_file(&path).ok();
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("error[E3002]"), "{stderr}");
}

/// Writes `files` into a fresh temporary directory and returns it.
fn temp_project(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rharbour-cli-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for (file, text) in files {
        if let Some(parent) = dir.join(file).parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(dir.join(file), text).unwrap();
    }
    dir
}

#[test]
fn preprocessor_error_directive_stops_compilation() {
    let dir = temp_project("pperr", &[("t.prg", "#error Not for this platform\n? 1\n")]);
    let output = bin().arg("run").arg(dir.join("t.prg")).output().unwrap();
    std::fs::remove_dir_all(&dir).ok();
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("error[E4014]: #error: 'Not for this platform'"),
        "{stderr}"
    );
}

#[test]
fn include_paths_and_command_line_defines() {
    let dir = temp_project(
        "ppinc",
        &[(
            "t.prg",
            "#include \"lib.ch\"\n#ifdef FAST\n? MODE, LIMIT\n#endif\n",
        )],
    );
    std::fs::create_dir_all(dir.join("inc")).unwrap();
    std::fs::write(dir.join("inc/lib.ch"), "#define LIMIT 10\n").unwrap();
    let output = bin()
        .arg("run")
        .arg(dir.join("t.prg"))
        .arg("-I")
        .arg(dir.join("inc"))
        .arg("-DFAST")
        .arg("-D")
        .arg("MODE=\"quick\"")
        .output()
        .unwrap();
    let pp = bin()
        .arg("pp")
        .arg(dir.join("t.prg"))
        .arg(format!("-I{}", dir.join("inc").display()))
        .arg("-DFAST")
        .arg("-DMODE=1")
        .output()
        .unwrap();
    std::fs::remove_dir_all(&dir).ok();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stderr}");
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).replace("\r\n", "\n"),
        "\nquick         10"
    );
    assert_eq!(String::from_utf8_lossy(&pp.stdout), "QOut ( 1 , 10 )\n");
}

/// The executable `rharbour build` makes for a source of a project.
fn built(dir: &Path, name: &str) -> PathBuf {
    dir.join(name)
        .with_extension(std::env::consts::EXE_EXTENSION)
}

#[test]
fn build_makes_a_standalone_program() {
    let dir = temp_project(
        "exe",
        &[
            (
                "app.prg",
                "PROCEDURE Main( cName )\n? cName, Twice( 21 ), hb_argc()\n\
                 ? File( hb_DirBase() + 'app.prg' ), &( '1+1' )\nErrorLevel( 3 )\nRETURN\n",
            ),
            ("lib.prg", "FUNCTION Twice( n )\nRETURN n * 2\n"),
        ],
    );
    let status = bin()
        .arg("build")
        .arg(dir.join("app.prg"))
        .arg(dir.join("lib.prg"))
        .status()
        .unwrap();
    assert!(status.success());
    std::fs::remove_file(dir.join("lib.prg")).unwrap();
    // Words the compiler knows are plain parameters of the program.
    let output = Command::new(built(&dir, "app"))
        .args(["--version", "//GT:cgi"])
        .output()
        .unwrap();
    let files = std::fs::read_dir(&dir).unwrap().count();
    std::fs::remove_dir_all(&dir).ok();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(3), "{stderr}");
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).replace("\r\n", "\n"),
        "\n--version         42          2\n.T.          2"
    );
    assert_eq!(files, 2, "no temporary file is left");
}

#[test]
fn build_does_not_replace_its_source() {
    let source = "PROCEDURE Main()\nRETURN\n";
    let dir = temp_project("exesrc", &[("app.prg", source)]);
    let path = dir.join("app.prg");
    let output = bin()
        .arg("build")
        .arg(&path)
        .arg("-o")
        .arg(&path)
        .output()
        .unwrap();
    let kept = std::fs::read_to_string(&path).unwrap();
    std::fs::remove_dir_all(&dir).ok();
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(kept, source);
}

#[test]
fn truncated_program_is_rejected() {
    let dir = temp_project("exebad", &[("app.prg", "PROCEDURE Main()\nRETURN\n")]);
    assert!(bin()
        .arg("build")
        .arg(dir.join("app.prg"))
        .status()
        .unwrap()
        .success());
    let program = built(&dir, "app");
    // Break the length of the attached data, which stands before the magic.
    let mut data = std::fs::read(&program).unwrap();
    let at = data.len() - 9;
    data[at] = 0xFF;
    std::fs::write(&program, data).unwrap();
    let output = Command::new(&program).output().unwrap();
    std::fs::remove_dir_all(&dir).ok();
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("error[E0006]"));
}

fn text(data: &[u8]) -> String {
    String::from_utf8_lossy(data).replace("\r\n", "\n")
}

#[test]
fn project_with_a_library_builds_and_runs() {
    let dir = temp_project(
        "hbp",
        &[
            (
                "shop.hbp",
                "# test\n../missing.hbp lib/tools.hbp\n-obin/shop -n -w3 -inc -gtcgi\n\
                 src/*.prg defs.ch -iinclude -Llib -ltools -lhbct\n\
                 -main=Start -runflag=first\n-3rd=rharbour_codepage=CSWIN\n",
            ),
            // STATIC functions of modules with the same file name, and
            // functions that replace built-in ones.
            (
                "src/a.prg",
                "#include \"inc.ch\"\nPROCEDURE Main()\n? 'not here'\nRETURN\n\
                 STATIC FUNCTION Name()\nRETURN 'a'\nFUNCTION NameA()\nRETURN Name() + INC\n",
            ),
            (
                "src/b.prg",
                "PROCEDURE Start( c1, c2 )\nPRIVATE Name := 'memvar'\n\
                 SHOW NameA(), Name(), NameTool(), Upper( 'x' ), c1, c2\n\
                 SHOW M->Name, hb_SetCodepage(), hb_DirBase() == ROOT\nRETURN\n\
                 FUNCTION Name()\nRETURN 'public'\nFUNCTION Upper( c )\nRETURN '<' + c + '>'\n",
            ),
            ("defs.ch", "#command SHOW <x,...> => ? <x>\n"),
            ("include/inc.ch", "#define INC '!'\n"),
            ("lib/tools.hbp", "-hblib src/a.prg -otools\n"),
            (
                "lib/src/a.prg",
                "STATIC s := 'tool'\nFUNCTION NameTool()\nRETURN Name() + s\n\
                 STATIC FUNCTION Name()\nRETURN 'lib '\nFUNCTION NameA()\nRETURN 'unused'\n",
            ),
        ],
    );
    let root = format!(
        "-DROOT=\"{}{}\"",
        dir.join("bin").display(),
        std::path::MAIN_SEPARATOR
    );
    // The name without extension finds the project.
    let project = dir.join("shop");
    let build = bin().arg("build").arg(&project).arg(&root).output().unwrap();
    let program = dir
        .join("bin/shop")
        .with_extension(std::env::consts::EXE_EXTENSION);
    let built = Command::new(program).args(["one", "two"]).output().unwrap();
    let run = bin()
        .arg("run")
        .arg(&project)
        .args([&root, "--", "two"])
        .output()
        .unwrap();
    std::fs::remove_dir_all(&dir).ok();
    let stderr = text(&build.stderr);
    assert!(build.status.success(), "{stderr}");
    assert_eq!(stderr.matches("warning").count(), 1, "{stderr}");
    assert!(stderr.contains("shop.hbp:2: `../missing.hbp` is ignored"));
    let expected = "\na! public lib tool <x> FIRST two\nmemvar CSWIN .T.";
    assert_eq!(text(&built.stdout), expected.replace("FIRST", "one"));
    assert_eq!(text(&run.stdout), expected.replace("FIRST", "first"));
}

#[test]
fn build_reports_undefined_functions() {
    let dir = temp_project(
        "undef",
        &[
            ("app.hbp", "-oapp a.prg b.prg $hb_pkg_x.hbm -lhbnf -lhbtip -lxhb -lhbwin\n"),
            (
                "a.prg",
                "PROCEDURE Main()\n? Subs( 'abc', 2 ), Here()\nIF .F.\n? NoSuchA(), \
                 Eval( {|| NoSuchA() } )\nENDIF\nRETURN\n",
            ),
            ("b.prg", "FUNCTION Here()\nRETURN Upper( 'x' )\n"),
        ],
    );
    let output = bin().arg("build").arg(dir.join("app.hbp")).output().unwrap();
    let ran = Command::new(built(&dir, "app")).output();
    std::fs::remove_dir_all(&dir).ok();
    let stderr = text(&output.stderr);
    assert!(output.status.success(), "{stderr}");
    assert_eq!(stderr.matches("W0004").count(), 1, "{stderr}");
    assert!(stderr.to_uppercase().contains("NOSUCHA"), "{stderr}");
    assert!(stderr.contains("a.prg:4"), "{stderr}");
    for known in ["SUBS", "HERE", "UPPER"] {
        assert!(!stderr.to_uppercase().contains(known), "{stderr}");
    }
    assert_eq!(stderr.matches("W0002").count(), 1, "{stderr}");
    assert_eq!(text(&ran.unwrap().stdout).trim(), "bc X");
}

#[test]
fn project_errors() {
    let dir = temp_project(
        "hbperr",
        &[
            ("bad.hbp", "one.prg two.prg\n"),
            ("one.prg", "PROCEDURE Main()\nLOCAL a, a\nRETURN\n"),
            ("two.prg", "PROCEDURE Two()\nLOCAL b, b\nRETURN\n"),
            ("twice.hbp", "ok.prg same.prg helper.c -lnothing -k -main=Nobody\n"),
            ("ok.prg", "PROCEDURE Main()\nRETURN\nPROCEDURE Both()\nRETURN\n"),
            ("same.prg", "PROCEDURE Both()\nRETURN\n"),
            ("dll.hbp", "-hbdyn ok.prg\n"),
        ],
    );
    let build = |name: &str| bin().arg("build").arg(dir.join(name)).output().unwrap();
    let bad = build("bad.hbp");
    let twice = build("twice.hbp");
    let dll = build("dll.hbp");
    let files = std::fs::read_dir(&dir).unwrap().count();
    std::fs::remove_dir_all(&dir).ok();
    assert_eq!(bad.status.code(), Some(1));
    let stderr = text(&bad.stderr);
    assert_eq!(stderr.matches("error[E3002]").count(), 2, "{stderr}");
    let stderr = text(&twice.stderr);
    assert_eq!(twice.status.code(), Some(1));
    for part in [
        "functions of these files will be missing: helper.c",
        "`-k` is ignored",
        "libraries not found, their functions will be missing: nothing",
        "warning[W0003]: function BOTH is defined in",
        "error[E0009]: no function NOBODY",
    ] {
        assert!(stderr.contains(part), "{part}: {stderr}");
    }
    assert!(text(&dll.stderr).contains("error[E0007]"));
    assert_eq!(files, 7, "nothing is written");
}

#[test]
fn project_runs_the_program_it_builds() {
    let dir = temp_project(
        "hbprun",
        &[
            ("app.hbp", "app -run -runflag=7\n"),
            (
                "app.prg",
                "PROCEDURE Main( c )\n? 'code', c\nErrorLevel( Val( c ) )\nRETURN\n",
            ),
        ],
    );
    let output = bin().arg("build").arg(dir.join("app.hbp")).output().unwrap();
    std::fs::remove_dir_all(&dir).ok();
    assert_eq!(output.status.code(), Some(7), "{}", text(&output.stderr));
    assert_eq!(text(&output.stdout), "\ncode 7");
}

#[test]
fn programs_with_the_debugger_run_without_a_screen() {
    let dir = temp_project(
        "cld",
        &[
            ("app.hbp", "app.prg util.prg -b -oproj\n"),
            ("app.prg", "PROCEDURE Main()\nLOCAL n := 1\nAltD()\n? Util( n )\nRETURN\n"),
            ("util.prg", "FUNCTION Util( n )\nLOCAL m := n + 1\nRETURN m\n"),
        ],
    );
    let path = |name: &str| dir.join(name);
    let run = |command: &mut Command| {
        let output = command.stdin(std::process::Stdio::null()).output().unwrap();
        (output.status.code(), text(&output.stdout), text(&output.stderr))
    };
    let (prg, util) = (path("app.prg"), path("util.prg"));
    let direct = run(bin().args(["run", "-b"]).args([&prg, &util]));
    let project = run(bin().arg("build").arg(path("app.hbp")));
    let program = run(&mut Command::new(built(&dir, "proj")));
    let bytecode = path("util.rbc");
    let compiled = run(bin().args(["build", "-b"]).arg(&util).arg("-o").arg(&bytecode));
    let module = rharbour_bytecode::decode(&std::fs::read(&bytecode).unwrap()).unwrap();
    let plain = run(bin().arg("build").arg(&util).arg("-o").arg(&bytecode));
    let start = run(bin().arg("cld").arg(&prg));
    let without = run(bin().arg("cld").arg(&bytecode));
    std::fs::remove_dir_all(&dir).ok();

    let good = (Some(0), "\n         2".to_string(), String::new());
    assert_eq!(direct, good);
    assert_eq!(project.0, Some(0), "{}", project.2);
    assert_eq!(program, good);
    assert_eq!((compiled.0, plain.0), (Some(0), Some(0)));
    let debug = module.debug.expect("debug information");
    assert_eq!(debug.functions[0].slots, ["N", "M"]);
    assert!(start.2.contains("the debugger needs a terminal"), "{}", start.2);
    assert!(without.2.contains("no debug information"), "{}", without.2);
    assert_eq!((start.0, without.0), (Some(2), Some(2)));
}

/// The default error handler writes the file of SET ERRORLOG; with
/// ADDITIVE the new report goes before the old one. A program with its own
/// `ErrorSys()`, here in its second module, has no such log.
#[test]
fn unhandled_errors_are_logged() {
    let dir = temp_project(
        "errorlog",
        &[
            ("first.prg", "PROCEDURE Main()\n   LOCAL a := { 1 }\n   ? a[ 5 ]\n   RETURN\n"),
            (
                "second.prg",
                "PROCEDURE Main()\n   SET ERRORLOG TO error.log ADDITIVE\n   Missing( 7 )\n   RETURN\n",
            ),
            (
                "own.prg",
                "PROCEDURE ErrorSys()\n   ErrorBlock( {| e | OutStd( \"own\", e:SubCode ), __Quit() } )\n   RETURN\n",
            ),
        ],
    );
    let run = |files: &[&str]| {
        let output = bin().arg("run").args(files).current_dir(&dir).output().unwrap();
        let log = std::fs::read(dir.join("error.log")).unwrap_or_default();
        (output, String::from_utf8_lossy(&log).into_owned())
    };
    let (own, no_log) = run(&["first.prg", "own.prg"]);
    let (first, one) = run(&["first.prg"]);
    let (_, two) = run(&["second.prg"]);
    std::fs::remove_dir_all(&dir).ok();

    let text = String::from_utf8_lossy(&own.stdout);
    assert!(text.contains("own") && text.contains("1132"), "{text}");
    assert_eq!(no_log, "");
    assert_eq!(first.status.code(), Some(1));
    assert!(one.contains("System Code........: 1132"), "{one}");
    assert!(one.contains("MAIN                  :       3 in Module: first.prg"), "{one}");
    let new = two.find("Undefined function").expect("the new report");
    let old = two.find("Bound error").expect("the old report");
    assert!(new < old, "{two}");
}

/// hb_processOpen() and the pipes of its programs, with this compiler as
/// the program that runs.
#[test]
fn programs_run_beside_a_program() {
    let dir = temp_project(
        "process",
        &[
            (
                "child.prg",
                "PROCEDURE Main( cMode )\n\
                 \x20  LOCAL cLine := Space( 80 ), nLen\n\
                 \x20  IF cMode == \"wait\"\n\
                 \x20     hb_idleSleep( 60 )\n\
                 \x20  ENDIF\n\
                 \x20  nLen := FRead( hb_GetStdIn(), @cLine, 80 )\n\
                 \x20  OutStd( \"got \" + Upper( Left( cLine, nLen ) ) )\n\
                 \x20  OutErr( \"note\" )\n\
                 \x20  ErrorLevel( 7 )\n\
                 \x20  RETURN\n",
            ),
            (
                "parent.prg",
                "PROCEDURE Main( cExe )\n\
                 \x20  LOCAL cRun := '\"' + cExe + '\" run --gt cgi child.prg -- '\n\
                 \x20  LOCAL nIn, nOut, nErr, nPid, h, c, n, cAll\n\
                 \x20  h := hb_processOpen( cRun + \"talk\", @nIn, @nOut, @nErr, .F., @nPid )\n\
                 \x20  ? h > 0, nIn > 0, nOut > 0, nErr > 0, nPid > 0\n\
                 \x20  ? FWrite( nIn, \"ahoj\" ), FClose( nIn )\n\
                 \x20  ? hb_processValue( h ), hb_processValue( h )\n\
                 \x20  c := Space( 100 )\n\
                 \x20  n := FRead( nOut, @c, 100 )\n\
                 \x20  ? n, Left( c, n )\n\
                 \x20  n := hb_PRead( nErr, @c, 100, 1000 )\n\
                 \x20  ? n, Left( c, n ), FRead( nErr, @c, 100 )\n\
                 \x20  ? FClose( nOut ), FClose( nErr )\n\
                 \x20  h := hb_processOpen( cRun + \"talk\", @nIn, @nOut, @nOut )\n\
                 \x20  FWrite( nIn, \"obe\" )\n\
                 \x20  FClose( nIn )\n\
                 \x20  cAll := \"\"\n\
                 \x20  DO WHILE ( n := hb_PRead( nOut, @c, 100, -1 ) ) > 0\n\
                 \x20     cAll += Left( c, n )\n\
                 \x20  ENDDO\n\
                 \x20  ? n, cAll, hb_processValue( h )\n\
                 \x20  FClose( nOut )\n\
                 \x20  h := hb_processOpen( cRun + \"wait\", @nIn, @nOut, @nOut )\n\
                 \x20  ? hb_processValue( h, .F. ), hb_processClose( h, .F. ), hb_processValue( h ) >= 0\n\
                 \x20  ? hb_processOpen( \"no_such_program_here\" )\n\
                 \x20  RETURN\n",
            ),
        ],
    );
    let output = bin()
        .current_dir(&dir)
        .args(["run", "--gt", "cgi", "parent.prg", "--"])
        .arg(env!("CARGO_BIN_EXE_rharbour"))
        .output()
        .unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    let lines: Vec<String> = text(&output.stdout).lines().map(|l| l.trim().to_string()).collect();
    assert_eq!(
        lines,
        [
            "",
            ".T. .T. .T. .T. .T.",
            "4 .T.",
            "7         -2",
            "8 got AHOJ",
            "4 note          0",
            ".T. .T.",
            "-1 got OBEnote          7",
            "-1 .T. .T.",
            "-1",
        ],
        "{}",
        text(&output.stderr)
    );
}

#[test]
fn modules_are_built_run_and_loaded() {
    let dir = temp_project(
        "hrb",
        &[
            ("one.prg", "FUNCTION One( x )\n? 'one', x\nRETURN Two()\n"),
            ("two.prg", "FUNCTION Two()\nRETURN 'two'\n"),
            (
                "main.prg",
                "#include \"hbhrb.ch\"\nPROCEDURE Main( cDir )\nLOCAL pOne, pTwo\n\
                 pOne := hb_hrbLoad( HB_HRB_BIND_LAZY, cDir + 'one' )\n\
                 pTwo := hb_hrbLoad( cDir + 'two.hrb' )\n? hb_hrbDo( pOne, 5 )\nRETURN\n",
            ),
            ("both.hbp", "-gh -omods/ one.prg two.prg\n"),
            ("alone.hbp", "-prgflag=-gh -oalone main.prg\n"),
        ],
    );
    let separator = std::path::MAIN_SEPARATOR;
    let build = |arguments: &[&str]| {
        let output = bin().arg("build").args(arguments).current_dir(&dir).output().unwrap();
        assert!(output.status.success(), "{}", text(&output.stderr));
        assert_eq!(text(&output.stderr), "");
    };
    let run = |program: &str, argument: String| {
        let output = bin()
            .args(["run", program, "--gt", "CGI", "--", &argument])
            .current_dir(&dir)
            .output()
            .unwrap();
        (text(&output.stdout), text(&output.stderr))
    };
    build(&["both.hbp"]);
    build(&["alone.hbp"]);
    build(&["one.prg", "two.prg", "-gh", "-o", "out"]);
    build(&["two.prg", "-gh"]);
    build(&["two.prg", "-o", "other.hrb"]);
    let expected = "\none          5\ntwo".to_string();
    let of_project = run("alone.hrb", format!("mods{separator}"));
    let of_files = run("main.prg", format!("out{separator}"));
    let same = std::fs::read(dir.join("two.hrb")).unwrap()
        == std::fs::read(dir.join("other.hrb")).unwrap();
    std::fs::remove_dir_all(&dir).ok();
    assert_eq!(of_project, (expected.clone(), String::new()));
    assert_eq!(of_files, (expected, String::new()));
    assert!(same);
}
