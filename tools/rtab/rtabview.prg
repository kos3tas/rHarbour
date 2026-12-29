/*
 * rtabview.prg - rTab: the layout of the tables on the screen and the view
 * files, without a screen (tested by tests/golden/rtab_view.prg).
 *
 * A view file (.rtv) is JSON in UTF-8: the open tables with their orders,
 * filters, columns and relations, and the layout. Files in the folder of
 * the view and below it are written relative to it, so the folder can move.
 */

/* ------------------------------------------------------------------ */
/* Layout                                                              */
/* ------------------------------------------------------------------ */

/* The least useful size of a table on the screen: its name, the heading
   with a line and two records. */
#define MIN_ROWS     5
#define MIN_COLS    30

/* Divides a part of the screen among nCount tables: an array of { top,
   left, bottom, right }, shorter than nCount when they do not fit. cMode:
   "rows" one under another, "cols" side by side, "auto". Tables side by
   side have one column between them for a line. */
FUNCTION RtLayout( nCount, cMode, nTop, nLeft, nBottom, nRight )

   LOCAL nRows := nBottom - nTop + 1, nCols := nRight - nLeft + 1, nMaxRows, nMaxCols, nGridRows, nGridCols
   LOCAL aPanes := {}, nRow, nCol, nInRow, aRow

   nMaxRows := Max( 1, Int( nRows / MIN_ROWS ) )
   nMaxCols := Max( 1, Int( ( nCols + 1 ) / ( MIN_COLS + 1 ) ) )
   DO CASE
   CASE cMode == "rows"
      nCount := Min( nCount, nMaxRows )
      nGridCols := 1
   CASE cMode == "cols"
      nCount := Min( nCount, nMaxCols )
      nGridCols := Max( 1, nCount )
   OTHERWISE
      nCount := Min( nCount, nMaxRows * nMaxCols )
      /* A table needs the width, so columns come only when the rows would
         be few. */
      nGridCols := 1
      DO WHILE nGridCols < nMaxCols .AND. ( Ceil( nCount, nGridCols ) > nMaxRows .OR. Int( nRows / Ceil( nCount, nGridCols ) ) < MIN_ROWS + 2 )
         nGridCols++
      ENDDO
   ENDCASE
   IF nCount < 1
      RETURN aPanes
   ENDIF
   nGridRows := Ceil( nCount, nGridCols )
   FOR nRow := 1 TO nGridRows
      aRow := Portion( nRows, nGridRows, nRow, 0 )
      /* The last line may have fewer tables, they are wider. */
      nInRow := iif( nRow < nGridRows, nGridCols, nCount - ( nGridRows - 1 ) * nGridCols )
      FOR nCol := 1 TO nInRow
         AAdd( aPanes, { nTop + aRow[ 1 ], nLeft + Portion( nCols, nInRow, nCol, 1 )[ 1 ], ;
            nTop + aRow[ 2 ], nLeft + Portion( nCols, nInRow, nCol, 1 )[ 2 ] } )
      NEXT
   NEXT

   RETURN aPanes

STATIC FUNCTION Ceil( nValue, nBy )

   RETURN Int( ( nValue + nBy - 1 ) / nBy )

/* The part number nPart of nParts of a length: { first, last } from 0;
   nGap places between the parts are left out. */
STATIC FUNCTION Portion( nLength, nParts, nPart, nGap )

   LOCAL nFree := nLength - nGap * ( nParts - 1 ), nBase := Int( nFree / nParts ), nMore := nFree % nParts, nFirst

   nFirst := ( nPart - 1 ) * ( nBase + nGap ) + Min( nPart - 1, nMore )

   RETURN { Int( nFirst ), Int( nFirst + nBase + iif( nPart <= nMore, 1, 0 ) - 1 ) }

/* ------------------------------------------------------------------ */
/* View files                                                          */
/* ------------------------------------------------------------------ */

#define VIEW_VERSION  1

/* The text of a view file. hState: "layout", "zoom", "current" (the number
   of the current table), "deleted" (.T. hides the deleted records). */
FUNCTION RtViewText( aTables, hState, cFile )

   LOCAL cFolder := DbuPath( DbuFullPath( cFile ) ), aList := {}, hTab, aIndexes, hView, hOne

   FOR EACH hTab IN aTables
      aIndexes := {}
      AEval( hTab[ "indexes" ], {| c | AAdd( aIndexes, Relative( c, cFolder ) ) } )
      hOne := Ordered()
      hOne[ "file" ] := Relative( hTab[ "file" ], cFolder )
      hOne[ "alias" ] := hTab[ "alias" ]
      hOne[ "driver" ] := hTab[ "driver" ]
      hOne[ "page" ] := hTab[ "page" ]
      hOne[ "indexes" ] := aIndexes
      hOne[ "order" ] := hTab[ "order" ]
      hOne[ "filter" ] := hTab[ "filter" ]
      hOne[ "show" ] := hTab[ "show" ]
      hOne[ "column" ] := hTab[ "col" ]
      hOne[ "record" ] := ( hTab[ "alias" ] )->( RecNo() )
      hOne[ "columns" ] := hTab[ "columns" ]
      hOne[ "relations" ] := hTab[ "relations" ]
      AAdd( aList, hOne )
   NEXT
   hView := Ordered()
   hView[ "rtab" ] := VIEW_VERSION
   hView[ "layout" ] := hState[ "layout" ]
   hView[ "zoom" ] := hState[ "zoom" ]
   hView[ "deleted" ] := hState[ "deleted" ]
   hView[ "current" ] := hState[ "current" ]
   hView[ "tables" ] := aList

   RETURN hb_jsonEncode( hView, 2, "UTF8" )

