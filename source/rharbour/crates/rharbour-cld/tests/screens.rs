//! The debugger with typed keys.

mod common;

use common::*;
use rharbour_runtime::gt::key::{self, ALT_LETTERS, CTRL_F, DEL, DOWN, END, ENTER, ESC, TAB, UP};

const PROGRAM: &str = r#"STATIC s_nCount := 0

PROCEDURE Main()
   LOCAL nSum := 0, i, aList := { 1, "two", { 3, 4 } }
   PRIVATE cPriv := "private"

   CLS
   @ 5, 10 SAY "Application screen"
   AltD()
   FOR i := 1 TO 3
      nSum += Twice( i )
      s_nCount++
   NEXT
   @ 7, 10 SAY "Sum " + Str( nSum, 5 )
   Inkey( 0 )
   RETURN

FUNCTION Twice( n )
   LOCAL nResult := n * 2
   RETURN nResult
"#;

fn alt(letter: char) -> i32 {
    ALT_LETTERS[(letter as u8 - b'a') as usize]
}

#[test]
fn stops_at_altd_and_steps() {
    let run = debug("steps", PROGRAM, false, keys![F8, F8, F10, F10, F4, ' ' as i32, F5, 'x' as i32]);
    let at: Vec<String> = run.shots[..5].iter().map(Shot::stands_at).collect();
    assert_eq!(at[0], "10:    FOR i := 1 TO 3");
    assert_eq!(at[1], "11:       nSum += Twice( i )");
    assert_eq!(at[2], "19:    LOCAL nResult := n * 2");
    assert_eq!(at[3], "20:    RETURN nResult");
    assert_eq!(at[4], "12:       s_nCount++");
    run.shots[0].has("F1-Help F2-Zoom F3-Repeat").has(" File  Locate  View  Run  Point ");
    // F4 shows the program's screen and any key goes back.
    run.shots[5].has("Application screen").lacks("F1-Help");
    run.shots[6].has("F1-Help").lacks("Application screen  ");
    // The program waits for its own key on its own screen.
    run.shots[7].has("Application screen").has("Sum    12").lacks("F1-Help");
    assert_eq!((run.exit.code, run.unread, run.shots.len()), (0, 0, 8));
}

#[test]
fn stops_at_the_first_line_and_quits() {
    let run = debug("start", PROGRAM, true, keys![ALT_X]);
    assert_eq!(run.shots.len(), 1);
    assert!(run.shots[0].stands_at().starts_with("4:"));
    assert!(!run.exit.failed);
}

#[test]
fn breakpoints() {
    let run = debug(
        "breakpoints",
        PROGRAM,
        true,
        keys![
            "bp 12\n", F5, F5, "bp twice\n", F5, "bp 13\n", ENTER, "bp nofile.prg x\n", F9, "delete all bp\n", F5,
            'x' as i32
        ],
    );
    let shots = &run.shots;
    assert!(shots[6].stands_at().starts_with("4:"));
    // Line 12 has the color of breakpoints.
    let row = (1..20).find(|row| shots[6].row(*row).contains("12: ")).unwrap();
    assert_eq!(shots[6].color(row, 1), 0x34);
    assert!(shots[7].stands_at().starts_with("10:"), "AltD()");
    assert!(shots[8].stands_at().starts_with("12:"));
    assert_eq!(run.unread, 0);
    let last = shots.last().unwrap();
    last.has("Sum    12").lacks("F1-Help");
}

#[test]
fn run_to_the_cursor() {
    let run = debug("cursor", PROGRAM, false, keys![DOWN, DOWN, F7, F7, F5, 'x' as i32]);
    assert!(run.shots[3].stands_at().starts_with("12:"));
    assert!(run.shots[4].stands_at().starts_with("12:"));
    run.shots[5].has("Sum    12");
}

#[test]
fn next_routine_and_animate() {
    let run = debug("routine", PROGRAM, false, keys![CTRL_F[4], F5, 'x' as i32]);
    assert!(run.shots[1].stands_at().starts_with("19:"));
    // Animate runs until the program waits for a key.
    let run = debug("animate", PROGRAM, false, keys![alt('r'), 'a' as i32, 'x' as i32]);
    run.shots[2].has("Sum    12").lacks("F1-Help");
    assert_eq!((run.shots.len(), run.unread), (3, 0));
    // A breakpoint ends it.
    let run = debug("animate2", PROGRAM, false, keys!["bp 20\nanimate\n", F5, "delete all\n", F5, 'x' as i32]);
    assert!(run.shots[14].stands_at().starts_with("20:"));
    assert!(run.shots[15].stands_at().starts_with("20:"));
}

