/*
 * rtabout.prg - rTab: the records as an Excel workbook, a web page, JSON or
 * SQL. Without a screen.
 *
 * A column is a hash: "head", "block", "type" (C, N, D, T, L or M), "len",
 * "dec", "name" (of the field, or the heading) and "field" (its type in the
 * table, "" for an expression).
 */

#include "dbstruct.ch"
#include "fileio.ch"

/* So many bytes are written at once. */
#define OUT_PART      16000
/* The records of one INSERT; SQL Server takes no more than 1000. */
#define SQL_ROWS        500
/* The limits of a sheet of Excel. */
#define SHEET_ROWS  1048576
#define SHEET_COLS    16384
#define SHEET_TEXT    32767

/* ------------------------------------------------------------------ */
/* Columns                                                             */
/* ------------------------------------------------------------------ */

/* A column of an expression over the current table. */
FUNCTION RtColumn( cExpr, cHead )

   LOCAL nField := FieldPos( cExpr ), aField, xValue, bBlock, cType

   IF nField > 0
      aField := dbStruct()[ nField ]
      cType := DbuKind( aField[ DBS_TYPE ] )
      RETURN { "head" => iif( Empty( cHead ), aField[ DBS_NAME ], cHead ), "name" => aField[ DBS_NAME ], ;
         "block" => {|| FieldGet( nField ) }, "type" => cType, "len" => aField[ DBS_LEN ], ;
         "dec" => aField[ DBS_DEC ], "field" => aField[ DBS_TYPE ] }
   ENDIF
   bBlock := &( "{||" + cExpr + "}" )
   xValue := Eval( bBlock )
   cType := ValType( xValue )
   cType := iif( cType $ "NDTL", cType, "C" )

   RETURN { "head" => iif( Empty( cHead ), cExpr, cHead ), "name" => iif( Empty( cHead ), cExpr, cHead ), ;
      "block" => bBlock, "type" => cType, "len" => iif( cType == "C", Max( 20, Len( DbuText( xValue ) ) ), 15 ), ;
      "dec" => iif( cType == "N", Decimals( xValue ), 0 ), "field" => "" }

/* The columns of a table as they are on the screen: aCols is NIL for all
   fields, else { { "expr", "head", "width" } }. */
FUNCTION RtColumns( aCols )

   LOCAL aOut := {}, hCol, aField

   IF aCols == NIL
      FOR EACH aField IN dbStruct()
         IF ! aField[ DBS_TYPE ] == "0"
            AAdd( aOut, RtColumn( aField[ DBS_NAME ] ) )
         ENDIF
      NEXT
   ELSE
      FOR EACH hCol IN aCols
         AAdd( aOut, RtColumn( hCol[ "expr" ], hCol[ "head" ] ) )
      NEXT
   ENDIF

   RETURN aOut

/* The decimals that Str() gives a number. */
STATIC FUNCTION Decimals( nValue )

   LOCAL cText := Str( nValue ), nAt := At( ".", cText )

   RETURN iif( nAt == 0, 0, Len( cText ) - nAt )

/* A number for a machine: a decimal point, no spaces. */
STATIC FUNCTION PlainNumber( nValue, nDec )

   LOCAL cText := LTrim( Str( nValue, 40, Max( nDec, Decimals( nValue ) ) ) )

   RETURN iif( "*" $ cText, "0", cText )

STATIC FUNCTION IsoDate( dValue )

   LOCAL cText := DToS( dValue )

   RETURN Left( cText, 4 ) + "-" + SubStr( cText, 5, 2 ) + "-" + SubStr( cText, 7, 2 )

/* YYYYMMDDHHMMSS.mmm as YYYY-MM-DDcSepHH:MM:SS.mmm */
STATIC FUNCTION IsoStamp( tValue, cSep )

   LOCAL cText := StrTran( StrTran( StrTran( StrTran( TToS( tValue ), "." ), "-" ), ":" ), " " )

   cText := PadR( cText, 17, "0" )

   RETURN Left( cText, 4 ) + "-" + SubStr( cText, 5, 2 ) + "-" + SubStr( cText, 7, 2 ) + cSep + ;
      SubStr( cText, 9, 2 ) + ":" + SubStr( cText, 11, 2 ) + ":" + SubStr( cText, 13, 2 ) + ;
      iif( SubStr( cText, 15, 3 ) == "000", "", "." + SubStr( cText, 15, 3 ) )

/* A value for people: a decimal comma, spaces between thousands where the
   column has decimals (a number of an invoice has none), 1.2.2026 dates. */
