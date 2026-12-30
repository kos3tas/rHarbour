/*
 * ziparc.prg – ZIP archives in one call: hb_ZipFile(), hb_UnzipFile(),
 * hb_GetFilesInZip() and the rest of the library hbziparc of Harbour and of
 * hbzip of xHarbour (part of the rHarbour library). The work with one
 * archive step by step is in rharbour-runtime/src/rtl/ziparc.rs.
 */
/*
 * SPDX-License-Identifier: GPL-2.0-or-later
 *
 * Parts of this file come from Harbour (contrib/hbziparc/ziparc.prg) and
 * were changed for rHarbour in 2026:
 *
 * Copyright 2008 Viktor Szakats (vszakats.net/harbour)
 * Copyright 2008 Toninho (toninhofwi yahoo.com.br)
 * Copyright 2000-2001 Luiz Rafael Culik <culik@sl.conex.net>
 *
 * They keep the license of Harbour: the GNU GPL version 2 or any later
 * version, with the special exception of the Harbour Project. See the
 * files LICENSE, LICENSE-EXCEPTION and NOTICE.md.
 */

#include "directry.ch"
#include "fileio.ch"
#include "hbmzip.ch"

THREAD STATIC t_nReadBuffer := 32768
THREAD STATIC t_cComment

/* Does nothing, as in Harbour. */
PROCEDURE SetZipReadOnly( lReadOnly )

   HB_SYMBOL_UNUSED( lReadOnly )

   RETURN

/* The comment of the archives hb_ZipFile() makes from now on; NIL for none. */
PROCEDURE hb_SetZipComment( cComment )

   IF cComment == NIL .OR. HB_ISSTRING( cComment )
      t_cComment := cComment
   ENDIF

   RETURN

/* The comment of an archive. */
FUNCTION hb_GetZipComment( cFileName )

   LOCAL hUnzip := hb_unzipOpen( WithExt( cFileName ) )
   LOCAL cComment := ""

   IF ! Empty( hUnzip )
      hb_unzipGlobalInfo( hUnzip,, @cComment )
      hb_unzipClose( hUnzip )
   ENDIF

   RETURN cComment

/* The number of files in an archive. */
FUNCTION hb_GetFileCount( cFileName )

   LOCAL hUnzip := hb_unzipOpen( WithExt( cFileName ) )
   LOCAL nEntries := 0

   IF ! Empty( hUnzip )
      hb_unzipGlobalInfo( hUnzip, @nEntries )
      hb_unzipClose( hUnzip )
   ENDIF

   RETURN nEntries

/* Whether the first file of an archive needs a password. */
FUNCTION hb_ZipWithPassword( cFileName )

   LOCAL hUnzip := hb_unzipOpen( WithExt( cFileName ) )
   LOCAL lCrypted := .F.

   IF ! Empty( hUnzip )
      IF hb_unzipFileFirst( hUnzip ) == UNZ_OK
         hb_unzipFileInfo( hUnzip,,,,,,,,, @lCrypted )
      ENDIF
      hb_unzipClose( hUnzip )
   ENDIF

   RETURN lCrypted

/* The names of the files in an archive, or with lVerbose an array for each:
   { cName, nSize, nMethod, nPacked, nRatio, tTime, cTime, cCRC, nAttr,
   lCrypted, cComment }. */
FUNCTION hb_GetFilesInZip( cFileName, lVerbose )

   LOCAL hUnzip := hb_unzipOpen( WithExt( cFileName ) )
   LOCAL aFiles := {}
   LOCAL nErr, cName, tTime, cTime, nSize, nPacked, nAttr, nMethod, lCrypted, cComment, nCRC, nRatio

   IF Empty( hUnzip )
      RETURN aFiles
   ENDIF

   nErr := hb_unzipFileFirst( hUnzip )
   DO WHILE nErr == UNZ_OK
      cComment := NIL
      hb_unzipFileInfo( hUnzip, @cName, @tTime, @cTime, @nAttr,, @nMethod, @nSize, @nPacked, @lCrypted, @cComment, @nCRC )
      IF hb_defaultValue( lVerbose, .F. )
         nRatio := iif( nSize > 0, Max( 100 - ( ( nPacked * 100 ) / nSize ), 0 ), 0 )
         AAdd( aFiles, { cName, nSize, nMethod, nPacked, nRatio, tTime, cTime, hb_NumToHex( nCRC, 8 ), nAttr, lCrypted, cComment } )
      ELSE
         AAdd( aFiles, cName )
      ENDIF
      nErr := hb_unzipFileNext( hUnzip )
   ENDDO
   hb_unzipClose( hUnzip )

   RETURN aFiles

