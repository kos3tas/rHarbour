// ZIP archives: hb_ZipFile() and its family, and the functions step by
// step. The output is the same as that of Harbour with hbziparc and hbmzip.

#include "hbmzip.ch"
#include "fileio.ch"

PROCEDURE Main()

   LOCAL cHere := hb_cwd()
   LOCAL cDir := hb_DirTemp() + "rh_zip1"

   hb_DirRemoveAll( cDir )
   hb_DirCreate( cDir )
   DirChange( cDir )
   hb_DirCreate( "sub" )
   hb_DirCreate( "out" )
   hb_MemoWrit( "a.txt", Replicate( "Hello, archive! ", 5000 ) )
   hb_MemoWrit( "b.dat", hb_BChar( 0 ) + "binary" + hb_BChar( 255 ) )
   hb_MemoWrit( "empty.txt", "" )
   hb_MemoWrit( "sub" + hb_ps() + "c.txt", "in a folder" )
   hb_FSetDateTime( "a.txt", hb_SToT( "20260102030406" ) )
   hb_FSetDateTime( "b.dat", hb_SToT( "19991231235958" ) )

   SET DATE ANSI
   SET CENTURY ON

   Files()
   Passwords()
   Steps()
   Store()
   Codes()

   DirChange( cHere )
   hb_DirRemoveAll( cDir )

   RETURN

STATIC PROCEDURE Files()

   LOCAL aCalls := {}, aFile

   ? "-- hb_ZipFile"
   ? hb_ZipFile( "t1", { "a.txt", "b.dat", "missing.txt" }, 9, {| cFile, nPos | QOut( "  ", cFile, nPos ) },,,,, ;
      {| nPos, nAll | AAdd( aCalls, { nPos, nAll } ) } )
   ? hb_FileExists( "t1.zip" ), hb_GetFileCount( "t1" ), hb_ZipWithPassword( "t1.zip" )
   AEval( aCalls, {| a | QOut( "  ", a[ 1 ], a[ 2 ] ) } )
   ? hb_ValToExp( hb_GetFilesInZip( "t1" ) )
   FOR EACH aFile IN hb_GetFilesInZip( "t1", .T. )
      ? aFile[ 1 ], aFile[ 2 ], aFile[ 3 ], aFile[ 4 ] < 1000, aFile[ 5 ] >= 0, hb_TToS( aFile[ 6 ] ), aFile[ 7 ], aFile[ 8 ], aFile[ 10 ], ValType( aFile[ 11 ] )
   NEXT

   // Adding, masks and exclusion.
   ? hb_ZipFile( "t1", "*.txt",,,,,,,,, "a.*" ), hb_ValToExp( hb_GetFilesInZip( "t1" ) )
   ? hb_ZipFile( "t1", "sub" + hb_ps() + "*.txt",,,,, .T. ), hb_GetFileCount( "t1" )
   ? hb_ZipFile( "t1", { "sub" + hb_ps() + "c.txt" },,, .T. ), hb_ValToExp( hb_GetFilesInZip( "t1" ) )
   ? hb_ZipFile( "no" + hb_ps() + "where.zip", "a.txt" )

   ? "-- comment"
   hb_SetZipComment( "A remark" )
   hb_ZipFile( "t2.zip", { "a.txt", "b.dat", "empty.txt" } )
   ? hb_GetZipComment( "t2" )
   hb_SetZipComment()
   hb_ZipFile( "t2.zip", "sub" + hb_ps() + "c.txt" )
   ? hb_GetZipComment( "t2" ), hb_GetFileCount( "t2" )
   ? "[" + hb_GetZipComment( "missing.zip" ) + "]", hb_GetFileCount( "missing.zip" ), hb_ValToExp( hb_GetFilesInZip( "missing.zip" ) )

   ? "-- hb_UnzipFile"
   ? hb_UnzipFile( "t2", {| cFile, nPos | QOut( "  ", cFile, nPos ) },,, "out" )
   ? hb_MemoRead( "out" + hb_ps() + "a.txt" ) == hb_MemoRead( "a.txt" ), hb_MemoRead( "out" + hb_ps() + "b.dat" ) == hb_MemoRead( "b.dat" )
   ? hb_FSize( "out" + hb_ps() + "empty.txt" ), hb_MemoRead( "out" + hb_ps() + "c.txt" )
   Stamp( "out" + hb_ps() + "a.txt" )
   Stamp( "out" + hb_ps() + "b.dat" )
   hb_FileDelete( "out" + hb_ps() + "*" )
   ? hb_UnzipFile( "t2",, .T.,, "new", { "*.txt", 2 } ), hb_FileExists( "new" + hb_ps() + "b.dat" ), hb_FileExists( "new" + hb_ps() + "c.txt" )
   ? hb_UnzipFile( "t2",,,, "out", "A.TXT" ), hb_UnzipFile( "missing",,,, "out" )
   ? hb_UnzipFileIndex( "t2",,,, "out", 4 ), hb_FileExists( "out" + hb_ps() + "c.txt" ), hb_FileExists( "out" + hb_ps() + "b.dat" )

   ? "-- hb_ZipDeleteFiles"
   ? hb_ZipDeleteFiles( "t2", "a.txt" ), hb_ValToExp( hb_GetFilesInZip( "t2" ) ), hb_GetZipComment( "t2" )
   ? hb_ZipDeleteFiles( "t2", { "nothing", "b.dat" } ), hb_GetFileCount( "t2" )
   ? hb_UnzipFile( "t2",,,, "new" ), hb_MemoRead( "new" + hb_ps() + "c.txt" )
   ? hb_ZipDeleteFiles( "t2", "*" ), hb_FileExists( "t2.zip" )

   ? hb_ZipTestPK( "t1" ), hb_SetDiskZip( {|| NIL } ), TransferFromZip( "t1.zip", "t2.zip", {} )

   RETURN

