/*
 * dbuops.prg - the DBU table manager: structure, indexes, code pages,
 * copies, import and export.
 */

#include "inkey.ch"
#include "setcurs.ch"
#include "tbrowse.ch"
#include "dbinfo.ch"
#include "dbstruct.ch"
#include "dbu.ch"

/* The column of a structure row with the origin of the field: its old
   name, or its place in a CSV file; NIL for a new field. */
#define DBS_FROM     5

/* ------------------------------------------------------------------ */
/* Structure                                                           */
/* ------------------------------------------------------------------ */

/* Edits a structure in a window. Returns the new one, NIL after Esc. */
STATIC FUNCTION EditStruct( cTitle, aStruct )

   LOCAL oBrw, nItem := 1, nKey, nOld := WSelect(), aNew := AClone( aStruct ), aBad, aRow, lOk := .F.

   Window( MaxRow() - 6, 46, cTitle, CLR_FORM )
   oBrw := TBrowseNew( 0, 0, MaxRow(), MaxCol() )
   oBrw:colorSpec := CLR_FORM
   oBrw:headSep := Chr( 196 ) + Chr( 194 ) + Chr( 196 )
   oBrw:colSep := " " + Chr( 179 ) + " "
   oBrw:goTopBlock := {|| nItem := 1 }
   oBrw:goBottomBlock := {|| nItem := Max( 1, Len( aNew ) ) }
   oBrw:skipBlock := {| n | SkipArray( n, @nItem, Max( 1, Len( aNew ) ) ) }
   oBrw:addColumn( TBColumnNew( "Field", {|| RowText( aNew, nItem, 1 ) } ) )
   oBrw:addColumn( TBColumnNew( "Type", {|| RowText( aNew, nItem, 2 ) } ) )
   oBrw:addColumn( TBColumnNew( "Length", {|| RowText( aNew, nItem, 3 ) } ) )
   oBrw:addColumn( TBColumnNew( "Dec.", {|| RowText( aNew, nItem, 4 ) } ) )

   DO WHILE .T.
      oBrw:colorRect( { 1, 1, oBrw:rowCount, 4 }, { 1, 1 } )
      oBrw:forceStable()
      oBrw:colorRect( { oBrw:rowPos, 1, oBrw:rowPos, 4 }, { 2, 2 } )
      oBrw:forceStable()
      Status( "Enter edits  Ins adds  Del removes  + and - move  F2 saves  Esc back" )
      nKey := WaitKey()
      DO CASE
      CASE nKey == K_ESC
         IF SameStruct( aStruct, aNew ) .OR. Ask( "Discard the changes of the structure?" )
            EXIT
         ENDIF
      CASE nKey == K_F2
         aBad := DbuCheckStruct( aNew )
         IF aBad == NIL
            lOk := .T.
            EXIT
         ENDIF
         Message( StructMistake( aBad, aNew ) )
         nItem := Max( 1, aBad[ 1 ] )
         oBrw:refreshAll()
      CASE nKey == K_ENTER .OR. nKey == K_LDBLCLK
         IF Len( aNew ) > 0
            aRow := AskFieldRow( "Field " + aNew[ nItem, DBS_NAME ], aNew[ nItem ], aNew, nItem )
            IF aRow != NIL
               aNew[ nItem ] := aRow
            ENDIF
            oBrw:refreshAll()
         ENDIF
      CASE nKey == K_INS
         aRow := AskFieldRow( "New field", { "", "C", 10, 0, NIL }, aNew, 0 )
         IF aRow != NIL
            nItem := iif( Len( aNew ) == 0, 1, nItem + 1 )
            AAdd( aNew, NIL )
            AIns( aNew, nItem )
            aNew[ nItem ] := aRow
         ENDIF
         oBrw:refreshAll()
      CASE nKey == K_DEL
         IF Len( aNew ) > 0
            ADel( aNew, nItem )
            ASize( aNew, Len( aNew ) - 1 )
            nItem := Max( 1, Min( nItem, Len( aNew ) ) )
            oBrw:refreshAll()
         ENDIF
      CASE nKey == Asc( "+" ) .AND. nItem < Len( aNew )
         aRow := aNew[ nItem ]
         aNew[ nItem ] := aNew[ nItem + 1 ]
         aNew[ nItem + 1 ] := aRow
         oBrw:refreshAll():down()
      CASE nKey == Asc( "-" ) .AND. nItem > 1
         aRow := aNew[ nItem ]
         aNew[ nItem ] := aNew[ nItem - 1 ]
         aNew[ nItem - 1 ] := aRow
         oBrw:refreshAll():up()
      CASE nKey != K_LEFT .AND. nKey != K_RIGHT
         oBrw:applyKey( nKey )
      ENDCASE
   ENDDO
   WClose()
   WSelect( nOld )

   RETURN iif( lOk, aNew, NIL )

STATIC FUNCTION RowText( aStruct, nItem, nCol )

   LOCAL aWidth := { 12, 13, 6, 4 }, xValue

   IF nItem > Len( aStruct )
      RETURN PadR( iif( nCol == 1, "(no field)", "" ), aWidth[ nCol ] )
   ENDIF
   xValue := aStruct[ nItem, nCol ]
   IF nCol == DBS_TYPE
      xValue += " " + TypeName( xValue )
   ENDIF

   RETURN iif( ValType( xValue ) == "N", Str( xValue, aWidth[ nCol ] ), PadR( xValue, aWidth[ nCol ] ) )