/* Archives on more disks are not supported: always 0. */
FUNCTION hb_ZipTestPK( cFileName )

   HB_SYMBOL_UNUSED( cFileName )

   RETURN 0

/* Archives on more disks are not supported: always .F. */
FUNCTION hb_SetDiskZip( bBlock )

   HB_SYMBOL_UNUSED( bBlock )

   RETURN .F.

/* Does nothing and returns .F., as in Harbour. */
FUNCTION TransferFromZip( cZipSrc, cZipDst, aFiles )

   HB_SYMBOL_UNUSED( cZipSrc )
   HB_SYMBOL_UNUSED( cZipDst )
   HB_SYMBOL_UNUSED( aFiles )

   RETURN .F.

/* How much hb_ZipFile() and hb_UnzipFile() read at once, up to 32768 bytes;
   the blocks of progress are called as often. */
PROCEDURE hb_SetBuffer( nWriteBuffer, nExtractBuffer, nReadBuffer )

   HB_SYMBOL_UNUSED( nWriteBuffer )
   HB_SYMBOL_UNUSED( nExtractBuffer )

   IF HB_ISNUMERIC( nReadBuffer ) .AND. nReadBuffer >= 1
      t_nReadBuffer := Min( nReadBuffer, 32768 )
   ENDIF

   RETURN

/* hb_ZipFile() with a size of the parts, which is not used. */
FUNCTION hb_ZipFileByTDSpan( cFileName, acFiles, nLevel, bUpdate, lOverwrite, cPassword, nSpanSize, lWithPath, lWithDrive, bProgress, xFullPath, xExclude )

   HB_SYMBOL_UNUSED( nSpanSize )

   RETURN hb_ZipFile( cFileName, acFiles, nLevel, bUpdate, lOverwrite, cPassword, lWithPath, lWithDrive, bProgress, xFullPath, xExclude )

/* The same as hb_ZipFile(). */
FUNCTION hb_ZipFileByPKSpan( ... )
   RETURN hb_ZipFile( ... )

/* Packs files (names or masks) into a new archive, or adds them to one that
   exists; .T. when the archive is written. Harbour has lFullPath before
   acExclude, xHarbour after it; both orders work. */
