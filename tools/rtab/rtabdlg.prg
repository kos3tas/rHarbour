/*
 * rtabdlg.prg - rTab: the dialogs for the columns, the relations and the
 * view files.
 */

#include "inkey.ch"
#include "dbstruct.ch"
#include "dbu.ch"

STATIC s_cView               // the view file last opened or saved

/* ------------------------------------------------------------------ */
/* A list with keys                                                    */
/* ------------------------------------------------------------------ */

/* Shows a list until one of the keys, Enter or Esc. Returns the key; nItem
   (by reference) is the current item. A double click counts as Enter. */
FUNCTION PickKey( cTitle, aItems, nItem, cHint, aKeys )

   LOCAL nWidth := Len( cTitle ) + 6, nTop := 1, nRow, nKey, nOld := WSelect(), nRows

   AEval( aItems, {| c | nWidth := Max( nWidth, Len( c ) + 2 ) } )
   Window( Max( Len( aItems ), 5 ), Max( nWidth, 50 ), cTitle, CLR_LIST )
   Status( cHint )
   nRows := MaxRow() + 1
   DO WHILE .T.
      nItem := Max( 1, Min( nItem, Len( aItems ) ) )
      nTop := Max( nItem - nRows + 1, Min( nTop, nItem ) )
      DispBegin()
      FOR nRow := 0 TO nRows - 1
         DispOutAt( nRow, 0, PadR( iif( nTop + nRow <= Len( aItems ), " " + aItems[ Min( nTop + nRow, Len( aItems ) ) ], "" ), MaxCol() + 1 ), ;
            iif( nTop + nRow == nItem .AND. Len( aItems ) > 0, "W+/R", "N/W" ) )
      NEXT
      DispEnd()
      nKey := WaitKey()
      DO CASE
      CASE nKey == K_DOWN .OR. nKey == K_MWBACKWARD
         nItem++
      CASE nKey == K_UP .OR. nKey == K_MWFORWARD
         nItem--
      CASE nKey == K_PGDN
         nItem += nRows - 1
      CASE nKey == K_PGUP
         nItem -= nRows - 1
      CASE nKey == K_HOME .OR. nKey == K_CTRL_PGUP
         nItem := 1
      CASE nKey == K_END .OR. nKey == K_CTRL_PGDN
         nItem := Len( aItems )
      CASE nKey == K_LBUTTONDOWN .OR. nKey == K_LDBLCLK
         IF MRow() >= 0 .AND. MRow() < nRows .AND. MCol() >= 0 .AND. MCol() <= MaxCol() .AND. nTop + MRow() <= Len( aItems )
            nItem := nTop + MRow()
            IF nKey == K_LDBLCLK
               nKey := K_ENTER
               EXIT
            ENDIF
         ENDIF
      CASE nKey == K_ENTER .OR. nKey == K_ESC .OR. AScan( aKeys, nKey ) > 0
         EXIT
      ENDCASE
   ENDDO
   WClose()
   WSelect( nOld )

   RETURN nKey

/* ------------------------------------------------------------------ */
/* Columns                                                             */
/* ------------------------------------------------------------------ */

