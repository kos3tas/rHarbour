/*
 * dbuundo.prg - the table managers: the changes of a table that can be taken
 * back. Works with the data only, without a screen.
 *
 * The changes of one command are a step: { "text" => what it was, "items" =>
 * { { record, field, old value, new value } } }. The field 0 is the mark of
 * a deleted record; a new record is one that was deleted before, because a
 * record cannot leave a table without PACK.
 */

/* No more values than this are kept for a table. */
#define UNDO_MAX   200000

FUNCTION DbuUndoNew()

   RETURN { "done" => {}, "back" => {}, "size" => 0 }

FUNCTION DbuUndoMax()

   RETURN UNDO_MAX

FUNCTION DbuUndoStep( cText )

   RETURN { "text" => cText, "items" => {} }

/* Puts a value into a field of the current record and notes the change;
   hStep may be NIL. */
PROCEDURE DbuUndoPut( hStep, nField, xValue )

   LOCAL xOld

   IF hStep == NIL
      FieldPut( nField, xValue )
      RETURN
   ENDIF
   xOld := FieldGet( nField )
   FieldPut( nField, xValue )
   /* As the field keeps it: a text has its spaces. */
   xValue := FieldGet( nField )
   IF ! DbuSame( xOld, xValue )
      AAdd( hStep[ "items" ], { RecNo(), nField, xOld, xValue } )
   ENDIF

   RETURN

/* Marks the current record as deleted, or takes the mark away. */
PROCEDURE DbuUndoDelete( hStep, lDelete )

   IF Deleted() == lDelete
      RETURN
   ENDIF
   IF lDelete
      dbDelete()
   ELSE
      dbRecall()
   ENDIF
   IF hStep != NIL
      AAdd( hStep[ "items" ], { RecNo(), 0, ! lDelete, lDelete } )
   ENDIF

   RETURN

/* Notes records added at the end of the table. */
PROCEDURE DbuUndoAppended( hStep, nFrom, nTo )

   LOCAL nRec

   IF hStep != NIL .AND. nTo - nFrom < UNDO_MAX
      FOR nRec := nFrom TO nTo
         AAdd( hStep[ "items" ], { nRec, 0, .T., .F. } )
      NEXT
   ELSEIF hStep != NIL
      hStep[ "items" ] := NIL
   ENDIF

   RETURN

/* Ends a step. The oldest steps go when there are too many values; a step
   too big (or without its items) ends the whole history, because the older
   steps would not fit the data any more. */
PROCEDURE DbuUndoKeep( hUndo, hStep )

   IF hUndo == NIL .OR. hStep == NIL
      RETURN
   ENDIF
   IF hStep[ "items" ] == NIL .OR. Len( hStep[ "items" ] ) > UNDO_MAX
      DbuUndoClear( hUndo )
      RETURN
   ELSEIF Len( hStep[ "items" ] ) == 0
      RETURN
   ENDIF
   AEval( hUndo[ "back" ], {| h | hUndo[ "size" ] -= Len( h[ "items" ] ) } )
   hUndo[ "back" ] := {}
   AAdd( hUndo[ "done" ], hStep )
   hUndo[ "size" ] += Len( hStep[ "items" ] )
   DO WHILE hUndo[ "size" ] > UNDO_MAX
      hUndo[ "size" ] -= Len( hUndo[ "done" ][ 1 ][ "items" ] )
      hb_ADel( hUndo[ "done" ], 1, .T. )
   ENDDO

   RETURN

/* Forgets everything: the records have other numbers or other fields. */
PROCEDURE DbuUndoClear( hUndo )

   IF hUndo != NIL
      hUndo[ "done" ] := {}
      hUndo[ "back" ] := {}
      hUndo[ "size" ] := 0
   ENDIF

   RETURN

/* The step that would be taken back (lAgain: done again), or NIL. */
FUNCTION DbuUndoNext( hUndo, lAgain )

   LOCAL aSteps

   IF hUndo == NIL
      RETURN NIL
   ENDIF
   aSteps := hUndo[ iif( lAgain == .T., "back", "done" ) ]

   RETURN iif( Len( aSteps ) == 0, NIL, ATail( aSteps ) )

