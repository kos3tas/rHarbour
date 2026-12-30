// Notations of older programs that Harbour compiles: declarations after
// PARAMETERS, REPLACE with a macro after NEXT, `o:&name` in a codeblock,
// CASE with Chr(), HB_SYMBOL_UNUSED(), mutexes of a single thread.

PROCEDURE Main()

   LOCAL bSend := {| o | o:&( "className" ) }, hMutex := hb_mutexCreate()
   STATIC s_hOnce
   PRIVATE cField := "NAME"

   dbCreate( "syn_old.dbf", { { "NAME", "C", 5, 0 } } )
   USE syn_old.dbf EXCLUSIVE NEW
   dbAppend()
   dbAppend()
   GO TOP
   REPLACE NEXT 2 &cField WITH "abc"
   GO BOTTOM
   ? FIELD->NAME
   CLOSE DATABASES
   FErase( "syn_old.dbf" )
   ? Old( 1 ), Old( 2 )
   ? Eval( bSend, ErrorNew() ), Eval( bSend, {} ), Eval( bSend, "x" )
   SWITCH "B"
   CASE Chr( 65 )
      ? "A"
      EXIT
   CASE Chr( 66 )
      ? "B"
      EXIT
   ENDSWITCH
   HB_SYMBOL_UNUSED( cField )
   ? hb_mutexLock( hMutex ), hb_mutexUnlock( hMutex ), hb_mtvm()
   ? hb_threadOnce( @s_hOnce, {|| QOut( "once" ) } ), hb_threadOnce( @s_hOnce, {|| QOut( "once" ) } )

   RETURN

FUNCTION Old

   PARAMETERS nValue
   LOCAL nThree := 3
   STATIC s_nCount := 0
   PRIVATE nTwo := 2

   RETURN nValue + nTwo + nThree + s_nCount++
