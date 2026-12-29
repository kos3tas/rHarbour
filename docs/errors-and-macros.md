# Errors and macros

Milestone M5: an error system compatible with xHarbour (the `Error` object, `ErrorBlock()`, `BEGIN SEQUENCE`, `TRY/CATCH/FINALLY`, `Break()`, `Throw()`) and the macro operator `&` with the function `Type()`. The behaviour is taken from the xHarbour sources @ `13f796c`; an overview with the sources is in [compatibility.md](compatibility.md).

## How an error arises and is processed

1. An operation or function that fails returns an `RtError` (subsystem, generic code `EG_*`, subcode, operation, arguments, flags `EF_*`).
2. The VM turns it into an `Error` object like `hb_errNew()`: `ProcName`, `ProcLine` and `ModuleName` are level 0 of the call stack. An error in a built-in function has a level of its own (for example `SUBSTR`, line 0, an empty module), like C functions in xHarbour.
3. The block from `ErrorBlock()` receives the object (`hb_errLaunch`):
   - an error with `EF_CANSUBSTITUTE` (operators, function arguments, an undefined function, a macro): the value of the block replaces the result of the operation;
   - any other error: the block must return `.T.` (only with `EF_CANRETRY`, the operation is repeated) or `.F.` (only with `EF_CANDEFAULT`). Reading a variable that does not exist (1003) can be repeated;
   - otherwise the program ends with the unrecoverable error `Unrecoverable error 9001: Error recovery failure` on standard error with code 1;
   - without a block it is error 9002, more than 8 nested runs of the block (SET ERRORLOOP) are error 9003.
4. The default block is DefError() from `errorsys.prg`: division by zero returns 0, otherwise it prints the message and "Called from" and ends the program with `ErrorLevel()` 1. On a screen it first asks in an `Alert()` window with the choices Quit, Retry (only `CanRetry`) and Default (only `CanDefault`). On a stream (the CGI driver) it does not ask. When the program ends, it writes a log, see below.

## ErrorSys()

- If the program has its own `ErrorSys()` (in any module), the runtime calls it after initialising the STATIC variables and before the main function, like `ClipInit()` in xHarbour. It usually sets `ErrorBlock()` to its own handler, and the default block is then not used.
- Without your own procedure, `ErrorSys()` is a built-in function that returns the default error block.
- The debugger does not stop in an automatically called `ErrorSys()`; the program starts only with its first line. Breakpoints do work in the error block.

## Call stack overflow

- Infinite recursion (more than 10,000 call levels, or three quarters of the runtime stack used) is the error `BASE/1900 Call stack overflow`, `GenCode` 31 (`EG_LIMIT`). `ErrorBlock()` receives it, so it is written to the log and can be caught with `RECOVER`. *An rHarbour rule*, xHarbour crashes in this case.
- The error handler has a reserve of 1,000 levels. If it uses them up, the program ends with the message `Unrecoverable error: call stack overflow`.
- The program runs in its own thread with a stack of 256 MB. Windows gives the main thread only 1 MB, where about 400 nested blocks were enough (`AEval()`, index keys) for the program to crash without a message.
- The "Called from" listing shows at most 50 levels, `error.log` shows all of them.

## The error.log

The default handler writes the error to the file `error.log` in the working folder (`lib/errorsys.prg`): the system, `SET` settings, open tables, the error object, the call stack and the contents of the screen.

- `SET ERRORLOG TO file [ADDITIVE]` changes the file name. Without ADDITIVE the file is overwritten each time, with it a new report is inserted before the older ones. If the file cannot be created, `error.log` is used.
- A program with its own `ErrorSys()` writes its log itself.
- Differences from xHarbour: the header `rHarbour Error Log`, the stack starts with the place of the error without omitted levels, values are not converted to upper case and data about threads are missing.

## BEGIN SEQUENCE and BREAK

```clipper
BEGIN SEQUENCE
   ...
   BREAK xValue          // or Break( xValue ), also from a called function or block
RECOVER USING xVar      // RECOVER is optional
   ...
END SEQUENCE            // also END or ENDSEQUENCE
```

- BREAK ends the call frames up to the nearest sequence; PRIVATE variables of the ended functions are released. Without RECOVER the program continues after END.
- BREAK outside any sequence silently ends the program.
- The compiler reports `Invalid RETURN from within of SEQUENCE code` and the same for EXIT/LOOP that would jump out of the sequence body (rules from `harbour.sly`). RECOVER is no longer part of the sequence body.
- A typical pattern: `ErrorBlock( {| e | Break( e ) } )` sends an error to RECOVER.

## TRY / CATCH / FINALLY

```clipper
TRY
   ...
CATCH oErr              // the variable is optional
   ...
FINALLY
   ...
END
```