FUNCTION hb_ZipFile( cFileName, acFiles, nLevel, bUpdate, lOverwrite, cPassword, lWithPath, lWithDrive, bProgress, lFullPath, acExclude )

   LOCAL hZip, hHandle, cBuffer, nLen, nRead, nSize, tTime, nAttr
   LOCAL aExclude, aFiles, cFile, aFile, cPath, cName, cExt, cDrive, xSwap
   LOCAL nPos := 1
   LOCAL lRetVal := .T.

   IF HB_ISLOGICAL( acExclude ) .OR. HB_ISSTRING( lFullPath ) .OR. HB_ISARRAY( lFullPath )
      xSwap := lFullPath
      lFullPath := acExclude
      acExclude := xSwap
   ENDIF

   hb_default( @lOverwrite, .F. )
   hb_default( @lFullPath, .F. )
   hb_default( @lWithPath, .F. )
   hb_default( @lWithDrive, .F. )

   cFileName := WithExt( cFileName )

   IF lOverwrite .AND. hb_FileExists( cFileName )
      FErase( cFileName )
   ENDIF

   hZip := hb_zipOpen( cFileName, iif( ! lOverwrite .AND. hb_FileExists( cFileName ), HB_ZIP_OPEN_ADDINZIP, HB_ZIP_OPEN_CREATE ) )
   IF Empty( hZip )
      RETURN .F.
   ENDIF

   // The archive does not go into itself.
   aExclude := { hb_FNameNameExt( cFileName ) }
   FOR EACH cFile IN AsArray( acExclude )
      IF "?" $ cFile .OR. "*" $ cFile
         FOR EACH aFile IN Directory( cFile )
            AAdd( aExclude, aFile[ F_NAME ] )
         NEXT
      ELSE
         AAdd( aExclude, cFile )
      ENDIF
   NEXT

   aFiles := {}
   FOR EACH cFile IN AsArray( acFiles )
      IF "?" $ cFile .OR. "*" $ cFile
         hb_FNameSplit( cFile, @cPath )
         DO WHILE hb_LeftEq( cPath, "." + hb_ps() )
            cPath := SubStr( cPath, 3 )
         ENDDO
         IF lFullPath
            cPath := hb_PathJoin( hb_cwd(), cPath )
         ENDIF
         FOR EACH aFile IN Directory( cFile )
            IF ! IsOneOf( aFile[ F_NAME ], aExclude )
               AAdd( aFiles, cPath + aFile[ F_NAME ] )
            ENDIF
         NEXT
      ELSEIF ! IsOneOf( hb_FNameNameExt( cFile ), aExclude ) .AND. hb_FileExists( cFile )
         AAdd( aFiles, iif( lFullPath, hb_PathJoin( hb_cwd(), cFile ), cFile ) )
      ENDIF
   NEXT

   cBuffer := Space( t_nReadBuffer )
   FOR EACH cFile IN aFiles
      IF ( hHandle := FOpen( cFile ) ) == F_ERROR
         LOOP
      ENDIF

      IF HB_ISEVALITEM( bUpdate )
         Eval( bUpdate, cFile, nPos++ )
      ENDIF

      nRead := 0
      nSize := hb_FSize( cFile )
      hb_FGetDateTime( cFile, @tTime )

      hb_FNameSplit( cFile, @cPath, @cName, @cExt, @cDrive )
      IF ! lWithPath
         cPath := NIL
      ELSEIF ! lWithDrive
         IF ! Empty( cDrive ) .AND. hb_LeftEq( cPath, cDrive + hb_osDriveSeparator() )
            cPath := SubStr( cPath, Len( cDrive + hb_osDriveSeparator() ) + 1 )
         ENDIF
         DO WHILE ! Empty( cPath ) .AND. Left( cPath, 1 ) $ "\/"
            cPath := SubStr( cPath, 2 )
         ENDDO
      ENDIF

      lRetVal := lRetVal .AND. hb_zipFileCreate( hZip, hb_FNameMerge( cPath, cName, cExt ), ;
         tTime,,,,, nLevel, iif( Empty( cPassword ), NIL, cPassword ), ;
         iif( Empty( cPassword ), NIL, hb_zipFileCRC32( cFile ) ),,, nSize ) == ZIP_OK

      DO WHILE lRetVal .AND. ( nLen := FRead( hHandle, @cBuffer, hb_BLen( cBuffer ) ) ) > 0
         IF HB_ISEVALITEM( bProgress )
            nRead += nLen
            Eval( bProgress, nRead, nSize )
         ENDIF
         lRetVal := hb_zipFileWrite( hZip, cBuffer, nLen ) == ZIP_OK
      ENDDO

      lRetVal := lRetVal .AND. hb_zipFileClose( hZip ) == ZIP_OK
      FClose( hHandle )

      IF ! lRetVal
         EXIT
      ENDIF

      // Only Windows has the archive bit.
      IF hb_ps() == "\" .AND. hb_FGetAttr( cFile, @nAttr )
         hb_FSetAttr( cFile, hb_bitAnd( nAttr, hb_bitNot( HB_FA_ARCHIVE ) ) )
      ENDIF
   NEXT

   RETURN hb_zipClose( hZip, t_cComment ) == ZIP_OK .AND. lRetVal

/* Unpacks an archive to cPath (the folder of the archive when empty): all
   files or those of acFiles (names, masks, numbers). .F. when something is
   damaged or the password is wrong. lWithPath .T. creates the folders. */
