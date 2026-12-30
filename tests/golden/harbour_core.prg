// Shortened names of Clipper functions, hb_vf*(), hb_ArrayToParams() and other
// functions of the Harbour core. As in Harbour.

#include "fileio.ch"
PROCEDURE Main()

   LOCAL p, c, a := { 3, "x", .T. }, n, t, cF := "vf_test.tmp"

   ? Subs( "abcdef", 2, 3 ), Repl( "x", 3 ), Tran( 5, "999" ), Uppe( "a" ), LTri( "  z" ) + "|", Spac( 2 ) + "|", Valt( 1 ), Mont( hb_SToD( "20260302" ) )
   ? Type( "Subs( 'abc', 2 )" ), &( "Subs( 'abc', 2 )" )
   Show( 0, hb_ArrayToParams( a ), "end" )
   Show( hb_ArrayToParams( {} ) )
   ? Len( { 1, hb_ArrayToParams( a ), 2 } )
   ? Eval( {| ... | PCount() }, hb_ArrayToParams( a ), 1 )
   ? hb_i18n_gettext( "Text" ), hb_i18n_ngettext( 1, { "file", "files" } ), hb_i18n_ngettext( 3, { "file", "files" } ), hb_i18n_ngettext( 3, "one" )
   ? Eval( hb_macroBlock( "1 + 2" ) ), hb_macroBlock( 5 )
   ? hb_threadID()

   ? hb_vfOpen( "no/such/file" )
   p := hb_vfOpen( cF, FO_CREAT + FO_TRUNC + FO_READWRITE )
   ? ValType( p ), Empty( p ), HB_ISPOINTER( p )
   ? hb_vfWrite( p, "Hello world" ), hb_vfWrite( p, "12345", 2 ), hb_vfSize( p ), hb_vfEof( p )
   ? hb_vfSeek( p, 6 ), hb_vfReadLen( p, 5 ), hb_vfSeek( p, 0, FS_RELATIVE )
   c := Space( 4 )
   ? hb_vfReadAt( p, @c, , 0 ), c, hb_vfSeek( p, 0, FS_RELATIVE )
   c := Space( 40 )
   ? hb_vfRead( p, @c, 100 ), "[" + RTrim( c ) + "]", hb_vfEof( p )
   ? hb_vfWriteAt( p, "HELLO", , 0 ), hb_vfTrunc( p, 5 ), hb_vfSize( p )
   ? hb_vfLock( p, 0, 1 ), hb_vfUnlock( p, 0, 1 )
   hb_vfFlush( p )
   hb_vfCommit( p )
   ? hb_vfClose( p ), FError()
   BEGIN SEQUENCE WITH {| e | Break( e ) }
      hb_vfSize( p )
   RECOVER USING n
      ? n:subCode, n:operation, n:description
   END SEQUENCE
   BEGIN SEQUENCE WITH {| e | Break( e ) }
      Show( hb_ArrayToParams( 5 ) )
   RECOVER USING n
      ? n:subCode, n:operation, n:description
   END SEQUENCE
   ? hb_vfLoad( cF ), hb_vfLoad( cF, 3 ), hb_vfLoad( "nofile" )
   ? hb_vfCopyFile( cF, "vf_2.tmp" ), hb_vfRename( "vf_2.tmp", "vf_3.tmp" ), hb_vfMoveFile( "vf_3.tmp", "vf_4.tmp" ), hb_vfExists( "vf_4.tmp" ), hb_vfSize( "vf_4.tmp" )
   ? hb_vfTimeSet( cF, hb_SToT( "20250102030405" ) ), hb_vfTimeGet( cF, @t ), hb_TToS( t )
   ? hb_vfErase( "vf_4.tmp" ), hb_vfErase( "vf_4.tmp" ), FError()
   ? hb_vfDirMake( "vf_dir" ), hb_vfDirMake( "vf_dir" ), hb_vfDirExists( "vf_dir" ), hb_vfDirRemove( "vf_dir" ), hb_vfDirRemove( "vf_dir" )
   ? hb_vfSave( cF, "new" ), hb_vfLoad( cF ), hb_vfErase( cF )
   p := hb_vfTempFile( @c, ".", "pre", ".txt" )
   ? ValType( p ), hb_vfExists( c ), hb_vfClose( p ), hb_vfErase( c )

   RETURN

PROCEDURE Show( ... )

   LOCAL x

   ? PCount()
   FOR EACH x IN hb_AParams()
      ?? "", x
   NEXT

   RETURN
