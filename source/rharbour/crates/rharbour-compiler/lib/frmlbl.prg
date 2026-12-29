/*
 * REPORT FORM and LABEL FORM of Clipper 5: the report (.frm) and label
 * (.lbl) files of RL.EXE and dBASE III. The file layouts and the output
 * follow Clipper (`frmrun.prg`, `lblrun.prg`) and xHarbour
 * (`rtl/treport.prg`, `rtl/tlabel.prg`); the code is rHarbour's own.
 */

#include "common.ch"
#include "set.ch"
#include "fileio.ch"
#include "error.ch"

/* National messages */
#define MSG_PAGENO        3
#define MSG_SUBTOTAL      4
#define MSG_SUBSUBTOTAL   5
#define MSG_TOTAL         6
#define MSG_SAMPLES       2
#define MSG_YN            12

/* The report */
#define R_HEADER          1    // lines of the report header
#define R_WIDTH           2    // page width
#define R_LMARGIN         3
#define R_RMARGIN         4
#define R_LINES           5    // lines per page
#define R_SPACING         6    // 1 or 2
#define R_BEJECT          7    // eject before the report
#define R_AEJECT          8    // eject after it
#define R_PLAIN           9
#define R_SUMMARY         10
#define R_COLUMNS         11
#define R_GROUPS          12
#define R_HEADING         13   // the HEADING of the command
/* State of a run */
#define R_PAGE            14
#define R_LEFT            15   // lines left on the page
#define R_FIRST           16   // before the first record
#define R_FEEDS           17   // form feeds (to the printer)
#define R_AVAIL           18   // lines of a page below the header
#define R_TOTALS          19   // { grand totals, group totals, subgroup totals }
#define R_GROUPVAL        20   // the group values of the last record
#define R_SIZE            20

/* A column */
#define C_EXP             1
#define C_TEXT            2
#define C_TYPE            3
#define C_HEADER          4    // array of heading lines
#define C_WIDTH           5
#define C_DECIMALS        6
#define C_TOTAL           7
#define C_PICT            8
#define C_SIZE            8

/* A group */
#define G_EXP             1
#define G_TEXT            2
#define G_TYPE            3
#define G_HEADER          4
#define G_AEJECT          5
#define G_SIZE            5

/* The .frm file: 1990 bytes, the number 2 at the start and the end */
#define FRM_SIZE          1990
#define FRM_LENGTHS       5      // 55 lengths of expressions
#define FRM_OFFSETS       115    // 55 offsets in the expression area
#define FRM_EXPR          225    // 1440 bytes of expressions
#define FRM_FIELDS        1665   // 25 blocks of 12 bytes, the first unused
#define FRM_PARAMS        1965   // 24 bytes of parameters

/* The label */
#define L_REMARK          1
#define L_HEIGHT          2
#define L_WIDTH           3
#define L_LMARGIN         4
#define L_LINES           5    // lines between labels
#define L_SPACES          6    // spaces between labels
#define L_ACROSS          7
#define L_FIELDS          8    // { bExp, cText, lCompress } or NIL per line
#define L_SIZE            8

/* The .lbl file: 1034 bytes, the lines from byte 74, 60 bytes each */
#define LBL_SIZE          1034
#define LBL_LINES_AT      74

/* Opens a form file: as named, else in SET DEFAULT and SET PATH. Error
   EG_OPEN of the FRMLBL subsystem when it is not found. */
STATIC FUNCTION ReadForm( cFile, nSize, lPath )

   LOCAL nHandle, cBuffer, nRead, oError, aDirs, cDir

   nHandle := FOpen( cFile )
   IF nHandle == F_ERROR .AND. Empty( hb_FNameDir( cFile ) )
      aDirs := { Set( _SET_DEFAULT ) }
      IF lPath
         AEval( hb_ATokens( StrTran( Set( _SET_PATH ), ",", ";" ), ";" ), ;
            {| c | iif( Empty( c ), NIL, AAdd( aDirs, AllTrim( c ) ) ) } )
      ENDIF
      FOR EACH cDir IN aDirs
         IF ! Empty( cDir )
            nHandle := FOpen( hb_FNameMerge( cDir, cFile ) )
            IF nHandle != F_ERROR
               EXIT
            ENDIF
         ENDIF
      NEXT
   ENDIF
   IF nHandle == F_ERROR
      oError := ErrorNew()
      oError:severity := ES_ERROR
      oError:genCode := EG_OPEN
      oError:subSystem := "FRMLBL"
      oError:osCode := FError()
      oError:filename := cFile
      Eval( ErrorBlock(), oError )
      RETURN NIL
   ENDIF
   cBuffer := Space( nSize )
   nRead := FRead( nHandle, @cBuffer, nSize )
   FClose( nHandle )

   RETURN iif( nRead > 0, Left( cBuffer, nRead ), NIL )

