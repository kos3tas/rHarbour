//! `init.cld` in the current folder; alone, as the folder belongs to the
//! whole process.

mod common;

use common::*;
use rharbour_runtime::gt::key::{ALT_LETTERS, ENTER, TAB};

const PROGRAM: &str = "PROCEDURE Main()\n   LOCAL n := 1\n   n++\n   n++\n   Inkey(0)\n   RETURN\n";

#[test]
fn settings_are_saved_and_read() {
    let folder = folder("init");
    std::env::set_current_dir(&folder).unwrap();
    let options = ALT_LETTERS[14];
    let run = debug(
        "init",
        PROGRAM,
        true,
        keys![
            "bp 4\nbp other\nwp n + 1\nmonitor local\nnum off\noptions tab 8\nwindow size 6 50\n",
            options, 's' as i32, ENTER, F5, F5, 'x' as i32
        ],
    );
    assert_eq!(run.unread, 0);
    let text = std::fs::read_to_string("init.cld").unwrap();
    for line in [
        "Options Colors {\"W+/BG\",\"N/BG\"",
        "Monitor Local",
        "Num Off",
        "Options Tab 8",
        "BP 4 test.prg",
        "BP OTHER",
        "WP n + 1",
        "Window Size 6 50",
    ] {
        assert!(text.contains(line), "`{line}` is not in\n{text}");
    }

    // Without the start at the first line the breakpoint of the file
    // stops the program.
    let run = debug("init", PROGRAM, false, keys![TAB, F5, 'x' as i32]);
    let shot = &run.shots[0];
    assert_eq!(shot.stands_at(), "n++");
    shot.has("Monitor: Local").has("0) N <Local, N>: 2").has("0) n + 1 <wp, N>: 3");

    std::fs::write("init.cld", "* remark\nOptions NoRunAtStartup\nbogus line\nOptions mono\n").unwrap();
    let run = debug("init", PROGRAM, false, keys![F5, 'x' as i32]);
    run.shots[0].has("2:    LOCAL n := 1");
    assert_eq!(run.shots[0].color(2, 0), 0x0F);
}