FUNCTION RtPretty( xValue, nDec )

   LOCAL cType := ValType( xValue ), cText, cWhole, cOut := "", cSign := "", nAt

   DO CASE
   CASE cType == "N"
      cText := PlainNumber( xValue, 0 )
      IF nDec != NIL
         cText := LTrim( Str( xValue, 40, nDec ) )
      ENDIF
      nAt := At( ".", cText )
      IF nAt == 0
         RETURN cText
      ENDIF
      cWhole := Left( cText, nAt - 1 )
      IF Left( cWhole, 1 ) == "-"
         cSign := "-"
         cWhole := SubStr( cWhole, 2 )
      ENDIF
      DO WHILE Len( cWhole ) > 3
         cOut := " " + Right( cWhole, 3 ) + cOut
         cWhole := Left( cWhole, Len( cWhole ) - 3 )
      ENDDO
      RETURN cSign + cWhole + cOut + "," + SubStr( cText, nAt + 1 )
   CASE cType == "D"
      RETURN iif( Empty( xValue ), "", DToC( xValue ) )
   CASE cType == "T"
      RETURN iif( Empty( xValue ), "", DbuStamp( xValue ) )
   CASE cType == "L"
      RETURN iif( xValue, "yes", "no" )
   ENDCASE

   RETURN RTrim( DbuText( xValue ) )

/* ------------------------------------------------------------------ */
/* Export                                                              */
/* ------------------------------------------------------------------ */

/* The format of a file by its extension, "" for another one. */
FUNCTION RtFormat( cFile )

   LOCAL cExt := Lower( DbuExt( cFile ) )

   RETURN iif( cExt == ".xlsx", "XLSX", iif( cExt == ".html" .OR. cExt == ".htm", "HTML", ;
      iif( cExt == ".json", "JSON", iif( cExt == ".sql", "SQL", "" ) ) ) )

/*
 * Writes the records of a scope to a file. hOpt:
 *    "format"    "XLSX", "HTML", "JSON" or "SQL"
 *    "columns"   the columns, see RtColumns()
 *    "scope"     which records, see RtScope()
 *    "title"     heading of the page, name of the sheet
 *    "dialect"   of SQL: "STANDARD" (PostgreSQL, SQLite), "MYSQL", "MSSQL"
 *    "table"     name of the table in SQL
 *    "progress"  block or NIL
 * Returns the number of records.
 */
FUNCTION RtExport( cFile, hOpt )

   LOCAL hOut, oError, nCount := 0, cTemp := cFile

   IF Len( hOpt[ "columns" ] ) == 0
      CmdFail( "The table has no columns to write." )
   ENDIF
   IF hOpt[ "format" ] == "XLSX"
      IF Len( hOpt[ "columns" ] ) > SHEET_COLS
         CmdFail( "An Excel sheet has at most " + LTrim( Str( SHEET_COLS ) ) + " columns." )
      ENDIF
      /* The sheet is packed when it is whole. */
      cTemp := cFile + ".tmp"
   ENDIF
   hOut := { "handle" => FCreate( cTemp ), "text" => "", "file" => cTemp }
   IF hOut[ "handle" ] == F_ERROR
      DbuRaise( "Cannot create " + cTemp, cTemp, FError() )
   ENDIF
   TRY
      SWITCH hOpt[ "format" ]
      CASE "XLSX"
         nCount := Sheet( hOut, hOpt )
         EXIT
      CASE "HTML"
         nCount := Page( hOut, hOpt )
         EXIT
      CASE "JSON"
         nCount := Json( hOut, hOpt )
         EXIT
      CASE "SQL"
         nCount := Sql( hOut, hOpt )
         EXIT
      END
      Flush( hOut )
      FClose( hOut[ "handle" ] )
      hOut[ "handle" ] := NIL
      IF ! cTemp == cFile
         Workbook( cFile, cTemp, hOpt )
         FErase( cTemp )
      ENDIF
   CATCH oError
      /* A part of a file would look like the whole one. */
      IF hOut[ "handle" ] != NIL
         FClose( hOut[ "handle" ] )
      ENDIF
      FErase( cTemp )
      Throw( oError )
   END

   RETURN nCount

STATIC PROCEDURE Put( hOut, cText )

   hOut[ "text" ] += cText
   IF Len( hOut[ "text" ] ) > OUT_PART
      Flush( hOut )
   ENDIF

   RETURN

