# Preprocessor

The preprocessor (crate `rharbour-pp`) stands between the lexer and the parser. It reads the tokens of a source file, executes directives and rewrites commands by rules. Its behaviour matches the xHarbour preprocessor (`source/pp/ppcore.c` @ `13f796c`); deviations are at the end of this page.

```text
source → lexer → preprocessor → parser → semantics → IR → bytecode → VM
```

Tokens created by the preprocessor carry their own text, but their span points to the code they replaced. Error messages and `ProcLine()` therefore point to the line where the command stands in the program. Code from `#include` files has the lines of its own file.

## Directives

Names of directives are compared as in dBASE: case-insensitively, and the first four characters are enough (`#defi`, `#comm`).

| Directive | Meaning |
| --- | --- |
| `#define NAME [text]` | replacement of a name; case-sensitive |
| `#define F( a, b ) text` | replacement with parameters; `(` must follow the name immediately |
| `#undef NAME` | removes the last definition |
| `#ifdef`, `#ifndef`, `#if`, `#elif`, `#else`, `#endif` | conditional compilation |
| `#include "file"`, `#include <file>` | inserts a file |
| `#command`, `#xcommand`, `#ycommand` | a rule for a whole command |
| `#translate`, `#xtranslate`, `#ytranslate` | a rule for part of a command |
| `#uncommand`, `#xuncommand`, `#yuncommand` | removes a rule for a whole command |
| `#untranslate`, `#xuntranslate`, `#yuntranslate` | removes a rule for part of a command |
| `#error text` | compile error E4014 |
| `#stdout text`, `#message "text"` | prints a text during compilation |
| `#pragma __text` and others | [blocks of text](#blocks-of-text) |
| other `#pragma`, `#line` | ignored |

A directive continues on the next line if its line ends with `;`. The first line of a file starting with `#!` is skipped.

### Blocks of text

As in Harbour, a text of several lines can stand in the source as it is, without quotes:

```foxpro
#pragma __cstream | cPage := %s
<h1 class="title">Customers</h1>
<p>two\nlines</p>
#pragma __endtext
```

| Directive | The program gets |
| --- | --- |
| `#pragma __text \| line \| end \| begin` | one command for every line; `%s` in it is the line |
| `#pragma __stream \| line \| end \| begin` | the whole text with LF line ends in one string |
| `#pragma __cstream \| line \| end \| begin` | the same, with escapes such as `\n` and `\"` |
| `#pragma __streaminclude "file" \| line` | the content of a file as text; a file in another encoding than the sources as it is |
| `#pragma __cstreaminclude "file" \| line` | the content of a file with escapes |
| `#pragma __binarystreaminclude "file" \| line` | the bytes of a file without any change |

The parts `end` and `begin` are optional commands for after the text and before it. A block ends with `#pragma __endtext` or the line `ENDTEXT`. A wrong notation is error E4025.

### Expressions in `#if` and `#elif`

Integers (also `0x1F`), `.T.`/`.F.`, `defined( NAME )`, parentheses, unary `- + !`, `* / %`, `+ -`, bitwise `| & ^`, comparisons `== != <> # < <= > >=` and `.AND.`/`.OR.` (also `||`). Names are first replaced according to `#define`. Note: `=` in `#if` is not a comparison and leads to error E4018 as in xHarbour; `!` has the lowest priority, so `! A == B` means `!( A == B )`.

### Searching for `#include`

First the directory of the file that contains the `#include`, then the directories from `-I` in the given order. `std.ch` is built in and including it changes nothing. Also built in are the headers of the available functions, for example `fileio.ch`, `directry.ch`, `dbinfo.ch`, `dbstruct.ch`, `inkey.ch`, `box.ch`, `setcurs.ch`, `color.ch`, `achoice.ch`, `error.ch`, `hboo.ch` and `hbclass.ch`; they are used if the search on disk does not find a file of the same name.

## `#command` and `#translate` rules

```text
#command SAY <x> [AT <r>, <c>] [COLOR <clr>] => DevSay( <x>, <r>, <c>, <clr> )
```

- `#command` must cover the whole command, `#translate` is used anywhere in a command.
- Comparing words: `#command`/`#translate` case-insensitively with shortening to four characters (`DISP` = `DISPLAY`), `#x…` whole words case-insensitively, `#y…` exactly.
- A newer rule takes precedence. The result is processed again as long as something changes (beware of a rule whose result starts with the same word: it ends with error E4015–E4017 about circularity).
- `#uncommand` and `#untranslate` remove the newest rule of the same kind with the given pattern; the names of the markers do not matter and `=>` after the pattern is optional (Harbour writes it, xHarbour does not). One word without a pattern (`#uncommand SAY`) removes all the rules that start with it, unless there is a rule with that word alone.
- The statements of a code block are commands of their own. The command with the block is processed after them, so `@ 1, 2 GET x VALID {|o|` may start a block with statements.
- `;` in the result separates commands, `\` removes the special meaning of the following token (`\[`, `\<`).

### Markers in the pattern

| Marker | Captures |
| --- | --- |
| `<x>` | one expression |
| `<x,...>` | a list of expressions separated by commas |
| `<x: A, B C, &>` | one of the listed words or sequences; `&` = a macro |
| `<*x*>` | the rest of the command |
| `<(x)>` | an expression in parentheses, otherwise tokens written without spaces (a file name) |
| `<!x!>` | one name |
| `[ … ]` | an optional part; adjacent optional parts in any order, also repeatedly. Of two adjacent parts, the one with a keyword (also with a restricted marker) is tried first, so `SET INDEX TO x ADDITIVE` does not take `ADDITIVE` as an index name; two adjacent parts without a keyword are error E4024 (`hb_pp_matchPatternNew`, `hb_pp_matchHasKeywords`) |

### Markers in the result

| Marker | Result |
| --- | --- |
| `<x>` | the captured tokens |
| `#<x>` | the whole capture as a string (empty `""` if missing) |
| `<"x">` | every item of a list as a string |
| `<(x)>` | like `<"x">`, but strings and expressions in parentheses stay as they are |
| `<{x}>` | every item as a code block `{\|\| … }` |
| `<.x.>` | `.T.` if the marker captured something, otherwise `.F.` |
| `<-x->` | nothing |
| `[ … ]` | repeated for every value of the markers inside |

A string is enclosed in `"` if the text does not contain `"`, otherwise in `'`, otherwise in `[ ]`.

A word written in the result immediately after another one (`@<c>_<m>()`, `<a>[<b>]`) is joined with it into one name. An optional part `[ … ]` is spaced according to its bracket, so `<a> [<b>]` does not join the words.

The result can contain directives: after the separator `;;` (or at the start of the result) `#define`, `#undef`, `#translate`, `#xtranslate`, `#command` and `#xcommand` are executed instead of being printed. `hbclass.ch` relies on this (see [classes.md](classes.md)).

## Predefined names

`__XHARBOUR__` and `__HARBOUR__` (`0x0132`, the xHarbour version 1.3.2 we compare with), `__RHARBOUR__` (`0x0020`), `__PLATFORM__WINDOWS` / `__PLATFORM__LINUX` (on Linux also `__PLATFORM__UNIX`), `__DATE__` (`"YYYYMMDD"`), `__TIME__` (`"HH:MM:SS"`), `__FILE__`, `__PRG__`, `__ARCH64BIT__`, `__LITTLE_ENDIAN__` and names from `-D`.

## `std.ch`

The standard rules are built in, as in the xHarbour compiler. The file `source/rharbour/crates/rharbour-pp/src/std.ch` is written for rHarbour according to the documented syntax of the commands and the `std.ch` of xHarbour, some of the rules are identical, and it grows with the functions that the commands need:

- `?`, `??` → `QOut()`, `QQOut()`
- `STORE x TO a, b`
- `SET EXACT`, `SET FIXED` (`ON`/`OFF`/`&var`/`( expression )`), `SET DECIMALS TO` → `Set()`
- constants `_SET_EXACT`, `_SET_FIXED`, `_SET_DECIMALS`
- `HB_SYMBOL_UNUSED( x )` of Harbour, for parameters that a function does not use

## Command line

```text
rharbour run program.prg -I include -D DEBUG -D VERSION=2
rharbour pp program.prg          prints the preprocessor output, one command per line
```

`-I` and `-D` can also be written without a space (`-Iinclude`, `-DDEBUG`) and in lower case as in xHarbour.

## Error messages

The codes are those of rHarbour, the texts follow xHarbour: E4001 "Syntax error in #define", E4002 "Label missing in #define", E4003 "Comma or right parenthesis missing in #define", E4004 "Missing => in #translate/#command", E4005 "Unknown result marker", E4007 "Bad match marker", E4008 "Empty optional clause", E4009 "Unclosed optional clause", E4010 "Error in #ifdef", E4011 "#endif does not match #ifdef", E4012 "#else does not match #ifdef", E4013 "Error in #undef", E4014 `#error`, E4015–E4017 circularity, E4018 "Error in #if expression", E4019 "Can't open #include file", E4020 "Bad filename in #include", E4021 "Too many nested #includes", E4022 "Invalid name follows #", E4023 a nested optional part in the result, E4024 "Ambiguous match pattern in #translate/#command", E4025 "Error in #pragma". Warnings W4001 (a new definition of an existing name) and W4002 (an overloaded `#define`).

## Deviations from xHarbour

- `#if` inside a disabled branch is not evaluated (xHarbour evaluates it and may report an expression error).
- `<*x*>` captures the rest of the command up to the nearest `;`, xHarbour up to the end of the line.
- `__DATE__` and `__TIME__` are in UTC, xHarbour uses local time.
- `<"x">` and `#<x>` write a string `e"…"` as it stands in the source, Harbour writes its value.
- Not available: `#pragma BEGINDUMP`.