STATIC FUNCTION TypeName( cType )

   LOCAL aNames := { "C text", "N number", "D date", "L yes/no", "M memo", "T date+time", ;
      "I integer", "B double", "F number", "Y currency", "@ date+time", "= changed at" }
   LOCAL n := AScan( aNames, {| c | Left( c, 1 ) == cType } )

   RETURN iif( n == 0, "", SubStr( aNames[ n ], 3 ) )

STATIC FUNCTION SameStruct( aOld, aNew )

   LOCAL n, i

   IF Len( aOld ) != Len( aNew )
      RETURN .F.
   ENDIF
   FOR n := 1 TO Len( aOld )
      FOR i := 1 TO 4
         IF ! aOld[ n, i ] == aNew[ n, i ]
            RETURN .F.
         ENDIF
      NEXT
      IF ! aNew[ n, DBS_FROM ] == aOld[ n, DBS_FROM ]
         RETURN .F.
      ENDIF
   NEXT

   RETURN .T.

STATIC FUNCTION StructMistake( aBad, aStruct )

   LOCAL cField := iif( aBad[ 1 ] == 0, "", "Field " + aStruct[ aBad[ 1 ], DBS_NAME ] + ": " )

   DO CASE
   CASE aBad[ 2 ] == "empty"
      RETURN "A table must have at least one field."
   CASE aBad[ 2 ] == "name"
      RETURN cField + "a name starts with a letter and has at most;10 characters A to Z, 0 to 9 and _."
   CASE aBad[ 2 ] == "twice"
      RETURN cField + "the name is in the table twice."
   CASE aBad[ 2 ] == "type"
      RETURN cField + "an unknown type."
   CASE aBad[ 2 ] == "len"
      RETURN cField + "this length cannot be used for the type."
   ENDCASE

   RETURN cField + "so many decimals do not fit in the field."

/* The form of one field; NIL after Esc. */
STATIC FUNCTION AskFieldRow( cTitle, aRow, aStruct, nItem )

   LOCAL GetList, cName := PadR( aRow[ DBS_NAME ], 10 ), cType := aRow[ DBS_TYPE ]
   LOCAL nLen := aRow[ DBS_LEN ], nDec := aRow[ DBS_DEC ], nOld := WSelect(), aNew, aBad, aTry

   Window( 9, 50, cTitle, CLR_FORM )
   @ 6, 2 SAY "C text  N number  D date  L yes/no  M memo" COLOR "N/BG"
   @ 7, 2 SAY "T date and time  I integer  B double  Y currency" COLOR "N/BG"
   DO WHILE .T.
      GetList := {}
      Status( "Enter next item  Esc back" )
      @ 1, 2 SAY "Name          " GET cName PICTURE "@!"
      @ 2, 2 SAY "Type          " GET cType PICTURE "!" VALID TypeChosen( cType, @nLen, @nDec, GetList )
      @ 3, 2 SAY "Length        " GET nLen PICTURE "99999" WHEN DbuFixedLen( cType ) == NIL
      @ 4, 2 SAY "Decimals      " GET nDec PICTURE "99" WHEN cType $ "NFI"
      SetCursor( SC_NORMAL )
      ReadModal( GetList )
      SetCursor( SC_NONE )
      IF LastKey() == K_ESC
         EXIT
      ENDIF
      aNew := { RTrim( cName ), cType, nLen, iif( cType $ "NFIBY", nDec, 0 ), aRow[ DBS_FROM ] }
      aTry := AClone( aStruct )
      IF nItem == 0
         AAdd( aTry, aNew )
      ELSE
         aTry[ nItem ] := aNew
      ENDIF
      aBad := DbuCheckStruct( aTry )
      IF aBad == NIL .OR. ! ( aTry[ aBad[ 1 ] ] == aNew )
         EXIT
      ENDIF
      Message( StructMistake( aBad, aTry ) )
      aNew := NIL
   ENDDO
   WClose()
   WSelect( nOld )

   RETURN aNew

STATIC FUNCTION TypeChosen( cType, nLen, nDec, GetList )

   LOCAL nFixed

   IF ! cType $ "CNDLMTIBYF@=" .OR. cType == " "
      RETURN .F.
   ENDIF
   nFixed := DbuFixedLen( cType )
   IF nFixed != NIL
      nLen := nFixed
      nDec := iif( cType == "Y", 4, iif( cType == "B", Max( nDec, 2 ), 0 ) )
   ELSEIF cType == "I"
      nLen := iif( nLen == 1 .OR. nLen == 2 .OR. nLen == 8, nLen, 4 )
   ELSEIF cType == "C"
      nDec := 0
   ENDIF
   GetList[ 3 ]:display()
   GetList[ 4 ]:display()

   RETURN .T.

/* F7: shows the structure and rewrites the table when it changes. */
PROCEDURE ModifyStructure( hTab )

   LOCAL aOld := dbStruct(), aNew

   AEval( aOld, {| a | ASize( a, 4 ), AAdd( a, a[ DBS_NAME ] ) } )
   aNew := EditStruct( "Structure of " + hTab[ "alias" ], aOld )
   IF aNew == NIL .OR. SameStruct( aOld, aNew )
      RETURN
   ENDIF
   IF dbInfo( DBI_ISREADONLY )
      Message( "The table is read-only." )
      RETURN
   ENDIF
   IF Ask( "Rewrite the table with the new structure?;The original table stays as a backup." )
      RebuildTable( hTab, aNew, hTab[ "page" ] )
   ENDIF

   RETURN

