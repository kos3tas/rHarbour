# Classes and objects (M9)

Milestone M9 adds xHarbour objects: a class engine in the VM, class declarations through `hbclass.ch` and the library classes `HBClass` and `HBObject`. Part M9a contains the core, part M9b visibility scopes, destructors, operator overloading, the constructor `Class( args )`, `...` and further `__obj*` functions.

## Division

| Part | Where | Contents |
| --- | --- | --- |
| Class engine | `rharbour-vm/src/class.rs` | `__ClsNew`, `__ClsAddMsg`, `__ClsInst`, sending messages, inheritance, `Super`, `QSelf()`, default messages |
| PRG library | `rharbour-compiler/lib/class.prg`, `lib/object.prg` | `HBClass` (builds classes) and `HBObject` (ancestor of all classes), functions `__obj*` |
| Headers | `rharbour-pp/src/include/hbclass.ch`, `hboo.ch`, `error.ch` | commands `CLASS … ENDCLASS`, constants `HB_OO_*`, `EG_*` |
| Compiler | parser, sema, ir, bytecode | `::` (= `Self:`), `@Function()` (a value of type `P`), the instruction `PUSH_FUNC` (`.rbc` format version 7) |

The PRG library is written for rHarbour from scratch according to xHarbour behaviour (decision of 16 December 2026); the code of `tclass.prg` and `tobject.prg` is not taken over. It is compiled when the program starts (`rharbour_compiler::library()`) and the VM attaches it with `Vm::add_library`. Its STATIC functions have names of their own, so they do not collide with functions of the program, and a public function of the program with the same name takes precedence.

## Class engine

The engine follows `source/vm/classes.c` of xHarbour:

- Class handles: 1 = `ERROR`, 2 = `HASHENTRY`, then classes in the order of creation. `HBClass` is 3 and `HBObject` 4 if the program uses them in this order (the same as in xHarbour).
- `__ClsNew( cName, nDatas, [nExtra], [ahSupers] )` copies the messages of the ancestors (with shifted data indexes) and adds a message with the class name that casts to this class.
- Message types of `__ClsAddMsg`: METHOD 0, DATA 1, CLASSDATA 2, INLINE 3, VIRTUAL 4, SUPER 5, ONERROR 6, DESTRUCTOR 7, PROPERTY 9, CLASSPROPERTY 10, DELEGATE 11. Any other type is unrecoverable error 9005 as in xHarbour.
- An unknown message: first the default messages of every object (`ClassName`, `ClassH`, `ClassSel`, `IsDerivedFrom`), then the `ON ERROR` handler, otherwise the error "Class: 'X' has no exported method".
- A class without an ancestor has the first data slot reserved, so `Len()` of an object with two `DATA` is 3.
- Shared class data (`CLASSDATA`) lie in the class that declared them; for non-shared data (`CLASSVAR`) every class has its own copy. They are initialised at the first `__ClsInst`.
- An object behaves like an array of its instance variables: `Len( o )`, `o[ n ]`, `o[ n ] := x`.

### Several superclasses

A class that is inherited twice (`CLASS D FROM B, C`, both from `A`) is there once. `o:B:x` and `o:C:x` reach the data of the superclass that is named, `Self` stays the whole object. `ClassDef.bases` in `class.rs` holds where the data of each superclass begin.

### Names of stack levels

As in `source/vm/proc.c`: a method is named `CLASS:MESSAGE`, a block created in a method `(b)CLASS:FUNCTION`, and an inline method (`INLINE`) has an additional level `CLASS:MESSAGE(0)` with an empty module. `Eval()` and `bBlock:Eval()` have no level of their own; the block runs directly above the caller (this applies generally, not only to classes).

## hbclass.ch

The header is our own and covers the xHarbour notations:

- `CLASS <class> [FROM | INHERIT <ancestor>, …] [STATIC]`, `CREATE CLASS`, `ENDCLASS`, `END CLASS`.
- `DATA`, `VAR` with `AS <type>`, `INIT`, `READONLY`, `PERSISTENT`; `CLASSDATA` (shared) and `CLASSVAR` (`SHARED` optionally). `AS LOGICAL` without `INIT` starts as `.F.`, `AS NUMERIC` as zero.
- `METHOD` with the implementation `METHOD <m>( … ) CLASS <class>`, `INLINE`, `BLOCK`, `VIRTUAL`/`DEFERRED`, `SETGET`, `CONSTRUCTOR`, `EXTERN`, `OPERATOR`.
- `ACCESS`, `ASSIGN` (declaration, `INLINE` and the implementation `ACCESS <n> CLASS <class>`), `MESSAGE … METHOD | IS | TO | IN`, `DELEGATE … TO`, `ON ERROR`/`ERROR HANDLER`, `DESTRUCTOR`.
- The sections `EXPORTED:`, `VISIBLE:`, `PROTECTED:`, `HIDDEN:` and the clauses `PROTECTED`/`HIDDEN`/`READONLY` of individual members. The rules of the sections come at the very end of the header, otherwise `HIDDEN <names,...>` would swallow `HIDDEN:` as well (the xHarbour preprocessor behaves the same way).
- `CLASS <class> … FUNCTION <f>`: the class function has another name than the class. `MESSAGE <m> EXTERN <f>` and `MESSAGE <m> BLOCK <b>` are a method in a function and in a code block.
- `ENDCLASS` ends the class function by calling `__ClsConstruct()` if it received arguments (the constructor `Class( args )`).
- `FRIEND FUNCTION <f>, …` and `FRIEND CLASS <class>, …`: functions and classes of other modules that may use the `PROTECTED` and `HIDDEN` members. `METHOD PROCEDURE <m>( … ) CLASS <class>` and `PROCEDURE <m>( … ) CLASS <class>` implement a method without a value.
- `::Super:`, `::<ancestor>:`, `Super():` and `InitClass()`, called after the class is created.

The header needs directives in the result of a rule (`#define`, `#undef`, `#xtranslate` after `;;`), which the rHarbour preprocessor executes the same way as xHarbour.

## Visibility scopes (M9b)

The check follows `hb_clsValidScope` of xHarbour. A message with the scope `HIDDEN`, `PROTECTED` or `READONLY` (writing) is allowed:

- to a caller from the same module as the class function (all functions of a module are "friends" of the class, so a program in one file never gets a scope error);
- to a method of the class itself, `PROTECTED` also to a method of a descendant; `HIDDEN` only to a method of the class that declared the member;
- reading a member that is only `READONLY`, always.

The caller is determined from the stack level: for a block it is the function in which the block was created (or the class of its `Self`), for an inline method (`INLINE`) the level of the message. A violation is the error `EG_NOMETHOD` 1004 with the description `Scope Violation <HIDDEN>` (or `PROTECTED`, `READONLY`), the operation = the message and the object as the argument. `HBClass:Create()` passes `__ClsNew` the stack level of the class function (the 5th parameter), from which the engine knows the module of the class.

`__SetClassScope( [lOn] ) -> lOld` turns the check off temporarily (used by `__objGetMsgList` and `__objGetValueList`).

## Operator overloading (M9b)

`OPERATOR "+" ARG x INLINE …` or `METHOD … OPERATOR "+"` adds a message with the text of the operator. For an operator whose left operand is an object of a class with such a message, the VM then sends the message instead of computing: `+ - * / % ^ ** = == != <> # < <= > >= $ ! ++ --` and indexing `[]` (reading, and also the assignment `o[ i ] := x` as a message with the arguments `i, x`). For `$` the right operand is tried as well, with the message `$$`. The list of overloaded operators is inherited. `OPERATOR "+" FUNCTION Name` uses a function of the source file (Harbour), and `ARGS a, b` names more arguments.

The bit operators `& | ^^ << >>` can be overloaded too; xHarbour accepts the declaration but never sends the message.

## Destructors (M9b)

`DESTRUCTOR <method>` is called when an object is no longer reachable, and for the remaining objects at the end of the program (after static, private and public variables and class data are cleared). rHarbour does not count references, objects are found by the garbage collector, so a destructor runs later than in xHarbour: at the next cleanup or after `HB_GCAll()`. The order of destructors at the end is the order in which the objects are found.

