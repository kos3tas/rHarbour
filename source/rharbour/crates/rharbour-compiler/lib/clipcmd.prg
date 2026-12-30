/*
 * Commands of Clipper 5 written in PRG: TEXT TO FILE/PRINTER, DIR, TYPE,
 * LIST/DISPLAY, ADir() and the help key (F1 runs HELP()).
 * After the behaviour of Clipper and xHarbour (`rtl/text.prg`,
 * `dircmd.prg`, `typefile.prg`, `adir.prg`, `rdd/dblist.prg`,
 * `vm/harbinit.prg`); the code is rHarbour's own.
 */

#include "common.ch"
#include "set.ch"
#include "fileio.ch"
#include "directry.ch"
#include "dbstruct.ch"
#include "error.ch"
#include "inkey.ch"

/* The SETs that TEXT TO FILE/PRINTER changes, as a stack for nested use. */
STATIC s_aText := {}

/* TEXT TO FILE <f> and TEXT TO PRINTER: the lines go to SET EXTRA (the
   file) or to the printer until ENDTEXT. */
PROCEDURE __TextSave( cFile )

   IF cFile == "PRINTER"
      AAdd( s_aText, { cFile, Set( _SET_PRINTER, .T. ) } )
   ELSE
      AAdd( s_aText, { cFile, Set( _SET_EXTRA, .T. ), Set( _SET_EXTRAFILE, cFile ) } )
   ENDIF

   RETURN

PROCEDURE __TextRestore()

   LOCAL aSaved

   IF Empty( s_aText )
      RETURN
   ENDIF
   aSaved := ATail( s_aText )
   ASize( s_aText, Len( s_aText ) - 1 )
   IF aSaved[ 1 ] == "PRINTER"
      Set( _SET_PRINTER, aSaved[ 2 ] )
   ELSE
      Set( _SET_EXTRAFILE, aSaved[ 3 ] )
      Set( _SET_EXTRA, aSaved[ 2 ] )
   ENDIF

   RETURN

/* The SET DEFAULT directory for a file name without one. */
STATIC FUNCTION WithDefault( cMask )

   LOCAL cPath, cName, cExt

   hb_FNameSplit( cMask, @cPath, @cName, @cExt )
   IF Empty( cPath )
      RETURN hb_FNameMerge( Set( _SET_DEFAULT ), cName, cExt )
   ENDIF

   RETURN cMask

/* DIR [<mask>]: without a mask the tables (.dbf) with their records, last
   update and size; with one the files, their size and date. */
PROCEDURE __Dir( cMask )

   IF Empty( cMask )
      QOut( NationMsg( 1 ) )
      AEval( Directory( hb_FNameMerge( Set( _SET_DEFAULT ), "*", ".dbf" ) ), ;
         {| aFile | DirTable( aFile ) } )
   ELSE
      AEval( Directory( WithDefault( LTrim( cMask ) ) ), {| aFile | DirFile( aFile ) } )
   ENDIF
   QOut()

   RETURN

STATIC PROCEDURE DirTable( aFile )

   LOCAL nHandle, cHeader := Space( 8 ), nRecords := 0, dUpdate := SToD( "" )

   nHandle := FOpen( hb_FNameMerge( Set( _SET_DEFAULT ), aFile[ F_NAME ] ) )
   IF nHandle != F_ERROR
      IF FRead( nHandle, @cHeader, 8 ) == 8 .AND. ;
            AScan( { 0x03, 0x06, 0x30, 0x31, 0x83, 0x86, 0xE5, 0xE6, 0xF5, 0xF6 }, ;
            Asc( cHeader ) ) > 0
         nRecords := Bin2L( SubStr( cHeader, 5, 4 ) )
         dUpdate := SToD( StrZero( Asc( SubStr( cHeader, 2, 1 ) ) + 1900, 4 ) + ;
            StrZero( Asc( SubStr( cHeader, 3, 1 ) ), 2 ) + ;
            StrZero( Asc( SubStr( cHeader, 4, 1 ) ), 2 ) )
      ENDIF
      FClose( nHandle )
   ENDIF
   QOut( PadR( aFile[ F_NAME ], 21 ) + Str( nRecords, 12 ) + "    " + ;
      DToC( dUpdate ) + Str( aFile[ F_SIZE ], 12 ) )

   RETURN