STATIC FUNCTION FormName( cName, cExt )

   IF cName == NIL
      Eval( ErrorBlock(), FormError() )
      RETURN NIL
   ENDIF
   cName := RTrim( cName )
   IF Set( _SET_DEFEXTENSIONS ) .AND. Empty( hb_FNameExt( cName ) )
      cName += cExt
   ENDIF

   RETURN cName

STATIC FUNCTION FormError()

   LOCAL oError := ErrorNew()

   oError:severity := ES_ERROR
   oError:genCode := EG_ARG
   oError:subSystem := "FRMLBL"

   RETURN oError

STATIC FUNCTION FormWord( cBuffer, nAt )
   RETURN Bin2W( SubStr( cBuffer, nAt, 2 ) )

STATIC FUNCTION IsYes( cChar )
   RETURN cChar $ "YyTt" .AND. ! Empty( cChar )

/* A delimited list as an array; a delimiter at the end adds "". */
STATIC FUNCTION Split( cList, cDelim )

   LOCAL aList := {}, nAt, lLast := .F.

   DO WHILE Len( cList ) > 0
      nAt := At( cDelim, cList )
      IF nAt == 0
         AAdd( aList, cList )
         lLast := .F.
         EXIT
      ENDIF
      AAdd( aList, Left( cList, nAt - 1 ) )
      lLast := .T.
      cList := SubStr( cList, nAt + 1 )
   ENDDO
   IF lLast
      AAdd( aList, "" )
   ENDIF

   RETURN aList

/* The first nCount items of a ";" list, "" for the missing ones. */
STATIC FUNCTION HeaderItems( cText, nCount )

   LOCAL aItems := {}, nAt, n

   FOR n := 1 TO nCount
      cText := Left( cText, 254 )
      nAt := At( ";", cText )
      IF nAt > 0
         AAdd( aItems, Left( cText, nAt - 1 ) )
         cText := SubStr( cText, nAt + 1 )
      ELSE
         AAdd( aItems, cText )
         cText := ""
      ENDIF
   NEXT

   RETURN aItems

/* MemoLine() and MLCount() as the report uses them: tabs of 4. */
STATIC FUNCTION LineCount( cText, nWidth )
   RETURN MLCount( Trim( cText ), nWidth, Min( 4, nWidth - 1 ), .T. )

STATIC FUNCTION TextLine( cText, nWidth, nLine )
   RETURN MemoLine( cText, nWidth, nLine, Min( 4, nWidth - 1 ), .T. )

/* A group value as text, to compare and show. */
STATIC FUNCTION GroupText( xValue, cType )

   SWITCH Upper( cType )
   CASE "D"
      RETURN DToC( xValue )
   CASE "L"
      RETURN iif( xValue, "T", "F" )
   CASE "N"
      RETURN Str( xValue )
   CASE "C"
      RETURN xValue
   ENDSWITCH

   RETURN NationMsg( 13 )

/* The expression number nIndex of the .frm file; "" for none (65535). */
STATIC FUNCTION FormExpr( cFile, nIndex )

   LOCAL nAt, nOffset, nLength, cText

   IF nIndex == 65535
      RETURN ""
   ENDIF
   nAt := nIndex * 2 + 1
   nOffset := FormWord( cFile, FRM_OFFSETS - 1 + nAt )
   nLength := FormWord( cFile, FRM_LENGTHS - 1 + nAt )
   cText := SubStr( cFile, FRM_EXPR + nOffset, nLength - 1 )
   IF Left( cText, 1 ) == Chr( 0 )
      RETURN ""
   ENDIF

   RETURN cText