PROCEDURE EditColumns( hTab )

   LOCAL aCols := iif( hTab[ "columns" ] == NIL, AllFields(), AClone( hTab[ "columns" ] ) ), nItem, nKey, aItems, hCol, hSwap
   LOCAL cBefore := hb_jsonEncode( aCols )

   nItem := Max( 1, Min( hTab[ "col" ] - 1, Len( aCols ) ) )
   DO WHILE .T.
      aItems := {}
      FOR EACH hCol IN aCols
         AAdd( aItems, PadR( iif( hCol[ "head" ] == "", hCol[ "expr" ], hCol[ "head" ] ), 20 ) + " " + ;
            PadR( iif( hCol[ "width" ] == 0, "", LTrim( Str( hCol[ "width" ] ) ) ), 4 ) + ;
            iif( FieldPos( hCol[ "expr" ] ) > 0, "", "= " ) + Left( hCol[ "expr" ], 36 ) )
      NEXT
      nKey := PickKey( "Columns of the table " + hTab[ "alias" ], aItems, @nItem, ;
         "Ins adds  Del removes  + - move  Enter edits  F3 all fields  F2 saves", ;
         { K_INS, K_DEL, Asc( "+" ), Asc( "-" ), K_F2, K_F3 } )
      DO CASE
      CASE nKey == K_ESC
         IF hb_jsonEncode( aCols ) == cBefore .OR. Ask( "Discard the changes of the columns?" )
            RETURN
         ENDIF
      CASE nKey == K_F2
         EXIT
      CASE nKey == K_F3
         aCols := AllFields()
      CASE nKey == K_INS
         IF ( hCol := NewColumn( hTab ) ) != NIL
            nItem := iif( Len( aCols ) == 0, 1, nItem + 1 )
            hb_AIns( aCols, nItem, hCol, .T. )
         ENDIF
      CASE Len( aCols ) == 0
         LOOP
      CASE nKey == K_ENTER
         IF ( hCol := AskColumn( "Column", aCols[ nItem ] ) ) != NIL
            aCols[ nItem ] := hCol
         ENDIF
      CASE nKey == K_DEL
         hb_ADel( aCols, nItem, .T. )
      CASE nKey == Asc( "+" ) .AND. nItem < Len( aCols )
         hSwap := aCols[ nItem ]
         aCols[ nItem ] := aCols[ nItem + 1 ]
         aCols[ ++nItem ] := hSwap
      CASE nKey == Asc( "-" ) .AND. nItem > 1
         hSwap := aCols[ nItem ]
         aCols[ nItem ] := aCols[ nItem - 1 ]
         aCols[ --nItem ] := hSwap
      ENDCASE
   ENDDO
   /* All fields as they are: a changed structure shows by itself. */
   hTab[ "columns" ] := iif( Len( aCols ) == 0 .OR. hb_jsonEncode( aCols ) == hb_jsonEncode( AllFields() ), NIL, aCols )
   hTab[ "brw" ] := NIL
   hTab[ "col" ] := Min( hTab[ "col" ], Max( 2, Len( aCols ) + 1 ) )

   RETURN

STATIC FUNCTION AllFields()

   LOCAL aCols := {}, n

   FOR n := 1 TO FCount()
      AAdd( aCols, { "expr" => FieldName( n ), "head" => "", "width" => 0 } )
   NEXT

   RETURN aCols

/* A column to add: a field of any open table, or an expression. */
STATIC FUNCTION NewColumn( hTab )

   LOCAL aItems := {}, aTabs := {}, hOther, nItem, nField, cAlias

   FOR EACH hOther IN Tables()
      IF hOther[ "alias" ] == hTab[ "alias" ]
         hb_AIns( aItems, 1, "Fields of this table", .T. )
         hb_AIns( aTabs, 1, hOther[ "alias" ], .T. )
      ELSE
         AAdd( aItems, "Fields of the table " + hOther[ "alias" ] )
         AAdd( aTabs, hOther[ "alias" ] )
      ENDIF
   NEXT
   AAdd( aItems, "Expression" )
   nItem := iif( Len( aItems ) == 1, 1, Choose( "Add a column", aItems ) )
   IF nItem == 0
      RETURN NIL
   ELSEIF nItem == Len( aItems )
      RETURN AskColumn( "New column", { "expr" => "", "head" => "", "width" => 0 } )
   ENDIF
   cAlias := aTabs[ nItem ]
   nField := ( cAlias )->( ChooseField( aItems[ nItem ] ) )
   IF nField == 0
      RETURN NIL
   ENDIF

   RETURN { "expr" => iif( nItem == 1, "", cAlias + "->" ) + ( cAlias )->( FieldName( nField ) ), "head" => "", "width" => 0 }