/* A hash that keeps the order of its keys. */
STATIC FUNCTION Ordered()

   LOCAL h := { => }

   hb_HKeepOrder( h, .T. )

   RETURN h

STATIC FUNCTION Relative( cFile, cFolder )

   LOCAL cFull := DbuFullPath( cFile )

   RETURN iif( Lower( Left( cFull, Len( cFolder ) ) ) == Lower( cFolder ), SubStr( cFull, Len( cFolder ) + 1 ), cFull )

/* Reads the text of a view file. Returns a hash with the same keys, with
   whole file names, every value of the right type; NIL when the text is
   not a view. */
FUNCTION RtViewParse( cText, cFile )

   LOCAL xView := hb_jsonDecode( cText,, "UTF8" ), cFolder := DbuPath( DbuFullPath( cFile ) ), hView, xTab, hTab, xItem, aIndexes

   IF ! hb_isHash( xView ) .OR. Part( xView, "rtab", 0 ) < 1 .OR. Part( xView, "rtab", 0 ) > VIEW_VERSION
      RETURN NIL
   ENDIF
   hView := { "layout" => Part( xView, "layout", "auto" ), "zoom" => Part( xView, "zoom", .F. ), ;
      "deleted" => Part( xView, "deleted", .F. ), "current" => Part( xView, "current", 1 ), "tables" => {} }
   IF ! ( hView[ "layout" ] == "rows" .OR. hView[ "layout" ] == "cols" )
      hView[ "layout" ] := "auto"
   ENDIF
   FOR EACH xTab IN Part( xView, "tables", {} )
      IF ! hb_isHash( xTab ) .OR. Part( xTab, "file", "" ) == ""
         LOOP
      ENDIF
      aIndexes := {}
      FOR EACH xItem IN Part( xTab, "indexes", {} )
         IF hb_isString( xItem )
            AAdd( aIndexes, Absolute( xItem, cFolder ) )
         ENDIF
      NEXT
      hTab := { "file" => Absolute( Part( xTab, "file", "" ), cFolder ), "alias" => CleanAlias( Part( xTab, "alias", "" ) ), ;
         "driver" => Upper( Part( xTab, "driver", "" ) ), "page" => Part( xTab, "page", "" ), "indexes" => aIndexes, ;
         "order" => Part( xTab, "order", "" ), "filter" => Part( xTab, "filter", "" ), "show" => Part( xTab, "show", .T. ), ;
         "column" => Part( xTab, "column", 2 ), "record" => Part( xTab, "record", 1 ), "columns" => {}, "relations" => {} }
      IF ! ( hTab[ "driver" ] == "DBFNTX" .OR. hTab[ "driver" ] == "DBFCDX" )
         hTab[ "driver" ] := DbuDetectDriver( hTab[ "file" ] )
      ENDIF
      FOR EACH xItem IN Part( xTab, "columns", {} )
         IF hb_isHash( xItem ) .AND. ! Part( xItem, "expr", "" ) == ""
            AAdd( hTab[ "columns" ], { "expr" => Part( xItem, "expr", "" ), "head" => Part( xItem, "head", "" ), ;
               "width" => Max( 0, Min( 200, Int( Part( xItem, "width", 0 ) ) ) ) } )
         ENDIF
      NEXT
      IF Empty( hTab[ "columns" ] )
         hTab[ "columns" ] := NIL
      ENDIF
      FOR EACH xItem IN Part( xTab, "relations", {} )
         IF hb_isHash( xItem ) .AND. ! Part( xItem, "into", "" ) == "" .AND. ! Part( xItem, "expr", "" ) == ""
            AAdd( hTab[ "relations" ], { "into" => CleanAlias( Part( xItem, "into", "" ) ), "expr" => Part( xItem, "expr", "" ), ;
               "order" => Part( xItem, "order", "" ), ;
               "only" => Part( xItem, "only", .F. ) .AND. ! Part( xItem, "order", "" ) == "" } )
         ENDIF
      NEXT
      AAdd( hView[ "tables" ], hTab )
   NEXT

   RETURN hView

/* The value of a key when it has the type of the default one. */
STATIC FUNCTION Part( hFrom, cKey, xDefault )

   LOCAL xValue := hb_HGetDef( hFrom, cKey, xDefault )

   RETURN iif( ValType( xValue ) == ValType( xDefault ), xValue, xDefault )

STATIC FUNCTION CleanAlias( cAlias )

   LOCAL n

   cAlias := Upper( cAlias )
   FOR n := 1 TO Len( cAlias )
      IF ! SubStr( cAlias, n, 1 ) $ "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789_"
         RETURN ""
      ENDIF
   NEXT

   RETURN cAlias

STATIC FUNCTION Absolute( cFile, cFolder )

   cFile := StrTran( cFile, "\", "/" )

   RETURN iif( Left( cFile, 1 ) == "/" .OR. SubStr( cFile, 2, 1 ) == ":", cFile, cFolder + cFile )
