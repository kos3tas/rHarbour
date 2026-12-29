/*
 * rtabexp.prg - rTab: the windows for the export to Excel, HTML, JSON and
 * SQL and for the print.
 */

#include "inkey.ch"
#include "pscript.ch"
#include "dbu.ch"

/* The columns on the screen; without them nothing can be written. */
STATIC FUNCTION ScreenColumns( hTab )

   RETURN RtColumns( hTab[ "columns" ] )

/* The records shown that match a condition; the deleted ones stay out. */
STATIC FUNCTION Shown( cFor )

   LOCAL bFor := iif( cFor == "", NIL, &( "{||" + cFor + "}" ) )

   RETURN RtScope( {|| ! Deleted() .AND. ( bFor == NIL .OR. Eval( bFor ) ) } )

PROCEDURE ExportTable( hTab )

   LOCAL nFormat, cFile, cFor, cTitle := hTab[ "alias" ], nCount, cExt, cFormat

   nFormat := Choose( "Export to", { ;
      "XLSX   workbook for Excel, LibreOffice", ;
      "HTML   page for a browser", ;
      "JSON   for programs and web sites", ;
      "SQL    PostgreSQL, SQLite", ;
      "SQL    MySQL, MariaDB", ;
      "SQL    Microsoft SQL Server" } )
   IF nFormat == 0
      RETURN
   ENDIF
   cExt := { ".xlsx", ".html", ".json", ".sql", ".sql", ".sql" }[ nFormat ]
   IF ( cFile := AskNewFile( "Export", DbuSetExt( hTab[ "file" ], cExt ), cExt ) ) == NIL .OR. ;
      ( cFor := AskExpr( "Export", "Condition (empty: all shown records)", "", "L" ) ) == NIL
      RETURN
   ENDIF
   IF nFormat <= 2 .AND. ( cTitle := AskText( "Export", iif( nFormat == 1, "Name of the sheet", "Title of the page" ), cTitle, 100 ) ) == NIL
      RETURN
   ENDIF
   cFormat := { "XLSX", "HTML", "JSON", "SQL", "SQL", "SQL" }[ nFormat ]
   nCount := RtExport( cFile, { "format" => cFormat, "columns" => ScreenColumns( hTab ), "scope" => Shown( cFor ), "title" => cTitle, ;
      "dialect" => { "", "", "", "STANDARD", "MYSQL", "MSSQL" }[ nFormat ], "table" => Lower( hTab[ "alias" ] ), "progress" => {| n | Progress( n ) } } )
   IF nFormat <= 2
      IF Ask( "Records written: " + LTrim( Str( nCount ) ) + ";" + Right( cFile, 60 ) + ";;Open the file?" )
         OpenFile( cFile )
      ENDIF
   ELSE
      Message( "Records written: " + LTrim( Str( nCount ) ) + ";" + Right( cFile, 60 ) )
   ENDIF

   RETURN

/* Opens a file in the program that the system has for it. */
STATIC PROCEDURE OpenFile( cFile )

   IF wapi_ShellExecute( 0, "open", DbuFullPath( cFile ) ) <= 32
      Message( "The file cannot be opened, the system has no program for it.;" + Right( cFile, 60 ), .T. )
   ENDIF

   RETURN

/* ------------------------------------------------------------------ */
/* Print                                                               */
/* ------------------------------------------------------------------ */

PROCEDURE PrintTable( hTab )

   LOCAL aCols := ScreenColumns( hTab ), hAsk, aTotals, aPrinters, nTo, cFile, hRet, cNote := ""

   IF ( hAsk := AskReport( hTab ) ) == NIL .OR. ( aTotals := AskTotals( aCols ) ) == NIL
      RETURN
   ENDIF
   aPrinters := Printers()
   nTo := Choose( "Where to print", Targets( aPrinters ) )
   IF nTo == 0
      RETURN
   ENDIF
   IF nTo == 1
      cFile := AskNewFile( "Print to PDF", DbuSetExt( hTab[ "file" ], ".pdf" ), ".pdf" )
      IF cFile == NIL
         RETURN
      ENDIF
   ENDIF
   IF ! Empty( hTab[ "filter" ] )
      cNote := "Filter: " + hTab[ "filter" ]
   ENDIF
   IF ! hAsk[ "for" ] == ""
      cNote += iif( cNote == "", "", ", " ) + "condition: " + hAsk[ "for" ]
   ENDIF
   Status( "Preparing the print..." )
   hRet := RtPrint( { "columns" => aCols, "scope" => Shown( hAsk[ "for" ] ), "title" => hAsk[ "title" ], "note" => cNote, ;
      "group" => iif( hAsk[ "group" ] == "", NIL, &( "{||" + hAsk[ "group" ] + "}" ) ), "grouphead" => hAsk[ "group" ], "totals" => aTotals, ;
      "landscape" => iif( hAsk[ "wide" ], .T., NIL ), "file" => cFile, "printer" => Max( 0, nTo - 2 ), "progress" => {| n | Progress( n ) } } )
   cNote := "Pages: " + LTrim( Str( hRet[ "pages" ] ) ) + ", records: " + LTrim( Str( hRet[ "records" ] ) ) + ;
      iif( hRet[ "cut" ] > 0, ";Texts that did not fit whole in the columns: " + LTrim( Str( hRet[ "cut" ] ) ), "" )
   IF hRet[ "records" ] == 0
      Message( "No record matches, there is nothing to print." )
   ELSEIF cFile == NIL
      Message( "Sent to the printer.;" + cNote )
   ELSEIF Ask( cNote + ";" + Right( cFile, 60 ) + ";;Open the file?" )
      OpenFile( cFile )
   ENDIF

   RETURN