STATIC FUNCTION LoadReport( cName )

   LOCAL cFile, cParams, aRep := Array( R_SIZE ), aHeader, nLast, cExpr
   LOCAL aGroup, nOption, nCol, nAt, aCol

   aRep[ R_HEADER ] := {}
   aRep[ R_WIDTH ] := 80
   aRep[ R_LMARGIN ] := 8
   aRep[ R_RMARGIN ] := 0
   aRep[ R_LINES ] := 58
   aRep[ R_SPACING ] := 1
   aRep[ R_BEJECT ] := .T.
   aRep[ R_AEJECT ] := .F.
   aRep[ R_PLAIN ] := .F.
   aRep[ R_SUMMARY ] := .F.
   aRep[ R_COLUMNS ] := {}
   aRep[ R_GROUPS ] := {}
   aRep[ R_HEADING ] := ""

   cFile := ReadForm( cName, FRM_SIZE, .T. )
   IF cFile == NIL .OR. Len( cFile ) < FRM_SIZE .OR. ;
         FormWord( cFile, 1 ) != 2 .OR. FormWord( cFile, FRM_SIZE - 1 ) != 2
      RETURN aRep
   ENDIF
   cParams := SubStr( cFile, FRM_PARAMS, 24 )

   aRep[ R_WIDTH ] := FormWord( cParams, 11 )
   aRep[ R_LINES ] := FormWord( cParams, 13 )
   aRep[ R_LMARGIN ] := FormWord( cParams, 15 )
   aRep[ R_RMARGIN ] := FormWord( cParams, 17 )
   aRep[ R_SPACING ] := iif( IsYes( SubStr( cParams, 21, 1 ) ), 2, 1 )
   aRep[ R_SUMMARY ] := IsYes( SubStr( cParams, 22, 1 ) )
   nOption := Asc( SubStr( cParams, 24, 1 ) )
   IF Int( nOption / 4 ) == 1
      aRep[ R_PLAIN ] := .T.
      nOption -= 4
   ENDIF
   IF Int( nOption / 2 ) == 1
      aRep[ R_AEJECT ] := .T.
      nOption -= 2
   ENDIF
   IF nOption == 1
      aRep[ R_BEJECT ] := .F.
   ENDIF

   /* Up to four header lines; the empty ones at the end are dropped. */
   aHeader := HeaderItems( FormExpr( cFile, FormWord( cParams, 1 ) ), 4 )
   nLast := 4
   DO WHILE nLast > 0 .AND. Empty( aHeader[ nLast ] )
      nLast--
   ENDDO
   aRep[ R_HEADER ] := ASize( aHeader, nLast )

   /* The group and the subgroup */
   FOR nAt := 3 TO 5 STEP 2
      cExpr := FormExpr( cFile, FormWord( cParams, nAt ) )
      IF ! Empty( cExpr )
         aGroup := Array( G_SIZE )
         aGroup[ G_TEXT ] := cExpr
         aGroup[ G_EXP ] := &( "{|| " + cExpr + " }" )
         IF Used()
            aGroup[ G_TYPE ] := ValType( Eval( aGroup[ G_EXP ] ) )
         ENDIF
         aGroup[ G_HEADER ] := FormExpr( cFile, FormWord( cParams, nAt + 4 ) )
         aGroup[ G_AEJECT ] := nAt == 3 .AND. IsYes( SubStr( cParams, 23, 1 ) )
         AAdd( aRep[ R_GROUPS ], aGroup )
      ENDIF
   NEXT

   /* The columns: the first block of 12 bytes is not used. */
   FOR nCol := 1 TO FormWord( cParams, 19 )
      nAt := FRM_FIELDS - 1 + nCol * 12
      aCol := Array( C_SIZE )
      aCol[ C_WIDTH ] := FormWord( cFile, nAt + 1 )
      aCol[ C_TOTAL ] := IsYes( SubStr( cFile, nAt + 6, 1 ) )
      aCol[ C_DECIMALS ] := FormWord( cFile, nAt + 7 )
      aCol[ C_TEXT ] := FormExpr( cFile, FormWord( cFile, nAt + 9 ) )
      aCol[ C_EXP ] := &( "{|| " + aCol[ C_TEXT ] + " }" )
      aCol[ C_HEADER ] := Split( FormExpr( cFile, FormWord( cFile, nAt + 11 ) ), ";" )
      IF Used()
         aCol[ C_TYPE ] := ValType( Eval( aCol[ C_EXP ] ) )
         SWITCH aCol[ C_TYPE ]
         CASE "C"
         CASE "M"
            aCol[ C_PICT ] := Replicate( "X", aCol[ C_WIDTH ] )
            EXIT
         CASE "D"
            aCol[ C_PICT ] := "@D"
            EXIT
         CASE "N"
            IF aCol[ C_DECIMALS ] != 0
               aCol[ C_PICT ] := Replicate( "9", aCol[ C_WIDTH ] - aCol[ C_DECIMALS ] - 1 ) + ;
                  "." + Replicate( "9", aCol[ C_DECIMALS ] )
            ELSE
               aCol[ C_PICT ] := Replicate( "9", aCol[ C_WIDTH ] )
            ENDIF
            EXIT
         CASE "L"
            aCol[ C_PICT ] := "@L" + Replicate( "X", aCol[ C_WIDTH ] - 1 )
            EXIT
         ENDSWITCH
      ENDIF
      AAdd( aRep[ R_COLUMNS ], aCol )
   NEXT

   RETURN aRep

STATIC PROCEDURE PrintLine( cLine )

   QQOut( iif( cLine == NIL, "", cLine ) )
   QOut()

   RETURN

STATIC PROCEDURE Eject( aRep )

   IF aRep[ R_FEEDS ]
      __Eject()
   ENDIF

   RETURN