/* Rewrites a table and opens it again; reports what happened. */
PROCEDURE RebuildTable( hTab, aStruct, cTo )

   LOCAL hRet, cText, nRec := RecNo(), aFail, oError, aFull

   IF ! Exclusive( hTab )
      RETURN
   ENDIF
   CloseArea( hTab )
   TRY
      hRet := DbuRebuild( hTab[ "file" ], { "driver" => hTab[ "driver" ], "struct" => aStruct, "from" => hTab[ "page" ], ;
         "to" => cTo, "indexes" => hTab[ "indexes" ], "progress" => {| n, nAll | Progress( n, nAll ) } } )
   CATCH oError
      /* The table is as it was. */
      OpenArea( hTab, .F. )
      Throw( oError )
   END
   hTab[ "page" ] := cTo
   DbuUndoClear( hTab[ "undo" ] )
   aFull := hRet[ "indexes" ]
   hTab[ "indexes" ] := {}
   AEval( aFull, {| c | iif( IsStructural( hTab, c ), NIL, AAdd( hTab[ "indexes" ], c ) ) } )
   hTab[ "search" ] := NIL
   IF ! Empty( hTab[ "filter" ] ) .AND. aStruct != NIL
      hTab[ "filter" ] := ""
   ENDIF
   OpenArea( hTab, .F. )
   IF nRec <= LastRec()
      dbGoto( nRec )
   ENDIF

   cText := "Done, records: " + LTrim( Str( hRet[ "records" ] ) ) + ;
      ";Original table: " + DbuFileName( hRet[ "backup" ] )
   IF hRet[ "loss" ] > 0
      cText += ";;Values that did not fit in the new fields: " + LTrim( Str( hRet[ "loss" ] ) ) + ;
         ";The first one is in the record " + LTrim( Str( hRet[ "first" ][ 1 ] ) ) + ", field " + hRet[ "first" ][ 2 ] + "."
   ENDIF
   FOR EACH aFail IN hRet[ "failed" ]
      cText += ";;Index " + aFail[ 1, IX_TAG ] + " could not be created:;" + Left( aFail[ 1, IX_KEY ], 60 ) + ;
         iif( Empty( aFail[ 1, IX_FOR ] ), "", ";FOR " + Left( aFail[ 1, IX_FOR ], 56 ) )
   NEXT
   Message( cText, hRet[ "loss" ] > 0 .OR. ! Empty( hRet[ "failed" ] ) )

   RETURN

/* .T. for the index file that opens with the table by itself. */
STATIC FUNCTION IsStructural( hTab, cBag )

   RETURN hTab[ "driver" ] == "DBFCDX" .AND. ;
      Lower( DbuFileName( cBag ) ) == Lower( DbuFileName( DbuSetExt( hTab[ "file" ], ".cdx" ) ) )

/* Asks for the format of a new table; NIL after Esc. */
STATIC FUNCTION ChooseDriver()

   LOCAL n := Choose( "Table format", { "DBFCDX  FPT memos, CDX indexes (FoxPro)", "DBFNTX  DBT memos, NTX indexes (Clipper)" } )

   RETURN iif( n == 0, NIL, { "DBFCDX", "DBFNTX" }[ n ] )

PROCEDURE NewTable()

   LOCAL aStruct := EditStruct( "New table", {} )

   IF aStruct != NIL
      CreateTable( aStruct, "" )
   ENDIF

   RETURN

/* Asks for the name, format and code page of a new table, creates and
   opens it. Returns .F. after Esc. */
STATIC FUNCTION CreateTable( aStruct, cName )

   LOCAL cFile, cDriver, cPage, cExt

   IF ( cFile := AskNewFile( "Save the new table", cName, ".dbf" ) ) == NIL .OR. ;
      ( cDriver := ChooseDriver() ) == NIL .OR. ;
      ( cPage := ChoosePage( "Code page of the table", "CSWIN" ) ) == NIL
      RETURN .F.
   ENDIF
   /* Indexes and memos of a table that is overwritten. */
   FOR EACH cExt IN { ".cdx", ".fpt", ".dbt" }
      IF File( DbuSetExt( cFile, cExt ) )
         FErase( DbuSetExt( cFile, cExt ) )
      ENDIF
   NEXT
   DbuCreate( cFile, aStruct, cDriver, cPage )
   OpenTable( cFile, cPage )
   IF ! Table()[ "driver" ] == cDriver
      CloseArea( Table() )
      Table()[ "driver" ] := cDriver
      OpenArea( Table(), .F. )
   ENDIF

   RETURN .T.

/* ------------------------------------------------------------------ */
/* Code pages                                                          */
/* ------------------------------------------------------------------ */

/* Only reads the table in another code page. */
PROCEDURE ShowInPage( hTab )

   LOCAL cPage := ChoosePage( "The table is in the code page", hTab[ "page" ] ), nRec := RecNo()

   IF cPage != NIL .AND. ! cPage == hTab[ "page" ]
      CloseArea( hTab )
      hTab[ "page" ] := cPage
      /* The texts kept to be taken back are in the old page. */
      DbuUndoClear( hTab[ "undo" ] )
      OpenArea( hTab, .F. )
      dbGoto( nRec )
   ENDIF

   RETURN

PROCEDURE ConvertPage( hTab )

   LOCAL cTo := ChoosePage( "Convert from " + hTab[ "page" ] + " to", hTab[ "page" ] )

   IF cTo == NIL .OR. cTo == hTab[ "page" ]
      RETURN
   ENDIF
   IF Ask( "Convert the texts of the table from " + hTab[ "page" ] + " to " + cTo + "?;" + ;
      "The original table stays as a backup.;Characters missing in the new page are replaced." )
      RebuildTable( hTab, NIL, cTo )
   ENDIF

   RETURN