#[test]
fn expressions() {
    let run = debug(
        "expressions",
        PROGRAM,
        false,
        keys![
            "? nSum + 5\n", "? aList\n", "? nSum := 100\n", "? cPriv\n", "? nobody\n", "bogus\n", F5, 'x' as i32
        ],
    );
    let after = |text: &str| run.shots.iter().any(|shot| shot.text().contains(text));
    assert!(after("│5 ") && after("│{ ... }") && after("│\"private\""));
    assert!(after("│Error: ") && after("│Command error"));
    run.shots.last().unwrap().has("Sum   112");
}

#[test]
fn monitor_changes_variables() {
    let run = debug(
        "monitor",
        PROGRAM,
        false,
        keys![
            alt('m'), 'l' as i32, "monitor static\n", TAB, DOWN, ENTER, "40\n", UP, ENTER, ESC, F5, 'x' as i32
        ],
    );
    let shots = &run.shots;
    shots[2].has("Monitor: Local").has("0) NSUM <Local, N>: 0").has("2) ALIST <Local, A>: { ... }");
    let with_static = &shots[17];
    with_static.has("Monitor: Local Static").has("0) S_NCOUNT <Static, N>: 0").has("1) NSUM");
    // The input box offers the old value, typing replaces it.
    shots[20].has("NSUM ──").has("│0 ");
    shots[23].has("1) NSUM <Local, N>: 40");
    run.shots.last().unwrap().has("Sum    52");
}

#[test]
fn arrays_are_browsed_and_changed() {
    let run = debug(
        "arrays",
        PROGRAM,
        false,
        keys!["?? aList\n", END, ENTER, ENTER, "9\n", ESC, ESC, "? aList[3,1]\n", F5, 'x' as i32],
    );
    let shots = &run.shots;
    shots[9].has("aList").has("[1]  N  1").has("[2]  C  \"two\"").has("[3]  A  { ... }");
    shots[11].has("[1]  N  3").has("[2]  N  4");
    shots[14].has("[1]  N  9");
    shots[29].has("│9  ");
}

#[test]
fn watchpoints_and_tracepoints() {
    let run = debug(
        "watch",
        PROGRAM,
        false,
        keys!["wp nSum * 2\ntp s_nCount\n", F5, F5, "delete tp 1\n", F5, 'x' as i32],
    );
    let shots = &run.shots;
    shots[24].has("Watch").has("0) nSum * 2 <wp, N>: 0").has("1) s_nCount <tp, N>: 0");
    assert_eq!(shots[25].stands_at(), "11:       nSum += Twice( i )");
    shots[25].has("0) nSum * 2 <wp, N>: 4").has("1) s_nCount <tp, N>: 1").has("Tracepoint: s_nCount");
    shots[26].has("0) nSum * 2 <wp, N>: 12").has("1) s_nCount <tp, N>: 2");
    shots.last().unwrap().has("Sum    12");
}

#[test]
fn watch_window_keys() {
    let run = debug(
        "watchkeys",
        PROGRAM,
        false,
        keys!["wp nSum\n", TAB, ENTER, "nSum+1\n", DEL, F5, 'x' as i32],
    );
    let shots = &run.shots;
    shots[17].has("0) nSum+1 <wp, N>: 1");
    shots[18].lacks("Watch");
}

#[test]
fn call_stack_shows_the_caller() {
    let run = debug(
        "stack",
        PROGRAM,
        false,
        keys![F8, F8, "callstack\nmonitor local\n", key::SH_TAB, key::SH_TAB, DOWN, UP, F5, 'x' as i32],
    );
    let shots = &run.shots;
    let shot = &shots[26];
    shot.has("Calls").has("TWICE").has("MAIN").has("0) N <Local, N>: 1");
    assert!(shots[29].text().contains("0) NSUM <Local, N>: 0"));
    assert!(shots[29].stands_at().starts_with("11:"));
    assert!(shots[30].stands_at().starts_with("19:"));
}