/* A new page: the eject and the page header (none for PLAIN). */
STATIC PROCEDURE NewPage( aRep )

   Eject( aRep )
   IF aRep[ R_PLAIN ]
      aRep[ R_LEFT ] := 1000
   ELSE
      PageHeader( aRep )
   ENDIF

   RETURN

STATIC PROCEDURE PageHeader( aRep )

   LOCAL aLines := {}, nHeadWidth := aRep[ R_WIDTH ] - aRep[ R_LMARGIN ] - 30
   LOCAL nPageWidth := aRep[ R_WIDTH ] - aRep[ R_RMARGIN ]
   LOCAL cItem, nLine, nCount, cLine, aCol, nHeads := 0, nFirst

   IF ! aRep[ R_PLAIN ]
      IF aRep[ R_HEADING ] == ""
         AAdd( aLines, NationMsg( MSG_PAGENO ) + Str( aRep[ R_PAGE ], 6 ) )
      ELSE
         FOR EACH cItem IN HeaderItems( aRep[ R_HEADING ], ;
               Len( aRep[ R_HEADING ] ) - Len( StrTran( aRep[ R_HEADING ], ";" ) ) + 1 )
            nCount := Max( LineCount( LTrim( cItem ), nHeadWidth ), 1 )
            FOR nLine := 1 TO nCount
               AAdd( aLines, Space( 15 ) + PadC( Trim( TextLine( LTrim( cItem ), ;
                  nHeadWidth, nLine ) ), nHeadWidth ) )
            NEXT
         NEXT
         aLines[ 1 ] := Stuff( aLines[ 1 ], 1, 14, NationMsg( MSG_PAGENO ) + ;
            Str( aRep[ R_PAGE ], 6 ) )
      ENDIF
      AAdd( aLines, DToC( Date() ) )
   ENDIF

   FOR EACH cItem IN aRep[ R_HEADER ]
      nCount := Max( LineCount( LTrim( cItem ), 79 ), 1 )
      FOR nLine := 1 TO nCount
         cLine := Trim( TextLine( LTrim( cItem ), 79, nLine ) )
         AAdd( aLines, Space( Int( ( nPageWidth - aRep[ R_LMARGIN ] - Len( cLine ) ) / 2 ) ) + cLine )
      NEXT
   NEXT

   /* The column headings, numbers to the right */
   FOR EACH aCol IN aRep[ R_COLUMNS ]
      nHeads := Max( nHeads, Len( aCol[ C_HEADER ] ) )
   NEXT
   nFirst := Len( aLines )
   FOR nLine := 1 TO nHeads
      AAdd( aLines, "" )
   NEXT
   FOR EACH aCol IN aRep[ R_COLUMNS ]
      FOR nLine := 1 TO nHeads
         IF aCol:__enumIndex() > 1
            aLines[ nFirst + nLine ] += " "
         ENDIF
         IF nLine > Len( aCol[ C_HEADER ] )
            aLines[ nFirst + nLine ] += Space( aCol[ C_WIDTH ] )
         ELSEIF aCol[ C_TYPE ] == "N"
            aLines[ nFirst + nLine ] += PadL( aCol[ C_HEADER, nLine ], aCol[ C_WIDTH ] )
         ELSE
            aLines[ nFirst + nLine ] += PadR( aCol[ C_HEADER, nLine ], aCol[ C_WIDTH ] )
         ENDIF
      NEXT
   NEXT
   AAdd( aLines, "" )
   AAdd( aLines, "" )

   AEval( aLines, {| c | PrintLine( Space( aRep[ R_LMARGIN ] ) + c ) } )
   aRep[ R_PAGE ]++
   aRep[ R_LEFT ] := aRep[ R_LINES ] - Len( aLines )
   aRep[ R_AVAIL ] := aRep[ R_LINES ] - Len( aLines )

   RETURN

STATIC FUNCTION AnyTotals( aRep )

   LOCAL aCol

   FOR EACH aCol IN aRep[ R_COLUMNS ]
      IF aCol[ C_TOTAL ]
         RETURN .T.
      ENDIF
   NEXT

   RETURN .F.

/* The totals of level nLevel (1 = the report) under their columns. */
STATIC FUNCTION TotalsLine( aRep, nLevel )

   LOCAL cLine := "", aCol

   FOR EACH aCol IN aRep[ R_COLUMNS ]
      IF aCol:__enumIndex() > 1
         cLine += " "
      ENDIF
      IF aCol[ C_TOTAL ]
         cLine += Transform( aRep[ R_TOTALS, nLevel, aCol:__enumIndex() ], aCol[ C_PICT ] )
      ELSE
         cLine += Space( aCol[ C_WIDTH ] )
      ENDIF
   NEXT

   RETURN cLine

