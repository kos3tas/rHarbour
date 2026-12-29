#!/usr/bin/env python3
"""Runs one test file of xHarbour's hbtest suite with rHarbour.

Usage: run.py <rt_file> <Main_X> [--rharbour PATH] [--work DIR]
Example: run.py rt_str Main_STR

The test file is read from references/xharbour/utils/hbtest, a Main
procedure and the driver (driver.prg) are added and the result is written
to a work directory (default: target/hbtest), then run with rharbour.
Lines with non-ASCII bytes, aliases (->) and class syntax (::) are
skipped because rHarbour cannot compile them yet. The expected values of
hbtest come from Harbour and Clipper: a failure is a lead to check against
the xHarbour sources, not a verdict.
"""
import argparse
import pathlib
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parents[2]
HBTEST = ROOT / "references" / "xharbour" / "utils" / "hbtest"
INCLUDE = ROOT / "references" / "xharbour" / "include"

MAIN = """#define INIT
PROCEDURE Main()
   PUBLIC s_nPass := 0, s_nFail := 0, s_nCount := 0
   Driver()
   RETURN
"""


def skipped(line):
    return any(ord(c) > 127 for c in line) or "->" in line or "::" in line


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("file")
    parser.add_argument("main")
    exe = ROOT / "source" / "rharbour" / "target" / "debug" / "rharbour"
    parser.add_argument("--rharbour", default=str(exe))
    parser.add_argument("--work", default=str(ROOT / "source" / "rharbour" / "target" / "hbtest"))
    args = parser.parse_args()

    text = (HBTEST / f"{args.file}.prg").read_text(encoding="latin-1")
    lines = ["// skipped line" if skipped(l) else l for l in text.split("\n")]
    text = "\n".join(lines)
    key = '#include "rt_vars.ch"'
    cut = text.index(key) + len(key)
    # Main goes before the first routine, after file-wide declarations
    # such as MEMVAR.
    starts = [text.find(s, cut) for s in ("\nFUNCTION ", "\nPROCEDURE ", "\nSTATIC ")]
    starts = [i for i in starts if i != -1]
    if starts:
        cut = min(starts)
    driver = (pathlib.Path(__file__).parent / "driver.prg").read_text()
    driver = driver.replace("RT_MAIN()", f"{args.main}()")
    program = '#include "error.ch"\n' + text[:cut] + "\n" + MAIN + text[cut:] + "\n" + driver

    work = pathlib.Path(args.work)
    work.mkdir(parents=True, exist_ok=True)
    target = work / f"{args.file}.prg"
    target.write_text(program, encoding="latin-1")
    result = subprocess.run(
        [args.rharbour, "run", str(target), "-I", str(HBTEST), "-I", str(INCLUDE)]
    )
    return result.returncode


if __name__ == "__main__":
    sys.exit(main())
