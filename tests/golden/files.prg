// rharbour-test: exit 1
// Files according to xHarbour (philes.c, filesys.c, fserror.c, filehb.c,
// memofile.c, direct.c, dirdrive.c). Runs in an empty working directory.

#include "fileio.ch"
#include "directry.ch"

PROCEDURE Main()

   LOCAL h, cBuf, n, aDir, i

   ? "create", ( h := FCreate( "a.txt" ) ) > 0, FError()
   ? "write", FWrite( h, "Hello, world" ), FWrite( h, "!xyz", 1 ), FWrite( h, "abcdef", 2, 3 ), FError()
   ? "seek", FSeek( h, 0, FS_END ), FSeek( h, -3, FS_RELATIVE ), FSeek( h, 0 )
   ? "bad seek", FSeek( h, -1 ), FError(), FSeek( h, 4, FS_SET ), FError()
   cBuf := Space( 5 )
   ? "read", FRead( h, @cBuf, 5 ), "[" + cBuf + "]", FRead( h, cBuf, 2 ), FRead( h, @cBuf, 7 )
   ? "readstr", "[" + FReadStr( h, 4 ) + "]", HB_F_Eof( h )
   FSeek( h, 0 )
   cBuf := Space( 4 )
   ? "offset", FRead( h, @cBuf, 2, 2 ), "[" + cBuf + "]"
   ? "truncate", FSeek( h, 5 ), FWrite( h, "" ), FSeek( h, 0, FS_END ), HB_F_Eof( h )
   ? "close", FClose( h ), FClose( h ), FError(), FClose( "x" )
   ? "memoread", "[" + MemoRead( "a.txt" ) + "]", Len( MemoRead( "nothing.txt" ) )

   ? "open missing", FOpen( "nothing.txt" ), FError()
   h := FOpen( "a.txt", FO_READWRITE )
   ? "open", h > 0, FError(), FReadStr( h, 100 )
   FWrite( h, Chr( 0 ) + "tail" )
   FSeek( h, 0 )
   ? "nul", Len( FReadStr( h, 100 ) ), FSeek( h, 0, FS_END )
   FClose( h )

   ? "memowrit", MemoWrit( "b.txt", "line 1" + Chr( 13 ) + Chr( 10 ) + "line 2" ), MemoRead( "b.txt" ) == "line 1" + Chr( 13 ) + Chr( 10 ) + "line 2"
   ? "file", File( "a.txt" ), File( "b.txt" ), File( "c.txt" ), File( "*.txt" ), File( "?.txt" ), File( "*.prg" )
   ? "makedir", MakeDir( "sub" ), MakeDir( "sub" ) != 0, IsDirectory( "sub" ), File( "sub" )
   ? "rename", FRename( "b.txt", "sub" + HB_OsPathSeparator() + "c.txt" ), FError(), File( "b.txt" ), FRename( "nothing.txt", "d.txt" ), FError()
   ? "erase", FErase( "nothing.txt" ), FError(), FErase( "a.txt" ), FError(), File( "a.txt" )

   MemoWrit( "z.dat", Replicate( "x", 1000 ), .F. )
   MemoWrit( "y.dat", "" )
   aDir := Directory( "*.dat" )
   ASort( aDir,,, {| a, b | a[ F_NAME ] < b[ F_NAME ] } )
   ? "directory", Len( aDir )
   FOR i := 1 TO Len( aDir )
      ? " ", aDir[ i, F_NAME ], ValType( aDir[ i, F_SIZE ] ), ValType( aDir[ i, F_DATE ] ), ;
         aDir[ i, F_DATE ] == Date(), Len( aDir[ i, F_TIME ] ), "A" $ aDir[ i, F_ATTR ]
   NEXT
   ? "size", aDir[ 2, F_SIZE ]
   ? "no dirs", AScan( Directory(), {| a | a[ F_NAME ] == "sub" } ), AScan( Directory( , "D" ), {| a | a[ F_NAME ] == "sub" } ) > 0
   aDir := Directory( "sub" + HB_OsPathSeparator() + "*.txt", , , .T. )
   ? "full path", Len( aDir ), aDir[ 1, F_NAME ] == "sub" + HB_OsPathSeparator() + "c.txt"
   ? "dir only", Len( Directory( "s*", , .T. ) ), Directory( "s*", , .T. )[ 1, F_ATTR ]
   ? "remove", DirRemove( "sub" ) != 0, FErase( "sub" + HB_OsPathSeparator() + "c.txt" ), DirRemove( "sub" ), IsDirectory( "sub" )
   ? "chdir", DirChange( "nothing" ), MakeDir( "w" ), DirChange( "w" ), Right( CurDir(), 2 ) == HB_OsPathSeparator() + "w", DirChange( ".." )
   ? "args", FWrite(), FRead(), FSeek(), FReadStr(), FCreate(), FErase(), FRename(), MakeDir(), File(), ValType( Directory( 1 ) )
   FWrite( 1, "stdout" )
   ? FOpen( 1 )

   RETURN