## Constructor and a variable number of parameters (M9b)

A class function called with arguments (`Point( 1, 2 )`) creates an instance, passes the arguments to its first own constructor (`METHOD … CONSTRUCTOR`), otherwise to the last inherited one, and returns its result. Without a constructor it shows the `Alert()` "Warning! Class function 'X' called with arguments, but no constructor found.".

`WITH OBJECT o … END [WITH]` sends the messages written without an object (`:name`, `:name := x`, `:method()`) to `o`. The statements can be nested, `HB_QWith()` is the innermost object. The compiler keeps the object in a hidden local variable, so a code block made inside remembers it. A message without an object elsewhere is the error E3014.

`FUNCTION f( ... )` accepts any arguments; `HB_AParams( [nLevel] )` returns them as an array and `PValue( n [, xNew] )` reads or changes the n-th argument.

## `__obj*` functions (M9b)

In `object.prg`, written according to the description and behaviour of `objfunc.prg` of xHarbour: `__objGetMsgList( o, [lData], [nRange], [nScope] )` (sorted; data = messages that also have a `_message`), `__objGetMethodList`, `__objGetValueList( o, [aExcept] )`, `__objSetValueList`, `__objAddMethod`, `__objAddInline`, `__objAddData`, `__objAddAccessAssign`, `__objModMethod`, `__objModInline`, `__objDelMethod`, `__objDelInline`, `__objDelData`, `__objSetMethod`, `__objHasData`, `__objHasMethod`, `__objDerivedFrom`. `ClassSel( [nRange], [nScope] )` filters like xHarbour: `HB_MSGLISTCLASS` only class data, `HB_MSGLISTPURE` everything else. `__ClsDelMsg` does not delete an instance variable (error 3004 "Cannot delete a DATA item"), so `__objDelData` on ordinary `DATA` ends with an error as in xHarbour.

## Several modules

`rharbour run program.prg module1.prg module2.prg` compiles the other modules and attaches them before the library; the program starts with the public function `MAIN`, otherwise with the first function of the main file (like xHarbour, where the class function can be the first one). `.rbc` modules cannot be attached yet.

## Verification

A method declared `SYNC` runs in one [thread](threads.md) at a time; the lock is of the class that declares it.

The golden tests `class_basic`, `class_multi`, `class_decl`, `class_api`, `class_object`, `class_scope` and `class_friend` (with modules in `tests/golden/modules/`), `class_operators`, `class_destructor`, `class_ctor`, `class_objfunc` and `varparams` have the outputs of a real xHarbour (`xhbmk -gtcgi`).

## Differences from xHarbour

- A destructor runs during cleanup (garbage collector), not immediately when the last reference is released.
- A class function with arguments but without a constructor returns an instance after the warning (xHarbour returns a meaningless value).
- `HB_AParams()` in a function with named parameters also returns the extra values (xHarbour wrongly returns NIL for them).
- `FRIEND` in xHarbour is needed for functions of other modules only, the same as here; Harbour needs it within one module too, unless the class is `MODULE FRIENDLY`. rHarbour accepts `MODULE FRIENDLY`, it changes nothing.
- The `ON ERROR` handler of the class `HBObject` is a PRG function in rHarbour, so the level `CLASS:MESSAGE` in an error listing has a line number and the module `object.prg` (xHarbour has a C function with line 0).
- A message forwarded with `DELEGATE`/`MESSAGE … IN` has no stack level of its own.
- The listing of an unhandled error differs as elsewhere (without the line with "(Quit)"), see [errors-and-macros.md](errors-and-macros.md).

## Changing a finished class (L16)

A method of a finished class can be replaced and a class extended even from another file, the same as in xHarbour. `hbclass.ch` is enough:

```foxpro
OVERRIDE METHOD Show IN CLASS Customer WITH NewShow
EXTEND CLASS Customer WITH DATA cNote
EXTEND CLASS Customer WITH METHOD Print
```

The new method is an ordinary function; `QSelf()` returns the object in it. This does not work yet for classes of basic types (`EXTEND CLASS CHARACTER`).
