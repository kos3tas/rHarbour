# Modules loaded at run time

A module is a compiled source in a file with the extension `.hrb`. A program loads it while it runs and calls its functions: plug-ins, reports and scripts that change without a new build of the program. The functions are those of Harbour, `hbhrb.ch` has their constants.

```harbour
PROCEDURE Main()

   LOCAL pModule := hb_hrbLoad( "report.hrb" )

   ? hb_hrbDo( pModule, 2026 )        // calls the first function of the module
   ? &( "Total( 12 )" )               // any public function of it
   hb_hrbUnload( pModule )

   RETURN
```

## Making a module

```text
rharbour build report.prg -gh             makes report.hrb
rharbour build a.prg b.prg -gh -o mods    makes mods/a.hrb and mods/b.hrb
rharbour run report.hrb -- 2026           runs a module without a program
```

In a project the option `-gh` does the same, see [Building and projects](building.md).

A `.hrb` file has the instructions of the compiler that made it. rHarbour cannot load a file made by Harbour or xHarbour, and they cannot load a file of rHarbour: `hb_hrbLoad()` reports error `BASE/9995`. Compile the source with rHarbour. After an update of rHarbour with another version of the `.rbc` format build the modules again.

## Functions

| Function | |
| --- | --- |
| `hb_hrbLoad( [nMode], cFile \| cModule, [xParam, …] )` | loads a module and runs its `INIT` procedures with the parameters |
| `hb_hrbDo( pModule, [xParam, …] )` | calls the first function of the module |
| `hb_hrbRun( [nMode], cFile \| cModule, [xParam, …] )` | loads, calls the first function and unloads |
| `hb_hrbUnload( pModule )` | runs the `EXIT` procedures and removes the functions |
| `hb_hrbGetFunSym( pModule, cName )` | a function, also a `STATIC` one; call it with `xFunc:exec( … )`, `Do()` or `Eval()` |
| `hb_hrbGetFunList( pModule, [nType] )` | names of the functions; `HB_HRB_FUNC_PUBLIC`, `_STATIC`, `_LOCAL`, `_EXTERN` |
| `hb_hrbSignature()` | the first four bytes of every module |

The second parameter is the name of a file, or the content of one (from `hb_MemoRead()`, a table or the compiler below). A name without an extension gets `.hrb`.

A module is also unloaded when the program loses its pointer, so keep the value of `hb_hrbLoad()` in a variable as long as you call the functions. Codeblocks and objects made by a module work after it is unloaded, but the public functions they call are gone.

xHarbour has the names `__hrbRun()`, `__hrbLoad()`, `__hrbDo()`, `__hrbUnload()`, `__hrbGetFu()` and `__hrbDoFu()`. They are available, too.

## Functions of the same name

The mode says what happens when the module has a public function that the program has as well:

| Mode | The program calls | The module calls |
| --- | --- | --- |
| `HB_HRB_BIND_DEFAULT` | its own function | the function of the program |
| `HB_HRB_BIND_LOCAL` | its own function | its own function |
| `HB_HRB_BIND_OVERLOAD` | the function of the module, until it is unloaded | its own function |
| `HB_HRB_BIND_FORCELOCAL` | its own function; it does not see any function of the module | its own function |

A module that calls a function nobody has is not loaded (error `BASE/6101`). Add `HB_HRB_BIND_LAZY` to the mode to look for the functions when they are called, for example when two modules call each other.

## Compiling in the program

```harbour
cModule := hb_compileFromBuf( hb_MemoRead( "script.prg" ), "harbour", "-n", "-q2" )
IF ! Empty( cModule )
   ? hb_hrbRun( cModule, "parameter" )
ENDIF
```

| Function | |
| --- | --- |
| `hb_compileFromBuf( cSource, [lErrors], [hHeaders], cCompiler, [cOption, …] )` | compiles a text and returns the module, `NIL` after an error |
| `hb_compileBuf( [lErrors], [hHeaders], cCompiler, cFile, [cOption, …] )` | the same for a source file |
| `hb_compile( [lErrors], [hHeaders], cCompiler, cFile, [cOption, …] )` | writes `.hrb` files (`-gh`) and returns the exit code |

- `cCompiler` is the name of the compiler, usually `"harbour"`. It is not used, but the options start behind it.
- With `lErrors` = `.T.` the first error of the source is a run-time error with the subsystem `COMPILER`; its `operation` is the line. Otherwise the messages go to the standard error output, with `-q2` nowhere.
- `hHeaders` are header files kept in memory: `{ "my.ch" => cText }`.
- The options `-D`, `-undef:`, `-I`, `-u+`, `-o`, `-gh`, `-s` and `-q2` work; the other options of Harbour are accepted and change nothing.
- String literals keep the bytes of the source text.

The compiler is a part of every program made by `rharbour build`, nothing else is needed on the computer of the user.

A module can do everything the program can: read and delete files, start programs. Load only modules and sources you trust.

## Differences from Harbour

- The format of the file, see above.
- Each load starts with new `STATIC` variables and runs the `INIT` procedures. Harbour leaves the `INIT` procedures out when the same module was loaded and unloaded before.
- After a module with `HB_HRB_BIND_OVERLOAD` is unloaded, the function of the program works again. In Harbour it is lost and a call is an error.
- When two loaded modules have the same public function and the first one is unloaded, the function of the second one takes its place.
- All library functions of rHarbour are always there. A module with a function of such a name has it for itself in the default mode; the program keeps the library function.
- `ValType()` of a function is `P` as in xHarbour, Harbour returns `S`.
- `DYNAMIC` in a module has no effect, use `HB_HRB_BIND_LAZY`.
- The debugger does not stop in loaded modules.