/* ------------------------------------------------------------------ */
/* Indexes                                                             */
/* ------------------------------------------------------------------ */

/* F4: the order of the browser. */
PROCEDURE ChooseOrder( hTab )

   LOCAL nItem

   IF OrdCount() == 0
      IF Ask( "The table has no index. Create a new one?" )
         NewIndex( hTab )
      ENDIF
      RETURN
   ENDIF
   nItem := Choose( "Order", IndexTexts( { "(record order, no index)" } ), OrdNumber() + 1 )
   IF nItem > 0 .AND. nItem - 1 != OrdNumber() .AND. MayChangeOrder( hTab )
      dbSetOrder( nItem - 1 )
      hTab[ "order" ] := OrdSetFocus()
      IF Eof()
         dbGoTop()
      ENDIF
   ENDIF

   RETURN

STATIC FUNCTION IndexTexts( aItems )

   LOCAL aIndex

   FOR EACH aIndex IN DbuIndexes()
      AAdd( aItems, PadR( aIndex[ IX_TAG ], 11 ) + aIndex[ IX_KEY ] + ;
         iif( Empty( aIndex[ IX_FOR ] ), "", "  FOR " + aIndex[ IX_FOR ] ) + ;
         iif( aIndex[ IX_UNIQUE ] == .T., "  UNIQUE", "" ) + ;
         iif( aIndex[ IX_DESCEND ] == .T., "  descending", "" ) )
   NEXT

   RETURN aItems

PROCEDURE NewIndex( hTab )

   LOCAL GetList, cTag, cKey := Space( 250 ), cFor := Space( 250 ), lUnique := .F., lDescend := .F.
   LOCAL nField := CurrentField( hTab ), nOld := WSelect(), lOk := .F., cBag
   LOCAL lCdx := hTab[ "driver" ] == "DBFCDX"

   cTag := Space( 10 )
   IF nField > 0 .AND. ! dbStruct()[ nField, DBS_TYPE ] == "M"
      cTag := PadR( FieldName( nField ), 10 )
      cKey := PadR( iif( FieldType( nField ) == "C", "Upper( " + FieldName( nField ) + " )", FieldName( nField ) ), 250 )
   ENDIF
   Window( 9, 70, "New index", CLR_FORM )
   DO WHILE .T.
      GetList := {}
      Status( "Enter next item  F2 inserts a field  space bar toggles  Esc back" )
      @ 1, 2 SAY iif( lCdx, "Tag name  ", "NTX file  " ) GET cTag PICTURE "@!"
      @ 2, 2 SAY "Expression" GET cKey PICTURE "@S54"
      @ 3, 2 SAY "Condition " GET cFor PICTURE "@S54"
      @ 5, 2 GET lUnique CHECKBOX CAPTION "Only the first record with the same key (UNIQUE)" STYLE CHECK_STYLE
      @ 6, 2 GET lDescend CHECKBOX CAPTION "Descending" STYLE CHECK_STYLE
      ReadForm( GetList )
      IF LastKey() == K_ESC
         EXIT
      ENDIF
      IF Empty( cTag ) .OR. Empty( cKey )
         Message( "Fill in the name and the expression." )
      ELSEIF Compile( cKey, "CNDLTM" ) != NIL .AND. ( Empty( cFor ) .OR. Compile( cFor, "L" ) != NIL )
         cTag := RTrim( cTag )
         IF OrdNumber( cTag ) == 0 .OR. Ask( "Index " + cTag + " already exists. Replace it?" )
            lOk := .T.
            EXIT
         ENDIF
         cTag := PadR( cTag, 10 )
      ENDIF
   ENDDO
   WClose()
   WSelect( nOld )
   IF ! lOk .OR. ! Exclusive( hTab )
      RETURN
   ENDIF

   cBag := iif( lCdx, NIL, DbuPath( hTab[ "file" ] ) + Lower( cTag ) + ".ntx" )
   IF lCdx .OR. ! File( cBag ) .OR. OrdNumber( cTag ) > 0 .OR. Ask( "The file " + DbuFileName( cBag ) + " already exists. Overwrite it?", .T. )
      Status( "Creating the index " + cTag + "..." )
      DbuMakeIndex( { cBag, cTag, RTrim( cKey ), RTrim( cFor ), lUnique, lDescend, .F. } )
      IF cBag != NIL .AND. AScan( hTab[ "indexes" ], {| c | Lower( c ) == Lower( cBag ) } ) == 0
         AAdd( hTab[ "indexes" ], cBag )
      ENDIF
      hTab[ "order" ] := cTag
      Share( hTab )
      dbGoTop()
   ELSE
      Share( hTab )
   ENDIF

   RETURN

PROCEDURE DeleteIndex( hTab )

   LOCAL nItem, aIndex, n

   nItem := Choose( "Delete index", IndexTexts( {} ) )
   IF nItem == 0
      RETURN
   ENDIF
   aIndex := DbuIndexes()[ nItem ]
   IF ! Ask( "Really delete the index " + aIndex[ IX_TAG ] + "?;" + Left( aIndex[ IX_KEY ], 60 ), .T. ) .OR. ! Exclusive( hTab )
      RETURN
   ENDIF
   IF hTab[ "driver" ] == "DBFCDX"
      OrdDestroy( aIndex[ IX_TAG ] )
   ELSE
      n := AScan( hTab[ "indexes" ], {| c | Lower( DbuFileName( c ) ) == Lower( DbuFileName( aIndex[ IX_BAG ] ) ) } )
      IF n > 0
         ADel( hTab[ "indexes" ], n )
         ASize( hTab[ "indexes" ], Len( hTab[ "indexes" ] ) - 1 )
      ENDIF
      OrdListClear()
      FErase( aIndex[ IX_BAG ] )
      AEval( hTab[ "indexes" ], {| c | OrdListAdd( c ) } )
   ENDIF
   Share( hTab )

   RETURN

