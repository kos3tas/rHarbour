/*
 * dbutab.prg - the table managers DBU and rTab: the open tables, their work
 * areas and the relations between them.
 */

#include "dbinfo.ch"
#include "dbu.ch"

/* The open tables and the current one. A table is a hash:
   "file", "alias", "driver", "page" (its code page), "excl" (.T. when
   opened exclusively), "indexes" (index files beside the structural one),
   "filter" (an expression or ""), "order" (name of the order), "brw" (the
   browser, NIL: make a new one), "col" (its current column), "search" (block
   of the last search), "pane" (its part of the screen, NIL: all of it),
   "columns" (NIL: all fields, else { { "expr" =>, "head" =>, "width" => } }),
   "relations" (see DbuConnect()), "changed" (.T. after a change of data),
   "undo" (NIL or the changes to take back, see dbuundo.prg), "show" and
   "synced" (used by rTab). */
STATIC s_aTables := {}, s_nTable := 0

/* The current table, NIL without one. */
FUNCTION Table()

   RETURN iif( s_nTable == 0, NIL, s_aTables[ s_nTable ] )

FUNCTION Tables()

   RETURN s_aTables

FUNCTION TableNumber( nNew )

   IF nNew != NIL
      s_nTable := nNew
   ENDIF

   RETURN s_nTable

/* The open table with an alias, or NIL. */
FUNCTION TableByAlias( cAlias )

   LOCAL n := AScan( s_aTables, {| h | h[ "alias" ] == cAlias } )

   RETURN iif( n == 0, NIL, s_aTables[ n ] )

/* ------------------------------------------------------------------ */
/* Open tables                                                         */
/* ------------------------------------------------------------------ */

/* .T. when a file is one of the open tables. */
FUNCTION IsOpen( cFile )

   RETURN FindTable( cFile ) > 0

STATIC FUNCTION FindTable( cFile )

   LOCAL cName := DbuFileKey( cFile )

   RETURN AScan( s_aTables, {| h | DbuFileKey( h[ "file" ] ) == cName } )

/* Opens a table, or goes to it when it is open. cDriver and aIndexes: NIL
   finds the driver by the files and opens no more indexes. */
PROCEDURE OpenTable( cFile, cPage, cAlias, cDriver, aIndexes )

   LOCAL hTab, n := FindTable( cFile )

   IF n > 0
      s_nTable := n
      RETURN
   ENDIF
   IF cPage == NIL
      cPage := DbuDetectPage( cFile )
      IF cPage == ""
         cPage := DbuGuessPage( cFile )
      ENDIF
   ENDIF
   hTab := { "file" => cFile, "alias" => iif( cAlias == NIL, DbuAlias( cFile ), cAlias ), ;
      "driver" => iif( cDriver == NIL, DbuDetectDriver( cFile ), cDriver ), ;
      "page" => iif( cPage == "", DBU_PAGE, cPage ), "excl" => .F., ;
      "indexes" => iif( aIndexes == NIL, {}, aIndexes ), "filter" => "", ;
      "order" => "", "brw" => NIL, "col" => 2, "search" => NIL, ;
      "pane" => NIL, "columns" => NIL, "relations" => {}, "changed" => .F., "show" => .T., "synced" => NIL, ;
      "undo" => iif( KeepsUndo(), DbuUndoNew(), NIL ) }
   IF ! WholeFile( cFile )
      RETURN
   ENDIF
   OpenArea( hTab, .F. )
   AAdd( s_aTables, hTab )
   s_nTable := Len( s_aTables )

   RETURN

/* A table shorter than its header says opens, but the last records would
   be wrong: warns, writes it down and asks. */
STATIC FUNCTION WholeFile( cFile )

   LOCAL hFile := DbuInspect( cFile ), cText

   IF ! hFile[ "fault" ] == "short"
      RETURN .T.
   ENDIF
   cText := Right( cFile, 60 ) + ";The file is shorter than the header of the table says.;Missing or incomplete records at the end: " + LTrim( Str( hFile[ "missing" ] ) )
   LogError( cText, hFile[ "facts" ] )

   RETURN Ask( cText + ";;Open it anyway?", .T. )