STATIC FUNCTION AskColumn( cTitle, hCol )

   LOCAL GetList, cExpr := PadR( hCol[ "expr" ], 250 ), cHead := PadR( hCol[ "head" ], 30 ), nWidth := hCol[ "width" ]
   LOCAL nOld := WSelect(), hNew

   Window( 6, 70, cTitle, CLR_FORM )
   DO WHILE .T.
      GetList := {}
      Status( "Enter next item  F2 inserts a field  Esc back" )
      @ 1, 2 SAY "Expression" GET cExpr PICTURE "@S54"
      @ 2, 2 SAY "Heading   " GET cHead PICTURE "@S30"
      @ 3, 2 SAY "Width     " GET nWidth PICTURE "999"
      @ 5, 2 SAY "An empty heading is the expression, width 0 is set by itself." COLOR "N/BG"
      ReadForm( GetList )
      IF LastKey() == K_ESC
         EXIT
      ENDIF
      IF Empty( cExpr )
         Message( "Fill in the expression." )
      ELSEIF Compile( RTrim( cExpr ), "CNDLTM" ) != NIL
         hNew := { "expr" => AllTrim( cExpr ), "head" => AllTrim( cHead ), "width" => Min( nWidth, 200 ) }
         /* A field is kept as its name alone. */
         IF FieldPos( hNew[ "expr" ] ) > 0
            hNew[ "expr" ] := FieldName( FieldPos( hNew[ "expr" ] ) )
         ENDIF
         EXIT
      ENDIF
   ENDDO
   WClose()
   WSelect( nOld )

   RETURN hNew

/* ------------------------------------------------------------------ */
/* Relations                                                           */
/* ------------------------------------------------------------------ */

PROCEDURE EditRelations( hTab )

   LOCAL nItem := 1, nKey, aItems, hRel, aRels := hTab[ "relations" ]

   IF Len( Tables() ) < 2
      Message( "A relation connects two open tables.;Open the second one in the menu File." )
      RETURN
   ENDIF
   IF Empty( aRels )
      NewRelation( hTab )
      IF Empty( aRels )
         RETURN
      ENDIF
   ENDIF
   DO WHILE .T.
      aItems := {}
      FOR EACH hRel IN aRels
         AAdd( aItems, "into " + PadR( hRel[ "into" ], 11 ) + PadR( Left( hRel[ "expr" ], 30 ), 31 ) + ;
            PadR( iif( hRel[ "order" ] == "", "record number", "index " + hRel[ "order" ] ), 17 ) + ;
            iif( hRel[ "only" ], "matching only", "all" ) )
      NEXT
      nKey := PickKey( "Relations from the table " + hTab[ "alias" ], aItems, @nItem, ;
         "Ins adds a relation  Del cancels it  space bar: matching only / all  Esc back", { K_INS, K_DEL, K_SPACE } )
      DO CASE
      CASE nKey == K_ESC .OR. nKey == K_ENTER
         EXIT
      CASE nKey == K_INS
         NewRelation( hTab )
         nItem := Len( aRels )
      CASE Len( aRels ) == 0
         LOOP
      CASE nKey == K_DEL
         hb_ADel( aRels, nItem, .T. )
         ConnectTables()
      CASE nKey == K_SPACE
         IF aRels[ nItem ][ "order" ] == ""
            Message( "Records can be limited only with a relation by an index." )
         ELSE
            aRels[ nItem ][ "only" ] := ! aRels[ nItem ][ "only" ]
            ConnectTables()
         ENDIF
      ENDCASE
   ENDDO

   RETURN