PROCEDURE Reindex( hTab )

   IF Exclusive( hTab )
      Status( "Creating the indexes again..." )
      OrdListRebuild()
      Share( hTab )
      Message( "The indexes are created again: " + LTrim( Str( OrdCount() ) ) )
   ENDIF

   RETURN

PROCEDURE OpenIndex( hTab )

   LOCAL cFile, nOrders := OrdCount(), oError, nRec := RecNo()

   cFile := ChooseFile( "Open index", iif( hTab[ "driver" ] == "DBFCDX", { ".cdx", ".idx" }, { ".ntx" } ), DbuPath( hTab[ "file" ] ) )
   IF cFile == NIL
      RETURN
   ENDIF
   TRY
      OrdListAdd( cFile )
      IF OrdCount() > nOrders
         /* An index of another table opens, its expression fails. */
         Eval( &( "{||" + OrdKey( nOrders + 1 ) + "}" ) )
      ENDIF
   CATCH oError
      CloseArea( hTab )
      OpenArea( hTab, hTab[ "excl" ] )
      dbGoto( nRec )
      oError:FileName := cFile
      Throw( oError )
   END
   IF OrdCount() > nOrders
      AAdd( hTab[ "indexes" ], cFile )
      dbSetOrder( nOrders + 1 )
      hTab[ "order" ] := OrdSetFocus()
      /* A relation keeps its own order. */
      ConnectTables()
      dbGoTop()
   ENDIF

   RETURN

/* ------------------------------------------------------------------ */
/* All records                                                         */
/* ------------------------------------------------------------------ */

PROCEDURE PackTable( hTab )

   LOCAL nBefore

   IF Ask( "Remove the records marked as deleted for good?", .T. ) .AND. Exclusive( hTab )
      nBefore := LastRec()
      Status( "Removing deleted records..." )
      PACK
      DbuUndoClear( hTab[ "undo" ] )
      Share( hTab )
      Message( "Records removed: " + LTrim( Str( nBefore - LastRec() ) ) + ";Remaining: " + LTrim( Str( LastRec() ) ) )
   ENDIF

   RETURN

PROCEDURE ZapTable( hTab )

   LOCAL cText := LTrim( Str( LastRec() ) )

   IF Ask( "Remove ALL records of the table " + hTab[ "alias" ] + " for good?;Number of records: " + cText, .T. ) .AND. ;
      Ask( "The data cannot be brought back. Really empty the table?", .T. ) .AND. Exclusive( hTab )
      ZAP
      DbuUndoClear( hTab[ "undo" ] )
      Share( hTab )
   ENDIF

   RETURN

/* Puts the value of an expression into a field of many records. */
PROCEDURE ReplaceValues( hTab )

   LOCAL nField, cExpr, cFor, bExpr, bFor, nCount := 0, nLoss := 0, nRec := RecNo(), aField, lLoss, cFirst := "", aRecords := {}, nDone, hStep

   nField := ChooseField( "Which field to replace", Max( 1, CurrentField( hTab ) ) )
   IF nField == 0
      RETURN
   ENDIF
   aField := dbStruct()[ nField ]
   cExpr := AskExpr( "Replace " + aField[ DBS_NAME ], "New value (an expression, text in quotes)", aField[ DBS_NAME ], "CNDLTM" )
   IF cExpr == NIL .OR. cExpr == ""
      RETURN
   ENDIF
   cFor := AskExpr( "Replace " + aField[ DBS_NAME ], "Condition (empty: all shown records)", "", "L" )
   IF cFor == NIL
      RETURN
   ENDIF
   bExpr := &( "{||" + cExpr + "}" )
   bFor := &( "{||" + iif( cFor == "", ".T.", cFor ) + "}" )

   /* What would happen. */
   dbGoTop()
   DO WHILE ! Eof()
      IF Eval( bFor )
         nCount++
         AAdd( aRecords, RecNo() )
         DbuConvert( Eval( bExpr ), aField, @lLoss )
         IF lLoss .AND. nLoss++ == 0
            cFirst := ";The first such record: " + LTrim( Str( RecNo() ) )
         ENDIF
      ENDIF
      dbSkip()
   ENDDO
   dbGoto( nRec )
   IF nCount == 0
      Message( "No record meets the condition." )
      RETURN
   ENDIF
   IF ! Ask( "Change the field " + aField[ DBS_NAME ] + " in " + LTrim( Str( nCount ) ) + " records?" + ;
      iif( nLoss == 0, "", ";Values that will not fit in the field: " + LTrim( Str( nLoss ) ) + cFirst ) + TooMany( hTab, nCount ), .T. ) .OR. ;
      ! Exclusive( hTab )
      RETURN
   ENDIF
   /* The records found above, one by one: a changed key would move them in
      the order, and the order or a relation may show only some records. */
   hStep := iif( nCount > DbuUndoMax(), NIL, UndoStep( hTab, "replacing " + aField[ DBS_NAME ] + " with " + cExpr ) )
   IF hStep == NIL
      DbuUndoClear( hTab[ "undo" ] )
   ENDIF
   FOR nDone := 1 TO nCount
      dbGoto( aRecords[ nDone ] )
      IF Eval( bFor )
         DbuUndoPut( hStep, nField, DbuConvert( Eval( bExpr ), aField, @lLoss ) )
      ENDIF
      IF nDone % 500 == 0
         Progress( nDone, nCount )
      ENDIF
   NEXT
   DbuUndoKeep( hTab[ "undo" ], hStep )
   dbGoto( nRec )
   Share( hTab )

   RETURN