/* Opens the work area of a table with its indexes, order and filter. */
PROCEDURE OpenArea( hTab, lExclusive )

   LOCAL cIndex, oError, lReadOnly := .F., lAuto := .T., lOpen := .F.

   DO WHILE ! lOpen
      TRY
         Set( _SET_AUTOPEN, lAuto )
         dbUseArea( .T., hTab[ "driver" ], hTab[ "file" ], hTab[ "alias" ], ! lExclusive, lReadOnly, hTab[ "page" ] )
         lOpen := .T.
      CATCH oError
         IF Select( hTab[ "alias" ] ) > 0
            ( hTab[ "alias" ] )->( dbCloseArea() )
         ENDIF
         IF lAuto .AND. Lower( Right( DbuText( oError:FileName ), 4 ) ) $ ".cdx"
            /* A damaged index must not stop the work with the data. */
            LogError( ErrorText( oError ), DbuErrorLines( oError, "Index of the table " + hTab[ "file" ], {} ) )
            IF Ask( "An index of the table cannot be opened.;" + ErrorText( oError ) + ";;Open the table without indexes?" )
               lAuto := .F.
               LOOP
            ENDIF
         ELSEIF ! lReadOnly .AND. ! lExclusive .AND. ( oError:OsCode == 5 .OR. oError:OsCode == 13 )
            lReadOnly := .T.
            LOOP
         ENDIF
         Set( _SET_AUTOPEN, .T. )
         /* Some errors name the alias only. */
         IF DbuExt( DbuText( oError:FileName ) ) == ""
            oError:FileName := hTab[ "file" ]
         ENDIF
         Throw( oError )
      END
   ENDDO
   Set( _SET_AUTOPEN, .T. )
   FOR EACH cIndex IN hTab[ "indexes" ]
      OrdListAdd( cIndex )
   NEXT
   IF Empty( hTab[ "order" ] ) .OR. OrdNumber( hTab[ "order" ] ) == 0
      hTab[ "order" ] := ""
      dbSetOrder( 0 )
   ELSE
      OrdSetFocus( hTab[ "order" ] )
   ENDIF
   hTab[ "excl" ] := lExclusive
   hTab[ "brw" ] := NIL
   IF ! Empty( hTab[ "filter" ] )
      dbSetFilter( &( "{||" + hTab[ "filter" ] + "}" ), hTab[ "filter" ] )
   ENDIF
   ConnectTables()
   dbGoTop()

   RETURN

/* Closes the work area of a table; the table stays in the list. */
PROCEDURE CloseArea( hTab )

   IF Select( hTab[ "alias" ] ) > 0
      ( hTab[ "alias" ] )->( dbCloseArea() )
   ENDIF
   hTab[ "brw" ] := NIL

   RETURN

/* Opens a table exclusively for a step that needs it. .F. after a message
   when other programs use the table. */
FUNCTION Exclusive( hTab )

   LOCAL nRec, oError, lOk := .T.

   IF hTab[ "excl" ]
      RETURN .T.
   ENDIF
   nRec := RecNo()
   IF dbInfo( DBI_ISREADONLY )
      Message( "The table is read-only." )
      RETURN .F.
   ENDIF
   CloseArea( hTab )
   TRY
      OpenArea( hTab, .T. )
   CATCH oError
      lOk := .F.
      CloseArea( hTab )
      OpenArea( hTab, .F. )
      Message( "The table cannot be opened exclusively now.;" + ErrorText( oError ), .T. )
   END
   dbGoto( nRec )

   RETURN lOk

/* Back to sharing with other programs after Exclusive(). */
PROCEDURE Share( hTab )

   LOCAL nRec := RecNo()

   IF hTab[ "excl" ]
      CloseArea( hTab )
      OpenArea( hTab, .F. )
      IF nRec <= LastRec()
         dbGoto( nRec )
      ENDIF
   ENDIF

   RETURN