STATIC PROCEDURE ReportRecord( aRep )

   LOCAL aHead := {}, aLines := {}, aCol, aGroup, nGroup, nLine, nCount, cLine
   LOCAL lChanged := .F., lEjectGroup := .F., lSubTotals := .F., nLevel

   FOR EACH aCol IN aRep[ R_COLUMNS ]
      IF aCol[ C_TOTAL ]
         aRep[ R_TOTALS, 1, aCol:__enumIndex() ] += Eval( aCol[ C_EXP ] )
      ENDIF
   NEXT

   /* Subtotals of the groups that end before this record */
   IF ! aRep[ R_FIRST ]
      lSubTotals := AnyTotals( aRep )
      FOR nGroup := Len( aRep[ R_GROUPS ] ) TO 1 STEP -1
         IF nGroup == 1
            lEjectGroup := aRep[ R_GROUPS, 1, G_AEJECT ]
         ENDIF
         IF ! lSubTotals
            LOOP
         ENDIF
         aGroup := aRep[ R_GROUPS, 1 ]
         IF ! GroupText( Eval( aGroup[ G_EXP ] ), aGroup[ G_TYPE ] ) == aRep[ R_GROUPVAL, 1 ]
            lChanged := .T.
         ENDIF
         aGroup := aRep[ R_GROUPS, nGroup ]
         IF lChanged .OR. ;
               ! GroupText( Eval( aGroup[ G_EXP ] ), aGroup[ G_TYPE ] ) == aRep[ R_GROUPVAL, nGroup ]
            AAdd( aHead, NationMsg( iif( nGroup == 1, MSG_SUBTOTAL, MSG_SUBSUBTOTAL ) ) )
            nLevel := nGroup + 1
            AAdd( aHead, TotalsLine( aRep, nLevel ) )
            FOR EACH aCol IN aRep[ R_COLUMNS ]
               IF aCol[ C_TOTAL ]
                  aRep[ R_TOTALS, nLevel, aCol:__enumIndex() ] := 0
               ENDIF
            NEXT
         ENDIF
      NEXT
   ENDIF

   IF Len( aHead ) > 0 .AND. lEjectGroup .AND. lChanged
      IF Len( aHead ) > aRep[ R_LEFT ]
         NewPage( aRep )
      ENDIF
      AEval( aHead, {| c | PrintLine( Space( aRep[ R_LMARGIN ] ) + c ) } )
      aHead := {}
      NewPage( aRep )
   ENDIF

   /* Headers of the groups that start here */
   FOR EACH aGroup IN aRep[ R_GROUPS ]
      cLine := GroupText( Eval( aGroup[ G_EXP ] ), aGroup[ G_TYPE ] )
      IF ! cLine == aRep[ R_GROUPVAL, aGroup:__enumIndex() ]
         AAdd( aHead, "" )
         IF aGroup:__enumIndex() == 1 .AND. ! aRep[ R_FIRST ] .AND. ! lSubTotals ;
               .AND. aGroup[ G_AEJECT ]
            aRep[ R_LEFT ] := 0
         ENDIF
         AAdd( aHead, iif( aGroup:__enumIndex() == 1, "** ", "* " ) + ;
            aGroup[ G_HEADER ] + " " + cLine )
      ENDIF
   NEXT
   aRep[ R_FIRST ] := .F.

   IF Len( aHead ) > 0
      IF Len( aHead ) > aRep[ R_LEFT ]
         NewPage( aRep )
      ENDIF
      AEval( aHead, {| c | PrintLine( Space( aRep[ R_LMARGIN ] ) + c ) } )
      aRep[ R_LEFT ] -= Len( aHead )
      IF aRep[ R_LEFT ] == 0
         NewPage( aRep )
      ENDIF
   ENDIF

   FOR EACH aCol IN aRep[ R_COLUMNS ]
      IF aCol[ C_TOTAL ]
         FOR nLevel := 2 TO Len( aRep[ R_TOTALS ] )
            aRep[ R_TOTALS, nLevel, aCol:__enumIndex() ] += Eval( aCol[ C_EXP ] )
         NEXT
      ENDIF
   NEXT
   FOR EACH aGroup IN aRep[ R_GROUPS ]
      aRep[ R_GROUPVAL, aGroup:__enumIndex() ] := GroupText( Eval( aGroup[ G_EXP ] ), aGroup[ G_TYPE ] )
   NEXT

   IF aRep[ R_SUMMARY ]
      RETURN
   ENDIF

   /* The detail lines; texts wrap in their column, ";" breaks a line */
   nCount := 1
   FOR EACH aCol IN aRep[ R_COLUMNS ]
      IF aCol[ C_TYPE ] == "M"
         nCount := Max( LineCount( Eval( aCol[ C_EXP ] ), aCol[ C_WIDTH ] ), nCount )
      ELSEIF aCol[ C_TYPE ] == "C"
         nCount := Max( LineCount( StrTran( Eval( aCol[ C_EXP ] ), ";", hb_eol() ), ;
            aCol[ C_WIDTH ] ), nCount )
      ENDIF
   NEXT
   aLines := AFill( Array( nCount ), "" )
   FOR EACH aCol IN aRep[ R_COLUMNS ]
      FOR nLine := 1 TO nCount
         IF aCol[ C_TYPE ] == "C"
            cLine := TextLine( Trim( StrTran( Eval( aCol[ C_EXP ] ), ";", hb_eol() ) ), ;
               aCol[ C_WIDTH ], nLine )
         ELSEIF aCol[ C_TYPE ] == "M"
            cLine := TextLine( Trim( Eval( aCol[ C_EXP ] ) ), aCol[ C_WIDTH ], nLine )
         ELSEIF nLine == 1
            cLine := Transform( Eval( aCol[ C_EXP ] ), aCol[ C_PICT ] )
         ELSE
            cLine := ""
         ENDIF
         IF aCol:__enumIndex() > 1
            aLines[ nLine ] += " "
         ENDIF
         aLines[ nLine ] += PadR( cLine, aCol[ C_WIDTH ] )
      NEXT
   NEXT

   IF Len( aLines ) > aRep[ R_LEFT ]
      IF Len( aLines ) > aRep[ R_AVAIL ]
         /* Longer than a page: the lines go over the page break (the
            last one is not printed, as in Clipper). */
         nLine := 1
         DO WHILE nLine < Len( aLines )
            PrintLine( Space( aRep[ R_LMARGIN ] ) + aLines[ nLine ] )
            nLine++
            aRep[ R_LEFT ]--
            IF aRep[ R_LEFT ] == 0
               NewPage( aRep )
            ENDIF
         ENDDO
      ELSE
         NewPage( aRep )
         AEval( aLines, {| c | PrintLine( Space( aRep[ R_LMARGIN ] ) + c ) } )
         aRep[ R_LEFT ] -= Len( aLines )
      ENDIF
   ELSE
      AEval( aLines, {| c | PrintLine( Space( aRep[ R_LMARGIN ] ) + c ) } )
      aRep[ R_LEFT ] -= Len( aLines )
   ENDIF

   IF aRep[ R_SPACING ] > 1 .AND. aRep[ R_LEFT ] >= aRep[ R_SPACING ] - 1
      FOR nLine := 2 TO aRep[ R_SPACING ]
         PrintLine()
         aRep[ R_LEFT ]--
      NEXT
   ENDIF

   RETURN