- Inside TRY the error block is a breaking block, so every error ends in CATCH as an `Error` object; after TRY (and in CATCH) the original block applies again.
- FINALLY runs after a normal end, after CATCH and also when leaving through BREAK or RETURN; the postponed action is executed after FINALLY.
- FINALLY may call functions of the program, including those that have a TRY of their own. The postponed action waits for them (golden test `finally_calls`).
- `ALWAYS` in `BEGIN SEQUENCE` does the same for a BREAK; the error block stays as it was.
- Without CATCH, the error or the BREAK value propagates further after FINALLY.
- TRY without both CATCH and FINALLY is the error `TRY section requires a CATCH or FINALLY handler`. EXIT/LOOP from a CATCH followed by FINALLY, and from FINALLY, is an error.
- `Throw( oErr )` runs the error block with your own object; outside TRY the object must have `CanSubstitute`, otherwise a block that returns leads to error 9001.

## The Error object

Messages as in the class `ERROR` (`hb_errClassCreate`): `Args`, `CanDefault`, `CanRetry`, `CanSubstitute`, `Cargo`, `Description`, `FileName`, `GenCode`, `Operation`, `OsCode`, `Severity`, `SubCode`, `SubSystem`, `Tries`, `ProcName`, `ProcLine`, `ModuleName`, `aaStack` and the assignments `_X`. Text properties accept only a string, numeric ones only a number (otherwise an argument error); `GenCode := n` also sets the standard description. `ErrorNew( [cSubSystem], [nGenCode], [nSubCode], [cOperation], [cDescription], [aArgs], [cModule], [cProc], [nLine] )` creates an object with the place of the caller.

An unknown message is error 1004 `Class: 'X' has no exported method`, an unknown property in an assignment 1005 `Class: 'X' has no property`. Every value knows `:ClassName()`, a code block `:Eval( … )`. Other classes come with M9.

## Macros

| Notation | Meaning |
| --- | --- |
| `&cVar`, `&cVar.` | an expression from the string in a variable (also LOCAL) |
| `&( cExpr )` | an expression from the value of an expression |
| `x&cVar.y`, `&a.b` | a word composed of text and variables |
| `&cVar := v`, `&cVar += v`, `&cVar++` | assignment to what the string names (a variable, an array element) |
| `&cFun( args )` | calling a function by name |
| `f( &cList )`, `{ &cList }`, `a[ &cList ]` | the text may hold several expressions separated by commas |
| `&cAlias->field`, `alias->&cField`, `( xAlias )->&cField` | a field whose alias or name is in a variable, also in an assignment |
| `o:&cName`, `o:&cName( args )`, `o:&cName := v` | the text is the name of a message |
| `PRIVATE &cName`, `PUBLIC &cName` | declaration by name |
| `"Hello &cName."` | in a string literal, `&name` is replaced with the value of the memvar at run time |

- A macro sees only PRIVATE/PUBLIC variables and functions, not the LOCAL and STATIC ones of the calling function. A string with `&name` of a local or static variable is the compile error `Macro of declared symbol`.
- Before compilation, `&name` in the text of a macro is replaced with values of memvars (`hb_macroTextSubst`); not in assignments.
- A code block that contains `&name` is compiled as a whole from its text when it is created (early binding). `{|| &cVar }` is compiled as `"{||" + cVar + "}"`. A block with both a macro and a LOCAL/STATIC variable is the error `Code block contains both macro and declared symbol references`.
- An invalid text is error BASE/1449 `Syntax error` with the operation `&`, a value that is not a string is error 1065.
- The VM remembers compiled macros by their text; repeated evaluation does not compile them again.

`Type( cExpr )` returns the type of an expression: `U` for an unknown variable or function, `UI` for calling a function outside the list of reserved ones (`reserved.c`), `UE` for a syntax or evaluation error, `B` for a code block, otherwise the letter of the result type.

## QUIT and ErrorLevel

`QUIT` (also `CANCEL`) ends the program with the code `ErrorLevel()`; `ErrorLevel( n )` returns the old code and sets a new one. A normal end of the program also returns `ErrorLevel()`.

## Implementation

- The parser creates `Sequence`, `Try`, `MacroDecl` and the expressions `Macro`, `MacroCall`, `Send`; it stores the text of a code block with a macro. Sema checks the rules above, IR has the terminators `SeqBegin` and `GuardBegin` (FINALLY) and the instructions `SeqEnd`, `GuardEnd`, `EndFinally`, `Macro*`, `Send`.
- `.rbc` files of an older format version have to be compiled again (now version 11).
- The VM keeps code in units (0 = the program, others = compiled macros) and a global symbol table. The handler stack records sequences and FINALLY; the stack of postponed actions holds a BREAK or RETURN waiting for the end of FINALLY.
- Macros are compiled by the crate `rharbour-compiler` (`compile_macro`); the VM receives it as a function pointer, so it does not depend on the compiler.
