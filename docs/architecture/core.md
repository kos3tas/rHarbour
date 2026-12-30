# Design of the new core

**Status:** approved direction (13 December 2026), details are refined in the individual milestones.

The core is built from scratch. The first prototype is not used. The vision stays as described in [overview.md](overview.md): compatibility as the default state, modernisation as the direction.

## Principles

- **The right foundations from day one.** The value model, variable scopes, source positions and the AST → semantics → IR layers are not added afterwards.
- **Tests as a condition.** Every feature has a golden test (`.prg` + expected output). Without a test it is not done.
- **Behaviour according to xHarbour.** First the documentation in `references/xharbour/doc/` and the language reference; when something is unclear or contradictory, the source code in `references/xharbour/source/`. The procedure is described in [compatibility.md](../compatibility.md).
- **Commands through the preprocessor.** `SET`, `?`, `USE` and other commands are defined with `#command` in the standard header, as in `include/std.ch` of xHarbour. The parser stays small.
- **xHarbour is the primary profile**, CA-Clipper 5.3c and 5.2e are secondary. The profile controls the differences.
- **Small vertical slices.** Every milestone ends with a runnable program and green tests on Windows and Linux.

## Value model and memory

| Type | `ValType()` | Representation | Note |
| --- | --- | --- | --- |
| NIL | U | variant without data | |
| Logical | L | `bool` | |
| Number | N | `Int(i64)` or `Double(f64)` + width + decimals | `Str()` and output do not have to guess the format |
| String | C, M | immutable bytes (`Rc<[u8]>`) in the runtime code page | converted to Unicode only at the boundary with the OS and the terminal |
| Date | D | Julian day (`i32`) | |
| Timestamp | T | Julian day + milliseconds | |
| Array | A | handle to the heap | |
| Hash | H | handle to the heap | order, CaseMatch, AutoAdd |
| Code block | B | handle to the heap: code + captured variables | |
| Object | O | handle to the heap: class + data | |
| Symbol, pointer | S, P | index into the symbol table, opaque pointer | |

- Reference types live in our own heap and a value carries a handle (index + generation). GC roots: the VM stack, statics, memvars, work areas. We start with a simple mark-and-sweep.
- The target size of a value is 16 bytes.
- The runtime has a code page (`HB_SETCODEPAGE`), tables can have their own. A `.prg` source is read in the given encoding.

## Variables and scopes

| Kind | Where it lives | Access |
| --- | --- | --- |
| `LOCAL`, parameters | a slot in the call frame | index determined at compile time |
| `STATIC` | the statics table of the module | index determined at compile time |
| `PRIVATE` | the memvar table with a stack of shadowed values | by symbol, released on return from the function |
| `PUBLIC` | the memvar table | by symbol |
| `FIELD`, `alias->field` | the work area | through the RDD |
| undeclared name | memvar or field | xHarbour rules |

- Local variables captured by a code block are stored in a cell on the heap (detached locals).
- Passing by reference (`@var`) creates a reference to the slot or cell.
- The macro `&` compiles the expression at run time with the same front end.

## Compilation pipeline

1. `rharbour-source` – file map, `FileId` + `Span`, reading in the given encoding.
2. `rharbour-pp` – preprocessor over tokens: `#include`, `#define`, `#if`, `#command/#translate/#xcommand/#xtranslate`, built-in `std.ch`.
3. `rharbour-lexer` – tokens with spans, profiles through flags.
4. `rharbour-syntax` – AST with a span on every node, recursive descent + Pratt, error recovery.
5. `rharbour-sema` – resolution of names and scopes, checks, warnings.
6. `rharbour-ir` – linear IR with basic blocks and slots, a validator; suitable for both the bytecode and a native backend.
7. `rharbour-bytecode` – generator from IR, serialisation, validator.

Diagnostics have a uniform shape in `rharbour-diagnostics`.

## Bytecode and VM

- Module = one compiled `.prg`: a header with a version, a constant pool, a symbol table, functions with slots, relative jumps. A program is linked from several modules.
- Instructions work with slots and indexes, not with textual names. The validator checks jumps, indexes and the stack depth.
- The VM has explicit call frames and calls built-in functions through the symbol table.
- Errors are `Error` objects compatible with xHarbour; `ErrorBlock()`, `BEGIN SEQUENCE`, `TRY/CATCH/FINALLY` (described in [../errors-and-macros.md](../errors-and-macros.md)).
- Code is in units: the program and the macros compiled at run time (`rharbour-compiler`); symbols of functions and memvars are global.
- Ordinary code runs in a prepared form (`rharbour-vm/src/fast.rs`): when a function is first called, its instructions are joined with the loads of their operands, for example `n <= nLast` is one step. The prepared code only does what cannot fail and has no side effects elsewhere (numbers, strings, comparisons, array items, jumps, calls of PRG functions); before anything else it hands the instruction over to `Vm::step()`, which stays the only definition of the behaviour. Positions are those of the original bytecode, so error handlers, lines and the debugger do not know about it; with the debugger on it is not used. Whoever changes the meaning of an instruction in `step()` checks `fast.rs`, too (golden test vm_operands).
- A string (`rharbour-runtime/src/bytes.rs`) is a shared buffer with spare room at its end: `c := c + "x"` appends in place when nobody else holds the text.
- `rharbour-runtime` contains values, the heap, symbols and errors, so that a native backend can use it as well.

## Threads

Every PRG thread runs on a thread of the operating system with its own native stack, but the program lock (`rharbour_runtime::threads::Scheduler`) lets only one of them touch the VM, so values stay without atomic counters. There is one `Vm`; what belongs to a thread (`ThreadState` in `rharbour-vm/src/threads.rs`: stack, frames, memvars, settings, work areas) is exchanged when *another* thread gets the lock. A program without threads never takes the lock and never switches; the interpreter only counts loops and calls (`polls`), as it did for Alt+C.

- A native function that waits calls `threads::allow()`, `sleep()` or `block()`; it must not hold a borrow of a shared table meanwhile, and a function that keeps `&mut Vm` uses `allow_with()`.
- Tables of the program (sockets, ports, child programs, OLE) are `threads::Table`, not `thread_local!`, because native threads change.
- The garbage collector sees the states of all threads, the queues of the mutexes and the detached work areas (`Threads::values()`).

## Runtime library and databases

- Function signature: `fn(&mut Ctx, &[Value]) -> Result<Value, RtError>`. Every function has tests and a link to the reference.
- RTL modules: strings, numbers, date and time, arrays, hashes, conversions, files, `SET`, terminal.
- The work area is an RDD trait; DBF with DBT/FPT, NTX, CDX. Locking uses the same offsets as xHarbour.

## Crates

```text
frontend:  source → pp → lexer → syntax → sema → ir
backend:   ir → bytecode → vm        ir → native (later)
runtime:   runtime ← rtl → rdd → dbf · ntx · cdx
other:     diagnostics (shared by all phases), cli
```

Crates are created gradually with the milestones.

## Open questions

- A Harbour profile next to xHarbour and Clipper?
- Priority of code pages (CP852, Kamenický, CP1250)?
- Language of diagnostics (Czech, English, selectable)?
- A particular legacy application as the first target?
- Native backend: LLVM or Cranelift?
- GC: our own or an existing crate (our own is recommended)?