STATIC PROCEDURE Flush( hOut )

   IF FWrite( hOut[ "handle" ], hOut[ "text" ] ) != Len( hOut[ "text" ] )
      DbuRaise( "Cannot write " + hOut[ "file" ], hOut[ "file" ], FError() )
   ENDIF
   hOut[ "text" ] := ""

   RETURN

/* A text in UTF-8 for HTML and XML; the control characters have no place
   there. */
STATIC FUNCTION Markup( cText )

   cText := StrTran( StrTran( StrTran( cText, "&", "&amp;" ), "<", "&lt;" ), ">", "&gt;" )

   RETURN hb_StrToUTF8( CharRem( Controls( .F. ), StrTran( cText, '"', "&quot;" ) ) )

/* The control characters; lAll .F. leaves out the tabulator and the line
   feed. */
STATIC FUNCTION Controls( lAll )

   STATIC cAll, cBut
   LOCAL n

   IF cAll == NIL
      cAll := ""
      FOR n := 0 TO 31
         cAll += Chr( n )
      NEXT
      cBut := StrTran( StrTran( cAll, Chr( 9 ) ), Chr( 10 ) )
   ENDIF

   RETURN iif( lAll, cAll, cBut )

/* ------------------------------------------------------------------ */
/* HTML                                                                */
/* ------------------------------------------------------------------ */

STATIC FUNCTION Page( hOut, hOpt )

   LOCAL cTitle := Markup( hOpt[ "title" ] ), hCol, nCount, cEol := hb_osNewLine(), cLine := "<tr>"

   Put( hOut, "<!DOCTYPE html>" + cEol + '<html lang="en">' + cEol + "<head>" + cEol + '<meta charset="utf-8">' + cEol + ;
      '<meta name="viewport" content="width=device-width">' + cEol + "<title>" + cTitle + "</title>" + cEol + "<style>" + cEol + ;
      "body { font: 14px/1.4 system-ui, sans-serif; margin: 24px; color: #1c1c1c; background: #fff }" + cEol + ;
      "h1 { font-size: 20px; margin: 0 0 12px }" + cEol + ;
      "table { border-collapse: collapse }" + cEol + ;
      "th, td { border: 1px solid #cfd4da; padding: 4px 8px; text-align: left; vertical-align: top }" + cEol + ;
      "th { background: #e9edf1; position: sticky; top: 0 }" + cEol + ;
      "tbody tr:nth-child(even) { background: #f6f8fa }" + cEol + ;
      ".n { text-align: right; white-space: nowrap }" + cEol + ;
      "td { white-space: pre-wrap }" + cEol + ;
      "p { color: #555 }" + cEol + ;
      "@media print { body { margin: 0; font-size: 10px } thead { display: table-header-group } tr { break-inside: avoid } th { position: static } }" + cEol + ;
      "</style>" + cEol + "</head>" + cEol + "<body>" + cEol + "<h1>" + cTitle + "</h1>" + cEol + "<table>" + cEol + "<thead>" + cEol )
   FOR EACH hCol IN hOpt[ "columns" ]
      cLine += iif( hCol[ "type" ] == "N", '<th class="n">', "<th>" ) + Markup( hCol[ "head" ] ) + "</th>"
   NEXT
   Put( hOut, cLine + "</tr>" + cEol + "</thead>" + cEol + "<tbody>" + cEol )
   nCount := RtWalk( hOpt[ "scope" ], {|| Put( hOut, HtmlRow( hOpt[ "columns" ] ) + cEol ) }, hOpt[ "progress" ] )
   Put( hOut, "</tbody>" + cEol + "</table>" + cEol + "<p>" + Markup( "Records: " + LTrim( Str( nCount ) ) ) + "</p>" + cEol + "</body>" + cEol + "</html>" + cEol )

   RETURN nCount

STATIC FUNCTION HtmlRow( aCols )

   LOCAL cLine := "<tr>", hCol, xValue

   FOR EACH hCol IN aCols
      xValue := Eval( hCol[ "block" ] )
      cLine += iif( hb_isNumeric( xValue ), '<td class="n">' + RtPretty( xValue, hCol[ "dec" ] ), "<td>" + Markup( RtPretty( xValue ) ) ) + "</td>"
   NEXT

   RETURN cLine + "</tr>"

/* ------------------------------------------------------------------ */
/* JSON                                                                */
/* ------------------------------------------------------------------ */

