# Threads

A program can run several of its functions at the same time. The functions
of Harbour (`hb_thread*()`, `hb_mutex*()`) and the names of xHarbour
(`StartThread()`, `Subscribe()` and others) are both available, always and
without any switch: there is no separate library for programs with threads,
and `-mt` in a project changes nothing.

```harbour
PROCEDURE Main()
   LOCAL pThread, nSum
   pThread := hb_threadStart( @Sum(), 1, 1000000 )
   ? "the main thread goes on"
   hb_threadJoin( pThread, @nSum )      // waits for the end and takes the result
   ? nSum
RETURN

FUNCTION Sum( nFrom, nTo )
   LOCAL n := 0, i
   FOR i := nFrom TO nTo
      n += i
   NEXT
RETURN n
```

A thread is a function (`@Name()` or its name in a string), a codeblock or,
with `StartThread( oObject, "Method" )`, a method. The other arguments go to
it; a variable passed by reference (`@x`) is shared with it.

## What threads are good for

Each thread is a thread of the operating system, but **only one of them runs
PRG code at any moment**; they take turns after a few milliseconds.

- Waiting costs the others nothing. While a thread waits for the network, a
  key, a child program, a lock, a message or the end of `hb_idleSleep()`, the
  others run. A server with a thread for each client or a long export that
  leaves the screen alive are the typical uses.
- A long computation split into four threads does **not** end sooner. Harbour
  runs PRG code on several processors at once, rHarbour does not.
- A change of one variable or one element of an array is never half done.
  Several steps that belong together (read, add, write) still need a mutex,
  as in Harbour.
- Programs that start no thread are as fast as before.

A long operation of one function of the runtime, such as `INDEX ON`, `PACK`
or the sort of a large array, holds up the other threads until it ends or
calls a codeblock of the program.

## What a thread has for itself

| For itself | Shared |
| --- | --- |
| `LOCAL` variables, the call stack, the error block | `STATIC` and `GLOBAL` variables |
| `PRIVATE` and `PUBLIC` variables | arrays, hashes and objects both threads can reach |
| `THREAD STATIC` variables; each thread starts with the initial value | the screen, the keyboard and the mouse |
| `SET` settings; a copy of those of the thread that started it | sockets, open files (handles), child programs |
| work areas, their locks and the current area | |

The first argument of `hb_threadStart()` can say which memory variables the
thread gets (`hbthread.ch`): `HB_THREAD_INHERIT_PUBLIC`,
`HB_THREAD_INHERIT_PRIVATE`, `HB_THREAD_INHERIT_MEMVARS` (both) and
`HB_THREAD_MEMVARS_COPY` for copies instead of the same variables. Without it
the thread sees none, as in Harbour.

## Mutexes and messages

`hb_mutexCreate()` makes a mutex. It is a lock (`hb_mutexLock()`,
`hb_mutexUnlock()`, `hb_mutexEval()`) and also a queue of messages:
`hb_mutexNotify( hMutex, xValue )` sends a value, `hb_mutexSubscribe( hMutex,
nTimeout, @xValue )` waits for one.

```harbour
hQueue := hb_mutexCreate()
pWorker := hb_threadStart( @Worker(), hQueue )
hb_mutexNotify( hQueue, "file1.dbf" )
hb_mutexNotify( hQueue, "file2.dbf" )
hb_mutexNotify( hQueue )                // NIL: no more work
hb_threadJoin( pWorker )

PROCEDURE Worker( hQueue )
   LOCAL cFile
   DO WHILE hb_mutexSubscribe( hQueue,, @cFile ) .AND. cFile != NIL
      Process( cFile )
   ENDDO
RETURN
```

- Timeouts are in seconds in the functions of Harbour and in milliseconds in
  `Subscribe()`, `SubscribeNow()` and `hb_mutexTimeOutLock()` of xHarbour.
- The same thread can lock a mutex several times and has to unlock it as many
  times. The locks of a thread end with it.
- `hb_threadOnce( @xOnce, bAction )` does something only once, whichever
  thread comes first.
- A function declared `CRITICAL` and the methods declared `SYNC` run in one
  thread at a time. A `SYNC` lock belongs to the class, as in xHarbour (in
  Harbour to each object).

## Tables

Each thread opens the tables it works with; the same table in two threads has
to be opened `SHARED` and records are locked as between two programs. A work
area can also be handed over with its position and locks:

```harbour
hb_dbDetach( "orders" )                 // in one thread
hb_dbRequest( "orders", .T.,, .T. )     // in another one, waits for it
```

## The end of a thread

- `hb_threadQuitRequest( pThread )` asks a thread to end. It ends as with
  `QUIT` at the next loop, call or wait; `ALWAYS` sections run.
- `QUIT` in a thread ends that thread. The end of the main thread ends the
  program: the others are asked to end first, then the `EXIT` procedures run.
- An error that nothing in the thread handles goes to its error block, which
  is the one of `ErrorSys()`. After the message that thread ends and the
  program goes on.

## The debugger

A breakpoint stops the whole program in whichever thread reaches it. Steps
stay in that thread. In an editor the list of threads shows the calls and
the variables of each one; [CLD](cld.md) shows the number of the thread in
the title of the Calls window.

## Differences from Harbour and xHarbour

- PRG code runs on one processor at a time, see above.
- `hb_threadQuitRequest()` also ends a thread that waits for a connection or
  for data; in Harbour it waits on.
- `JoinThread()` and `GetThreadId()` with a thread that has ended are not an
  error as in xHarbour.
- `ThreadIdleFence()` only keeps its value.
- Missing: `hb_gtReload()` and more screens (a console for each thread),
  `hb_threadGetTryErrorArray()` and the messages about threads in the object
  `Error`.
- On Windows an OLE object belongs to the thread that created it; do not use
  it in another one.
