#!/usr/bin/env python3
"""Runs a program in a 25x80 pseudo terminal, types keys and prints the
screen as a terminal emulator (pyte) sees it.

Usage: ptyrun.py [--utf8] [--keys STEPS] -- command [args...]

STEPS is a list separated by "|": each step is typed after a pause of
half a second (an empty step only waits); "SNAP" prints the screen.
Python escapes work in steps: \\x1b[B is Down, \\r is Enter, \\x1bOQ is
F2, \\x1bc is Alt+C. The screen is printed once more at the end.

Each screen row is followed by a line "   @ from-to:fg/bg..." with the
cells whose colors are not white on black. Box characters print as the
letters of the VT100 line drawing set (l k m j q x), so that xHarbour's
GTTRM and rHarbour's TRM can be compared.

Needs: pip install pyte
"""
import argparse
import codecs
import fcntl
import os
import pty
import select
import struct
import sys
import termios
import time

import pyte


class Screen(pyte.Screen):
    # pyte does not take the private flag of some CSI sequences.
    def set_margins(self, *args, **kwargs):
        kwargs.pop("private", None)
        return super().set_margins(*args, **kwargs)


BOX = str.maketrans("┌┐└┘─│╔╗╚╝═║├┤┬┴┼", "lkmjqxlkmjqxtuwvn")
PLAIN = (("default", "default", False), ("white", "black", False))


def drain(fd, stream, decoder, seconds):
    end = time.time() + seconds
    while True:
        ready, _, _ = select.select([fd], [], [], max(0, end - time.time()))
        if not ready:
            return True
        try:
            data = os.read(fd, 65536)
        except OSError:
            return False
        if not data:
            return False
        # An incremental decoder: a UTF-8 character can be split between
        # two reads.
        stream.feed(decoder.decode(data))


def snap(screen):
    lines = [line.rstrip() for line in screen.display]
    while lines and not lines[-1]:
        lines.pop()
    print("---- screen (cursor %d,%d) ----" % (screen.cursor.y, screen.cursor.x))
    for y, line in enumerate(lines):
        print(line.translate(BOX))
        runs = []
        for x in range(screen.columns):
            ch = screen.buffer[y][x]
            fg = ch.fg
            if ch.bold and not fg.startswith("bright"):
                fg = "bright" + fg
            attr = (fg, ch.bg, ch.reverse)
            if runs and runs[-1][2] == attr:
                runs[-1][1] = x
            else:
                runs.append([x, x, attr])
        shown = ["%d-%d:%s/%s%s" % (a, b, at[0], at[1], "R" if at[2] else "")
                 for a, b, at in runs if at not in PLAIN]
        if shown:
            print("   @ " + " ".join(shown))
    sys.stdout.flush()


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--utf8", action="store_true", help="the program writes UTF-8 (rHarbour)")
    parser.add_argument("--keys", default="")
    parser.add_argument("command", nargs=argparse.REMAINDER)
    args = parser.parse_args()
    command = [c for c in args.command if c != "--"]
    encoding = "utf-8" if args.utf8 else "cp437"
    decoder = codecs.getincrementaldecoder(encoding)("replace")
    screen = Screen(80, 25)
    stream = pyte.Stream(screen)
    pid, fd = pty.fork()
    if pid == 0:
        os.environ.update(TERM="xterm", LINES="25", COLUMNS="80")
        os.execvp(command[0], command)
    fcntl.ioctl(fd, termios.TIOCSWINSZ, struct.pack("HHHH", 25, 80, 0, 0))
    # Time for the program to start.
    alive = drain(fd, stream, decoder, 3.0)
    for step in args.keys.split("|"):
        if not alive:
            break
        if step == "SNAP":
            snap(screen)
            continue
        if step:
            os.write(fd, codecs.decode(step, "unicode_escape").encode("latin-1"))
        alive = drain(fd, stream, decoder, 0.5)
    drain(fd, stream, decoder, 0.5)
    snap(screen)
    try:
        os.kill(pid, 9)
    except OSError:
        pass


main()