/* An array with an object for each record, one on a line. */
STATIC FUNCTION Json( hOut, hOpt )

   LOCAL aNames := {}, hCol, nCount := 0, cEol := hb_osNewLine(), cName, n

   FOR EACH hCol IN hOpt[ "columns" ]
      /* The same name twice would lose a value. */
      cName := hCol[ "head" ]
      n := 1
      DO WHILE AScan( aNames, {| c | c == cName } ) > 0
         cName := hCol[ "head" ] + "_" + LTrim( Str( ++n ) )
      ENDDO
      AAdd( aNames, cName )
   NEXT
   AEval( aNames, {| c, i | aNames[ i ] := JsonText( c ) + ": " } )
   Put( hOut, "[" )
   RtWalk( hOpt[ "scope" ], {|| Put( hOut, iif( ++nCount == 1, "", "," ) + cEol + JsonRow( hOpt[ "columns" ], aNames ) ) }, hOpt[ "progress" ] )
   Put( hOut, cEol + "]" + cEol )

   RETURN nCount

STATIC FUNCTION JsonRow( aCols, aNames )

   LOCAL cLine := "{", hCol

   FOR EACH hCol IN aCols
      cLine += iif( HB_EnumIndex() == 1, "", ", " ) + aNames[ HB_EnumIndex() ] + JsonValue( Eval( hCol[ "block" ] ), hCol[ "dec" ] )
   NEXT

   RETURN cLine + "}"

STATIC FUNCTION JsonValue( xValue, nDec )

   LOCAL cType := ValType( xValue ), cOut, xItem

   DO CASE
   CASE cType == "N"
      RETURN PlainNumber( xValue, nDec )
   CASE cType == "L"
      RETURN iif( xValue, "true", "false" )
   CASE cType == "D"
      RETURN iif( Empty( xValue ), "null", '"' + IsoDate( xValue ) + '"' )
   CASE cType == "T"
      RETURN iif( Empty( xValue ), "null", '"' + IsoStamp( xValue, "T" ) + '"' )
   CASE cType == "U"
      RETURN "null"
   CASE cType == "A"
      cOut := "["
      FOR EACH xItem IN xValue
         cOut += iif( HB_EnumIndex() == 1, "", ", " ) + JsonValue( xItem, 0 )
      NEXT
      RETURN cOut + "]"
   ENDCASE

   RETURN JsonText( RTrim( DbuText( xValue ) ) )

