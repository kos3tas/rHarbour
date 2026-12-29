// PageScript-compatible printing (lib/pscript.prg): pictures, Code 39 and
// Code 128 barcodes and a QR code in a PDF document.
#include "pscript.ch"

PROCEDURE Main()
   LOCAL cPdf

   // A BMP picture of 2 x 1 pixels: red and blue.
   MemoWrit( "ps_pic.bmp", "BM" + Le4( 62 ) + Le4( 0 ) + Le4( 54 ) + ;
      Le4( 40 ) + Le4( 2 ) + Le4( 1 ) + Chr( 1 ) + Chr( 0 ) + Chr( 24 ) + Chr( 0 ) + ;
      Le4( 0 ) + Le4( 8 ) + Le4( 0 ) + Le4( 0 ) + Le4( 0 ) + Le4( 0 ) + ;
      Chr( 0 ) + Chr( 0 ) + Chr( 255 ) + Chr( 255 ) + Chr( 0 ) + Chr( 0 ) + Chr( 0 ) + Chr( 0 ), .F. )

   PSInit()
   PSSetDevice( DEV_PDFFILE )
   PSSetFileName( "ps_img.pdf" )
   PSSetUnit( APS_MILL )
   PSBeginDoc()
   PSBitmap( 10, 10, 30, 50, "ps_pic.bmp" )
   PSBitmap( 10, 60, 30, 0, "ps_pic.bmp", RGB( 255, 0, 0 ) )
   PSBitmap( 40, 10, 60, 30, "ps_pic.bmp", , .T. )
   PSBitmap( 70, 10, 0, 30, "ps_pic.bmp" )
   PSBitmap( 40, 60, 60, 80, "missing.bmp" )
   PSBarCode( 100, 10, "abc-12", 36, 1, .T., APS_BC39 )
   PSBarCode( 100, 100, "Hello 128", 36, .5, .F. )
   PSBarCode( 130, 10, "DOWN", , , , , .T. )
   PSQRCode( 130, 100, "rHarbour", 1, 130 )
   PSEndDoc()

   cPdf := MemoRead( "ps_img.pdf" )
   ? "images", "/Subtype /Image /Width 2 /Height 1" $ cPdf, "/Im0 Do" $ cPdf, "/Im1 Do" $ cPdf, ;
      "/Im2 Do" $ cPdf, "/Mask [255 255 0 0 0 0]" $ cPdf, "/FlateDecode" $ cPdf
   ? "texts", "(ABC-12) Tj" $ cPdf, "(Hello 128) Tj" $ cPdf, "(DOWN) Tj" $ cPdf
   ? "bars", ( Len( cPdf ) - Len( StrTran( cPdf, " re" + Chr( 10 ), "" ) ) ) / 4 > 150
   FErase( "ps_img.pdf" )
   FErase( "ps_pic.bmp" )
   RETURN

STATIC FUNCTION Le4( n )
   RETURN Chr( n % 256 ) + Chr( Int( n / 256 ) % 256 ) + Chr( Int( n / 65536 ) % 256 ) + Chr( Int( n / 16777216 ) )
