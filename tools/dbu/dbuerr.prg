/*
 * dbuerr.prg - the table managers DBU and rTab: what is wrong with a file
 * and the text of an error record for the log. No screen here; tested by
 * tests/golden/dbu_errors.prg. The window is ShowError() in dbuui.prg.
 */

#include "error.ch"
#include "fileio.ch"
#include "dbu.ch"

/* ------------------------------------------------------------------ */
/* Files                                                               */
/* ------------------------------------------------------------------ */

/*
 * Looks into a file without opening it as a table. Returns a hash:
 *    "kind"    what the file is: "missing", "folder", "locked", "empty",
 *              "dbf", "cdx", "ntx", "fpt", "dbt", "xlsx", "zip", "xls",
 *              "pdf", "sqlite", "mdb", "exe", "image", "text", "unknown"
 *    "fault"   for a table: "" or "header", "field", "short", "memo",
 *              "smt" (memos of the SIx drivers)
 *    "size"    size in bytes
 *    "missing" the number of records the file is too short for
 *    "facts"   lines with what was read, for the log
 */
FUNCTION DbuInspect( cFile )

   LOCAL h := { "kind" => "unknown", "fault" => "", "size" => 0, "missing" => 0, "facts" => {} }, nHandle, cHead, nRead

   IF IsDirectory( cFile )
      h[ "kind" ] := "folder"
      RETURN h
   ELSEIF ! File( cFile )
      h[ "kind" ] := "missing"
      RETURN h
   ENDIF
   nHandle := FOpen( cFile, FO_READ + FO_SHARED )
   IF nHandle == F_ERROR
      h[ "kind" ] := "locked"
      AAdd( h[ "facts" ], "open: OS error " + LTrim( Str( FError() ) ) )
      RETURN h
   ENDIF
   h[ "size" ] := FSeek( nHandle, 0, FS_END )
   FSeek( nHandle, 0, FS_SET )
   cHead := Space( 65536 )
   nRead := FRead( nHandle, @cHead, 65536 )
   cHead := Left( cHead, nRead )
   FClose( nHandle )
   AAdd( h[ "facts" ], "size: " + LTrim( Str( h[ "size" ] ) ) + " B" )
   IF cHead == ""
      h[ "kind" ] := "empty"
      RETURN h
   ENDIF
   AAdd( h[ "facts" ], "first bytes: " + HexText( Left( cHead, 16 ) ) )
   h[ "kind" ] := FileKind( cHead, Lower( DbuExt( cFile ) ) )
   IF h[ "kind" ] == "dbf"
      CheckTable( cFile, cHead, h )
   ENDIF

   RETURN h

STATIC FUNCTION HexText( cBytes )

   LOCAL cText := "", n

   FOR n := 1 TO Len( cBytes )
      cText += iif( n > 1, " ", "" ) + PadL( hb_NumToHex( Asc( SubStr( cBytes, n, 1 ) ) ), 2, "0" )
   NEXT

   RETURN cText

STATIC FUNCTION Word( cBytes, nFrom )

   RETURN Asc( SubStr( cBytes, nFrom, 1 ) ) + 256 * Asc( SubStr( cBytes, nFrom + 1, 1 ) )

STATIC FUNCTION Number4( cBytes, nFrom )

   RETURN Word( cBytes, nFrom ) + 65536 * Word( cBytes, nFrom + 2 )

