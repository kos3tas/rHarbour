# rHarbour -- Project architecture

**Document status:** conceptual architecture\
**Implementation language:** Rust\
**Target platforms:** Windows and Linux\
**Main goal:** a modern, backward compatible successor of CA-Clipper,
Harbour and xHarbour

------------------------------------------------------------------------

## 1. Vision and basic principles

rHarbour is a new compiler, runtime and application platform inspired by
the CA-Clipper language and its successors Harbour and xHarbour. It is
neither a mechanical port of xHarbour nor a mere rewrite of its source
code in Rust. The goal is to build our own implementation that can be
maintained for a long time, keeps historical compatibility and at the
same time allows gradual modernisation.

The basic philosophy of the project:

> **Compatibility as the default state. Modernisation as the direction.**

These principles follow from it:

-   Keep the highest possible compatibility with CA-Clipper, Harbour and
    xHarbour.
-   Understand compatibility as compatibility of syntax, semantics,
    runtime behaviour and important historical peculiarities.
-   Control differences between dialects with explicit compatibility
    profiles.
-   Add new features so that they do not change the meaning of existing
    programs.
-   Implement our own compiler, intermediate representation, bytecode,
    virtual machine and runtime in Rust.
-   Keep language semantics separate from the target backend.
-   Verify compatibility with automatic tests against the available
    reference implementations.
-   Follow the development of Harbour and xHarbour and evaluate relevant
    changes for our own implementation in Rust. Take the historical
    basis of CA-Clipper into account in the same way.

## 2. Goals and scope

### 2.1 Main goals

1.  Read and compile programs in compatible dialects.
2.  Provide our own runtime for the dynamic semantics of the language.
3.  Support running through our own bytecode VM.
4.  Allow later compilation to native code for Windows and Linux.
5.  Provide the database and RDD capabilities needed by traditional
    xBase applications.
6.  Keep TUI/text applications and offer a unified GUI API for Windows
    and Linux.
7.  Offer an optional application framework including MVC.
8.  Allow modern language and runtime extensions to be introduced
    gradually.

### 2.2 What the project is not meant to be

-   A mere fork of Harbour or xHarbour.
-   A rewrite of C source code in Rust without our own design.
-   A compiler tied to LLVM.
-   A language that drops historical behaviour without reason for the
    sake of modernisation.
-   A runtime whose use would automatically require an MVC or GUI
    framework.

## 3. Technologies and target platforms

  Area                           Decision / direction
  ------------------------------ -----------------------------------
  Main implementation language   Rust
  Project management             Cargo workspace
  Target platforms               Windows and Linux
  Own intermediate repr.         Yes, a backend-independent IR
  First runnable target          Our own bytecode and VM
  Native compilation             LLVM as a later backend
  Runtime                        Our own implementation in Rust
  Outputs                        Bytecode and native EXE/ELF
  GUI                            Unified API, platform backends
  Application framework          A separate optional layer

LLVM is planned as a means of generating native code, not as the basis of
the compiler or the runtime. The basic compilation phases, the IR and the
semantics must stay independent of LLVM. This makes it possible to use
the bytecode VM even where LLVM is not available.

JIT compilation, for example through LLVM ORC, can be a later extension.
It is not a condition of the first working version.

## 4. Compilation architecture

rHarbour will use a single shared compilation pipeline. Individual
backends attach only to our own IR.

``` text
Source code
    |
    v
Preprocessor
    |
    v
Lexer
    |
    v
Parser
    |
    v
AST
    |
    v
Semantic Analyzer
    |
    v
Intermediate Representation (IR)
    |
    +---------------------------+
    |                           |
    v                           v
Bytecode Backend            Native Backend
    |                           |
    v                           v
.hrbc                       LLVM
    |                           |
    v                           v
Bytecode VM                 EXE / ELF
    |                           |
    +-------------+-------------+
                  |
                  v
            Shared Runtime
```

### 4.1 Principles of the shared pipeline