/* The warning before a change with more values than can be kept. */
FUNCTION TooMany( hTab, nCount )

   RETURN iif( hTab[ "undo" ] != NIL .AND. nCount > DbuUndoMax(), ";So many changes at once cannot be taken back.", "" )

/* Notes the records that a command added behind the record nBefore. */
STATIC PROCEDURE NoteAppended( hTab, nBefore, cText )

   LOCAL hStep := UndoStep( hTab, cText )

   DbuUndoAppended( hStep, nBefore + 1, LastRec() )
   DbuUndoKeep( hTab[ "undo" ], hStep )

   RETURN

/* Count, sum, average, the least and the greatest value of a column. */
PROCEDURE ColumnTotals( hTab )

   LOCAL nField, cFor, bFor, xValue, nCount := 0, nFilled := 0, nSum := 0, xMin, xMax, nRec := RecNo(), aLines, cKind

   nField := ChooseField( "Column totals", Max( 1, CurrentField( hTab ) ), "CNDLT" )
   IF nField == 0
      RETURN
   ENDIF
   cFor := AskExpr( "Totals of " + FieldName( nField ), "Condition (empty: all shown records)", "", "L" )
   IF cFor == NIL
      RETURN
   ENDIF
   bFor := &( "{||" + iif( cFor == "", ".T.", cFor ) + "}" )
   dbGoTop()
   DO WHILE ! Eof()
      IF Eval( bFor )
         nCount++
         xValue := FieldGet( nField )
         cKind := ValType( xValue )
         IF cKind == "N"
            nSum += xValue
         ELSEIF cKind == "L"
            nSum += iif( xValue, 1, 0 )
         ENDIF
         IF cKind == "N" .OR. ( ! cKind == "L" .AND. ! Empty( xValue ) )
            nFilled++
            xMin := iif( xMin == NIL .OR. xValue < xMin, xValue, xMin )
            xMax := iif( xMax == NIL .OR. xValue > xMax, xValue, xMax )
         ENDIF
         IF nCount % 1000 == 0
            Progress( nCount )
         ENDIF
      ENDIF
      dbSkip()
   ENDDO
   dbGoto( nRec )

   aLines := { "Records         " + LTrim( Str( nCount ) ) }
   cKind := FieldType( nField )
   IF cKind == "L"
      AAdd( aLines, "Yes (T)         " + LTrim( Str( nSum ) ) )
      AAdd( aLines, "No (F)          " + LTrim( Str( nCount - nSum ) ) )
   ELSE
      IF ! DbuKind( cKind ) == "N"
         AAdd( aLines, "Filled in       " + LTrim( Str( nFilled ) ) )
      ELSEIF nCount > 0
         AAdd( aLines, "Sum             " + LTrim( Str( nSum ) ) )
         AAdd( aLines, "Average         " + LTrim( Str( Round( nSum / nCount, 4 ) ) ) )
      ENDIF
      IF nFilled > 0
         AAdd( aLines, "Smallest        " + Left( LTrim( DbuText( xMin ) ), 50 ) )
         AAdd( aLines, "Largest         " + Left( LTrim( DbuText( xMax ) ), 50 ) )
      ENDIF
   ENDIF
   ShowText( "Totals of " + FieldName( nField ), aLines )

   RETURN

/* ------------------------------------------------------------------ */
/* Copies                                                              */
/* ------------------------------------------------------------------ */

/* The records shown (filter, order) go to a new table or a text file. */
PROCEDURE CopyRecords( hTab )

   LOCAL nFormat, cFile, cPage, cFor, nRec := RecNo(), cDriver, bFor, cBase := DbuSetExt( hTab[ "file" ], "" )

   nFormat := Choose( "Copy to", { ;
      "DBFCDX table    FPT memos", ;
      "DBFNTX table    DBT memos", ;
      "SDF text        columns of fixed width", ;
      "DELIMITED text  commas and quotes" } )
   IF nFormat == 0 .OR. ;
      ( cFile := AskNewFile( "Copy to a file", cBase + iif( nFormat > 2, ".txt", "_copy.dbf" ), iif( nFormat > 2, ".txt", ".dbf" ) ) ) == NIL .OR. ;
      ( cPage := ChoosePage( "Code page of the copy", hTab[ "page" ] ) ) == NIL .OR. ;
      ( cFor := AskExpr( "Copy", "Condition (empty: all shown records)", "", "L" ) ) == NIL
      RETURN
   ENDIF
   bFor := iif( cFor == "", NIL, &( "{||" + cFor + "}" ) )
   Status( "Copying..." )
   DO CASE
   CASE nFormat == 3
      __dbSDF( .T., cFile, {}, bFor,,,, .F., cPage )
   CASE nFormat == 4
      __dbDelim( .T., cFile,, {}, bFor,,,, .F., cPage )
   OTHERWISE
      cDriver := { "DBFCDX", "DBFNTX" }[ nFormat ]
      __dbCopy( cFile, {}, bFor,,,, .F., cDriver,, cPage )
   ENDCASE
   dbGoto( nRec )
   Message( "Done.;" + Right( cFile, 60 ) )
   IF nFormat < 3 .AND. Ask( "Open the new table?" )
      OpenTable( cFile, cPage )
   ENDIF

   RETURN