STATIC PROCEDURE Passwords()

   ? "-- passwords"
   ? hb_ZipFile( "p", { "a.txt", "b.dat" },,,, "secret" ), hb_ZipWithPassword( "p" )
   ? hb_UnzipFile( "p",,, "secret", "out" ), hb_MemoRead( "out" + hb_ps() + "a.txt" ) == hb_MemoRead( "a.txt" ), hb_MemoRead( "out" + hb_ps() + "b.dat" ) == hb_MemoRead( "b.dat" )

   RETURN

STATIC PROCEDURE Steps()

   LOCAL hZip, hUnzip, cName, tTime, cTime, nInt, nExt, nMethod, nSize, nPacked, lCrypted, cComment, nCRC
   LOCAL cBuffer := Space( 8 ), nPos, nCount, nRead

   ? "-- step by step"
   hZip := hb_zipOpen( "s.zip" )
   ? ValType( hZip ), Empty( hZip )
   ? hb_zipFileWrite( hZip, "x" ), hb_zipFileClose( hZip )
   ? hb_zipFileCreate( hZip, "one.txt", hb_SToD( "20261224" ), "18:30:20", 1, 0x81B60020, 0, 5,,, "note" )
   ? hb_zipFileWrite( hZip, "first " ), hb_zipFileWrite( hZip, "second and more", 6 )
   ? hb_zipFileCreate( hZip, "dir/two.txt", hb_SToT( "20250630120102" ),,, 0x81B60021,, 1 )
   ? hb_zipFileWrite( hZip, Replicate( "two", 20 ) ), hb_zipFileClose( hZip )
   ? hb_zipFileCreate( hZip, "three", hb_SToD( "20260101" ), "",,, 12 )
   ? hb_zipClose( hZip, "all" )

   hUnzip := hb_unzipOpen( "s.zip" )
   ? hb_unzipGlobalInfo( hUnzip, @nCount, @cComment ), nCount, cComment
   ? hb_unzipFileFirst( hUnzip )
   DO WHILE .T.
      cComment := NIL
      ? hb_unzipFileInfo( hUnzip, @cName, @tTime, @cTime, @nInt, @nExt, @nMethod, @nSize, @nPacked, @lCrypted, @cComment, @nCRC )
      ? cName, hb_TToS( tTime ), cTime, nInt, hb_NumToHex( nExt ), nMethod, nSize, nPacked <= nSize, lCrypted, cComment, hb_ntos( nCRC )
      IF hb_unzipFileNext( hUnzip ) != UNZ_OK
         EXIT
      ENDIF
      nPos := hb_unzipFilePos( hUnzip )
   ENDDO
   ? hb_unzipFileGoto( hUnzip, nPos ), hb_unzipFileInfo( hUnzip, @cName ), cName
   ? hb_unzipFileFirst( hUnzip ), hb_unzipFileRead( hUnzip, @cBuffer ), hb_unzipFileClose( hUnzip )
   ? hb_unzipFileOpen( hUnzip )
   DO WHILE ( nRead := hb_unzipFileRead( hUnzip, @cBuffer ) ) > 0
      ? nRead, "[" + Left( cBuffer, nRead ) + "]"
   ENDDO
   ? nRead, hb_unzipFileClose( hUnzip )
   ? hb_unzipFileOpen( hUnzip ), hb_unzipFileRead( hUnzip, @cBuffer, 3 ), hb_unzipFileClose( hUnzip )
   ? hb_unzipClose( hUnzip )

   // Adding and what comes back about the comment.
   cComment := NIL
   hZip := hb_zipOpen( "s.zip", HB_ZIP_OPEN_ADDINZIP, @cComment )
   ? cComment, hb_zipFileCreate( hZip, "three.txt", hb_SToD( "20260101" ), "01:02:04" ), hb_zipFileWrite( hZip, "3" ), hb_zipClose( hZip )
   ? hb_ValToExp( hb_GetFilesInZip( "s" ) ), hb_GetZipComment( "s" )

   // An archive behind other data.
   hb_MemoWrit( "after.exe", Replicate( "program ", 100 ) )
   hZip := hb_zipOpen( "after.exe", HB_ZIP_OPEN_CREATEAFTER )
   ? hb_zipStoreFile( hZip, "b.dat" ), hb_zipClose( hZip ), Left( hb_MemoRead( "after.exe" ), 8 )
   ? hb_ValToExp( hb_GetFilesInZip( "after.exe" ) ), hb_UnzipFile( "after.exe",,,, "out" ), hb_MemoRead( "out" + hb_ps() + "b.dat" ) == hb_MemoRead( "b.dat" )

   ? hb_zipOpen( "missing.zip", HB_ZIP_OPEN_ADDINZIP ), hb_zipOpen( "missing.zip", HB_ZIP_OPEN_CREATEAFTER ), hb_unzipOpen( "missing.zip" ), hb_unzipOpen( "a.txt" )

   RETURN