/* How many values of the next step are no more what the step left there:
   somebody else changed them. */
FUNCTION DbuUndoConflicts( hUndo, lAgain )

   LOCAL hStep := DbuUndoNext( hUndo, lAgain ), aItem, nCount := 0, nRec := RecNo()

   IF hStep != NIL
      FOR EACH aItem IN hStep[ "items" ]
         IF ! Expected( aItem, lAgain == .T. )
            nCount++
         ENDIF
      NEXT
      dbGoto( nRec )
   ENDIF

   RETURN nCount

/* Goes to the record of an item and compares its value. */
STATIC FUNCTION Expected( aItem, lAgain )

   IF aItem[ 1 ] > LastRec()
      RETURN .F.
   ENDIF
   dbGoto( aItem[ 1 ] )

   RETURN DbuSame( iif( aItem[ 2 ] == 0, Deleted(), FieldGet( aItem[ 2 ] ) ), aItem[ iif( lAgain, 3, 4 ) ] )

/* Takes the last step back, or does again the one taken back last. lForce:
   writes over the values changed by somebody else, too. bLock: locks the
   current record, .F. from it leaves the value as it is. The current record
   is then the first one that changed.
   Returns { "text", "changed", "conflicts", "locked" }, NIL without a step. */
FUNCTION DbuUndo( hUndo, lAgain, lForce, bLock )

   LOCAL hStep, aItems, aItem, n, nCount, hRet, nFirst := 0

   lAgain := ( lAgain == .T. )
   hStep := DbuUndoNext( hUndo, lAgain )
   IF hStep == NIL
      RETURN NIL
   ENDIF
   hRet := { "text" => hStep[ "text" ], "changed" => 0, "conflicts" => 0, "locked" => 0 }
   aItems := hStep[ "items" ]
   nCount := Len( aItems )
   FOR n := 1 TO nCount
      /* Back in the opposite order. */
      aItem := aItems[ iif( lAgain, n, nCount - n + 1 ) ]
      IF ! Expected( aItem, lAgain ) .AND. ( ! lForce == .T. .OR. aItem[ 1 ] > LastRec() )
         hRet[ "conflicts" ]++
      ELSEIF bLock != NIL .AND. ! Eval( bLock )
         hRet[ "locked" ]++
      ELSE
         Restore( aItem, lAgain )
         hRet[ "changed" ]++
         nFirst := iif( nFirst == 0 .OR. aItem[ 1 ] < nFirst, aItem[ 1 ], nFirst )
      ENDIF
   NEXT
   IF hRet[ "changed" ] > 0 .OR. hRet[ "locked" ] == 0
      hb_ADel( hUndo[ iif( lAgain, "back", "done" ) ], Len( hUndo[ iif( lAgain, "back", "done" ) ] ), .T. )
      AAdd( hUndo[ iif( lAgain, "done", "back" ) ], hStep )
   ENDIF
   IF nFirst > 0
      dbGoto( nFirst )
   ENDIF

   RETURN hRet

STATIC PROCEDURE Restore( aItem, lAgain )

   LOCAL xValue := aItem[ iif( lAgain, 4, 3 ) ]

   IF aItem[ 2 ] > 0
      FieldPut( aItem[ 2 ], xValue )
   ELSEIF xValue
      dbDelete()
   ELSE
      dbRecall()
   ENDIF

   RETURN

/* .T. when two values are the same; arrays (from memos) item by item. */
FUNCTION DbuSame( xOne, xTwo )

   LOCAL n

   IF hb_isArray( xOne )
      IF ! hb_isArray( xTwo ) .OR. Len( xOne ) != Len( xTwo )
         RETURN .F.
      ENDIF
      FOR n := 1 TO Len( xOne )
         IF ! DbuSame( xOne[ n ], xTwo[ n ] )
            RETURN .F.
         ENDIF
      NEXT
      RETURN .T.
   ELSEIF hb_isString( xOne )
      RETURN hb_isString( xTwo ) .AND. xOne == xTwo
   ENDIF

   RETURN ValType( xOne ) == ValType( xTwo ) .AND. xOne == xTwo