PROCEDURE SortTable( hTab )

   LOCAL nField := CurrentField( hTab ), cList, cFile, nRec := RecNo(), aList, cItem, lOk := .F.

   cList := iif( nField > 0, FieldName( nField ), "" )
   DO WHILE ! lOk
      cList := AskText( "Sort by fields", "Field", cList, 200 )
      IF cList == NIL .OR. cList == ""
         RETURN
      ENDIF
      aList := DbuSplit( Upper( StrTran( cList, " " ) ), "," )
      lOk := .T.
      FOR EACH cItem IN aList
         IF FieldPos( DbuSplit( cItem, "/" )[ 1 ] ) == 0
            Message( "Field " + cItem + " is not in the table.;Write for example: CITY, PRICE/D, NAME/C;(/D descending, /C regardless of case)" )
            lOk := .F.
            EXIT
         ENDIF
      NEXT
   ENDDO
   cFile := AskNewFile( "Sorted table", DbuSetExt( hTab[ "file" ], "" ) + "_sorted.dbf", ".dbf" )
   IF cFile == NIL
      RETURN
   ENDIF
   Status( "Sorting..." )
   __dbSort( cFile, aList,,,,, .F., hTab[ "driver" ],, hTab[ "page" ] )
   dbGoto( nRec )
   IF Ask( "Done. Open the new table?" )
      OpenTable( cFile, hTab[ "page" ] )
   ENDIF

   RETURN

PROCEDURE AppendTable( hTab )

   LOCAL cFile := ChooseFile( "Append from a table", { ".dbf" }, DbuPath( hTab[ "file" ] ) ), cPage, nBefore

   IF cFile == NIL
      RETURN
   ENDIF
   IF Lower( cFile ) == Lower( hTab[ "file" ] )
      Message( "A table cannot be appended to itself." )
      RETURN
   ENDIF
   cPage := DbuDetectPage( cFile )
   cPage := iif( cPage == "", DbuGuessPage( cFile ), cPage )
   cPage := ChoosePage( "Code page of the appended table", iif( cPage == "", hTab[ "page" ], cPage ) )
   IF cPage == NIL .OR. ! Exclusive( hTab )
      RETURN
   ENDIF
   nBefore := LastRec()
   Status( "Appending..." )
   TRY
      __dbApp( cFile, {},,,,, .F., DbuDetectDriver( cFile ),, cPage )
   FINALLY
      NoteAppended( hTab, nBefore, "appending records from " + DbuFileName( cFile ) )
      Share( hTab )
   END
   dbGoBottom()
   Message( "Records added: " + LTrim( Str( LastRec() - nBefore ) ) )

   RETURN

/* SDF and DELIMITED files. */
PROCEDURE ImportText( hTab )

   LOCAL nFormat, cFile, cPage, nBefore

   nFormat := Choose( "Text format", { "SDF        columns of fixed width", "DELIMITED  commas and quotes" } )
   IF nFormat == 0 .OR. ;
      ( cFile := ChooseFile( "Import a text", { ".txt", ".sdf", ".dlm", ".csv" }, DbuPath( hTab[ "file" ] ) ) ) == NIL .OR. ;
      ( cPage := ChoosePage( "Code page of the file", hTab[ "page" ] ) ) == NIL .OR. ! Exclusive( hTab )
      RETURN
   ENDIF
   nBefore := LastRec()
   Status( "Importing..." )
   TRY
      IF nFormat == 1
         __dbSDF( .F., cFile, {},,,,, .F., cPage )
      ELSE
         __dbDelim( .F., cFile,, {},,,,, .F., cPage )
      ENDIF
   FINALLY
      NoteAppended( hTab, nBefore, "import from " + DbuFileName( cFile ) )
      Share( hTab )
   END
   dbGoBottom()
   Message( "Records added: " + LTrim( Str( LastRec() - nBefore ) ) )

   RETURN

/* ------------------------------------------------------------------ */
/* CSV                                                                 */
/* ------------------------------------------------------------------ */

PROCEDURE ExportCsv( hTab )

   LOCAL GetList := {}, cFile, cTo, cSep := ";", lBom := .T., lHeader := .T., lComma := .T., lDmy := .F., lDeleted := .F.
   LOCAL nOld := WSelect(), nCount

   IF ( cFile := AskNewFile( "Export to CSV", DbuSetExt( hTab[ "file" ], ".csv" ), ".csv" ) ) == NIL .OR. ;
      ( cTo := ChoosePage( "Code page of the CSV file", "UTF8", .T. ) ) == NIL
      RETURN
   ENDIF
   Window( 9, 60, "Export to CSV", CLR_FORM )
   Status( "Enter next item  space bar toggles  Esc back" )
   @ 1, 2 SAY "Separator (; , | or T = tab)" GET cSep PICTURE "!" VALID cSep $ ";,|T"
   @ 2, 2 GET lHeader CHECKBOX CAPTION "First line with the names of fields" STYLE CHECK_STYLE
   @ 3, 2 GET lComma CHECKBOX CAPTION "Decimal comma" STYLE CHECK_STYLE
   @ 4, 2 GET lDmy CHECKBOX CAPTION "Dates as 22.12.2026 (otherwise 2026-12-22)" STYLE CHECK_STYLE
   @ 5, 2 GET lDeleted CHECKBOX CAPTION "Also records marked as deleted" STYLE CHECK_STYLE
   IF cTo == "UTF8"
      @ 6, 2 GET lBom CHECKBOX CAPTION "UTF-8 mark at the beginning (for Excel)" STYLE CHECK_STYLE
   ENDIF
   ReadForm( GetList )
   WClose()
   WSelect( nOld )
   IF LastKey() == K_ESC
      RETURN
   ENDIF
   nCount := DbuCsvExport( cFile, { "page" => hTab[ "page" ], "topage" => cTo, "bom" => lBom, ;
      "sep" => iif( cSep == "T", Chr( 9 ), cSep ), "header" => lHeader, "comma" => lComma, "dmy" => lDmy, ;
      "deleted" => lDeleted, "progress" => {| n, nAll | Progress( n, nAll ) } } )
   Message( "Records written: " + LTrim( Str( nCount ) ) + ";" + Right( cFile, 60 ) )

   RETURN