/* What a file is by its first bytes; cExt decides where they do not. */
STATIC FUNCTION FileKind( cHead, cExt )

   LOCAL nSign := Word( cHead, 1 ), nCount := Word( cHead, 15 )

   /* NTX: a mark and the sizes of an item and a key, which belong together. */
   IF Len( cHead ) >= 1024 .AND. nSign > 0 .AND. nSign < 1024 .AND. nCount > 0 .AND. nCount <= 256 .AND. ;
      Word( cHead, 13 ) == nCount + 8 .AND. Number4( cHead, 5 ) % 1024 == 0
      RETURN "ntx"
   ENDIF

   DO CASE
   CASE Left( cHead, 4 ) == "PK" + Chr( 3 ) + Chr( 4 )
      RETURN iif( "xl/" $ cHead .OR. "[Content_Types].xml" $ cHead, "xlsx", "zip" )
   CASE Left( cHead, 4 ) == Chr( 208 ) + Chr( 207 ) + Chr( 17 ) + Chr( 224 )
      RETURN "xls"
   CASE Left( cHead, 5 ) == "%PDF-"
      RETURN "pdf"
   CASE Left( cHead, 15 ) == "SQLite format 3"
      RETURN "sqlite"
   CASE SubStr( cHead, 5, 15 ) == "Standard Jet DB" .OR. SubStr( cHead, 5, 15 ) == "Standard ACE DB"
      RETURN "mdb"
   CASE Left( cHead, 2 ) == "MZ" .OR. Left( cHead, 4 ) == Chr( 127 ) + "ELF"
      RETURN "exe"
   CASE Left( cHead, 4 ) == Chr( 137 ) + "PNG" .OR. Left( cHead, 3 ) == Chr( 255 ) + Chr( 216 ) + Chr( 255 ) .OR. Left( cHead, 4 ) == "GIF8"
      RETURN "image"
   CASE IsText( Left( cHead, 512 ) )
      RETURN "text"
   CASE IsTableHead( cHead )
      RETURN "dbf"
   ENDCASE

   /* CDX: the root at a block, the compact and compound options. */
   IF Len( cHead ) >= 1024 .AND. Number4( cHead, 1 ) % 512 == 0 .AND. Word( cHead, 13 ) > 0 .AND. Word( cHead, 13 ) <= 240 .AND. ;
      Int( Asc( SubStr( cHead, 15, 1 ) ) / 32 ) % 2 == 1
      RETURN "cdx"
   ENDIF
   IF Len( cHead ) >= 512 .AND. ( cExt == ".fpt" .OR. cExt == ".dbt" )
      RETURN SubStr( cExt, 2 )
   ENDIF

   RETURN "unknown"

STATIC FUNCTION IsText( cBytes )

   LOCAL n, nCode

   FOR n := 1 TO Len( cBytes )
      nCode := Asc( SubStr( cBytes, n, 1 ) )
      IF nCode < 32 .AND. nCode != 9 .AND. nCode != 10 .AND. nCode != 13
         RETURN .F.
      ENDIF
   NEXT

   RETURN .T.

/* The versions of a DBF header (byte 0) in use. */
STATIC FUNCTION IsTableHead( cHead )

   LOCAL nVersion := Asc( cHead )

   IF AScan( { 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x30, 0x31, 0x32, 0x43, 0x63, 0x7B, 0x83, 0x87, 0x8B, 0x8E, 0xCB, 0xE5, 0xE6, 0xF5, 0xFB }, nVersion ) == 0
      RETURN .F.
   ENDIF

   /* The month and the day of the last change. */
   RETURN Asc( SubStr( cHead, 3, 1 ) ) <= 12 .AND. Asc( SubStr( cHead, 4, 1 ) ) <= 31

STATIC PROCEDURE CheckTable( cFile, cHead, h )

   LOCAL nVersion := Asc( cHead ), nRecords := Number4( cHead, 5 ), nHeader := Word( cHead, 9 ), nRecord := Word( cHead, 11 )
   LOCAL nPos, cType, nSum := 1, cName, nLen, lMemo := .F., nWhole

   AAdd( h[ "facts" ], "table: version 0x" + PadL( hb_NumToHex( nVersion ), 2, "0" ) + ", records " + LTrim( Str( nRecords ) ) + ;
      ", header " + LTrim( Str( nHeader ) ) + " B, record " + LTrim( Str( nRecord ) ) + " B" )
   IF Len( cHead ) < 32 .OR. nHeader < 33 .OR. nRecord < 1 .OR. nHeader > h[ "size" ]
      h[ "fault" ] := "header"
      RETURN
   ENDIF
   nPos := 33
   DO WHILE nPos + 31 <= Min( nHeader, Len( cHead ) ) .AND. ! SubStr( cHead, nPos, 1 ) == Chr( 13 )
      cName := SubStr( cHead, nPos, 11 )
      cName := Left( cName, At( Chr( 0 ), cName + Chr( 0 ) ) - 1 )
      cType := SubStr( cHead, nPos + 11, 1 )
      nLen := Asc( SubStr( cHead, nPos + 16, 1 ) )
      IF cType == "C"
         nLen += 256 * Asc( SubStr( cHead, nPos + 17, 1 ) )
      ENDIF
      nSum += nLen
      lMemo := lMemo .OR. cType $ "MPGW"
      IF ! cType $ "CNDLMTIBYF@=+^VPGWQ0" .OR. cName == ""
         h[ "fault" ] := "field"
         AAdd( h[ "facts" ], "field " + LTrim( Str( Int( nPos / 32 ) ) ) + ": name " + HexText( Left( cName, 10 ) ) + ", type " + HexText( cType ) )
         RETURN
      ENDIF
      nPos += 32
   ENDDO
   IF nSum != nRecord
      AAdd( h[ "facts" ], "fields: " + LTrim( Str( nSum ) ) + " B together" )
   ENDIF
   IF nVersion == 0xE5
      h[ "fault" ] := "smt"
      RETURN
   ENDIF
   IF lMemo .AND. ! File( DbuSetExt( cFile, ".fpt" ) ) .AND. ! File( DbuSetExt( cFile, ".dbt" ) )
      h[ "fault" ] := "memo"
      RETURN
   ENDIF
   IF nHeader + nRecords * nRecord > h[ "size" ]
      nWhole := Int( ( h[ "size" ] - nHeader ) / nRecord )
      h[ "fault" ] := "short"
      h[ "missing" ] := nRecords - nWhole
      AAdd( h[ "facts" ], "whole records in the file: " + LTrim( Str( nWhole ) ) )
   ENDIF

   RETURN