STATIC PROCEDURE NewRelation( hTab )

   LOCAL aItems := {}, aInto := {}, hInto, nItem, hRel, aIndex, cField, cExpr, cFault

   FOR EACH hInto IN Tables()
      /* Not into itself or back to a table that leads here. */
      IF ! DbuLeadsTo( Tables(), hInto[ "alias" ], hTab[ "alias" ] ) .AND. ;
         AScan( hTab[ "relations" ], {| h | h[ "into" ] == hInto[ "alias" ] } ) == 0
         AAdd( aInto, hInto )
         AAdd( aItems, PadR( hInto[ "alias" ], 12 ) + Right( hInto[ "file" ], 50 ) )
      ENDIF
   NEXT
   IF Len( aInto ) == 0
      Message( "No other open table can be connected from here." )
      RETURN
   ENDIF
   nItem := Choose( "Connect " + hTab[ "alias" ] + " with the table", aItems )
   IF nItem == 0
      RETURN
   ENDIF
   hInto := aInto[ nItem ]
   hRel := { "into" => hInto[ "alias" ], "expr" => "", "order" => "", "only" => .F. }

   aItems := {}
   FOR EACH aIndex IN ( hInto[ "alias" ] )->( DbuIndexes() )
      AAdd( aItems, PadR( aIndex[ IX_TAG ], 11 ) + aIndex[ IX_KEY ] )
   NEXT
   AAdd( aItems, "(record number)" )
   nItem := Choose( "By what to search in " + hInto[ "alias" ], aItems, Max( 1, ( hInto[ "alias" ] )->( OrdNumber() ) ), ;
      iif( Len( aItems ) == 1, "The table has no index. Create one in the menu Indexes, New index.", NIL ) )
   IF nItem == 0
      RETURN
   ENDIF
   IF nItem < Len( aItems )
      hRel[ "order" ] := ( hInto[ "alias" ] )->( OrdName( nItem ) )
      /* A field of the same name is the likely value. */
      cField := AllTrim( ( hInto[ "alias" ] )->( OrdKey( nItem ) ) )
      cExpr := StrTran( Upper( cField ), " " )
      IF Left( cExpr, 6 ) == "UPPER("
         cExpr := SubStr( cExpr, 7, Len( cExpr ) - 7 )
      ENDIF
      hRel[ "expr" ] := iif( FieldPos( cExpr ) > 0, cField, "" )
   ENDIF
   DO WHILE .T.
      cExpr := AskExpr( "Relation from " + hTab[ "alias" ] + " to " + hInto[ "alias" ], ;
         "Value in " + hTab[ "alias" ] + " that is looked up" + iif( cField == NIL, " as a record number", " by the key " + Left( cField, 25 ) ), ;
         hRel[ "expr" ], "CNDLT" )
      IF cExpr == NIL .OR. cExpr == ""
         RETURN
      ENDIF
      hRel[ "expr" ] := cExpr
      cFault := DbuRelationFault( hRel )
      IF cFault == ""
         EXIT
      ENDIF
      Message( iif( cFault == "type", "The expression has another type than the key that is searched.", "The expression cannot be evaluated." ), .T. )
   ENDDO
   IF ! hRel[ "order" ] == ""
      hRel[ "only" ] := Ask( "Show in " + hInto[ "alias" ] + " only the records that belong;to the current record in " + hTab[ "alias" ] + "?" )
   ENDIF
   AAdd( hTab[ "relations" ], hRel )
   hInto[ "show" ] := .T.
   ConnectTables()

   RETURN

/* ------------------------------------------------------------------ */
/* View files                                                          */
/* ------------------------------------------------------------------ */

PROCEDURE SaveView( hTab )

   LOCAL cFile := AskNewFile( "Save a view", ;
      iif( s_cView == NIL, DbuSetExt( hTab[ "file" ], ".rtv" ), s_cView ), ".rtv" )

   IF cFile != NIL
      IF ! hb_MemoWrit( cFile, RtViewText( Tables(), ScreenState(), cFile ) )
         DbuRaise( "Cannot write " + cFile, cFile, FError() )
      ENDIF
      s_cView := DbuFullPath( cFile )
      Message( "The view is saved.;" + Right( cFile, 60 ) )
   ENDIF

   RETURN