#[test]
fn unhandled_error_opens_the_debugger() {
    let source = "PROCEDURE Main()\n   LOCAL n := 1\n   ? n + 'a'\n   RETURN\n";
    let run = debug("error", source, false, keys![ENTER, "? n\n", F5, 'q' as i32]);
    run.shots[0].has("Argument error").has("Ok");
    assert!(run.shots[1].stands_at().starts_with("3:"));
    run.shots[5].has("│1  ");
    assert!(run.exit.failed);
    // An error the program handles does not.
    let source = "PROCEDURE Main()\n   BEGIN SEQUENCE\n   Break(1)\n   END\n   Inkey(0)\n   RETURN\n";
    let run = debug("handled", source, false, keys!['x' as i32]);
    run.shots[0].lacks("F1-Help");
}

#[test]
fn alt_d_stops_a_wait_for_a_key() {
    let source = "PROCEDURE Main()\n   LOCAL n := 7\n   ? 'waiting'\n   Inkey( 0 )\n   ? n\n   Inkey( 0 )\n   RETURN\n";
    let run = debug("altd", source, false, keys![key::ALT_D, "? n := 8\n", F10, 'a' as i32, F5, 'x' as i32]);
    run.shots[0].has("waiting").lacks("F1-Help");
    assert!(run.shots[1].stands_at().starts_with("4:"));
    // The step is not over before the key comes: the program's screen.
    run.shots[11].has("waiting").lacks("F1-Help");
    assert!(run.shots[12].stands_at().starts_with("5:"));
    run.shots[13].has("8");
}

#[test]
fn work_areas() {
    let folder = folder("areas").join("wa.dbf");
    let source = format!(
        "PROCEDURE Main()\n   LOCAL cFile := '{}'\n   DbCreate( cFile, {{ {{'NAME','C',10,0}}, {{'QTY','N',5,1}} }} )\n   USE (cFile) ALIAS stock\n   APPEND BLANK\n   REPLACE name WITH 'nail', qty WITH 2.5\n   AltD()\n   ? qty\n   Inkey(0)\n   USE\n   RETURN\n",
        folder.display()
    );
    let run = debug("areas", &source, false, keys![F6, TAB, DOWN, ENTER, "3.5\n", ESC, F5, 'x' as i32]);
    let shots = &run.shots;
    shots[1]
        .has("1: STOCK")
        .has("record 1 of 1")
        .has("Bof: .F.  Eof: .F.  Found: .F.  Deleted: .F.")
        .has("NAME       C    10  0  \"nail      \"")
        .has("QTY        N     5  1  2.5");
    shots[8].has("QTY        N     5  1  3.5");
    shots.last().unwrap().has("3.5");
}

#[test]
fn search_and_goto() {
    let run = debug(
        "search",
        PROGRAM,
        false,
        keys!["find twice\n", "next\n", "next\n", "x", ESC, F9, ENTER, "goto 14\n", F9, "list bp\n", ESC, "find nowhere\n", ENTER, F5, 'x' as i32],
    );
    let texts = || run.shots.iter().map(Shot::text);
    // Line 18 has no statement, line 14 has one.
    assert!(texts().any(|text| text.contains("There is no statement on this line")));
    assert!(texts().any(|text| text.contains("'twice' not found")));
    assert!(texts().any(|text| text.contains("0) 14 test.prg")));
    assert!(texts().any(|text| text.contains("'nowhere' not found")));
}

#[test]
fn windows_and_help() {
    let run = debug(
        "windows",
        PROGRAM,
        false,
        keys![F2, F2, F1, DOWN, ESC, "window size 8 40\n", "window move 5 20\n", alt('w'), 't' as i32, F5, 'x' as i32],
    );
    let shots = &run.shots;
    assert!(shots[1].row(23).starts_with('╚'));
    assert!(shots[2].row(18).starts_with('╚'));
    shots[3].has("About Help").has("Page 1 of 1").has("Return to the debugger");
    shots[4].has("Run to the next routine");
    let moved = &shots[5 + 17 + 17];
    assert!(moved.row(5).chars().nth(20) == Some('╔') && moved.row(12).chars().nth(59) == Some('╝'), "{}", moved.text());
    assert!(shots[5 + 17 + 17 + 2].row(1).starts_with('╔'));
}

#[test]
fn letters_of_the_source() {
    let source = "PROCEDURE Main()\n   ? 'Příliš žluťoučký kůň'\n   Inkey(0)\n   RETURN\n";
    let run = debug("letters", source, true, keys![F5, 'x' as i32]);
    run.shots[0].has("╔[■]═").has("? 'Příliš žluťoučký kůň'");
}
