// PageScript-compatible printing (lib/pscript.prg): settings of the PS*
// functions and a PDF document with text, frames, ellipses and lines.
#include "pscript.ch"

PROCEDURE Main()
   LOCAL nLoop, cPdf, aOld

   HB_SetCodepage( "CSWIN" )

   ? "before init", PSGetUnit(), PSBeginDoc(), PSGetFontName()
   ? "init", PSInit(), PSVersion(), PSGetVersion()
   ? "unit", PSGetUnit(), PSSetUnit( APS_INCH ), PSGetUnit(), PSSetUnit( APS_MILL )
   ? "coor", PSGetCoorSystem(), "cpi", PSGetCPI(), "lpi", PSGetLPI()
   ? "decimal", PSSetDecimalSep( "," ), PSGetDecimalSep(), PSSetDecimalSep( "." )
   aOld := PSSetFont( APS_TIMES, APS_BOLD, 12.5, APS_RED, APS_NONE, 0 )
   ? "font", Len( aOld ), PSGetFontName(), PSGetFontStyle(), PSGetFontSize(), ;
      PSGetFontFColor(), PSGetFontBColor()
   ? "border", PSSetBorder( 2, RGB( 1, 2, 3 ) )[ 1 ], PSGetBorderThickness(), PSGetBorderColor()
   ? "fill", PSSetFill( APS_YELLOW, APS_CROSS )[ 2 ], PSGetFillColor(), PSGetFillPattern()
   ? "orientation", PSSetOrientation( 5 ), PSGetOrientation(), PSSetOrientation( APS_LANDSCAPE ), PSGetOrientation()
   PSSetOrientation( APS_PORTRAIT )
   ? "ascii", PSAsciiToAnsi( .T. ), PSGetAsciiToAnsi()
   ? "watermark", ValType( PSWaterMark( {| o | o:TextOut( 5, 5, "W" ) }, .F. ) )
   ? "rowcol", PSSetRowCol( 70, 132 )[ 1 ], PSGetCPI(), PSGetLPI()
   PSSetCPI( 10 )
   PSSetLPI( 6 )

   PSSetDevice( DEV_PDFFILE )
   PSSetFileName( "ps_test.pdf" )
   PSSetPageSize( DMPAPER_A4 )
   ? "page", PSGetMaxWidth(), PSGetMaxHeight(), PSGetPrinterCapsEx( APC_PAPERWIDTH ), ;
      PSGetPrinterCapsEx( APC_HPIXELS ), PSGetPrinterCaps()[ 2 ]
   ? "paper", PSGetPaperCount() > 0, PSGetPaperNumbers( 1 ), PSGetPaperNames( 1 )
   PSSetFont( APS_ARIAL, APS_PLAIN, 10, APS_BLACK, APS_NONE, 0 )
   PSSetBorder( 1, APS_BLACK )
   PSSetFill( APS_NONE, APS_SOLID )
   ? "width", PSGetTextWidth( "Patterns" ), PSGetTextHeight( "X" )

   ? "begin", PSBeginDoc( , "rHarbour PS test", APS_PORTRAIT )
   @ 10, 10 TEXTOUT "Patterns" STYLE APS_BOLD
   FOR nLoop := APS_SOLID TO APS_VERTICAL
      @ 15, nLoop * 10 + 10 FRAME TO 25, nLoop * 10 + 20 THICKNESS .5 COLOR APS_RED, APS_BLUE PATTERN nLoop
   NEXT
   @ 27.5, 10 LINE TO 27.5, 190 THICKNESS 1 COLOR APS_BLACK
   @ 30, 10 TEXTOUT 1234.5 PICTURE "999,999.99"
   @ 30, 100 TEXTOUT "right" JUSTIFY APS_RIGHT
   PSTextOut( , , "+next" )
   @ 35, 10 TEXTOUT Chr( 232 ) + "esky" FONT APS_COURIER SIZE 12 ANGLE 90
   @ 40, 10 TO 60, 60 TEXTBOX Replicate( "word ", 30 ) JUSTIFY APS_CENTER COLOR APS_BLACK, APS_PALEGRAY THICKNESS 1
   @ 40, 100 ELLIPSE TO 60, 150 THICKNESS 2 COLOR APS_BLUE, APS_YELLOW
   PSFrame( 65, 10, 80, 60, 1, APS_GREEN, APS_NONE, APS_SOLID, 3 )
   PSNewPage()
   PSSetUnit( APS_TEXT )
   @ 1, 0 TEXTOUT "page two"
   PSEndDoc()

   cPdf := MemoRead( "ps_test.pdf" )
   ? "pdf", Left( cPdf, 8 ), "%%EOF" $ cPdf, "/Count 2" $ cPdf
   ? "fonts", "/Helvetica-Bold" $ cPdf, "/Courier " $ cPdf, "/ccaron" $ cPdf
   ? "text", "(Patterns) Tj" $ cPdf, "1,234.50) Tj" $ cPdf, "(+next) Tj" $ cPdf
   ? "colors", "0 0 1 rg" $ cPdf, "1 0 0 RG" $ cPdf, "1 1 0 rg" $ cPdf
   ? "box", "0.753 0.753 0.753 rg" $ cPdf, "(word word" $ cPdf, "(W) Tj" $ cPdf
   FErase( "ps_test.pdf" )

   ? "stubs", PSPrnChanged(), ValType( PSSetTimeSlice() ), PSSendMail()[ 1 ]
   PSShutDown()
   ? "after shutdown", PSGetUnit()
   RETURN