/* REPORT FORM <frm> [HEADING <c>] [PLAIN] [NOEJECT] [SUMMARY] [NOCONSOLE]
   [TO PRINTER] [TO FILE <f>] [<scope>] */
FUNCTION __ReportForm( cFrmName, lPrinter, cAltFile, lNoConsole, bFor, bWhile, ;
      nNext, nRecord, lRest, lPlain, cHeading, lNoEject, lSummary )

   LOCAL lPrintOn, lConsoleOn, lExtra, cExtraFile, aRep, nGroup, oBreak, lBroke := .F.

   cFrmName := FormName( cFrmName, ".frm" )
   IF cFrmName == NIL
      RETURN NIL
   ENDIF
   hb_Default( @lPrinter, .F. )
   hb_Default( @lNoConsole, .F. )
   hb_Default( @cHeading, "" )

   lPrintOn := iif( lPrinter, Set( _SET_PRINTER, .T. ), Set( _SET_PRINTER ) )
   lConsoleOn := iif( lNoConsole, Set( _SET_CONSOLE, .F. ), Set( _SET_CONSOLE ) )
   IF ! Empty( cAltFile )
      lExtra := Set( _SET_EXTRA, .T. )
      cExtraFile := Set( _SET_EXTRAFILE, cAltFile )
   ENDIF

   BEGIN SEQUENCE
      aRep := LoadReport( cFrmName )
      aRep[ R_FEEDS ] := lPrinter
      aRep[ R_AVAIL ] := aRep[ R_LINES ]
      IF ! Empty( lSummary )
         aRep[ R_SUMMARY ] := .T.
      ENDIF
      IF ! Empty( lNoEject )
         aRep[ R_BEJECT ] := .F.
      ENDIF
      IF ! Empty( lPlain )
         aRep[ R_PLAIN ] := .T.
         cHeading := ""
         aRep[ R_FEEDS ] := .F.
      ENDIF
      aRep[ R_HEADING ] := cHeading
      aRep[ R_PAGE ] := 1
      aRep[ R_FIRST ] := .T.
      aRep[ R_LEFT ] := aRep[ R_LINES ]

      IF aRep[ R_BEJECT ]
         Eject( aRep )
      ENDIF
      PageHeader( aRep )

      aRep[ R_TOTALS ] := Array( Len( aRep[ R_GROUPS ] ) + 1 )
      FOR nGroup := 1 TO Len( aRep[ R_TOTALS ] )
         aRep[ R_TOTALS, nGroup ] := AFill( Array( Len( aRep[ R_COLUMNS ] ) ), 0 )
      NEXT
      aRep[ R_GROUPVAL ] := Array( Len( aRep[ R_GROUPS ] ) )

      dbEval( {|| ReportRecord( aRep ) }, bFor, bWhile, nNext, nRecord, lRest )

      IF AnyTotals( aRep )
         FOR nGroup := Len( aRep[ R_GROUPS ] ) TO 1 STEP -1
            IF aRep[ R_LEFT ] < 2
               NewPage( aRep )
            ENDIF
            PrintLine( Space( aRep[ R_LMARGIN ] ) + ;
               NationMsg( iif( nGroup == 1, MSG_SUBTOTAL, MSG_SUBSUBTOTAL ) ) )
            QQOut( Space( aRep[ R_LMARGIN ] ) + TotalsLine( aRep, nGroup + 1 ) )
            QOut()
         NEXT
         IF aRep[ R_LEFT ] < 2
            NewPage( aRep )
         ENDIF
         PrintLine( Space( aRep[ R_LMARGIN ] ) + NationMsg( MSG_TOTAL ) )
         QQOut( Space( aRep[ R_LMARGIN ] ) + TotalsLine( aRep, 1 ) )
         QOut()
      ENDIF
      IF aRep[ R_AEJECT ]
         Eject( aRep )
      ENDIF
   RECOVER USING oBreak
      lBroke := .T.
   END SEQUENCE

   Set( _SET_PRINTER, lPrintOn )
   Set( _SET_CONSOLE, lConsoleOn )
   IF ! Empty( cAltFile )
      Set( _SET_EXTRAFILE, cExtraFile )
      Set( _SET_EXTRA, lExtra )
   ENDIF
   IF lBroke
      Break( oBreak )
   ENDIF

   RETURN NIL