/* The printers of the system. */
STATIC FUNCTION Printers()

   LOCAL aNames

   PSInit()
   aNames := PSGetPrinters()
   PSShutDown()

   RETURN iif( hb_isArray( aNames ), aNames, {} )

STATIC FUNCTION Targets( aPrinters )

   LOCAL aOut := { "PDF file" }

   IF Len( aPrinters ) > 0
      AAdd( aOut, "Default printer" )
      AEval( aPrinters, {| c | AAdd( aOut, Left( AllTrim( c ), 60 ) ) } )
   ENDIF

   RETURN aOut

/* The number of a printer by its name, 0 for the default one. */
FUNCTION RtPrinter( cName )

   LOCAL aNames, n, cAll := ""

   aNames := Printers()
   IF Len( aNames ) == 0
      CmdFail( "The system has no printer." )
   ENDIF
   IF cName == ""
      RETURN 0
   ENDIF
   n := AScan( aNames, {| c | Upper( AllTrim( c ) ) == Upper( AllTrim( cName ) ) } )
   IF n == 0
      AEval( aNames, {| c | cAll += iif( cAll == "", "", ", " ) + AllTrim( c ) } )
      CmdFail( "The printer " + cName + " does not exist. " + "There are: " + cAll )
   ENDIF

   RETURN n

/* The heading, the condition, the groups and the direction; NIL after Esc. */
STATIC FUNCTION AskReport( hTab )

   LOCAL GetList, cTitle := PadR( hTab[ "alias" ], 100 ), cFor := Space( 250 ), cGroup := Space( 250 ), lWide := .F., nOld := WSelect(), lOk := .F.

   Window( 8, 72, "Print", CLR_FORM )
   DO WHILE .T.
      GetList := {}
      Status( "Enter next item  F2 inserts a field  space bar toggles  Esc back" )
      @ 1, 2 SAY "Title        " GET cTitle PICTURE "@S54"
      @ 2, 2 SAY "Condition    " GET cFor PICTURE "@S54"
      @ 3, 2 SAY "Groups by    " GET cGroup PICTURE "@S54"
      @ 5, 2 GET lWide CHECKBOX CAPTION "Always landscape (otherwise by the width of columns)" STYLE CHECK_STYLE
      @ 7, 2 SAY "The columns of the screen are printed, View, Columns changes them." COLOR "N/BG"
      ReadForm( GetList )
      IF LastKey() == K_ESC
         EXIT
      ENDIF
      IF ( Empty( cFor ) .OR. Compile( cFor, "L" ) != NIL ) .AND. ( Empty( cGroup ) .OR. Compile( cGroup, "CNDLT" ) != NIL )
         lOk := .T.
         EXIT
      ENDIF
   ENDDO
   WClose()
   WSelect( nOld )

   RETURN iif( lOk, { "title" => AllTrim( cTitle ), "for" => AllTrim( cFor ), "group" => AllTrim( cGroup ), "wide" => lWide }, NIL )

/* Which columns to add up: their numbers; NIL after Esc. Offered are those
   with decimals. */
STATIC FUNCTION AskTotals( aCols )

   LOCAL aNumbers := {}, aOn := {}, aItems, nItem := 1, nKey, aOut := {}

   AEval( aCols, {| h, n | iif( h[ "type" ] == "N", ( AAdd( aNumbers, n ), AAdd( aOn, h[ "dec" ] > 0 ) ), NIL ) } )
   IF Len( aNumbers ) == 0
      RETURN {}
   ENDIF
   DO WHILE .T.
      aItems := {}
      AEval( aNumbers, {| n, i | AAdd( aItems, iif( aOn[ i ], "[X] ", "[ ] " ) + aCols[ n ][ "head" ] ) } )
      nKey := PickKey( "Which columns to add up", aItems, @nItem, "Space bar chooses  Enter continues  Esc back", { K_SPACE } )
      IF nKey == K_ESC
         RETURN NIL
      ELSEIF nKey == K_SPACE
         aOn[ nItem ] := ! aOn[ nItem ]
         nItem++
      ELSE
         EXIT
      ENDIF
   ENDDO
   AEval( aNumbers, {| n, i | iif( aOn[ i ], AAdd( aOut, n ), NIL ) } )

   RETURN aOut
