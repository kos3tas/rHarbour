// The analyses of rTab (tools/rtab) and the changes that can be taken back
// (tools/dbu/dbuundo.prg), the parts without a screen.
#include "../../tools/dbu/dbucore.prg"
#include "../../tools/dbu/dbuundo.prg"
#include "../../tools/rtab/rtabstat.prg"

REQUEST DBFCDX

PROCEDURE Main()

   LOCAL h, a, hUndo, hStep, n

   SET DATE FORMAT TO "dd.mm.yyyy"
   dbCreate( "t", { { "NAME", "C", 10, 0 }, { "PRICE", "N", 8, 2 }, { "DAY", "D", 8, 0 }, { "OK", "L", 1, 0 }, { "NOTE", "M", 10, 0 } }, "DBFCDX" )
   USE t VIA "DBFCDX"
   FOR EACH a IN { { "Beta", 10, "20260105" }, { "alpha", 2.5, "20260101" }, { "Beta", -3, "" }, { "", 0, "20260110" }, ;
      { "ALPHA ", 10, "20260101" }, { "gamma", 7, "20260103" }, { "Beta", 10, "20260105" } }
      dbAppend()
      FieldPut( 1, a[ 1 ] )
      FieldPut( 2, a[ 2 ] )
      FieldPut( 3, SToD( a[ 3 ] ) )
      FieldPut( 4, a[ 2 ] > 5 )
      FieldPut( 5, iif( a[ 2 ] == 7, 12, iif( a[ 2 ] > 5, "x", { 1, 2 } ) ) )
   NEXT

   dbGoto( 3 )
   FOR n := 1 TO 5
      ? "values", FieldName( n )
      h := RtValues( FieldBlock( FieldName( n ) ), RtScope() )
      AEval( h[ "rows" ], {| r | QQOut( " [" + RtShown( r[ 1 ] ) + "]" + LTrim( Str( r[ 2 ] ) ) + "@" + LTrim( Str( r[ 3 ] ) ) ) } )
      AEval( RtStatistics( h ), {| r | QOut( "  ", PadR( r[ 1 ], 21 ), r[ 2 ] ) } )
   NEXT
   ? "by count:"
   AEval( RtByCount( RtValues( {|| FIELD->NAME }, RtScope() )[ "rows" ] ), {| r | QQOut( " " + RtShown( r[ 1 ], 12 ) + ":" + LTrim( Str( r[ 2 ] ) ) ) } )
   ? "scope", RecNo()
   h := RtScope( {|| FIELD->PRICE > 5 } )
   ?? hb_ValToExp( RtRecords( h ) )
   h[ "all" ] := .F.
   ?? hb_ValToExp( RtRecords( h ) )
   h[ "next" ] := 3
   ?? hb_ValToExp( RtRecords( h ) )
   h := RtScope()
   h[ "record" ] := 6
   ?? hb_ValToExp( RtRecords( h ) ), RecNo()
   h := RtScope()
   h[ "while" ] := {|| ! Empty( FIELD->NAME ) }
   ?? hb_ValToExp( RtRecords( h ) )

   ? "duplicates"
   h := RtDuplicates( {|| RtKey( { 1 }, .F. ) }, RtScope() )
   ? h[ "records" ], h[ "extra" ], hb_ValToExp( h[ "groups" ] )
   h := RtDuplicates( {|| RtKey( { 1 }, .T. ) }, RtScope() )
   ? h[ "records" ], h[ "extra" ], hb_ValToExp( h[ "groups" ] ), hb_ValToExp( RtExtra( h[ "groups" ] ) )
   h := RtDuplicates( {|| RtKey( { 1, 2, 3 }, .F. ) }, RtScope() )
   ? h[ "records" ], h[ "extra" ], hb_ValToExp( h[ "groups" ] )

   ? "undo"
   hUndo := DbuUndoNew()
   dbGoto( 1 )
   hStep := DbuUndoStep( "one" )
   DbuUndoPut( hStep, 1, "First" )
   DbuUndoPut( hStep, 1, "First" )
   DbuUndoPut( hStep, 5, { 7, 8 } )
   DbuUndoKeep( hUndo, hStep )
   hStep := DbuUndoStep( "two" )
   DbuUndoDelete( hStep, .T. )
   dbGoto( 2 )
   DbuUndoPut( hStep, 2, 99 )
   dbAppend()
   DbuUndoAppended( hStep, RecNo(), RecNo() )
   DbuUndoKeep( hUndo, hStep )
   DbuUndoKeep( hUndo, DbuUndoStep( "nothing" ) )
   ? Len( hUndo[ "done" ] ), hUndo[ "size" ], DbuUndoNext( hUndo )[ "text" ], DbuUndoNext( hUndo, .T. ) == NIL
   State()
   Show( DbuUndo( hUndo ) )
   State()
   Show( DbuUndo( hUndo ) )
   State()
   ? DbuUndo( hUndo ) == NIL
   Show( DbuUndo( hUndo, .T. ) )
   Show( DbuUndo( hUndo, .T. ) )
   State()
   ? "somebody else"
   dbGoto( 2 )
   FieldPut( 2, 50 )
   ? DbuUndoConflicts( hUndo ), RecNo()
   Show( DbuUndo( hUndo ) )
   State()
   Show( DbuUndo( hUndo, .T. ) )
   dbGoto( 2 )
   FieldPut( 2, 51 )
   Show( DbuUndo( hUndo, .F., .T. ) )
   State()
   ? "locked"
   Show( DbuUndo( hUndo, .F., .F., {|| .F. } ) )
   ? Len( hUndo[ "done" ] ), Len( hUndo[ "back" ] )
   Show( DbuUndo( hUndo, .F., .F., {|| .T. } ) )
   hStep := DbuUndoStep( "new" )
   DbuUndoPut( hStep, 1, "New" )
   DbuUndoKeep( hUndo, hStep )
   ? Len( hUndo[ "done" ] ), Len( hUndo[ "back" ] ), hUndo[ "size" ]
   hStep[ "items" ] := NIL
   DbuUndoKeep( hUndo, hStep )
   ? Len( hUndo[ "done" ] ), hUndo[ "size" ]
   USE

   RETURN

STATIC PROCEDURE State()

   LOCAL n

   ? "  "
   FOR EACH n IN { 1, 2, 8 }
      dbGoto( n )
      ?? iif( Deleted(), "*", " " ) + RTrim( FIELD->NAME ), LTrim( Str( FIELD->PRICE ) ), hb_ValToExp( FIELD->NOTE ), ""
   NEXT

   RETURN

STATIC PROCEDURE Show( h )

   ? "  ", h[ "text" ], h[ "changed" ], h[ "conflicts" ], h[ "locked" ], "at", RecNo()

   RETURN