/* Sets the relations of all tables again; says which ones had to go. */
PROCEDURE ConnectTables()

   LOCAL aLost := DbuConnect( s_aTables ), hLost, cText := ""

   FOR EACH hLost IN aLost
      cText += iif( cText == "", "", ";;" ) + "The relation from " + hLost[ "from" ] + " into " + hLost[ "into" ] + " is cancelled:;" + ;
         iif( hLost[ "why" ] == "order", "the index it used is gone", ;
         iif( hLost[ "why" ] == "type", "the expression has another type than the index key", "there is an error in the expression" ) )
   NEXT
   IF ! cText == ""
      Message( cText )
   ENDIF

   RETURN

/* Asks before another order ends the relations into a table. */
FUNCTION MayChangeOrder( hTab )

   LOCAL hFrom, n, lAsked := .F.

   FOR EACH hFrom IN s_aTables
      FOR n := Len( hFrom[ "relations" ] ) TO 1 STEP -1
         IF hFrom[ "relations" ][ n ][ "into" ] == hTab[ "alias" ]
            IF ! lAsked .AND. ! Ask( "This order is used by a relation from the table " + hFrom[ "alias" ] + ".;" + ;
               "Change the order and cancel the relation?" )
               RETURN .F.
            ENDIF
            lAsked := .T.
            hb_ADel( hFrom[ "relations" ], n, .T. )
         ENDIF
      NEXT
   NEXT
   IF lAsked
      ConnectTables()
   ENDIF

   RETURN .T.

PROCEDURE CloseTable()

   LOCAL cAlias := Table()[ "alias" ], hTab, n, cText := ""

   /* What the other tables have from this one. */
   FOR EACH hTab IN s_aTables
      IF ! hTab[ "alias" ] == cAlias
         FOR n := Len( hTab[ "relations" ] ) TO 1 STEP -1
            IF hTab[ "relations" ][ n ][ "into" ] == cAlias .OR. DbuUsesAlias( hTab[ "relations" ][ n ][ "expr" ], cAlias )
               hb_ADel( hTab[ "relations" ], n, .T. )
            ENDIF
         NEXT
         IF DbuUsesAlias( hTab[ "filter" ], cAlias )
            ( hTab[ "alias" ] )->( dbClearFilter() )
            hTab[ "filter" ] := ""
            cText += ";The filter of the table " + hTab[ "alias" ] + " used the closed table, it is cancelled."
         ENDIF
         hTab[ "search" ] := NIL
         IF hTab[ "columns" ] != NIL
            FOR n := Len( hTab[ "columns" ] ) TO 1 STEP -1
               IF DbuUsesAlias( hTab[ "columns" ][ n ][ "expr" ], cAlias )
                  cText += ";The column " + hTab[ "columns" ][ n ][ "expr" ] + " was from that table, it is removed from " + hTab[ "alias" ] + "."
                  hb_ADel( hTab[ "columns" ], n, .T. )
               ENDIF
            NEXT
            IF Len( hTab[ "columns" ] ) == 0
               hTab[ "columns" ] := NIL
            ENDIF
            hTab[ "brw" ] := NIL
         ENDIF
      ENDIF
   NEXT
   CloseArea( Table() )
   hb_ADel( s_aTables, s_nTable, .T. )
   s_nTable := Min( s_nTable, Len( s_aTables ) )
   ConnectTables()
   Desk()
   IF ! cText == ""
      Message( SubStr( cText, 2 ) )
   ENDIF

   RETURN

PROCEDURE NextTable()

   LOCAL aItems := {}, n

   IF Len( s_aTables ) < 2
      Message( "Only one table is open.;Open another one in the menu File." )
      RETURN
   ENDIF
   AEval( s_aTables, {| h | AAdd( aItems, PadR( h[ "alias" ], 12 ) + Right( h[ "file" ], 55 ) ) } )
   n := Choose( "Open tables", aItems, s_nTable % Len( s_aTables ) + 1 )
   IF n > 0
      s_nTable := n
      s_aTables[ n ][ "show" ] := .T.
   ENDIF

   RETURN