STATIC FUNCTION LoadLabel( cName )

   LOCAL cFile, aLbl := Array( L_SIZE ), nLine, cText

   aLbl[ L_REMARK ] := Space( 60 )
   aLbl[ L_HEIGHT ] := 5
   aLbl[ L_WIDTH ] := 35
   aLbl[ L_LMARGIN ] := 0
   aLbl[ L_LINES ] := 1
   aLbl[ L_SPACES ] := 0
   aLbl[ L_ACROSS ] := 1
   aLbl[ L_FIELDS ] := {}

   cFile := ReadForm( cName, LBL_SIZE, .F. )
   IF cFile == NIL
      RETURN aLbl
   ENDIF
   cFile := PadR( cFile, LBL_SIZE, Chr( 0 ) )
   aLbl[ L_REMARK ] := SubStr( cFile, 2, 60 )
   aLbl[ L_HEIGHT ] := FormWord( cFile, 62 )
   aLbl[ L_WIDTH ] := FormWord( cFile, 64 )
   aLbl[ L_LMARGIN ] := FormWord( cFile, 66 )
   aLbl[ L_LINES ] := FormWord( cFile, 68 )
   aLbl[ L_SPACES ] := FormWord( cFile, 70 )
   aLbl[ L_ACROSS ] := FormWord( cFile, 72 )
   FOR nLine := 1 TO aLbl[ L_HEIGHT ]
      cText := Trim( StrTran( SubStr( cFile, LBL_LINES_AT + ( nLine - 1 ) * 60, 60 ), Chr( 0 ), " " ) )
      IF Empty( cText )
         AAdd( aLbl[ L_FIELDS ], NIL )
      ELSE
         AAdd( aLbl[ L_FIELDS ], { &( "{|| " + cText + " }" ), cText, .T. } )
      ENDIF
   NEXT

   RETURN aLbl