FUNCTION hb_UnzipFile( cFileName, bUpdate, lWithPath, cPassword, cPath, acFiles, bProgress )

   LOCAL lRetVal := .T.
   LOCAL hUnzip, hHandle, nErr, nPos, cName, cBuffer, nSize, nRead, nLen, tTime

   hb_default( @lWithPath, .F. )

   IF lWithPath .AND. ! Empty( cPath ) .AND. ! hb_DirExists( cPath ) .AND. ! hb_DirBuild( cPath )
      lRetVal := .F.
   ENDIF

   cFileName := WithExt( cFileName )
   IF Empty( hUnzip := hb_unzipOpen( cFileName ) )
      RETURN .F.
   ENDIF

   IF Empty( cPassword )
      cPassword := NIL
   ENDIF
   IF Empty( cPath )
      cPath := hb_FNameDir( cFileName )
   ENDIF
   cPath := hb_DirSepAdd( cPath )
   acFiles := AsArray( acFiles )

   nPos := 0
   nErr := hb_unzipFileFirst( hUnzip )
   DO WHILE nErr == UNZ_OK
      nPos++
      hb_unzipFileInfo( hUnzip, @cName, @tTime,,,,, @nSize )

      IF Empty( acFiles ) .OR. AScan( acFiles, nPos ) > 0 .OR. IsOneOf( cName, acFiles )
         IF ! IsInside( cName )
            // A name like ../../file would leave the folder.
            lRetVal := .F.
         ELSEIF Right( cName, 1 ) $ "/\"
            IF lWithPath
               hb_DirBuild( cPath + cName )
            ENDIF
         ELSE
            // The first piece is read before the file is created, so a
            // wrong password does not destroy the file of that name.
            cBuffer := Space( t_nReadBuffer )
            IF hb_unzipFileOpen( hUnzip, cPassword ) != UNZ_OK
               lRetVal := .F.
               EXIT
            ENDIF
            nLen := hb_unzipFileRead( hUnzip, @cBuffer, hb_BLen( cBuffer ) )
            IF lWithPath .AND. nLen >= 0
               hb_DirBuild( hb_FNameDir( cPath + cName ) )
            ENDIF

            IF nLen < 0
               lRetVal := .F.
               hb_unzipFileClose( hUnzip )
            ELSEIF ( hHandle := FCreate( cPath + cName ) ) == F_ERROR
               // Harbour leaves such a file out without a word.
               hb_unzipFileClose( hUnzip )
            ELSE
               nRead := 0
               DO WHILE nLen > 0
                  IF HB_ISEVALITEM( bProgress )
                     nRead += nLen
                     Eval( bProgress, nRead, nSize )
                  ENDIF
                  IF FWrite( hHandle, cBuffer, nLen ) != nLen
                     lRetVal := .F.
                     EXIT
                  ENDIF
                  nLen := hb_unzipFileRead( hUnzip, @cBuffer, hb_BLen( cBuffer ) )
               ENDDO
               IF hb_unzipFileClose( hUnzip ) != UNZ_OK .OR. nLen < 0
                  lRetVal := .F.
               ENDIF
               FClose( hHandle )
               hb_FSetDateTime( cPath + cName, tTime )
               IF HB_ISEVALITEM( bUpdate )
                  Eval( bUpdate, cName, nPos )
               ENDIF
            ENDIF
         ENDIF
      ENDIF

      nErr := hb_unzipFileNext( hUnzip )
   ENDDO
   hb_unzipClose( hUnzip )

   RETURN lRetVal

/* The same as hb_UnzipFile(), which takes numbers as well. */
FUNCTION hb_UnzipFileIndex( ... )
   RETURN hb_UnzipFile( ... )

/* The same as hb_UnzipFile(). */
FUNCTION hb_UnzipAllFile( ... )
   RETURN hb_UnzipFile( ... )

/* Deletes files (names, masks, numbers) from an archive; .F. when one is
   not there. An archive without files is deleted. */
FUNCTION hb_ZipDeleteFiles( cFileName, acFiles )

   LOCAL lRetVal := .T.
   LOCAL aNames, xFile

   cFileName := WithExt( cFileName )
   acFiles := AsArray( acFiles )

   // The numbers mean the archive as it is before the first deletion.
   IF AScan( acFiles, {| x | HB_ISNUMERIC( x ) } ) > 0
      aNames := hb_GetFilesInZip( cFileName )
      acFiles := AClone( acFiles )
      FOR EACH xFile IN acFiles
         IF HB_ISNUMERIC( xFile )
            xFile := iif( xFile >= 1 .AND. xFile <= Len( aNames ), aNames[ xFile ], "" )
         ENDIF
      NEXT
   ENDIF

   FOR EACH xFile IN acFiles
      lRetVal := lRetVal .AND. hb_zipDeleteFile( cFileName, xFile ) == UNZ_OK
   NEXT

   RETURN lRetVal

/* ----- Help functions --------------------------------------------------- */

STATIC FUNCTION WithExt( cFileName )
   RETURN iif( Set( _SET_DEFEXTENSIONS ), hb_FNameExtSetDef( cFileName, ".zip" ), cFileName )

STATIC FUNCTION AsArray( xFiles )

   DO CASE
   CASE HB_ISARRAY( xFiles )
      RETURN xFiles
   CASE HB_ISSTRING( xFiles ) .OR. HB_ISNUMERIC( xFiles )
      RETURN { xFiles }
   ENDCASE

   RETURN {}

/* Whether a name matches one of the masks; both slashes are the same on
   Windows. */
STATIC FUNCTION IsOneOf( cName, acMasks )
   RETURN AScan( acMasks, {| cMask | HB_ISSTRING( cMask ) .AND. hb_FileMatch( Slashes( cName ), Slashes( cMask ) ) } ) > 0

STATIC FUNCTION Slashes( cName )
   RETURN iif( hb_ps() == "\", StrTran( cName, "\", "/" ), cName )

/* Whether a file of an archive stays in the folder it is unpacked to. */
STATIC FUNCTION IsInside( cName )

   cName := "/" + StrTran( cName, "\", "/" ) + "/"

   RETURN ! "/../" $ cName .AND. ! ( hb_ps() == "\" .AND. ":" $ cName )
