// ZIP archives where rHarbour does more than Harbour: folders, wrong
// passwords, names that leave the folder, both orders of the last two
// arguments of hb_ZipFile(), entries in memory, names in UTF-8.

#include "hbmzip.ch"

PROCEDURE Main()

   LOCAL cHere := hb_cwd()
   LOCAL cDir := hb_DirTemp() + "rh_zip2"
   LOCAL cSep := hb_ps()
   LOCAL hZip, hUnzip, cText, cName, cComment, cData, nAttr

   hb_DirRemoveAll( cDir )
   hb_DirBuild( cDir + cSep + "in" + cSep + "deep" )
   DirChange( cDir )
   hb_MemoWrit( "in" + cSep + "a.txt", "text A" )
   hb_MemoWrit( "in" + cSep + "deep" + cSep + "b.txt", Replicate( "text B ", 100 ) )
   hb_MemoWrit( "c.txt", "text C" )

   ? "-- folders"
   ? hb_ZipFile( "f", { "in" + cSep + "a.txt", "in" + cSep + "deep" + cSep + "b.txt", "c.txt" },,,,, .T. ), hb_ValToExp( hb_GetFilesInZip( "f" ) )
   ? hb_UnzipFile( "f",, .T.,, "out" + cSep + "new" )
   ? hb_MemoRead( "out" + cSep + "new" + cSep + "in" + cSep + "deep" + cSep + "b.txt" ) == hb_MemoRead( "in" + cSep + "deep" + cSep + "b.txt" )
   // Without lWithPath the files in folders that are missing are left out.
   hb_DirCreate( "flat" )
   ? hb_UnzipFile( "f",,,, "flat" ), hb_FileExists( "flat" + cSep + "c.txt" ), hb_DirExists( "flat" + cSep + "in" )

   ? "-- arguments as in xHarbour: acExclude before lFullPath"
   ? hb_ZipFile( "x", { "in" + cSep + "a.txt", "c.txt" },,,,,,,, "a.txt" ), hb_ValToExp( hb_GetFilesInZip( "x" ) )
   ? hb_ZipFile( "x", { "in" + cSep + "a.txt", "c.txt" },,, .T.,,,,, { "c.txt" }, .F. ), hb_ValToExp( hb_GetFilesInZip( "x" ) )

   ? "-- passwords"
   ? hb_ZipFile( "p", "in" + cSep + "deep" + cSep + "b.txt",,,, "right" )
   hb_MemoWrit( "b.txt", "keep me" )
   ? hb_UnzipFile( "p",,, "wrong", "." ), hb_UnzipFile( "p",,,, "." ), hb_MemoRead( "b.txt" )
   ? hb_UnzipFile( "p",,, "right", "." ), Len( hb_MemoRead( "b.txt" ) )
   ? "not needed", hb_UnzipFile( "x",,, "any", "flat" ), hb_MemoRead( "flat" + cSep + "a.txt" )

   ? "-- names that leave the folder"
   hZip := hb_zipOpen( "bad.zip" )
   hb_zipStoreFileMem( hZip, "evil", "../evil.txt" )
   hb_zipStoreFileMem( hZip, "evil", "/rh_evil/evil.txt" )
   hb_zipStoreFileMem( hZip, "good", "good..txt" )
   hb_zipClose( hZip )
   ? hb_UnzipFile( "bad",, .T.,, "flat" ), hb_FileExists( "evil.txt" ), hb_MemoRead( "flat" + cSep + "good..txt" )
   hUnzip := hb_unzipOpen( "bad.zip" )
   ? hb_unzipErrorStr( hb_unzipExtractCurrentFile( hUnzip ) ), hb_unzipExtractCurrentFile( hUnzip, "tame.txt" ), hb_MemoRead( "tame.txt" )
   hb_unzipClose( hUnzip )

   ? "-- damage"
   hZip := hb_zipOpen( "d.zip" )
   hb_zipFileCreate( hZip, "d.txt", Date(), "",,, 0 )
   hb_zipFileWrite( hZip, "good data" )
   hb_zipClose( hZip )
   hb_MemoWrit( "d.zip", StrTran( hb_MemoRead( "d.zip" ), "good data", "evil data" ) )
   hUnzip := hb_unzipOpen( "d.zip" )
   ? hb_unzipErrorStr( hb_unzipExtractCurrentFileToMem( hUnzip,, @cData ) ), Len( cData ), hb_UnzipFile( "d",,,, "." )
   hb_unzipClose( hUnzip )

   ? "-- deleting by numbers"
   ? hb_ZipDeleteFiles( "f", { 1, 3 } ), hb_ValToExp( hb_GetFilesInZip( "f" ) ), hb_ZipDeleteFiles( "f", 7 )

   ? "-- UTF-8 and memory"
   hb_cdpSelect( "CS852" )
   cText := hb_UTF8ToStr( "Příliš žluťoučký kůň" )
   hZip := hb_zipOpen( "u.zip" )
   ? hb_zipStoreFileMem( hZip, "memory", cText + ".txt",, cText, .T. ), hb_zipClose( hZip )
   ? hb_StrToUTF8( cText ) $ hb_MemoRead( "u.zip" ), cText $ hb_MemoRead( "u.zip" )
   hUnzip := hb_unzipOpen( "u.zip" )
   hb_unzipFileInfo( hUnzip, @cName,,,, @nAttr,,,,, @cComment )
   ? cName == cText + ".txt", cComment == cText, hb_NumToHex( nAttr )
   ? hb_unzipExtractCurrentFileToMem( hUnzip,, @cData ), cData
   ? hb_unzipExtractCurrentFile( hUnzip ), hb_MemoRead( cText + ".txt" )
   hb_unzipClose( hUnzip )

   ? "-- levels"
   cText := Replicate( "0123456789 abcdef ", 1000 )
   ? Len( hb_ZCompress( cText,,, 0 ) ) > Len( cText ), Len( hb_ZCompress( cText,,, 9 ) ) < 200, hb_ZUncompress( hb_ZCompress( cText,,, 1 ) ) == cText

   DirChange( cHere )
   hb_DirRemoveAll( cDir )

   RETURN