/* The file and its format: { file, page, separator, header }, or NIL. */
STATIC FUNCTION AskCsv( cFolder )

   LOCAL cFile, cPage, cSep, lHeader := .T., GetList := {}, nOld := WSelect()

   IF ( cFile := ChooseFile( "CSV file", { ".csv", ".txt", ".tsv" }, cFolder ) ) == NIL .OR. ;
      ( cPage := ChoosePage( "Code page of the CSV file", iif( DbuIsUtf8( cFile ), "UTF8", "CSWIN" ), .T. ) ) == NIL
      RETURN NIL
   ENDIF
   cSep := DbuCsvSep( cFile )
   cSep := iif( cSep == Chr( 9 ), "T", cSep )
   Window( 4, 60, "Import from CSV", CLR_FORM )
   Status( "Enter next item  space bar toggles  Esc back" )
   @ 1, 2 SAY "Separator (; , | or T = tab)" GET cSep PICTURE "!" VALID cSep $ ";,|T"
   @ 2, 2 GET lHeader CHECKBOX CAPTION "The first line has the names of fields" STYLE CHECK_STYLE
   ReadForm( GetList )
   WClose()
   WSelect( nOld )

   RETURN iif( LastKey() == K_ESC, NIL, { cFile, cPage, iif( cSep == "T", Chr( 9 ), cSep ), lHeader } )

PROCEDURE ImportCsv( hTab )

   LOCAL aCsv := AskCsv( DbuPath( hTab[ "file" ] ) )

   IF aCsv != NIL .AND. Exclusive( hTab )
      ReadCsv( hTab, aCsv, NIL )
   ENDIF

   RETURN

/* Appends a CSV file and reports; the table is open exclusively. */
STATIC PROCEDURE ReadCsv( hTab, aCsv, aMap )

   LOCAL hRet, cText, cNames := "", nBefore := LastRec()

   TRY
      hRet := DbuCsvImport( aCsv[ 1 ], { "page" => hTab[ "page" ], "from" => aCsv[ 2 ], "sep" => aCsv[ 3 ], ;
         "header" => aCsv[ 4 ], "map" => aMap, "progress" => {| n | Progress( n ) } } )
   FINALLY
      NoteAppended( hTab, nBefore, "import from " + DbuFileName( aCsv[ 1 ] ) )
      Share( hTab )
   END
   cText := "Records added: " + LTrim( Str( hRet[ "records" ] ) )
   IF ! Empty( hRet[ "unknown" ] )
      AEval( hRet[ "unknown" ], {| c | cNames += iif( cNames == "", "", ", " ) + hb_Translate( c, hTab[ "page" ], DBU_PAGE ) } )
      cText += ";;Columns the table does not have (left out):;" + Left( cNames, 65 )
   ENDIF
   IF hRet[ "loss" ] > 0
      cText += ";;Values that did not fit in the fields: " + LTrim( Str( hRet[ "loss" ] ) ) + ;
         ";The first one is in the record " + LTrim( Str( hRet[ "first" ][ 1 ] ) ) + ", field " + hRet[ "first" ][ 2 ] + "."
   ENDIF
   dbGoTop()
   Message( cText, hRet[ "loss" ] > 0 .OR. ! Empty( hRet[ "unknown" ] ) )

   RETURN

/* A new table with the structure guessed from a CSV file. */
PROCEDURE TableFromCsv()

   LOCAL aCsv := AskCsv( iif( Table() == NIL, "", DbuPath( Table()[ "file" ] ) ) ), aStruct, aMap := {}, n, nAll

   IF aCsv == NIL
      RETURN
   ENDIF
   Status( "Reading the CSV file..." )
   aStruct := DbuCsvStruct( aCsv[ 1 ], aCsv[ 2 ], "CSWIN", aCsv[ 3 ], aCsv[ 4 ] )
   nAll := Len( aStruct )
   FOR n := 1 TO nAll
      AAdd( aStruct[ n ], n )
   NEXT
   aStruct := EditStruct( "Structure by the CSV", aStruct )
   IF aStruct == NIL .OR. ! CreateTable( aStruct, DbuSetExt( aCsv[ 1 ], ".dbf" ) )
      RETURN
   ENDIF
   /* Which field gets each column of the file. */
   FOR n := 1 TO nAll
      AAdd( aMap, AScan( aStruct, {| a | a[ DBS_FROM ] == n } ) )
   NEXT
   IF Exclusive( Table() )
      ReadCsv( Table(), aCsv, aMap )
   ENDIF

   RETURN