STATIC PROCEDURE DirFile( aFile )

   LOCAL cName, cExt

   hb_FNameSplit( aFile[ F_NAME ], NIL, @cName, @cExt )
   QOut( PadR( cName + cExt, 21 ) + " " + Str( aFile[ F_SIZE ], 12 ) + "  " + ;
      DToC( aFile[ F_DATE ] ) )

   RETURN

/* TYPE <file> [TO PRINTER]: the file as it is, from a new line. A name
   without a directory is looked for in SET DEFAULT and SET PATH. */
PROCEDURE __TypeFile( cFile, lPrint )

   LOCAL nHandle, cBuffer, nRead, oError, xAction, nTries := 0
   LOCAL cDevice, lPrinter, aDirs, cDir, cName, cExt, cFound

   IF ! HB_ISSTRING( cFile )
      oError := ErrorNew()
      oError:severity := ES_ERROR
      oError:genCode := EG_ARG
      oError:subSystem := "BASE"
      oError:subCode := 2009
      oError:description := hb_langErrMsg( EG_ARG )
      oError:operation := "__TYPEFILE"
      Eval( ErrorBlock(), oError )
      RETURN
   ENDIF
   hb_Default( @lPrint, .F. )

   hb_FNameSplit( cFile, @cDir, @cName, @cExt )
   IF Empty( cDir )
      aDirs := { Set( _SET_DEFAULT ) }
      AEval( hb_ATokens( StrTran( Set( _SET_PATH ), ",", ";" ), ";" ), ;
         {| c | iif( Empty( c ), NIL, AAdd( aDirs, AllTrim( c ) ) ) } )
      FOR EACH cDir IN aDirs
         cFound := hb_FNameMerge( cDir, cName, cExt )
         IF File( cFound )
            cFile := cFound
            EXIT
         ENDIF
      NEXT
   ENDIF

   DO WHILE ( nHandle := FOpen( cFile, FO_READ + FO_SHARED ) ) == F_ERROR
      oError := ErrorNew()
      oError:severity := ES_ERROR
      oError:genCode := EG_OPEN
      oError:subSystem := "BASE"
      oError:subCode := 2011
      oError:description := hb_langErrMsg( EG_OPEN )
      oError:filename := cFile
      oError:canDefault := .T.
      oError:canRetry := .T.
      oError:osCode := FError()
      oError:tries := ++nTries
      xAction := Eval( ErrorBlock(), oError )
      IF ! HB_ISLOGICAL( xAction ) .OR. ! xAction
         RETURN
      ENDIF
   ENDDO

   IF lPrint
      cDevice := Set( _SET_DEVICE, "PRINTER" )
      lPrinter := Set( _SET_PRINTER, .T. )
   ENDIF
   QOut()
   cBuffer := Space( 4096 )
   DO WHILE ( nRead := FRead( nHandle, @cBuffer, 4096 ) ) > 0
      QQOut( Left( cBuffer, nRead ) )
   ENDDO
   FClose( nHandle )
   IF lPrint
      Set( _SET_DEVICE, cDevice )
      Set( _SET_PRINTER, lPrinter )
   ENDIF

   RETURN

/* ADir( [cMask], [aName], [aSize], [aDate], [aTime], [aAttr] ): fills the
   arrays as far as they are long; returns the number of files. With
   aAttr the hidden and system files and the directories count too. */