-   The preprocessor, parser, semantic analysis and IR are shared by all
    outputs.
-   The bytecode and native backends must not define language semantics
    on their own.
-   Both backends must use the same runtime contract.
-   Differences in behaviour between the VM and the native output are
    considered errors unless they are explicitly part of the
    specification.
-   The bytecode will be the first complete way of running programs.
-   The native backend will be added only after the IR and the runtime
    interface are stable.

## 5. Compatibility and language profiles

rHarbour must distinguish compatibility with its individual
predecessors. Proposed profiles:

-   CA-Clipper 5.2e
-   CA-Clipper 5.3c
-   Harbour
-   xHarbour
-   rHarbour

A profile determines the rules where the dialects differ. Automatic
recognition of a profile can be used only if it is safe and unambiguous.
In other cases the profile must be set explicitly.

### 5.1 Keeping track of compatibility

Every significant language, runtime or library feature will be recorded
with a status:

-   **Supported** -- supported and verified.
-   **Pending** -- identified, not included in the implementation yet.
-   **In progress** -- being implemented.
-   **Incompatible** -- not supported, deliberately or so far.
-   **Not applicable** -- does not apply to the given profile.

The record should also contain the source of the requirement, the
relevant profile, a note on differences and a link to the tests.

### 5.2 Testing compatibility

Depending on availability, compatibility tests should compare:

1.  A reference run in CA-Clipper, Harbour or xHarbour.
2.  A run in the rHarbour bytecode VM.
3.  A run of the natively compiled program.
4.  Outputs, return values, errors and relevant side effects.

The test suite must distinguish expected differences between profiles
from real regressions.

## 6. Runtime and memory management

The runtime will be created from scratch in Rust. Its task is to provide
the semantics of the dynamic language regardless of whether the program
runs in the VM or as native output.

Harbour's model cannot be directly subordinated to the Rust ownership
model. Dynamic values, arrays, objects and cyclic references require
their own strategy of memory management.

The initial design direction is:

-   our own heap,
-   access to objects through a handle/reference mechanism,
-   a tracing garbage collector,
-   explicitly defined lifetime rules for external resources.

The concrete garbage collection algorithm and its operating
characteristics will be the subject of a separate design and prototype.

### 6.1 Logical runtime subsystems

-   **Value System** -- dynamic values and their type rules.
-   **Memory Manager** -- heap, handles and garbage collection.
-   **Array Engine** -- arrays and their compatible behaviour.
-   **Hash Engine** -- hashed structures and maps.
-   **String Engine** -- strings, encoding and text operations.
-   **Object System** -- classes, instances, methods and inheritance.
-   **Symbol System** -- symbols, dynamic calls and registration of
    functions.
-   **Macro Engine** -- the macro operator and related dynamic
    evaluation.
-   **Error System** -- errors, exceptions and compatible reactions of
    the runtime.
-   **Runtime Library** -- standard functions and the basic library API.
-   **Database Engine** -- database operations.
-   **RDD System** -- drivers and abstraction of tables.

These are logical boundaries of subsystems. They do not automatically
mean separate Cargo crates.

## 7. Object system (OOP)

The chosen concept is a **compatible foundation with modern
extensions**.

rHarbour will keep the object model of Harbour and xHarbour in the
corresponding compatibility profiles. Modernisation will proceed by
extending this foundation, not by replacing it.

### 7.1 Compatible foundation

The required areas include mainly:

-   `CLASS`
-   `DATA`
-   `METHOD`
-   constructor methods
-   inheritance
-   polymorphism
-   dynamic method calls
-   class variables
-   supported access modifiers

The exact syntax and semantics must be specified for the individual
compatibility profiles.

### 7.2 Possible modern extensions

In a modern mode the following can gradually be considered:

-   interfaces or contracts,
-   properties and controlled access to data,
-   an extended visibility system,
-   events,
-   reflection,
-   generic types.

