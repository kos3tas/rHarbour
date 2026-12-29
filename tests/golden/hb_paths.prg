// Paths, directories and files of Harbour. The separator of the system is
// written as "/".
PROCEDURE Main()
   LOCAL c, d, a, h, t, x, n
   FOR EACH c IN { "", ".", "..", "/", "//", "///a", "a", "a/", "a//", "a/.", "a/./", "a/..", "a/../", "a/b/..", "a/b/../..", "a/b/../../..", "../a", "../../a/../b", "/..", "/a/..", "/a/../..", "a/b/../c/..", "./a", ".//a", "a/./../b" }
      c := Os( c )
      Line( "norm " + Esc( c ) + " => " + Dump( { hb_PathNormalize( c ), hb_DirSepAdd( c ), hb_DirSepDel( c ), hb_DirSepToOS( c ) } ) )
   NEXT
   Out( { hb_PathNormalize(), hb_PathNormalize( 5 ), hb_DirSepAdd(), hb_DirSepDel( 1 ), hb_DirSepToOS() } )
   FOR EACH c IN { NIL, "", "a", Os( "a/" ), Os( "/a/b" ), Os( "/a/b/" ), Os( "../x/" ) }
      FOR EACH d IN { NIL, "", "f", "f.txt", Os( "d/f" ), Os( "/r/f" ), Os( "../f.x" ), Os( "d/" ) }
         Line( "join " + Dump( c ) + Dump( d ) + "=>" + Dump( hb_PathJoin( c, d ) ) )
         IF ! ( HB_ISSTRING( d ) .AND. Empty( d ) )
            Line( "rel " + Dump( c ) + Dump( d ) + "=>" + Dump( StrTran( hb_PathRelativize( c, d ), hb_DirBase(), "BASE" + hb_ps() ) ) + Dump( StrTran( hb_PathRelativize( c, d, .F. ), hb_DirBase(), "BASE" + hb_ps() ) ) )
         ENDIF
      NEXT
   NEXT
   Out( { hb_PathRelativize( Os( "/a/b/c" ), Os( "/a/b/c/d/e.txt" ) ), hb_PathRelativize( Os( "/a/b/c" ), Os( "/a/b/x/e.txt" ) ), hb_PathRelativize( Os( "/a/b" ), Os( "/a/b" ) ), hb_PathRelativize( Os( "/a/b/" ), Os( "/a/b/" ) ), hb_PathRelativize( Os( "/" ), Os( "/a" ) ) } )
   Out( { hb_FNameExtSetDef( "a", "x" ), hb_FNameExtSetDef( "a.b", ".x" ), hb_FNameExtSetDef( "d.d/a", ".x" ), hb_FNameExtSetDef( "a" ), hb_FNameExtSetDef( "a.", ".y" ) } )
   Out( { hb_FileMatch( "abc.txt", "*.txt" ), hb_FileMatch( "abc", "a?c" ), hb_FileMatch( "a" ) } )
   /* outside of the base: relative only to a directory that exists */
   hb_DirBuild( "rel" + hb_ps() + "p" + hb_ps() + "q" ) ; hb_DirCreate( "rel" + hb_ps() + "z" )
   Out( { hb_PathRelativize( hb_cwd() + Os( "rel/p/q" ), hb_cwd() + Os( "rel/z/" ) ), ;
      hb_PathRelativize( hb_cwd() + Os( "rel/p/q" ), hb_cwd() + Os( "rel/none/" ) ) == hb_cwd() + Os( "rel/none/" ), ;
      hb_PathRelativize( hb_cwd() + Os( "rel/p/q" ), hb_cwd() + Os( "rel/z/" ), .F. ) == hb_cwd() + Os( "rel/z/" ), ;
      hb_DirRemoveAll( "rel" ) } )
   /* directories */
   Out( { hb_DirCreate( "t1" ), hb_DirCreate( "t1" ) > 0, hb_DirCreate( "no/t1" ) > 0, hb_DirCreate(), hb_DirExists( "t1" ), hb_DirExists( "t1/" ), hb_DirExists( "zz" ), hb_DirExists(), hb_FNameExists( "t1" ) } )
   Out( { hb_DirDelete( "t1" ), hb_DirDelete( "t1" ), hb_DirDelete() } )
   Out( { hb_DirBuild( "p/q/../r/s" ), hb_DirExists( "p/r/s" ), hb_DirExists( "p/q" ), hb_DirBuild( "p" ), hb_DirBuild(), hb_DirBuild( "" ) } )
   hb_MemoWrit( "p/f.txt", "x" )
   Out( { hb_DirBuild( "p/f.txt/z" ), hb_DirBuild( "p/f.txt" ), hb_DirUnbuild( Os( "p/r/s" ) ), hb_DirExists( "p/r" ), hb_DirExists( "p" ), hb_DirUnbuild( "none" ), hb_DirUnbuild() } )
   hb_DirBuild( "p/r/s" ) ; hb_MemoWrit( "p/r/a.txt", "12" ) ; hb_MemoWrit( "p/r/s/b.txt", "123" ) ; hb_MemoWrit( "p/r/s/c.dat", "1234" )
   Out( Names( hb_DirScan( "p" ) ) )
   Out( Names( hb_DirScan( "p", "*.txt" ) ) )
   Out( Names( hb_DirScan( "p", "*.txt", "H" ) ) )
   Out( Names( hb_DirScan( "p/", , "HSD" ) ) )
   a := hb_DirScan( "p", "c.*" )
   Out( { a[ 1, 2 ], Len( a[ 1 ] ), a[ 1, 5 ] } )
   Out( Names( hb_Directory( "p/r/*.txt" ) ) )
   Out( { hb_FileDelete( "p/r/*.txt" ), hb_FileDelete( "p/r/*.txt" ), hb_FileDelete( "p" ), hb_FileDelete( "" ), hb_FileDelete() } )
   Out( Names( hb_DirScan( "p", , "HSD" ) ) )
   Out( { hb_DirRemoveAll( "p" ), hb_DirExists( "p" ), hb_DirRemoveAll( "p" ), hb_DirRemoveAll( "" ), hb_DirRemoveAll() } )
   /* files */
   hb_MemoWrit( "a.bin", "abc" + Chr( 0 ) + "def" )
   Out( { hb_FCopy( "a.bin", "b.bin" ), FError(), hb_MemoRead( "b.bin" ), hb_FCopy( "none", "c.bin" ), FError(), File( "c.bin" ), hb_FCopy( "a.bin", "no/c" ), FError() > 0, hb_FCopy(), FError() } )
   Out( { hb_FSetDateTime( "a.bin", hb_SToT( "20240229123456" ) ), hb_FGetDateTime( "a.bin", @t ), t, hb_FGetDateTime( "a.bin", @d, @c ), d, c } )
   Out( { hb_FSetDateTime( "a.bin", hb_SToD( "20200101" ), "01:02:03" ), hb_FGetDateTime( "a.bin", @t ), t } )
   Out( { hb_FSetDateTime( "a.bin", , "07:08" ), hb_FGetDateTime( "a.bin", @t ), hb_TToD( t ) == Date(), hb_TToC( t, "", "hh:mm" ) } )
   Out( { hb_FSetDateTime( "a.bin" ), hb_FGetDateTime( "a.bin", @t ), Abs( t - hb_DateTime() ) < 0.01, hb_FSetDateTime( "none", Date() ), FError(), hb_FGetDateTime( "none", @t ), t, FError(), hb_FGetDateTime( "none", @d, @c ), d, c, hb_FGetDateTime( , @t ) } )
   Out( { hb_FSetAttr( "a.bin", 1 ), hb_FSetAttr( "a.bin", 0 ), hb_FSetAttr( "none", 0 ), FError() } )
   n := FOpen( "a.bin" )
   Out( { hb_FReadLen( n, 5 ), hb_FEof( n ), hb_FReadLen( n, 5 ), hb_FEof( n ), hb_FReadLen( n, 5 ), hb_FReadLen( n ), hb_FEof(), FError(), hb_FReadLen( 77, 5 ), FError() } )
   FClose( n )
   n := FOpen( "a.bin", 2 )
   Out( { hb_FLock( n, 0, 10 ), FError(), hb_FUnlock( n, 0, 10 ), hb_FLock( n, 0 ), hb_FLock( 99, 1, 1 ), FError(), hb_FUnlock(), FError() } )
   FClose( n )
   n := hb_FTempCreate( , "pre", , @c )
   Out( { n > 0, Left( hb_FNameNameExt( c ), 3 ), hb_DirSepAdd( hb_FNameDir( c ) ) == hb_DirSepAdd( hb_DirTemp() ), FWrite( n, "x" ), FClose( n ), hb_MemoRead( c ), FErase( c ) } )
   n := hb_FTempCreateEx( @c, ".", "pre", ".ext" )
   Out( { n > 0, Left( c, 5 ), Right( c, 4 ), Len( c ), FClose( n ), FErase( c ) } )
   Out( { hb_FTempCreateEx( @c, "none", "pre", ".ext" ), hb_FTempCreate( "none", , , @c ) } )
   c := hb_cwd()
   hb_DirCreate( "sub" )
   Out( { Right( c, 1 ), hb_cwd( "sub" ) == c, hb_cwd() == c + "sub" + hb_ps(), hb_cwd( ".." ) == c + "sub" + hb_ps(), hb_cwd( "none" ) == c, FError() } )
RETURN

/* A path with the separator of the system, and a value with it as "/". */
FUNCTION Os( cPath ) ; RETURN StrTran( cPath, "/", hb_ps() )
PROCEDURE Out( xValue )
   Line( Dump( xValue ) )
RETURN

PROCEDURE Line( cText )
   P( StrTran( cText, hb_ps(), "/" ) )
RETURN

FUNCTION Names( a )
   LOCAL r := {}, e
   FOR EACH e IN a ; AAdd( r, e[ 1 ] ) ; NEXT
RETURN ASort( r )

#include "include/show.inc"
