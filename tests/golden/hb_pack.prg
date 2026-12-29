// Check sums and compression in memory.
PROCEDURE Main()
   LOCAL c, d, n, a, x
   // sums
   FOR EACH c IN { "", "123456789", Replicate( "ab" + Chr( 255 ), 500 ) }
      Show( { hb_crc16( c ), hb_crc16( c, 5 ), hb_crc32( c ), hb_crc32( c, 7 ), hb_adler32( c ), hb_adler32( c, 1 ), hb_crc( c ), hb_crc( c, 3, 0x104C11DB7 ), hb_crc( c, 0, 0x107 ), hb_crcct( c ), hb_crcct( c, 5, 0x18005 ), hb_crcct( c, 0, 0x104C11DB7 ), hb_crcct( c, 0, 0x25 ), hb_crcct( c, 1, 0x107 ), hb_crc( c, 0, 0x25 ) } )
   NEXT
   Err( {|| hb_crc( 5 ) } )
   Err( {|| hb_adler32() } )
   Err( {|| hb_crc32( 5 ) } )
   // zlib
   c := Replicate( "Hello world! ", 40 )
   x := hb_ZCompress( c )
   Show( { Len( x ) < 100, hb_ZUncompress( x ) == c, hb_ZUncompressLen( x ), hb_ZUncompressLen( x, @n ), n } )
   Show( { hb_ZUncompress( x, 100, @n ), n, hb_ZUncompress( x, 1000, @n ) == c, n, hb_ZUncompress( Left( x, 15 ), , @n ), n, hb_ZUncompress( "blabla", , @n ), n, hb_ZUncompressLen( "blabla", @n ), n, hb_ZUncompressLen( Left( x, 15 ), @n ), n } )
   Show( { hb_ZCompress( c, 5, @n ), n, hb_ZCompress( "", , @n ), n, hb_ZUncompress( "" ), hb_ZUncompressLen( "" ), hb_ZCompressBound( 1000 ), hb_ZCompressBound( c ), hb_gzCompressBound( 10 ) } )
   a := Space( 600 ) ; x := hb_ZUncompress( hb_ZCompress( c ), @a, @n )
   Show( { x == c, Len( a ), Left( a, 20 ), Right( a, 85 ), n } )
   x := hb_gzCompress( c, , , 9 )
   Show( { hb_StrToHex( Left( x, 3 ) ), hb_ZUncompress( x ) == c } )
   FOR n := -6 TO 2 ; Show( hb_ZError( n ) ) ; NEXT
   Err( {|| hb_ZCompress( 5 ) } )
   Err( {|| hb_ZUncompress() } )
   Err( {|| hb_ZCompressBound() } )
   Err( {|| hb_ZUncompressLen( 1 ) } )
   c := Replicate( "Hello world! ", 40 ) ; x := HB_Compress( c )
   Show( { Len( x ) < 100, HB_Uncompress( Len( c ), x ) == c, HB_CompressError(), HB_Uncompress( 10, x ), HB_CompressError(), HB_Uncompress( 1000, "blabla" ), HB_CompressError(), HB_Uncompress( 1000, Left( x, 12 ) ), HB_CompressError(), HB_Uncompress( 1000, x ) == c, HB_CompressError() } )
   Show( { HB_Uncompress( 1000, HB_Compress( 9, c, 20 ) ), HB_CompressBufLen( 0 ), HB_CompressBufLen( 100 ), HB_CompressBufLen( 101 ), HB_CompressBufLen( 1234 ), HB_CompressErrorDesc( -3 ), HB_CompressErrorDesc( 0 ), HB_CompressErrorDesc( -5 ) } )
   d := Space( 600 )
   Show( { HB_Uncompress( 600, x, Len( x ), @d ), Left( d, 15 ), Len( d ), Right( d, 3 ) } )
   d := Space( 5 ) ; n := 5
   Show( { HB_Compress( c, Len( c ), @d, @n ), HB_CompressError() } )
   Err( {|| HB_Uncompress( 600, x, Len( x ), @d ) } )
   Err( {|| HB_Compress( 5 ) } )
   Err( {|| HB_Uncompress( "a" ) } )
RETURN

#include "include/show.inc"