None of these extensions is considered definitively designed merely
because it is on this list. Each must go through its own design,
evaluation of compatibility and specification.

## 8. Database layer and RDD

Database compatibility is an important part of the xBase ecosystem. The
architecture therefore includes its own database subsystem and an RDD
interface.

Historically important formats and drivers include mainly:

-   DBF
-   NTX
-   CDX

The exact scope of support, index compatibility, locking, data sharing
and behaviour under concurrent access must be described in a separate
database specification.

The RDD architecture should allow several implementations of data storage
without the rest of the language depending on a particular format.

## 9. User interfaces

The long-term architecture expects three ways of creating a user
interface:

1.  TUI -- a text/terminal interface.
2.  Desktop GUI -- graphical applications for Windows and Linux.
3.  Web UI -- a web interface displayed in a browser.

### 9.1 A unified GUI API for Windows and Linux

A **unified GUI API for Windows and Linux** is a binding conceptual
decision.

Applications will use one shared set of interfaces and components.
Platform differences will be handled by internal backends.

Expected areas of the API:

-   Window
-   Button
-   Input
-   Table
-   Dialog
-   Menu
-   Events

A programmer will therefore not write separate application logic for
Windows and Linux. A particular backend can use native platform controls
or a shared library.

The GUI subsystem will be separate from the language core and the runtime
core. The historical TUI/text mode must stay available for compatible
applications.

### 9.2 Choice of GUI technology

No particular GUI library has been chosen yet. The options considered
include Slint, Iced, egui and GTK4.

The choice must follow only after a prototype and a comparison of
criteria such as:

-   support for Windows and Linux,
-   stability and long-term maintenance,
-   availability and quality of components,
-   work with events and tables,
-   integration options,
-   license conditions,
-   size of the resulting applications and difficulty of distribution.

The public rHarbour GUI API must not be tied to a particular library. A
change of the internal backend must not require a change of application
code.

## 10. Runtime foundations, events and the MVC framework

The chosen concept is **basic mechanisms in the runtime and a full
separate framework**.

The runtime will provide only general building blocks that make sense
outside MVC applications as well:

-   an event dispatcher,
-   an observer/event mechanism,
-   data objects,
-   a basic object lifecycle,
-   possibly a minimal interface for View/Controller, if it proves
    necessary.

The full MVC application framework will be a separate optional layer.
Simple console or TUI programs will not be forced to use MVC.

### 10.1 Possible scope of the application framework

-   Model, View, Controller
-   Router
-   Dependency Injection Container
-   Repository
-   ORM
-   Validator
-   Form Builder
-   a template system
-   authentication and authorisation
-   REST API

The goal is to allow business logic and models to be reused in different
presentation layers -- for example in a desktop application, a web
interface or a TUI application.

The web backend will be a separate integration and presentation layer. It
is not meant to be an inseparable part of the runtime core.

## 11. Proposed layout of the Cargo workspace

The following tree is a proposal of the logical division of the project.
It is not a definitive list of crates; during implementation, small and
closely related modules can be merged so that the workspace is not
fragmented unnecessarily.

``` text
Harbour/
├── Cargo.toml
├── README.md
├── docs/
│   ├── architecture/
│   ├── compatibility/
│   ├── language/
│   ├── runtime/
│   ├── gui/
│   ├── object-system/
│   └── application-framework/
├── crates/
│   ├── compiler-core/
│   ├── preprocessor/
│   ├── lexer/
│   ├── parser/
│   ├── semantic-analyzer/
│   ├── intermediate-representation/
│   ├── bytecode/
│   ├── bytecode-vm/
│   ├── native-backend/
│   ├── runtime-core/
│   ├── runtime-memory/
│   ├── runtime-objects/
│   ├── runtime-events/
│   ├── runtime-database/
│   ├── runtime-rdd/
│   ├── runtime-platform/
│   ├── runtime-tui/
│   ├── runtime-gui/
│   ├── gui-backend-windows/
│   ├── gui-backend-linux/
│   ├── runtime-web/
│   ├── framework-core/
│   ├── framework-mvc/
│   ├── framework-routing/
│   ├── framework-di/
│   ├── framework-orm/
│   ├── framework-forms/
│   ├── framework-validation/
│   └── rharbour-cli/
└── tests/
    ├── compatibility/
    ├── compiler/
    ├── runtime/
    ├── object-system/
    ├── gui/
    └── framework/
```