STATIC FUNCTION JsonText( cText )

   LOCAL n

   cText := StrTran( StrTran( cText, "\", "\\" ), '"', '\"' )
   IF Len( CharRem( Controls( .T. ), cText ) ) < Len( cText )
      FOR n := 0 TO 31
         cText := StrTran( cText, Chr( n ), iif( n == 10, "\n", iif( n == 13, "\r", iif( n == 9, "\t", "\u00" + Lower( hb_NumToHex( n, 2 ) ) ) ) ) )
      NEXT
   ENDIF

   RETURN '"' + hb_StrToUTF8( cText ) + '"'

/* ------------------------------------------------------------------ */
/* SQL                                                                 */
/* ------------------------------------------------------------------ */

STATIC FUNCTION Sql( hOut, hOpt )

   LOCAL cDialect := hOpt[ "dialect" ], cEol := hb_osNewLine(), hCol, cInto, nCount := 0, cTable := SqlName( hOpt[ "table" ], cDialect ), cNames := "", aNames := {}, cName, n

   IF cDialect == "MSSQL"
      /* The tools of SQL Server know UTF-8 by its mark only. */
      Put( hOut, Chr( 239 ) + Chr( 187 ) + Chr( 191 ) )
   ELSEIF cDialect == "MYSQL"
      Put( hOut, "SET NAMES utf8mb4;" + cEol )
   ENDIF
   Put( hOut, "CREATE TABLE " + cTable + " (" + cEol )
   FOR EACH hCol IN hOpt[ "columns" ]
      cName := hCol[ "name" ]
      n := 1
      DO WHILE AScan( aNames, {| c | Upper( c ) == Upper( cName ) } ) > 0
         cName := hCol[ "name" ] + "_" + LTrim( Str( ++n ) )
      ENDDO
      AAdd( aNames, cName )
      cNames += iif( cNames == "", "", ", " ) + SqlName( cName, cDialect )
      Put( hOut, "   " + SqlName( cName, cDialect ) + " " + SqlType( hCol, cDialect ) + iif( HB_EnumIndex() == Len( hOpt[ "columns" ] ), "", "," ) + cEol )
   NEXT
   Put( hOut, ");" + cEol + iif( cDialect == "MYSQL", "START TRANSACTION;", iif( cDialect == "MSSQL", "BEGIN TRANSACTION;", "BEGIN;" ) ) + cEol )
   cInto := "INSERT INTO " + cTable + " (" + cNames + ") VALUES" + cEol
   RtWalk( hOpt[ "scope" ], {|| Put( hOut, iif( nCount++ % SQL_ROWS == 0, iif( nCount == 1, "", ";" + cEol ) + cInto, "," + cEol ) + SqlRow( hOpt[ "columns" ], cDialect ) ) }, hOpt[ "progress" ] )
   Put( hOut, iif( nCount == 0, "", ";" + cEol ) + "COMMIT;" + cEol )

   RETURN nCount

STATIC FUNCTION SqlName( cName, cDialect )

   DO CASE
   CASE cDialect == "MYSQL"
      cName := "`" + StrTran( cName, "`", "``" ) + "`"
   CASE cDialect == "MSSQL"
      cName := "[" + StrTran( cName, "]", "]]" ) + "]"
   OTHERWISE
      cName := '"' + StrTran( cName, '"', '""' ) + '"'
   ENDCASE

   RETURN hb_StrToUTF8( cName )

STATIC FUNCTION SqlType( hCol, cDialect )

   LOCAL nLen := hCol[ "len" ], nDec := hCol[ "dec" ], lField := ! hCol[ "field" ] == ""

   SWITCH hCol[ "type" ]
   CASE "N"
      IF ! lField .OR. hCol[ "field" ] $ "BIY+^8"
         /* Binary numbers and results have more digits than the length says. */
         RETURN "NUMERIC(30," + LTrim( Str( Max( nDec, iif( lField, 0, 6 ) ) ) ) + ")"
      ENDIF
      /* A field with decimals can hold a whole number over its full length. */
      RETURN "NUMERIC(" + LTrim( Str( Min( 38, nLen + nDec ) ) ) + "," + LTrim( Str( nDec ) ) + ")"
   CASE "D"
      RETURN "DATE"
   CASE "T"
      RETURN iif( cDialect == "MYSQL", "DATETIME(3)", iif( cDialect == "MSSQL", "DATETIME2(3)", "TIMESTAMP" ) )
   CASE "L"
      RETURN iif( cDialect == "MSSQL", "BIT", "BOOLEAN" )
   CASE "C"
      IF hCol[ "field" ] $ "CQ" .AND. lField
         RETURN iif( cDialect == "MSSQL", iif( nLen > 4000, "NVARCHAR(MAX)", "NVARCHAR(" + LTrim( Str( nLen ) ) + ")" ), ;
            iif( cDialect == "MYSQL" .AND. nLen > 1000, "TEXT", "VARCHAR(" + LTrim( Str( nLen ) ) + ")" ) )
      ENDIF
   END

   RETURN iif( cDialect == "MSSQL", "NVARCHAR(MAX)", iif( cDialect == "MYSQL", "LONGTEXT", "TEXT" ) )

STATIC FUNCTION SqlRow( aCols, cDialect )

   LOCAL cLine := "(", hCol

   FOR EACH hCol IN aCols
      cLine += iif( HB_EnumIndex() == 1, "", ", " ) + SqlValue( Eval( hCol[ "block" ] ), hCol, cDialect )
   NEXT

   RETURN cLine + ")"

STATIC FUNCTION SqlValue( xValue, hCol, cDialect )

   LOCAL cType := ValType( xValue )

   DO CASE
   CASE cType == "N" .AND. hCol[ "type" ] == "N"
      RETURN PlainNumber( xValue, hCol[ "dec" ] )
   CASE cType == "L" .AND. hCol[ "type" ] == "L"
      RETURN iif( cDialect == "MSSQL", iif( xValue, "1", "0" ), iif( xValue, "TRUE", "FALSE" ) )
   CASE cType == "D"
      /* YYYYMMDD is what SQL Server understands in every language. */
      RETURN iif( Empty( xValue ), "NULL", "'" + iif( cDialect == "MSSQL", DToS( xValue ), IsoDate( xValue ) ) + "'" )
   CASE cType == "T"
      RETURN iif( Empty( xValue ), "NULL", "'" + IsoStamp( xValue, iif( cDialect == "MSSQL", "T", " " ) ) + "'" )
   CASE cType == "U"
      RETURN "NULL"
   CASE cType == "N"
      /* A number in a memo field. */
      xValue := PlainNumber( xValue, 0 )
   ENDCASE
   xValue := StrTran( StrTran( RTrim( DbuText( xValue ) ), Chr( 0 ) ), "'", "''" )
   IF cDialect == "MYSQL"
      xValue := StrTran( xValue, "\", "\\" )
   ENDIF

   RETURN iif( cDialect == "MSSQL", "N'", "'" ) + hb_StrToUTF8( xValue ) + "'"

/* ------------------------------------------------------------------ */
/* XLSX                                                                */
/* ------------------------------------------------------------------ */

/* The styles of the cells: 0 plain, 1 heading, 2 date, 3 date and time,
   4 whole number, 5 to 14 numbers with 1 to 10 decimals. */
STATIC FUNCTION StyleOf( hCol )

   SWITCH hCol[ "type" ]
   CASE "D"
      RETURN 2
   CASE "T"
      RETURN 3
   CASE "N"
      RETURN 4 + Min( 10, hCol[ "dec" ] )
   END

   RETURN 0

#define XML_HEAD   '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>' + Chr( 10 )
#define XML_MAIN   'xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"'
#define XML_REL    "http://schemas.openxmlformats.org/officeDocument/2006/relationships"

STATIC FUNCTION Sheet( hOut, hOpt )

   LOCAL aCols := hOpt[ "columns" ], hCol, nRow := 1, cLine, aNames := {}, aStyles := {}, n, cLast

   FOR n := 1 TO Len( aCols )
      AAdd( aNames, ColumnName( n ) )
      AAdd( aStyles, LTrim( Str( StyleOf( aCols[ n ] ) ) ) )
   NEXT
   cLast := ATail( aNames )
   Put( hOut, XML_HEAD + "<worksheet " + XML_MAIN + '><sheetViews><sheetView workbookViewId="0"><pane ySplit="1" topLeftCell="A2" activePane="bottomLeft" state="frozen"/></sheetView></sheetViews><cols>' )
   FOR EACH hCol IN aCols
      n := HB_EnumIndex()
      Put( hOut, '<col min="' + LTrim( Str( n ) ) + '" max="' + LTrim( Str( n ) ) + '" width="' + ;
         LTrim( Str( Min( 60, Max( Len( hCol[ "head" ] ) + 4, iif( hCol[ "field" ] == "M", 40, iif( hCol[ "type" ] == "T", 20, iif( hCol[ "type" ] == "D", 11, hCol[ "len" ] ) ) ) + 2 ) ) ) ) + '" customWidth="1"/>' )
   NEXT
   cLine := '</cols><sheetData><row r="1">'
   FOR EACH hCol IN aCols
      cLine += '<c r="' + aNames[ HB_EnumIndex() ] + '1" s="1" t="inlineStr"><is><t>' + Markup( hCol[ "head" ] ) + "</t></is></c>"
   NEXT
   Put( hOut, cLine + "</row>" )
   RtWalk( hOpt[ "scope" ], {|| Put( hOut, SheetRow( ++nRow, aCols, aNames, aStyles ) ) }, hOpt[ "progress" ] )
   Put( hOut, '</sheetData><autoFilter ref="A1:' + cLast + LTrim( Str( nRow ) ) + '"/></worksheet>' )

   RETURN nRow - 1

STATIC FUNCTION ColumnName( nCol )

   LOCAL cName := ""

   DO WHILE nCol > 0
      cName := Chr( 65 + ( nCol - 1 ) % 26 ) + cName
      nCol := Int( ( nCol - 1 ) / 26 )
   ENDDO

   RETURN cName

STATIC FUNCTION SheetRow( nRow, aCols, aNames, aStyles )

   LOCAL cRow := LTrim( Str( nRow ) ), cLine := '<row r="' + cRow + '">', hCol, xValue, cType, n, cCell

   IF nRow > SHEET_ROWS
      CmdFail( "An Excel sheet has at most " + LTrim( Str( SHEET_ROWS ) ) + " rows. Limit the records by a condition." )
   ENDIF
   FOR EACH hCol IN aCols
      n := HB_EnumIndex()
      xValue := Eval( hCol[ "block" ] )
      cType := ValType( xValue )
      cCell := '<c r="' + aNames[ n ] + cRow + '"'
      DO CASE
      CASE cType == "N"
         cLine += cCell + ' s="' + aStyles[ n ] + '"><v>' + PlainNumber( xValue, 0 ) + "</v></c>"
      CASE cType == "L"
         cLine += cCell + ' t="b"><v>' + iif( xValue, "1", "0" ) + "</v></c>"
      CASE cType $ "DT" .AND. Empty( xValue )
      CASE cType == "D" .AND. xValue >= SToD( "19000301" )
         cLine += cCell + ' s="2"><v>' + LTrim( Str( xValue - SToD( "18991230" ) ) ) + "</v></c>"
      CASE cType == "T" .AND. IsoStamp( xValue, " " ) >= "1900-03-01"
         cLine += cCell + ' s="3"><v>' + StampNumber( xValue ) + "</v></c>"
      OTHERWISE
         /* Excel counts days wrong before March 1900: older dates as texts. */
         xValue := RtPretty( xValue )
         IF ! xValue == ""
            cLine += cCell + ' t="inlineStr"><is><t xml:space="preserve">' + Markup( Left( xValue, SHEET_TEXT ) ) + "</t></is></c>"
         ENDIF
      ENDCASE
   NEXT

   RETURN cLine + "</row>"

/* Days since 1899-12-30 with the time as a part of the day. */
STATIC FUNCTION StampNumber( tValue )

   LOCAL cText := IsoStamp( tValue, " " ), nDays, nSeconds

   nDays := SToD( Left( cText, 4 ) + SubStr( cText, 6, 2 ) + SubStr( cText, 9, 2 ) ) - SToD( "18991230" )
   nSeconds := Val( SubStr( cText, 12, 2 ) ) * 3600 + Val( SubStr( cText, 15, 2 ) ) * 60 + Val( SubStr( cText, 18 ) )

   RETURN LTrim( Str( nDays + nSeconds / 86400, 30, 10 ) )

/* The parts of a workbook around the sheet, packed together. */
STATIC PROCEDURE Workbook( cFile, cSheet, hOpt )

   LOCAL cFormats := "", cStyles := "", n, cName := hOpt[ "title" ], c, cSheets

   /* What the name of a sheet cannot have. */
   FOR EACH c IN { ":", "\", "/", "?", "*", "[", "]", "'" }
      cName := StrTran( cName, c, " " )
   NEXT
   cName := AllTrim( Left( AllTrim( cName ), 31 ) )
   cName := iif( cName == "", "List1", cName )
   FOR n := 1 TO 10
      cFormats += '<numFmt numFmtId="' + LTrim( Str( 164 + n ) ) + '" formatCode="#,##0.' + Replicate( "0", n ) + '"/>'
      cStyles += '<xf numFmtId="' + LTrim( Str( 164 + n ) ) + '" fontId="0" fillId="0" borderId="0" xfId="0" applyNumberFormat="1"/>'
   NEXT
   cSheets := '<sheets><sheet name="' + Markup( cName ) + '" sheetId="1" r:id="rId1"/></sheets>'
   RtZip( cFile, { ;
      { "[Content_Types].xml", XML_HEAD + '<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">' + ;
         '<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/>' + ;
         '<Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/>' + ;
         '<Override PartName="/xl/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml"/>' + ;
         '<Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/></Types>' }, ;
      { "_rels/.rels", XML_HEAD + '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">' + ;
         '<Relationship Id="rId1" Type="' + XML_REL + '/officeDocument" Target="xl/workbook.xml"/></Relationships>' }, ;
      { "xl/workbook.xml", XML_HEAD + "<workbook " + XML_MAIN + ' xmlns:r="' + XML_REL + '">' + cSheets + "</workbook>" }, ;
      { "xl/_rels/workbook.xml.rels", XML_HEAD + '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">' + ;
         '<Relationship Id="rId1" Type="' + XML_REL + '/worksheet" Target="worksheets/sheet1.xml"/>' + ;
         '<Relationship Id="rId2" Type="' + XML_REL + '/styles" Target="styles.xml"/></Relationships>' }, ;
      { "xl/styles.xml", XML_HEAD + "<styleSheet " + XML_MAIN + '><numFmts count="11"><numFmt numFmtId="164" formatCode="d.m.yyyy h:mm:ss"/>' + cFormats + "</numFmts>" + ;
         '<fonts count="2"><font><sz val="11"/><name val="Calibri"/></font><font><b/><sz val="11"/><name val="Calibri"/></font></fonts>' + ;
         '<fills count="3"><fill><patternFill patternType="none"/></fill><fill><patternFill patternType="gray125"/></fill>' + ;
         '<fill><patternFill patternType="solid"><fgColor rgb="FFE9EDF1"/><bgColor indexed="64"/></patternFill></fill></fills>' + ;
         '<borders count="1"><border><left/><right/><top/><bottom/><diagonal/></border></borders>' + ;
         '<cellStyleXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/></cellStyleXfs>' + ;
         '<cellXfs count="15"><xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/>' + ;
         '<xf numFmtId="0" fontId="1" fillId="2" borderId="0" xfId="0" applyFont="1" applyFill="1"/>' + ;
         '<xf numFmtId="14" fontId="0" fillId="0" borderId="0" xfId="0" applyNumberFormat="1"/>' + ;
         '<xf numFmtId="164" fontId="0" fillId="0" borderId="0" xfId="0" applyNumberFormat="1"/>' + ;
         '<xf numFmtId="1" fontId="0" fillId="0" borderId="0" xfId="0" applyNumberFormat="1"/>' + cStyles + "</cellXfs>" + ;
         '<cellStyles count="1"><cellStyle name="Normal" xfId="0" builtinId="0"/></cellStyles></styleSheet>' }, ;
      { "xl/worksheets/sheet1.xml", hb_MemoRead( cSheet ) } } )

   RETURN

/* ------------------------------------------------------------------ */
/* ZIP                                                                 */
/* ------------------------------------------------------------------ */

/* Writes a ZIP file of texts: { { name, content } }. */
PROCEDURE RtZip( cFile, aParts )

   LOCAL nHandle := FCreate( cFile ), aPart, cPacked, cHead, cIndex := "", nAt := 0, cTime := Time(), nTime, nDay, cEnd

   IF nHandle == F_ERROR
      DbuRaise( "Cannot create " + cFile, cFile, FError() )
   ENDIF
   nTime := Val( Left( cTime, 2 ) ) * 2048 + Val( SubStr( cTime, 4, 2 ) ) * 32 + Int( Val( SubStr( cTime, 7, 2 ) ) / 2 )
   nDay := ( Year( Date() ) - 1980 ) * 512 + Month( Date() ) * 32 + Day( Date() )
   TRY
      FOR EACH aPart IN aParts
         /* Zlib puts two bytes before the packed data and four behind. */
         cPacked := hb_ZCompress( aPart[ 2 ] )
         cPacked := SubStr( cPacked, 3, Len( cPacked ) - 6 )
         cHead := Bytes( 20, 2 ) + Bytes( 0, 2 ) + Bytes( 8, 2 ) + Bytes( nTime, 2 ) + Bytes( nDay, 2 ) + Bytes( hb_CRC32( aPart[ 2 ] ), 4 ) + ;
            Bytes( Len( cPacked ), 4 ) + Bytes( Len( aPart[ 2 ] ), 4 ) + Bytes( Len( aPart[ 1 ] ), 2 ) + Bytes( 0, 2 )
         cIndex += "PK" + Chr( 1 ) + Chr( 2 ) + Bytes( 20, 2 ) + cHead + Bytes( 0, 2 ) + Bytes( 0, 2 ) + Bytes( 0, 2 ) + Bytes( 0, 4 ) + Bytes( nAt, 4 ) + aPart[ 1 ]
         cHead := "PK" + Chr( 3 ) + Chr( 4 ) + cHead + aPart[ 1 ]
         ZipWrite( nHandle, cHead, cFile )
         ZipWrite( nHandle, cPacked, cFile )
         nAt += Len( cHead ) + Len( cPacked )
      NEXT
      cEnd := "PK" + Chr( 5 ) + Chr( 6 ) + Bytes( 0, 4 ) + Bytes( Len( aParts ), 2 ) + Bytes( Len( aParts ), 2 ) + Bytes( Len( cIndex ), 4 ) + Bytes( nAt, 4 ) + Bytes( 0, 2 )
      ZipWrite( nHandle, cIndex + cEnd, cFile )
   FINALLY
      FClose( nHandle )
   END

   RETURN

STATIC PROCEDURE ZipWrite( nHandle, cText, cFile )

   IF FWrite( nHandle, cText ) != Len( cText )
      DbuRaise( "Cannot write " + cFile, cFile, FError() )
   ENDIF

   RETURN

/* A number as bytes, the lowest one first. */
STATIC FUNCTION Bytes( nValue, nCount )

   LOCAL cOut := "", n

   IF nValue < 0
      nValue += 4294967296
   ENDIF
   FOR n := 1 TO nCount
      cOut += Chr( nValue % 256 )
      nValue := Int( nValue / 256 )
   NEXT

   RETURN cOut
