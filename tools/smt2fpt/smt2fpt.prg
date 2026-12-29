/*
 * smt2fpt.prg - the command line of the conversion of SMT memos to FPT.
 */

#include "directry.ch"

REQUEST DBFCDX

PROCEDURE Main( ... )

   LOCAL cArg, aPaths := {}, lTest := .F., lSkip := .F., lDeep := .F., aFiles, aSum := { 0, 0 }, cPath, cFile, lNamed

   FOR EACH cArg IN hb_AParams()
      DO CASE
      CASE Lower( cArg ) == "-n"
         lTest := .T.
      CASE Lower( cArg ) == "-r"
         lDeep := .T.
      CASE Lower( cArg ) == "-i"
         lSkip := .T.
      CASE Left( cArg, 1 ) == "-"
         ? "Unknown option " + cArg
         Usage()
         ErrorLevel( 2 )
         RETURN
      OTHERWISE
         AAdd( aPaths, cArg )
      ENDCASE
   NEXT
   IF Len( aPaths ) == 0
      Usage()
      ErrorLevel( 2 )
      RETURN
   ENDIF

   FOR EACH cPath IN aPaths
      aFiles := {}
      lNamed := ! hb_DirExists( cPath ) .AND. ! ( "*" $ cPath .OR. "?" $ cPath )
      IF lNamed
         AAdd( aFiles, iif( File( cPath ), cPath, cPath + ".dbf" ) )
         IF ! File( aFiles[ 1 ] )
            ? cPath + ": the file does not exist"
            aSum[ 2 ]++
            LOOP
         ENDIF
      ELSE
         Collect( cPath, lDeep, aFiles )
      ENDIF
      FOR EACH cFile IN aFiles
         IF SmtIsTable( cFile )
            Convert( cFile, lTest, lSkip, aSum )
         ELSEIF lNamed
            ? cFile + ": the table has no SMT memos"
            aSum[ 2 ]++
         ENDIF
      NEXT
   NEXT
   ?
   ? iif( lTest, "Tables all right: ", "Tables converted: " ) + LTrim( Str( aSum[ 1 ] ) ) + ", with an error: " + LTrim( Str( aSum[ 2 ] ) )
   ?
   ErrorLevel( iif( aSum[ 2 ] > 0, 1, 0 ) )

   RETURN

STATIC PROCEDURE Convert( cFile, lTest, lSkip, aSum )

   LOCAL hRet, n

   ? cFile + ": "
   hRet := SmtToFpt( cFile, lTest, lSkip )
   IF hRet[ "error" ] == ""
      aSum[ 1 ]++
      ?? iif( lTest, "can be converted", "converted" ) + ", records " + LTrim( Str( hRet[ "records" ] ) ) + ;
         ", memos " + LTrim( Str( hRet[ "memos" ] ) ) + ;
         iif( hRet[ "arrays" ] > 0, " (arrays among them " + LTrim( Str( hRet[ "arrays" ] ) ) + ")", "" )
   ELSE
      aSum[ 2 ]++
      ?? "ERROR, the table is unchanged"
      ? "   " + hRet[ "error" ]
   ENDIF
   IF ! hRet[ "note" ] == ""
      ? "   " + hRet[ "note" ]
   ENDIF
   FOR n := 1 TO Min( 20, Len( hRet[ "bad" ] ) )
      ? "   " + hRet[ "bad" ][ n ] + iif( hRet[ "error" ] == "", iif( lTest, ", will stay empty", ", is empty" ), "" )
   NEXT
   IF Len( hRet[ "bad" ] ) > 20
      ? "   and others, in total " + LTrim( Str( Len( hRet[ "bad" ] ) ) )
   ENDIF

   RETURN

/* The tables of a folder or of a mask. */
STATIC PROCEDURE Collect( cPath, lDeep, aFiles )

   LOCAL cFolder := "", cMask := hb_osFileMask(), aEntry, cName, cExt

   IF hb_DirExists( cPath )
      cFolder := cPath + iif( Right( cPath, 1 ) $ "/\", "", hb_osPathSeparator() )
   ELSE
      hb_FNameSplit( cPath, @cFolder, @cName, @cExt )
      cMask := cName + cExt
   ENDIF
   FOR EACH aEntry IN ASort( Directory( cFolder + cMask ),,, {| a, b | a[ F_NAME ] < b[ F_NAME ] } )
      IF Lower( Right( aEntry[ F_NAME ], 4 ) ) == ".dbf"
         AAdd( aFiles, cFolder + aEntry[ F_NAME ] )
      ENDIF
   NEXT
   IF lDeep
      FOR EACH aEntry IN ASort( Directory( cFolder + hb_osFileMask(), "D" ),,, {| a, b | a[ F_NAME ] < b[ F_NAME ] } )
         IF "D" $ aEntry[ F_ATTR ] .AND. ! aEntry[ F_NAME ] == "." .AND. ! aEntry[ F_NAME ] == ".." .AND. ;
            ! Lower( aEntry[ F_NAME ] ) == SmtBackupName()
            Collect( cFolder + aEntry[ F_NAME ] + iif( cMask == hb_osFileMask(), "", hb_osPathSeparator() + cMask ), .T., aFiles )
         ENDIF
      NEXT
   ENDIF

   RETURN

STATIC PROCEDURE Usage()

   ? "smt2fpt: converts tables with SMT memos (SIXNSX, SIXCDX) to FPT (DBFCDX)"
   ?
   ? "   smt2fpt [options] table.dbf | folder | mask ..."
   ?
   ? "   -n   only checks, changes nothing"
   ? "   -r   subfolders, too"
   ? "   -i   leaves memos that cannot be read empty"
   ?
   ? "The original DBF and SMT files are moved to the subfolder " + SmtBackupName() + "."
   ?

   RETURN