## 12. Recommended order of development

The roadmap is a working proposal. The order can change with the results
of prototypes and the detailed specification.

1.  **Specification of the language and compatibility** -- profiles,
    semantics, a record of differences and a testing strategy.
2.  **Lexer, parser and AST** -- reading and syntactic representation of
    source code.
3.  **Semantic analysis and IR** -- symbols, type/dynamic rules and a
    backend-independent representation.
4.  **Bytecode and VM** -- the first complete way from source code to a
    running program.
5.  **Basic runtime and object system** -- values, memory, functions,
    objects and errors.
6.  **Databases, RDD and the standard library** -- gradual addition of
    xBase functionality.
7.  **TUI compatibility** -- support for traditional text applications.
8.  **A unified GUI API and Windows/Linux backends** -- after
    verification with a prototype and a choice of the internal
    technology.
9.  **Native backend through LLVM** -- after the IR and the runtime
    contract are stable.
10. **MVC foundation and application framework** -- a separate optional
    layer.
11. **Web interface** -- a presentation and integration layer.
12. **Modern language extensions and optimisation** -- gradually,
    without breaking compatibility.

## 13. Open design questions

This document sets the main architectural direction, not all
implementation details. The following areas require separate
specifications or prototypes:

-   The exact grammar and semantics of the individual compatibility
    profiles.
-   The format, version and compatibility rules of the bytecode.
-   A detailed design of the IR.
-   The concrete garbage collection algorithm.
-   Behaviour of threads, concurrency and sharing of runtime values.
-   String encoding and rules for localisation.
-   The exact scope of DBF/NTX/CDX and RDD compatibility.
-   The concrete GUI library and platform backends.
-   The exact boundary between the runtime API and the application
    framework.
-   A strategy for distributing the runtime and native applications.

## 14. Rules for further architectural decisions

With every further proposal or change of the architecture it is
necessary to:

1.  Distinguish an approved decision, a working proposal and an open
    question.
2.  Evaluate the impact on CA-Clipper, Harbour and xHarbour
    compatibility.
3.  Make sure that modern extensions do not change the meaning of
    existing programs.
4.  Keep language semantics, IR, backends and the runtime separate.
5.  Prefer stable public interfaces to dependence on a particular
    internal library.
6.  Add tests for every change that affects language or runtime
    behaviour.
7.  Update the related specifications and compatibility records.

------------------------------------------------------------------------

## 15. Summary of binding conceptual decisions

  Area                      Chosen solution
  ------------------------- ----------------------------------------------------------
  Philosophy                Compatibility as the default, modernisation as direction
  Implementation language   Rust
  Compiler architecture     Our own IR and several backends
  First output              Our own bytecode and VM
  Native compilation        LLVM backend in a later phase
  Runtime                   Our own runtime in Rust
  Memory                    Own heap, handles and a tracing GC as design direction
  Compatibility             Profiles CA-Clipper, Harbour, xHarbour and rHarbour
  OOP                       Compatible foundation + modern extensions
  GUI                       Unified API for Windows and Linux
  TUI                       Keep the historical text mode
  MVC                       Basic mechanisms in runtime, a full separate framework
  Web                       A separate presentation/integration layer
  Databases                 Our own database subsystem and RDD architecture

**Note on status:** This document describes the approved conceptual
direction and working architectural proposals. It does not mean that the
subsystems mentioned are already implemented. Concrete libraries,
algorithms and detailed specifications remain open where this is
explicitly stated.