/* ------------------------------------------------------------------ */
/* Error records                                                       */
/* ------------------------------------------------------------------ */

/* The lines about an error for the log and the window with details.
   cAction: what the program was doing; aStack: lines of the call stack. */
FUNCTION DbuErrorLines( oError, cAction, aStack )

   LOCAL aLines := {}, hFile, cLine, xArg

   IF ! cAction == ""
      AAdd( aLines, "action:    " + cAction )
   ENDIF
   AAdd( aLines, "error:     " + DbuText( oError:SubSystem ) + "/" + LTrim( Str( oError:SubCode ) ) + " " + DbuText( oError:Description ) + ;
      " (general code " + LTrim( Str( oError:GenCode ) ) + ")" )
   IF ! Empty( oError:Operation )
      AAdd( aLines, "operation: " + DbuText( oError:Operation ) )
   ENDIF
   IF hb_isArray( oError:Args ) .AND. Len( oError:Args ) > 0
      cLine := ""
      FOR EACH xArg IN oError:Args
         cLine += iif( cLine == "", "", ", " ) + ValType( xArg ) + iif( ValType( xArg ) $ "CNDLTM", ":" + Left( DbuText( xArg ), 40 ), "" )
      NEXT
      AAdd( aLines, "arguments: " + cLine )
   ENDIF
   IF ! oError:OsCode == 0
      AAdd( aLines, "OS error:  " + LTrim( Str( oError:OsCode ) ) )
   ENDIF
   IF ! Empty( oError:FileName )
      AAdd( aLines, "file:      " + DbuFullPath( oError:FileName ) )
      hFile := DbuInspect( oError:FileName )
      AAdd( aLines, "looks as:  " + hFile[ "kind" ] + iif( hFile[ "fault" ] == "", "", ", fault: " + hFile[ "fault" ] ) )
      AEval( hFile[ "facts" ], {| c | AAdd( aLines, "   " + c ) } )
   ENDIF
   IF ! Empty( aStack )
      AAdd( aLines, "called from:" )
      AEval( aStack, {| c | AAdd( aLines, "   " + c ) } )
   ENDIF

   RETURN aLines

/* The call stack from a level, one line for a procedure. */
FUNCTION DbuCallStack( nFrom )

   LOCAL aStack := {}

   DO WHILE ! ProcName( nFrom ) == "" .AND. Len( aStack ) < 25
      AAdd( aStack, ProcName( nFrom ) + " (" + LTrim( Str( ProcLine( nFrom ) ) ) + ")" )
      nFrom++
   ENDDO

   RETURN aStack

/* The log grows to this size, then it becomes <name>.old.log. */
#define LOG_LIMIT  1000000

/* Adds lines with the time and a title to a log in UTF-8, the texts come in
   the code page of the program. .F. when the file cannot be written. */
FUNCTION DbuLogWrite( cFile, cTitle, aLines )

   LOCAL nHandle, cText, cOld := DbuSetExt( cFile, ".old.log" ), lOk

   cText := DToS( Date() )
   cText := "=== " + Left( cText, 4 ) + "-" + SubStr( cText, 5, 2 ) + "-" + Right( cText, 2 ) + " " + Time() + "  " + cTitle + CRLF
   AEval( aLines, {| c | cText += c + CRLF } )
   cText := hb_StrToUTF8( cText + CRLF )
   IF File( cFile )
      nHandle := FOpen( cFile, FO_READWRITE + FO_SHARED )
      IF nHandle != F_ERROR .AND. FSeek( nHandle, 0, FS_END ) > LOG_LIMIT
         FClose( nHandle )
         IF File( cOld )
            FErase( cOld )
         ENDIF
         FRename( cFile, cOld )
         nHandle := FCreate( cFile )
      ENDIF
   ELSE
      nHandle := FCreate( cFile )
   ENDIF
   IF nHandle == F_ERROR
      RETURN .F.
   ENDIF
   FSeek( nHandle, 0, FS_END )
   lOk := ( FWrite( nHandle, cText ) == Len( cText ) )
   FClose( nHandle )

   RETURN lOk