/* One label of a record into the band; a full band is printed. */
STATIC PROCEDURE LabelRecord( aLbl, aBand, aState )

   LOCAL aText := {}, aField, cText, nLine

   FOR EACH aField IN aLbl[ L_FIELDS ]
      IF aField == NIL
         AAdd( aText, NIL )
      ELSE
         cText := PadR( Eval( aField[ 1 ] ), aLbl[ L_WIDTH ] ) + Space( aLbl[ L_SPACES ] )
         /* An empty line of a field with compression is left out. */
         IF ! aField[ 3 ] .OR. ! Empty( cText )
            AAdd( aText, cText )
         ENDIF
      ENDIF
   NEXT
   ASize( aText, Len( aLbl[ L_FIELDS ] ) )
   FOR nLine := 1 TO Len( aBand )
      aBand[ nLine ] += iif( aText[ nLine ] == NIL, aState[ 3 ], aText[ nLine ] )
   NEXT

   IF aState[ 1 ] == aLbl[ L_ACROSS ]
      FOR nLine := 1 TO Len( aBand )
         aBand[ nLine ] := Trim( aBand[ nLine ] )
      NEXT
      aState[ 2 ] := .F.
      aState[ 1 ] := 1
      AEval( aBand, {| c | PrintLine( c ) } )
      FOR nLine := 1 TO aLbl[ L_HEIGHT ] - Len( aBand )
         PrintLine()
      NEXT
      FOR nLine := 1 TO aLbl[ L_LINES ]
         PrintLine()
      NEXT
      AFill( aBand, Space( aLbl[ L_LMARGIN ] ) )
   ELSE
      aState[ 2 ] := .T.
      aState[ 1 ]++
   ENDIF

   RETURN

/* LABEL SAMPLE: rows of asterisks until the answer is no. */
STATIC PROCEDURE SampleLabels( aLbl )

   LOCAL aBand, nLine, nKey

   aBand := AFill( Array( aLbl[ L_HEIGHT ] ), Space( aLbl[ L_LMARGIN ] ) + ;
      Replicate( Replicate( "*", aLbl[ L_WIDTH ] ) + Space( aLbl[ L_SPACES ] ), aLbl[ L_ACROSS ] ) )
   DO WHILE .T.
      AEval( aBand, {| c | PrintLine( c ) } )
      FOR nLine := 1 TO aLbl[ L_LINES ]
         PrintLine()
      NEXT
      DevPos( Row(), 0 )
      DevOut( NationMsg( MSG_SAMPLES ) + " (" + NationMsg( MSG_YN ) + ")" )
      nKey := Inkey( 0 )
      DevPos( Row(), Col() )
      DevOut( Chr( nKey ) )
      IF Row() == MaxRow()
         Scroll( 0, 0, MaxRow(), MaxCol(), 1 )
         DevPos( MaxRow(), 0 )
      ELSE
         DevPos( Row() + 1, 0 )
      ENDIF
      IF IsNegative( Chr( nKey ) )
         EXIT
      ENDIF
   ENDDO

   RETURN

/* LABEL FORM <lbl> [SAMPLE] [NOCONSOLE] [TO PRINTER] [TO FILE <f>] [<scope>] */
FUNCTION __LabelForm( cLblName, lPrinter, cAltFile, lNoConsole, bFor, bWhile, ;
      nNext, nRecord, lRest, lSample )

   LOCAL lPrintOn, lConsoleOn, lExtra, cExtraFile, nMargin, aLbl, aBand, aState
   LOCAL oBreak, lBroke := .F.

   cLblName := FormName( cLblName, ".lbl" )
   IF cLblName == NIL
      RETURN NIL
   ENDIF
   hb_Default( @lPrinter, .F. )
   hb_Default( @lNoConsole, .F. )
   hb_Default( @lSample, .F. )

   lPrintOn := iif( lPrinter, Set( _SET_PRINTER, .T. ), Set( _SET_PRINTER ) )
   lConsoleOn := Set( _SET_CONSOLE, Set( _SET_CONSOLE ) .AND. ! lNoConsole )
   IF ! Empty( cAltFile )
      lExtra := Set( _SET_EXTRA, .T. )
      cExtraFile := Set( _SET_EXTRAFILE, cAltFile )
   ENDIF
   nMargin := Set( _SET_MARGIN, 0 )

   BEGIN SEQUENCE
      aLbl := LoadLabel( cLblName )
      aLbl[ L_LMARGIN ] += nMargin
      aBand := AFill( Array( Len( aLbl[ L_FIELDS ] ) ), Space( aLbl[ L_LMARGIN ] ) )
      /* column in the band, a band to print, the text of an empty line */
      aState := { 1, .T., Space( aLbl[ L_WIDTH ] + aLbl[ L_SPACES ] ) }
      IF lSample
         SampleLabels( aLbl )
      ENDIF
      dbEval( {|| LabelRecord( aLbl, aBand, aState ) }, bFor, bWhile, nNext, nRecord, lRest )
      IF aState[ 2 ]
         AEval( aBand, {| c | PrintLine( c ) } )
      ENDIF
   RECOVER USING oBreak
      lBroke := .T.
   END SEQUENCE

   Set( _SET_PRINTER, lPrintOn )
   Set( _SET_CONSOLE, lConsoleOn )
   IF ! Empty( cAltFile )
      Set( _SET_EXTRAFILE, cExtraFile )
      Set( _SET_EXTRA, lExtra )
   ENDIF
   Set( _SET_MARGIN, nMargin )
   IF lBroke
      Break( oBreak )
   ENDIF

   RETURN NIL