FUNCTION ADir( cMask, aName, aSize, aDate, aTime, aAttr )

   LOCAL aDir, nFile, aFile

   IF ! HB_ISSTRING( cMask )
      RETURN 0
   ENDIF
   cMask := WithDefault( cMask )
   IF HB_ISARRAY( aAttr )
      aDir := Directory( cMask, "HSD" )
   ELSE
      aDir := Directory( cMask )
   ENDIF
   FOR nFile := 1 TO Len( aDir )
      aFile := aDir[ nFile ]
      IF HB_ISARRAY( aName ) .AND. Len( aName ) >= nFile
         aName[ nFile ] := aFile[ F_NAME ]
      ENDIF
      IF HB_ISARRAY( aSize ) .AND. Len( aSize ) >= nFile
         aSize[ nFile ] := aFile[ F_SIZE ]
      ENDIF
      IF HB_ISARRAY( aDate ) .AND. Len( aDate ) >= nFile
         aDate[ nFile ] := aFile[ F_DATE ]
      ENDIF
      IF HB_ISARRAY( aTime ) .AND. Len( aTime ) >= nFile
         aTime[ nFile ] := aFile[ F_TIME ]
      ENDIF
      IF HB_ISARRAY( aAttr ) .AND. Len( aAttr ) >= nFile
         aAttr[ nFile ] := aFile[ F_ATTR ]
      ENDIF
   NEXT

   RETURN Len( aDir )

/* LIST and DISPLAY: the record number (not with OFF), "*" for a deleted
   record and the values. */
PROCEDURE __dbList( lOff, abEval, lAll, bFor, bWhile, nNext, nRecord, lRest, ;
      lToPrint, cToFile )

   LOCAL bOut, lPrinter, lExtra, cExtraFile, oError, lError := .F.
   LOCAL cPath, cName, cExt, nItem

   IF ! HB_ISARRAY( abEval )
      abEval := {}
   ENDIF
   FOR nItem := 1 TO Len( abEval )
      IF HB_ISSTRING( abEval[ nItem ] )
         abEval[ nItem ] := &( "{||" + abEval[ nItem ] + "}" )
      ENDIF
   NEXT

   IF ! Empty( lOff )
      bOut := {|| QOut( iif( Deleted(), "*", " " ) ), ;
         AEval( abEval, {| b | QQOut( Eval( b ), "" ) } ) }
   ELSE
      bOut := {|| QOut( Str( RecNo(), 7 ), iif( Deleted(), "*", " " ) ), ;
         AEval( abEval, {| b | QQOut( Eval( b ), "" ) } ) }
   ENDIF

   IF ! Empty( lToPrint )
      lPrinter := Set( _SET_PRINTER, .T. )
   ENDIF
   IF ! Empty( cToFile )
      hb_FNameSplit( cToFile, @cPath, @cName, @cExt )
      IF Empty( cExt ) .AND. Set( _SET_DEFEXTENSIONS )
         cExt := ".txt"
      ENDIF
      lExtra := Set( _SET_EXTRA, .T. )
      cExtraFile := Set( _SET_EXTRAFILE, hb_FNameMerge( cPath, cName, cExt ) )
   ENDIF

   BEGIN SEQUENCE
      IF Empty( lAll ) .AND. Empty( bFor ) .AND. Empty( bWhile ) .AND. ;
            Empty( nNext ) .AND. Empty( nRecord ) .AND. Empty( lRest )
         Eval( bOut )
      ELSE
         dbEval( bOut, bFor, bWhile, nNext, nRecord, lRest )
      ENDIF
   RECOVER USING oError
      lError := .T.
   END SEQUENCE

   IF ! Empty( lToPrint )
      Set( _SET_PRINTER, lPrinter )
   ENDIF
   IF ! Empty( cToFile )
      Set( _SET_EXTRAFILE, cExtraFile )
      Set( _SET_EXTRA, lExtra )
   ENDIF
   IF lError
      Break( oError )
   ENDIF

   RETURN

/* F1 runs HELP() when the program has one (Clipper sets the key at the
   start). */
PROCEDURE __SetHelpK()

   IF Type( "Help()" ) == "UI"
      SetKey( K_F1, {| p, l, v | __XHelp( p, l, v ) } )
   ENDIF

   RETURN

FUNCTION __XHelp( cProc, nLine, cVar )

   IF Type( "Help()" ) == "UI"
      RETURN Eval( &( "{| p, l, v | Help( p, l, v ) }" ), cProc, nLine, cVar )
   ENDIF

   RETURN NIL

/* hb_macroBlock( cExpression ): a codeblock compiled from the text. */
FUNCTION hb_macroBlock( cExpression )

   IF HB_ISSTRING( cExpression )
      RETURN &( "{||" + cExpression + "}" )
   ENDIF

   RETURN NIL
