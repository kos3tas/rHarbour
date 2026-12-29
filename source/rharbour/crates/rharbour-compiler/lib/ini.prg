/*
 * Configuration files .ini: hb_ini*() of Harbour (behaviour of
 * src/rtl/hbini.prg) and HB_ReadIni(), HB_WriteIni() and
 * HB_SetIniComment() of xHarbour (source/rtl/hbini.prg).
 *
 * A file becomes a hash of sections; the lines before the first section go
 * to the section "MAIN", or right to the hash without lAutoMain.
 */

#include "fileio.ch"

/* Regular expressions of a comment line and of a comment inside of a line. */
STATIC s_cLineComment := ";"
STATIC s_cHalfLineComment := "#"

/* ------------------------------- Harbour -------------------------------- */

PROCEDURE hb_iniSetComment( cLine, cHalfLine )

   IF HB_ISSTRING( cLine )
      s_cLineComment := cLine
   ENDIF
   IF HB_ISSTRING( cHalfLine )
      s_cHalfLineComment := cHalfLine
   ENDIF

   RETURN

FUNCTION hb_iniNew( lAutoMain )

   RETURN NewIni( .T., .T., hb_defaultValue( lAutoMain, .T. ) )

/* The file, or the first one that can be read from a list separated as the
   system separates paths. */
FUNCTION hb_iniRead( cFiles, lKeyCaseSens, cSplitters, lAutoMain )

   LOCAL cText := iif( HB_ISSTRING( cFiles ), ReadFirst( cFiles, hb_osPathListSeparator() ), NIL )

   RETURN hb_iniReadStr( cText, lKeyCaseSens, cSplitters, lAutoMain )

FUNCTION hb_iniReadStr( cText, lKeyCaseSens, cSplitters, lAutoMain )

   LOCAL hIni

   lKeyCaseSens := hb_defaultValue( lKeyCaseSens, .T. )
   hIni := NewIni( .T., lKeyCaseSens, hb_defaultValue( lAutoMain, .T. ) )
   IF HB_ISSTRING( cText )
      ParseIni( hIni, cText, lKeyCaseSens, hb_defaultValue( cSplitters, "=" ), ;
         hb_osPathListSeparator() )
   ENDIF

   RETURN hIni

/* xFile is a name or an open handle. */
FUNCTION hb_iniWrite( xFile, hIni, cBegin, cEnd, lAutoMain )

   LOCAL cText := hb_iniWriteStr( hIni, cBegin, cEnd, lAutoMain )

   IF cText == NIL
      RETURN .F.
   ENDIF

   RETURN SaveIni( xFile, cText )

/* The text of a file; NIL for an empty one. */
FUNCTION hb_iniWriteStr( hIni, cBegin, cEnd, lAutoMain )

   LOCAL cText

   IF ! HB_ISHASH( hIni )
      RETURN NIL
   ENDIF
   cText := IniText( hIni, cBegin, cEnd, ;
      hb_defaultValue( lAutoMain, .T. ) .AND. hb_HHasKey( hIni, "MAIN" ), "=", {| x | hb_CStr( x ) } )

   RETURN iif( cText == "", NIL, cText )

/* ------------------------------- xHarbour ------------------------------- */

PROCEDURE HB_SetIniComment( cLine, cHalfLine )

   hb_iniSetComment( cLine, cHalfLine )

   RETURN

/* As hb_iniRead(), with ";" between the files, "=" and ":" after a key and
   NIL when no file can be read. */
FUNCTION HB_ReadIni( cFiles, lKeyCaseSens, cSplitters, lAutoMain )

   LOCAL cText := ReadFirst( cFiles, ";" )
   LOCAL hIni

   IF cText == NIL
      RETURN NIL
   ENDIF
   lKeyCaseSens := hb_defaultValue( lKeyCaseSens, .T. )
   hIni := NewIni( .F., .T., hb_defaultValue( lAutoMain, .T. ) )
   ParseIni( hIni, cText, lKeyCaseSens, hb_defaultValue( cSplitters, "=|:" ), ";" )

   RETURN hIni

/* As hb_iniWrite(); the keys of the main section are written "key = value". */
FUNCTION HB_WriteIni( xFile, hIni, cBegin, cEnd, lAutoMain )

   RETURN SaveIni( xFile, IniText( hIni, cBegin, cEnd, hb_defaultValue( lAutoMain, .T. ), ;
      " = ", {| x | CStr( x ) } ) )

/* -------------------------------- common -------------------------------- */

STATIC FUNCTION NewIni( lKeepOrder, lCaseMatch, lAutoMain )

   LOCAL hIni := { => }

   hb_HKeepOrder( hIni, lKeepOrder )
   hb_HCaseMatch( hIni, lCaseMatch )
   IF lAutoMain
      hIni[ "MAIN" ] := { => }
      hb_HKeepOrder( hIni[ "MAIN" ], lKeepOrder )
   ENDIF

   RETURN hIni