/* Opens a view instead of the open tables. */
PROCEDURE LoadView( cFile )

   LOCAL hView, hOne, hTab, cText := "", oError, n, hRel

   IF ! File( cFile )
      DbuRaise( "Cannot open " + cFile, cFile, 2 )
   ENDIF
   hView := RtViewParse( hb_MemoRead( cFile ), cFile )
   IF hView == NIL
      Message( "The file is not a view of rTab.;" + Right( cFile, 60 ), .T. )
      RETURN
   ENDIF
   IF Len( Tables() ) > 0 .AND. ! Ask( "The view replaces the open tables. Continue?" )
      RETURN
   ENDIF
   DO WHILE Len( Tables() ) > 0
      TableNumber( Len( Tables() ) )
      CloseArea( Table() )
      ASize( Tables(), Len( Tables() ) - 1 )
   ENDDO
   TableNumber( 0 )
   s_cView := DbuFullPath( cFile )
   Set( _SET_DELETED, hView[ "deleted" ] )

   /* First the tables, then what may need other tables. */
   FOR EACH hOne IN hView[ "tables" ]
      TRY
         n := Len( Tables() )
         OpenTable( hOne[ "file" ], iif( hOne[ "page" ] == "", NIL, hOne[ "page" ] ), ;
            iif( hOne[ "alias" ] == "" .OR. Select( hOne[ "alias" ] ) > 0, NIL, hOne[ "alias" ] ), hOne[ "driver" ], hOne[ "indexes" ] )
         hOne[ "tab" ] := iif( Len( Tables() ) > n, Table(), NIL )
      CATCH oError
         hOne[ "tab" ] := NIL
         LogError( ErrorText( oError ), DbuErrorLines( oError, "Opening the view " + cFile, {} ) )
         cText += ";;" + ErrorText( oError )
      END
   NEXT
   FOR EACH hOne IN hView[ "tables" ]
      IF ( hTab := hOne[ "tab" ] ) != NIL
         hTab[ "show" ] := hOne[ "show" ]
         hTab[ "col" ] := Max( 1, Int( hOne[ "column" ] ) )
         hTab[ "columns" ] := hOne[ "columns" ]
         dbSelectArea( hTab[ "alias" ] )
         IF ! hOne[ "order" ] == "" .AND. OrdNumber( hOne[ "order" ] ) > 0
            OrdSetFocus( hOne[ "order" ] )
            hTab[ "order" ] := hOne[ "order" ]
         ENDIF
         IF ! hOne[ "filter" ] == ""
            TRY
               SetTableFilter( hTab, hOne[ "filter" ] )
            CATCH oError
               dbClearFilter()
               hTab[ "filter" ] := ""
               LogError( ErrorText( oError ), DbuErrorLines( oError, "Filter from the view: " + hOne[ "filter" ], {} ) )
               cText += ";;The filter of the table " + hTab[ "alias" ] + ":;" + ErrorText( oError )
            END
         ENDIF
         FOR EACH hRel IN hOne[ "relations" ]
            IF TableByAlias( hRel[ "into" ] ) != NIL .AND. ! DbuLeadsTo( Tables(), hRel[ "into" ], hTab[ "alias" ] )
               AAdd( hTab[ "relations" ], hRel )
            ENDIF
         NEXT
      ENDIF
   NEXT
   ConnectTables()
   /* The records last: a related table follows the main one. */
   FOR EACH hOne IN hView[ "tables" ]
      IF ( hTab := hOne[ "tab" ] ) != NIL .AND. hOne[ "record" ] >= 1 .AND. hOne[ "record" ] <= ( hTab[ "alias" ] )->( LastRec() )
         ( hTab[ "alias" ] )->( dbGoto( hOne[ "record" ] ) )
      ENDIF
   NEXT
   IF Len( Tables() ) > 0
      n := Max( 1, Min( Int( hView[ "current" ] ), Len( hView[ "tables" ] ) ) )
      hTab := hView[ "tables" ][ n ][ "tab" ]
      TableNumber( iif( hTab == NIL, 1, Max( 1, AScan( Tables(), {| h | h[ "alias" ] == hTab[ "alias" ] } ) ) ) )
   ENDIF
   ScreenState( hView )
   IF ! cText == ""
      Message( "Something of the view cannot be opened (see Help, Error log):" + cText, .T. )
   ENDIF

   RETURN