STATIC PROCEDURE Store()

   LOCAL hZip, hUnzip, hFile, cName, tTime, nSize, lCrypted, nExt

   ? "-- whole files"
   hZip := hb_zipOpen( "w.zip" )
   ? hb_zipStoreFile( hZip, "a.txt" ), hb_zipStoreFile( hZip, "sub" + hb_ps() + "c.txt", "sub\d.txt", "pass", "why" )
   ? hb_zipStoreFile( hZip, "sub" + hb_ps() + "c.txt" ), hb_zipStoreFile( hZip, "missing.txt" ), hb_zipStoreFile( hZip, "sub" )
   hFile := FOpen( "b.dat" )
   ? hb_zipStoreFileHandle( hZip, hFile, "deep\er\b.dat" ), FClose( hFile )
   ? hb_zipClose( hZip )

   hUnzip := hb_unzipOpen( "w.zip" )
   hb_unzipFileFirst( hUnzip )
   DO WHILE .T.
      hb_unzipFileInfo( hUnzip, @cName, @tTime,,, @nExt,, @nSize,, @lCrypted )
      ? cName, nSize, lCrypted, hb_bitAnd( nExt, 0x40000000 ) != 0, iif( cName == "a.txt" .OR. "b.dat" $ cName, hb_TToS( tTime ), "" )
      IF cName == "sub/d.txt"
         ?? hb_unzipExtractCurrentFile( hUnzip, "x" + hb_ps() + "y" + hb_ps() + "z.txt", "pass" ), hb_MemoRead( "x" + hb_ps() + "y" + hb_ps() + "z.txt" )
      ELSEIF cName == "deep/er/b.dat"
         ?? hb_unzipExtractCurrentFile( hUnzip ), hb_MemoRead( "deep" + hb_ps() + "er" + hb_ps() + "b.dat" ) == hb_MemoRead( "b.dat" )
         hFile := FCreate( "handle.dat" )
         ?? hb_unzipExtractCurrentFileToHandle( hUnzip, hFile ), FClose( hFile ), hb_MemoRead( "handle.dat" ) == hb_MemoRead( "b.dat" )
      ENDIF
      IF hb_unzipFileNext( hUnzip ) != UNZ_OK
         EXIT
      ENDIF
   ENDDO
   hb_unzipClose( hUnzip )

   ? hb_zipDeleteFile( "w.zip", "c.*" ), hb_ValToExp( hb_GetFilesInZip( "w.zip" ) )
   ? hb_zipDeleteFile( "w.zip", "c.*" ), hb_zipDeleteFile( "missing.zip", "*" )
   ? hb_ntos( hb_zipFileCRC32( "a.txt" ) ), hb_ntos( hb_zipFileCRC32( "missing" ) )

   RETURN

STATIC PROCEDURE Codes()

   LOCAL n, hZip

   ? "-- codes and errors"
   FOR n := -7 TO 3
      ? n, hb_zipErrorStr( n ), hb_unzipErrorStr( n )
   NEXT
   FOR n := -106 TO -99
      ? n, hb_zipErrorStr( n ), hb_unzipErrorStr( n )
   NEXT
   ? hb_zipErrorStr( "x" ), hb_unzipErrorStr()

   hZip := hb_zipOpen( "e.zip" )
   hb_zipClose( hZip )
   Try( {|| hb_zipClose( hZip ) } )
   Try( {|| hb_zipOpen( 1 ) } )
   Try( {|| hb_zipFileClose( NIL ) } )
   Try( {|| hb_unzipFileFirst( hZip ) } )
   Try( {|| hb_zipFileCreate( hZip ) } )
   Try( {|| hb_unzipFileRead( hZip, "x" ) } )
   Try( {|| hb_zipDeleteFile( "e.zip" ) } )
   ? hb_ValToExp( hb_GetFilesInZip( "e" ) ), hb_GetFileCount( "e" ), hb_FSize( "e.zip" )

   RETURN

STATIC PROCEDURE Try( bBlock )

   LOCAL oError

   BEGIN SEQUENCE WITH {| o | Break( o ) }
      Eval( bBlock )
      ? "no error"
   RECOVER USING oError
      ? oError:SubSystem, oError:SubCode, oError:Operation
   END SEQUENCE

   RETURN

STATIC PROCEDURE Stamp( cFile )

   LOCAL tTime

   hb_FGetDateTime( cFile, @tTime )
   ? cFile == StrTran( cFile, "\", "/" ) .OR. hb_ps() == "\", hb_TToS( tTime )

   RETURN