STATIC FUNCTION ReadFirst( cFiles, cSeparator )

   LOCAL cFile, nHandle

   FOR EACH cFile IN hb_ATokens( cFiles, cSeparator )
      IF ! Empty( cFile ) .AND. hb_FileExists( cFile ) .AND. ;
         ( nHandle := FOpen( cFile, FO_READ + FO_SHARED ) ) != F_ERROR
         FClose( nHandle )
         RETURN hb_MemoRead( cFile )
      ENDIF
   NEXT

   RETURN NIL

STATIC PROCEDURE ParseIni( hIni, cText, lKeyCaseSens, cSplitters, cSeparator )

   LOCAL reComment := hb_regexComp( s_cHalfLineComment + "|^[ \t]*" + s_cLineComment )
   LOCAL reSplitters := hb_regexComp( cSplitters )
   LOCAL reInclude := hb_regexComp( "include (.*)" )
   LOCAL reSection := hb_regexComp( "[[](.*)[]]" )
   LOCAL hSection := hb_HGetDef( hIni, "MAIN", hIni )
   LOCAL aLines := hb_ATokens( cText, .T. )
   LOCAL cLine := "", cName, cPart, aFound, nLine

   FOR nLine := 1 TO Len( aLines )
      cLine += AllTrim( aLines[ nLine ] )

      /* " ||" at the end: the next line goes on. */
      IF Right( cLine, 3 ) == " ||"
         cLine := Left( cLine, Len( cLine ) - 2 )
         IF nLine < Len( aLines )
            LOOP
         ENDIF
      ENDIF

      cPart := cLine
      cLine := ""
      IF ! Empty( cPart ) .AND. ! Empty( aFound := hb_regexSplit( reComment, cPart ) )
         cPart := AllTrim( aFound[ 1 ] )
      ENDIF

      IF Empty( cPart )
         LOOP
      ELSEIF ! Empty( aFound := hb_regex( reInclude, cPart ) )
         IF ! Empty( aFound[ 2 ] ) .AND. ;
            ( cPart := ReadFirst( AllTrim( aFound[ 2 ] ), cSeparator ) ) != NIL
            ParseIni( hIni, cPart, lKeyCaseSens, cSplitters, cSeparator )
         ENDIF
      ELSEIF ! Empty( aFound := hb_regex( reSection, cPart ) )
         IF ! Empty( cName := AllTrim( aFound[ 2 ] ) )
            hSection := { => }
            hb_HKeepOrder( hSection, hb_HKeepOrder( hIni ) )
            hIni[ iif( lKeyCaseSens, cName, Upper( cName ) ) ] := hSection
         ENDIF
      ELSEIF Len( aFound := hb_regexSplit( reSplitters, cPart, , , 2 ) ) > 1
         cName := AllTrim( aFound[ 1 ] )
         hSection[ iif( lKeyCaseSens, cName, Upper( cName ) ) ] := AllTrim( aFound[ 2 ] )
      ENDIF
   NEXT

   RETURN

STATIC FUNCTION IniText( hIni, cBegin, cEnd, lAutoMain, cEqual, bText )

   LOCAL cText := "", cEol := hb_eol(), xValue, cKey

   IF HB_ISSTRING( cBegin ) .AND. ! Empty( cBegin )
      cText += cBegin + cEol
   ENDIF

   FOR EACH xValue IN iif( lAutoMain, hIni[ "MAIN" ], hIni )
      IF lAutoMain .OR. ! HB_ISHASH( xValue )
         cText += Eval( bText, xValue:__enumKey() ) + cEqual + Eval( bText, xValue ) + cEol
      ENDIF
   NEXT

   FOR EACH xValue IN hIni
      cKey := xValue:__enumKey()
      IF iif( lAutoMain, ! cKey == "MAIN", HB_ISHASH( xValue ) )
         cText += cEol + "[" + Eval( bText, cKey ) + "]" + cEol + SectionText( xValue, cEol, bText )
      ENDIF
   NEXT

   IF HB_ISSTRING( cEnd ) .AND. ! Empty( cEnd )
      cText += cEnd + cEol
   ENDIF

   RETURN cText

STATIC FUNCTION SectionText( hSection, cEol, bText )

   LOCAL cText := "", xValue

   FOR EACH xValue IN hSection
      cText += Eval( bText, xValue:__enumKey() ) + "=" + Eval( bText, xValue ) + cEol
   NEXT

   RETURN cText

STATIC FUNCTION SaveIni( xFile, cText )

   LOCAL nHandle, lDone

   IF HB_ISNUMERIC( xFile )
      RETURN FWrite( xFile, cText ) == Len( cText )
   ELSEIF ! HB_ISSTRING( xFile ) .OR. ( nHandle := FCreate( xFile ) ) == F_ERROR
      RETURN .F.
   ENDIF
   lDone := FWrite( nHandle, cText ) == Len( cText )

   RETURN FClose( nHandle ) .AND. lDone
