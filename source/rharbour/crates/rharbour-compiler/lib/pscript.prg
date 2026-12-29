/*
 * Printing compatible with PageScript 32 (part of the rHarbour library):
 * the class TPageScript and the PS* functions that programs written for
 * PageScript 32 call. The documents go to a Windows printer or a PDF
 * file through the natives __PS* of the runtime (rtl/pscript.rs); no
 * PScript.dll is needed.
 *
 * Written for rHarbour after the interface of the Harbour wrapper of
 * PageScript 32 (TPScript.prg of Pagescript32.com: names, parameters,
 * defaults); the code is rHarbour's own.
 */

#include "hbclass.ch"
#include "pscript.ch"
#include "set.ch"
#include "fileio.ch"
#include "common.ch"

STATIC s_oPS
STATIC s_lInit := .F.

CREATE CLASS TPageScript

   EXPORTED:

   VAR nError      INIT PSE_NOERROR
   VAR nUnit       INIT APS_MILL
   VAR aPrinters   INIT {}
   VAR bWaterMark
   VAR nWaterMark  INIT AWM_NONE
   VAR lFromDialog INIT .F.
   VAR lClipper    INIT .F.
   VAR aDocInfo
   VAR hDll        INIT 0

   METHOD New()
   METHOD Init()
   METHOD Abort()
   METHOD BarCode( nTop, nLeft, cCode, nHeight, nThick, lPrintText, nType, lVertical )
   METHOD BarCodeEx( nTop, nLeft, cCode, nHeight, nThick, nType, lValidate )
   METHOD QRCode( nTop, nLeft, cCode, nVersion, nSize, nModuleWidth )
   METHOD BeginDoc( nPrinter, cTitle, nOrientation, nCopies, nPageSize, nDuplex, nPaperBin )
   METHOD BeginDocEx()
   METHOD BeginEmuDoc( nPrinter, cTitle, nOrientation, nCopies, cFont )
   METHOD BeginRawDoc( nPrinter, cTitle )
   METHOD Bitmap( nTop, nLeft, nBottom, nRight, cBitmap, nTransColor, lKeepRatio )
   METHOD Ellipse( nTop, nLeft, nBottom, nRight, nThick, nBorderColor, nFillColor, nPattern )
   METHOD EllipseEx( nTop, nLeft, nBottom, nRight )
   METHOD EndDoc()
   METHOD EndEmuDoc()
   METHOD EndRawDoc()
   METHOD FindPrinter( cPrinter )
   METHOD Frame( nTop, nLeft, nBottom, nRight, nThick, nBorderColor, nFillColor, nPattern, nRadius )
   METHOD FrameEx( nTop, nLeft, nBottom, nRight, nRadius )
   METHOD GetAsciiToAnsi()          INLINE __PSSet( "ASCIITOANSI" )
   METHOD GetBorderColor()          INLINE __PSSet( "BORDERCOLOR" )
   METHOD GetBorderThickness()      INLINE __PSSet( "BORDERWIDTH" )
   METHOD GetCoorSystem()           INLINE __PSSet( "COOR" )
   METHOD GetCopies()               INLINE __PSSet( "COPIES" )
   METHOD GetCPI()                  INLINE __PSSet( "CPI" )
   METHOD GetDecimalSep()           INLINE __PSSet( "DECIMAL" )
   METHOD GetDefaultPrinter()       INLINE __PSDefPrinter() + 1
   METHOD GetDuplex()               INLINE __PSSet( "DUPLEX" )
   METHOD GetFillColor()            INLINE __PSSet( "FILLCOLOR" )
   METHOD GetFillPattern()          INLINE __PSSet( "FILLPATTERN" )
   METHOD GetFonts()                INLINE __PSFonts()
   METHOD GetFontAngle()            INLINE __PSSet( "FONTANGLE" )
   METHOD GetFontCount()            INLINE Len( __PSFonts() )
   METHOD GetFontName()             INLINE __PSSet( "FONTNAME" )
   METHOD GetFontNames( nFontIndex )
   METHOD GetFontJustify()          INLINE __PSSet( "JUSTIFY" )
   METHOD GetFontStyle()            INLINE __PSSet( "FONTSTYLE" )
   METHOD GetFontSize()             INLINE __PSSet( "FONTSIZE" )
   METHOD GetFontFColor()           INLINE __PSSet( "FONTFCOLOR" )
   METHOD GetFontBColor()           INLINE __PSSet( "FONTBCOLOR" )
   METHOD GetJustify()              INLINE __PSSet( "JUSTIFY" )
   METHOD GetLPI()                  INLINE __PSSet( "LPI" )
   METHOD GetMaxHeight()            INLINE __PSPage()[ 2 ]
   METHOD GetMaxWidth()             INLINE __PSPage()[ 1 ]
   METHOD GetOrientation()          INLINE __PSSet( "ORIENTATION" )
   METHOD GetPageSize()             INLINE __PSSet( "PAGESIZE" )
   METHOD GetPaperBin()             INLINE iif( __PSIsDoc(), -1, __PSSet( "BIN" ) )
   METHOD GetPaperBins()            INLINE __PSBins()
   METHOD GetPaperBinCount()        INLINE Len( __PSBins() )
   METHOD GetPaperBinNames( nIndex )
   METHOD GetPaperBinNumbers( nIndex )
   METHOD GetPaperCount()           INLINE Len( __PSPapers() )
   METHOD GetPaperNames( nIndex )
   METHOD GetPaperNumbers( nIndex )
   METHOD GetPrinter()
   METHOD GetPrinters()
   METHOD GetPrinterCaps()          INLINE __PSCaps()
   METHOD GetPrinterCapsEx( nCap )
   METHOD GetPrinterCount()         INLINE Len( __PSPrinters() )
   METHOD GetPrinterHandle()        INLINE 0
   METHOD GetPrinterNames( nPrinter )
   METHOD GetPrinterName( nPrinter ) INLINE ::GetPrinterNames( nPrinter )
   METHOD GetTextHeight( cText )    INLINE __PSTextHeight( cText )
   METHOD GetTextWidth( cText )     INLINE __PSTextWidth( iif( HB_ISSTRING( cText ), cText, "" ) )
   METHOD GetTitle()                INLINE __PSSet( "TITLE" )
   METHOD GetUnit()                 INLINE __PSSet( "UNIT" )
   METHOD GetUseDIB()               INLINE __PSSet( "USEDIB" )
   METHOD GetVersion()              INLINE __PSSet( "VERSION" )
   METHOD GetXerox()                INLINE __PSSet( "XEROX" )
   METHOD IsPreviewVisible()        INLINE .F.
   METHOD Line( nTop, nLeft, nBottom, nRight, nThick, nBorderColor )
   METHOD LineEx( nTop, nLeft, nBottom, nRight )
   METHOD NewPage()
   METHOD PrintDialog()
   METHOD PrintEmuFile( cFileName, lDelete, nPrinter, cTitle, nOrientation, nCopies, cFont )
   METHOD PrintRawFile( cFileName, lDelete, nPrinter, cTitle )
   METHOD SetAsciiToAnsi( lValue )
   METHOD SetBorder( nThickness, nBorderColor )
   METHOD SetBorderColor( nBorderColor )
   METHOD SetBorderThickness( nThickness )
   METHOD SetClipperComp( lClipper )
   METHOD SetCoorSystem( nCoor )
   METHOD SetCPI( nCPI )
   METHOD SetCopies( nCopies )
   METHOD SetDecimalSep( cSep )
   METHOD SetDevice( nDevice )
   METHOD SetDirectPrint( lDirect )
   METHOD SetDuplex( nDuplex )
   METHOD SetFileName( cFileName )
   METHOD SetFill( nFillColor, nFillPattern )
   METHOD SetFillColor( nFillColor )
   METHOD SetFillPattern( nFillPattern )
   METHOD SetFontAttributes( cFont, nStyle, nSize, nTFColor, nTBColor, nAngle )
   METHOD SetFontAngle( nAngle )
   METHOD SetFontBColor( nTBColor )
   METHOD SetFontFColor( nTFColor )
   METHOD SetFontName( cFont )
   METHOD SetFontSize( nSize )
   METHOD SetFontStyle( nStyle )
   METHOD SetJustify( nJustify )
   METHOD SetLPI( nLPI )
   METHOD SetOrientation( nOrientation )
   METHOD SetPageSize( nPageSize )
   METHOD SetPaperBin( nPaperBin )
   METHOD SetPDFCharSet( nCharSet )
   METHOD SetPDFOwnerPassword( cPassword )
   METHOD SetPDFUserPassword( cPassword )
   METHOD SetPDFEncoding( nEncoding )
   METHOD SetPDFVersion( nVersion )
   METHOD SetPDFEmbeddedFonts( nEmbedded )
   METHOD ShowPDF( lShow )
   METHOD SetPWState( nState )      INLINE Self
   METHOD SetPWPosition( nLeft, nTop ) INLINE Self
   METHOD SetPWSize( nWidth, nHeight ) INLINE Self
   METHOD SetPWBounds( nLeft, nTop, nWidth, nHeight ) INLINE Self
   METHOD SetPWZoomLevel( nZoomLevel ) INLINE Self
   METHOD SetPWColors( nBackground, nPaper, nShadow, nToolbar ) INLINE Self
   METHOD SetPrinter( nPrinter )
   METHOD SetRowCol( nRow, nCol )
   METHOD SetTitle( cTitle )
   METHOD SetUnit( nUnit )
   METHOD SetUseDIB( lUseDIB )
   METHOD SetXerox( lXerox )
   METHOD TextBox( nTop, nLeft, nBottom, nRight, cText, nJustify, cFont, nSize, nStyle, nFColor, nBColor, nThick )
   METHOD TextBoxEx( nTop, nLeft, nBottom, nRight, cText )
   METHOD TextOut( nTop, nLeft, xValue, cPicture, nJustify, cFont, nSize, nStyle, nTFColor, nTBColor, nAngle )
   METHOD TextOutEx( nTop, nLeft, xValue, cPicture )
   METHOD WaterMark( bWaterMark, nWaterMark )

   HIDDEN:

   METHOD Mark( nWhen )
   METHOD RedirectPrinter( nPrinter, cTitle, nOrientation, nCopies, cFont )
   METHOD RestorePrinter()

ENDCLASS

METHOD New() CLASS TPageScript
   RETURN ::Init()

/* The engine starts with millimetres and the top/left coordinates. */
METHOD Init() CLASS TPageScript
   ::aDocInfo := DocInfo()
   ::nUnit := APS_MILL
   ::nError := PSE_NOERROR
   __PSSet( "UNIT", APS_MILL )
   __PSSet( "COOR", APS_TOPLEFT )
   __PSSet( "INIT", .T. )
   RETURN Self

STATIC FUNCTION DocInfo()
   RETURN { 0, "", "", APS_PORTRAIT, 1, APS_COURIER }

METHOD Abort() CLASS TPageScript
   __PSAbort()
   ::lFromDialog := .F.
   RETURN Self

/* Code 128 (set B) or Code 39: bars nHeight points high, modules nThick
   points wide, the code in Arial of 8 points under them. */
METHOD BarCode( nTop, nLeft, cCode, nHeight, nThick, lPrintText, nType, lVertical ) CLASS TPageScript
   hb_Default( @nHeight, 36 )
   hb_Default( @nThick, 1 )
   hb_Default( @lPrintText, .T. )
   hb_Default( @nType, APS_BC128 )
   hb_Default( @lVertical, .F. )
   IF HB_ISSTRING( cCode )
      IF nType == APS_BC39
         cCode := Upper( cCode )
      ENDIF
      __PSBarCode( nTop, nLeft, cCode, Int( nHeight ), nThick, lPrintText, Int( nType ), lVertical )
   ENDIF
   RETURN NIL

METHOD BarCodeEx( nTop, nLeft, cCode, nHeight, nThick, nType, lValidate ) CLASS TPageScript
   HB_SYMBOL_UNUSED( lValidate )
   RETURN ::BarCode( nTop, nLeft, cCode, nHeight, nThick, .T., nType, .F. )

/* The QR code is nSize pixels of 1/96 inch wide (default 100), in the
   smallest version from nVersion that holds the text; the module width
   follows from the size. */
METHOD QRCode( nTop, nLeft, cCode, nVersion, nSize, nModuleWidth ) CLASS TPageScript
   HB_SYMBOL_UNUSED( nModuleWidth )
   IF HB_ISSTRING( cCode )
      __PSQRCode( nTop, nLeft, cCode, Int( hb_DefaultValue( nVersion, 1 ) ), Int( hb_DefaultValue( nSize, 100 ) ) )
   ENDIF
   RETURN NIL

METHOD BeginDoc( nPrinter, cTitle, nOrientation, nCopies, nPageSize, nDuplex, nPaperBin ) CLASS TPageScript
   ::SetTitle( cTitle )
   IF ! ::lFromDialog
      ::SetPrinter( nPrinter )
      ::SetPageSize( nPageSize )
      ::SetPaperBin( nPaperBin )
      ::SetDuplex( nDuplex )
      ::SetOrientation( nOrientation )
      ::SetCopies( nCopies )
   ENDIF
   RETURN ::BeginDocEx()

METHOD BeginDocEx() CLASS TPageScript
   ::nError := __PSBeginDoc()
   ::Mark( AWM_BACKGROUND )
   RETURN ::nError

/* Evaluates the watermark when it belongs to this moment. */
METHOD Mark( nWhen ) CLASS TPageScript
   IF ::nWaterMark == nWhen .AND. HB_ISBLOCK( ::bWaterMark )
      Eval( ::bWaterMark, Self )
   ENDIF
   RETURN Self

/* BeginEmuDoc() and BeginRawDoc(): the output of ? and @ SAY goes to a
   file named after the time, which EndEmuDoc() and EndRawDoc() print. */
METHOD RedirectPrinter( nPrinter, cTitle, nOrientation, nCopies, cFont ) CLASS TPageScript
   ::aDocInfo := { nPrinter, cTitle, StrTran( Time(), ":", "-" ) + ".PRN", ;
                   nOrientation, nCopies, cFont }
   Set( _SET_PRINTER, .T. )
   Set( _SET_CONSOLE, .F. )
   Set( _SET_DEVICE, "PRINTER" )
   Set( _SET_PRINTFILE, ::aDocInfo[ 3 ], .F. )
   RETURN ::nError

METHOD RestorePrinter() CLASS TPageScript
   Set( _SET_CONSOLE, .T. )
   Set( _SET_PRINTER, .F. )
   Set( _SET_PRINTFILE, "" )
   Set( _SET_DEVICE, "SCREEN" )
   SetPRC( 0, 0 )
   RETURN Self

METHOD BeginEmuDoc( nPrinter, cTitle, nOrientation, nCopies, cFont ) CLASS TPageScript
   RETURN ::RedirectPrinter( hb_DefaultValue( nPrinter, 0 ), cTitle, ;
      hb_DefaultValue( nOrientation, APS_PORTRAIT ), nCopies, ;
      hb_DefaultValue( cFont, APS_COURIER ) )

METHOD BeginRawDoc( nPrinter, cTitle ) CLASS TPageScript
   RETURN ::RedirectPrinter( nPrinter, cTitle, APS_PORTRAIT, 1, APS_COURIER )

METHOD EndEmuDoc() CLASS TPageScript
   LOCAL a := ::aDocInfo
   ::RestorePrinter()
   ::PrintEmuFile( a[ 3 ], .T., a[ 1 ], a[ 2 ], a[ 4 ], a[ 5 ], a[ 6 ] )
   ::aDocInfo := DocInfo()
   RETURN NIL

METHOD EndRawDoc() CLASS TPageScript
   LOCAL a := ::aDocInfo
   ::RestorePrinter()
   ::PrintRawFile( a[ 3 ], .T., a[ 1 ], a[ 2 ] )
   ::aDocInfo := DocInfo()
   RETURN NIL

/* BMP, GIF, PNG and JPEG files; see Engine::bitmap() of the runtime for
   the sizes. */
METHOD Bitmap( nTop, nLeft, nBottom, nRight, cBitmap, nTransColor, lKeepRatio ) CLASS TPageScript
   IF HB_ISSTRING( cBitmap ) .AND. File( cBitmap )
      __PSBitmap( nTop, nLeft, hb_DefaultValue( nBottom, 0 ), hb_DefaultValue( nRight, 0 ), cBitmap, ;
         hb_DefaultValue( nTransColor, APS_NONE ), hb_DefaultValue( lKeepRatio, .F. ) )
   ENDIF
   RETURN Self

METHOD Ellipse( nTop, nLeft, nBottom, nRight, nThick, nBorderColor, nFillColor, nPattern ) CLASS TPageScript
   __PSEllipse( nTop, nLeft, nBottom, nRight, nThick, nBorderColor, nFillColor, nPattern )
   RETURN Self

METHOD EllipseEx( nTop, nLeft, nBottom, nRight ) CLASS TPageScript
   __PSEllipse( nTop, nLeft, nBottom, nRight )
   RETURN Self

METHOD EndDoc() CLASS TPageScript
   ::Mark( AWM_FOREGROUND )
   __PSEndDoc()
   ::lFromDialog := .F.
   RETURN Self

METHOD FindPrinter( cPrinter ) CLASS TPageScript
   LOCAL cName
   IF HB_ISSTRING( cPrinter ) .AND. Len( cPrinter ) > 0
      cName := AllTrim( Upper( cPrinter ) )
      RETURN AScan( ::GetPrinters(), {| x | AllTrim( Upper( x ) ) == cName } )
   ENDIF
   RETURN -1

METHOD Frame( nTop, nLeft, nBottom, nRight, nThick, nBorderColor, nFillColor, nPattern, nRadius ) CLASS TPageScript
   __PSFrame( nTop, nLeft, nBottom, nRight, nThick, nBorderColor, nFillColor, nPattern, nRadius )
   RETURN Self

METHOD FrameEx( nTop, nLeft, nBottom, nRight, nRadius ) CLASS TPageScript
   __PSFrame( nTop, nLeft, nBottom, nRight, , , , , nRadius )
   RETURN Self

/* The n-th item (from 1) of a list, or the empty value. */
STATIC FUNCTION Item( aList, nIndex, xEmpty, nPart )
   IF HB_ISNUMERIC( nIndex ) .AND. nIndex >= 1 .AND. nIndex <= Len( aList )
      RETURN iif( nPart == NIL, aList[ nIndex ], aList[ nIndex, nPart ] )
   ENDIF
   RETURN xEmpty

METHOD GetFontNames( nFontIndex ) CLASS TPageScript
   RETURN Item( __PSFonts(), nFontIndex, "" )

METHOD GetPaperBinNames( nIndex ) CLASS TPageScript
   RETURN Item( __PSBins(), nIndex, "", 2 )

METHOD GetPaperBinNumbers( nIndex ) CLASS TPageScript
   RETURN Item( __PSBins(), nIndex, -1, 1 )

METHOD GetPaperNames( nIndex ) CLASS TPageScript
   RETURN Item( __PSPapers(), nIndex, "", 2 )

METHOD GetPaperNumbers( nIndex ) CLASS TPageScript
   RETURN Item( __PSPapers(), nIndex, -1, 1 )

METHOD GetPrinter() CLASS TPageScript
   LOCAL n := __PSSet( "PRINTER" )
   RETURN iif( n < 0, __PSDefPrinter(), n ) + 1

METHOD GetPrinters() CLASS TPageScript
   ::aPrinters := __PSPrinters()
   RETURN AClone( ::aPrinters )

/* APC_* (1 to 9) or the GetDeviceCaps() index of the value. */
METHOD GetPrinterCapsEx( nCap ) CLASS TPageScript
   LOCAL nAt
   IF ! HB_ISNUMERIC( nCap )
      RETURN -1
   ENDIF
   IF nCap < 1 .OR. nCap > 9
      nAt := AScan( { 110, 111, 8, 10, 113, 112, 88, 90, 12 }, nCap )
      IF nAt == 0
         nAt := iif( nCap == 24, 9, 0 )
      ENDIF
      nCap := nAt
   ENDIF
   RETURN iif( nCap == 0, -1, __PSCaps()[ nCap ] )

METHOD GetPrinterNames( nPrinter ) CLASS TPageScript
   RETURN Item( __PSPrinters(), nPrinter, "" )

METHOD Line( nTop, nLeft, nBottom, nRight, nThick, nBorderColor ) CLASS TPageScript
   __PSLine( nTop, nLeft, nBottom, nRight, nThick, nBorderColor )
   RETURN NIL

METHOD LineEx( nTop, nLeft, nBottom, nRight ) CLASS TPageScript
   __PSLine( nTop, nLeft, nBottom, nRight )
   RETURN NIL

METHOD NewPage() CLASS TPageScript
   ::Mark( AWM_FOREGROUND )
   __PSNewPage()
   ::Mark( AWM_BACKGROUND )
   RETURN NIL

/* The print dialog of Windows; the printer and settings it chooses are
   kept by the next BeginDoc(). Outside Windows there is no dialog and it
   returns .T. */
METHOD PrintDialog() CLASS TPageScript
   ::lFromDialog := __PSPrintDialog()
   RETURN ::lFromDialog

/* Prints a text file of the printer redirection: CR LF ends a line,
   Chr(12) the page, ESC with B/b, I/i, U/u, S/s switches bold, italic,
   underline and strikeout on and off, ESC with Chr(7), 10, 12, 15, 17,
   18, 20 sets 8 to 20 characters per inch and ESC with Chr(6) or Chr(8)
   the lines per inch. */
METHOD PrintEmuFile( cFileName, lDelete, nPrinter, cTitle, nOrientation, nCopies, cFont ) CLASS TPageScript
   LOCAL cData, nLen, nPos, nChar, nCode, nAt
   LOCAL nRow := 0, nCol := 0, nStyle := APS_PLAIN, cLine := ""
   LOCAL nSaveUnit, lOk

   hb_Default( @lDelete, .T. )
   hb_Default( @nOrientation, APS_PORTRAIT )
   hb_Default( @nPrinter, 0 )
   hb_Default( @cFont, APS_COURIER )

   lOk := HB_ISSTRING( cFileName ) .AND. File( cFileName )
   IF lOk
      cData := MemoRead( cFileName )
      ::BeginDoc( nPrinter, cTitle, nOrientation, nCopies )
      nSaveUnit := ::GetUnit()
      ::SetUnit( APS_TEXT )
      ::SetFontAttributes( cFont, APS_PLAIN, 12 )
      nLen := Len( cData )
      nPos := 1
      DO WHILE nPos <= nLen
         nChar := Asc( SubStr( cData, nPos, 1 ) )
         DO CASE
         CASE nChar == 27 .AND. nPos < nLen
            EmuFlush( Self, nRow, @nCol, @cLine, nStyle )
            nPos++
            nCode := Asc( SubStr( cData, nPos, 1 ) )
            nAt := At( Chr( nCode ), "BIUS" )
            IF nAt > 0
               nStyle := hb_BitOr( nStyle, { APS_BOLD, APS_ITALIC, APS_UNDERLINE, APS_STRIKEOUT }[ nAt ] )
            ELSEIF ( nAt := At( Chr( nCode ), "bius" ) ) > 0
               nStyle := hb_BitAnd( nStyle, hb_BitNot( { APS_BOLD, APS_ITALIC, APS_UNDERLINE, APS_STRIKEOUT }[ nAt ] ) )
            ELSEIF nCode == 7
               ::SetCPI( 8 )
            ELSEIF AScan( { 10, 12, 15, 17, 18, 20 }, nCode ) > 0
               ::SetCPI( nCode )
            ELSEIF nCode == 6 .OR. nCode == 8
               ::SetLPI( nCode )
            ENDIF
         CASE nChar == 12
            EmuFlush( Self, nRow, @nCol, @cLine, nStyle )
            nRow := 0
            nCol := 0
            ::NewPage()
         CASE nChar == 13
            EmuFlush( Self, nRow, @nCol, @cLine, nStyle )
            IF SubStr( cData, nPos + 1, 1 ) == Chr( 10 )
               nPos++
               nRow++
            ENDIF
            nCol := 0
         CASE nChar == 10
            EmuFlush( Self, nRow, @nCol, @cLine, nStyle )
            nRow++
            nCol := 0
         OTHERWISE
            cLine += Chr( nChar )
         ENDCASE
         nPos++
      ENDDO
      EmuFlush( Self, nRow, @nCol, @cLine, nStyle )
      ::SetUnit( nSaveUnit )
      ::EndDoc()
   ENDIF
   IF lDelete .AND. HB_ISSTRING( cFileName )
      FErase( cFileName )
   ENDIF
   SetPRC( 0, 0 )
   RETURN lOk

STATIC PROCEDURE EmuFlush( oPS, nRow, nCol, cLine, nStyle )
   IF Len( cLine ) > 0
      oPS:TextOut( nRow, nCol, cLine, , , , , nStyle )
      nCol += Len( cLine )
      cLine := ""
   ENDIF
   RETURN

/* Sends a file unchanged to the printer. */
METHOD PrintRawFile( cFileName, lDelete, nPrinter, cTitle ) CLASS TPageScript
   LOCAL lOk

   hb_Default( @lDelete, .T. )
   hb_Default( @nPrinter, 0 )
   hb_Default( @cTitle, "Untitled" )

   lOk := HB_ISSTRING( cFileName ) .AND. File( cFileName )
   IF lOk
      ::SetPrinter( nPrinter )
      ::SetTitle( cTitle )
      lOk := win_PrintFileRaw( ::GetPrinterNames( ::GetPrinter() ), cFileName, cTitle ) > 0
      IF lDelete
         FErase( cFileName )
      ENDIF
   ENDIF
   RETURN lOk

METHOD SetAsciiToAnsi( lValue ) CLASS TPageScript
   __PSSet( "ASCIITOANSI", lValue )
   RETURN Self

METHOD SetBorder( nThickness, nBorderColor ) CLASS TPageScript
   __PSSet( "BORDERWIDTH", nThickness )
   __PSSet( "BORDERCOLOR", nBorderColor )
   RETURN Self

METHOD SetBorderColor( nBorderColor ) CLASS TPageScript
   __PSSet( "BORDERCOLOR", nBorderColor )
   RETURN Self

METHOD SetBorderThickness( nThickness ) CLASS TPageScript
   __PSSet( "BORDERWIDTH", nThickness )
   RETURN Self

METHOD SetClipperComp( lClipper ) CLASS TPageScript
   IF HB_ISLOGICAL( lClipper )
      ::lClipper := lClipper
   ENDIF
   RETURN Self

METHOD SetCoorSystem( nCoor ) CLASS TPageScript
   __PSSet( "COOR", nCoor )
   RETURN Self

METHOD SetCPI( nCPI ) CLASS TPageScript
   __PSSet( "CPI", nCPI )
   RETURN Self

METHOD SetCopies( nCopies ) CLASS TPageScript
   __PSSet( "COPIES", nCopies )
   RETURN Self

METHOD SetDecimalSep( cSep ) CLASS TPageScript
   IF HB_ISSTRING( cSep ) .AND. Len( cSep ) > 0
      __PSSet( "DECIMAL", cSep )
   ENDIF
   RETURN Self

METHOD SetDevice( nDevice ) CLASS TPageScript
   __PSSet( "DEVICE", nDevice )
   RETURN Self

METHOD SetDirectPrint( lDirect ) CLASS TPageScript
   __PSSet( "DIRECTPRINT", lDirect )
   RETURN Self

METHOD SetDuplex( nDuplex ) CLASS TPageScript
   __PSSet( "DUPLEX", nDuplex )
   RETURN Self

METHOD SetFileName( cFileName ) CLASS TPageScript
   IF HB_ISSTRING( cFileName ) .AND. ! Empty( cFileName )
      __PSSet( "FILENAME", cFileName )
   ENDIF
   RETURN Self

METHOD SetFill( nFillColor, nFillPattern ) CLASS TPageScript
   __PSSet( "FILLCOLOR", nFillColor )
   __PSSet( "FILLPATTERN", nFillPattern )
   RETURN Self

METHOD SetFillColor( nFillColor ) CLASS TPageScript
   __PSSet( "FILLCOLOR", nFillColor )
   RETURN Self

METHOD SetFillPattern( nFillPattern ) CLASS TPageScript
   __PSSet( "FILLPATTERN", nFillPattern )
   RETURN Self

METHOD SetFontAttributes( cFont, nStyle, nSize, nTFColor, nTBColor, nAngle ) CLASS TPageScript
   __PSSet( "FONTNAME", cFont )
   __PSSet( "FONTSTYLE", nStyle )
   __PSSet( "FONTSIZE", nSize )
   __PSSet( "FONTFCOLOR", nTFColor )
   __PSSet( "FONTBCOLOR", nTBColor )
   __PSSet( "FONTANGLE", nAngle )
   RETURN Self

METHOD SetFontAngle( nAngle ) CLASS TPageScript
   __PSSet( "FONTANGLE", nAngle )
   RETURN Self

METHOD SetFontBColor( nTBColor ) CLASS TPageScript
   __PSSet( "FONTBCOLOR", nTBColor )
   RETURN Self

METHOD SetFontFColor( nTFColor ) CLASS TPageScript
   __PSSet( "FONTFCOLOR", nTFColor )
   RETURN Self

METHOD SetFontName( cFont ) CLASS TPageScript
   __PSSet( "FONTNAME", cFont )
   RETURN Self

METHOD SetFontSize( nSize ) CLASS TPageScript
   __PSSet( "FONTSIZE", nSize )
   RETURN Self

METHOD SetFontStyle( nStyle ) CLASS TPageScript
   __PSSet( "FONTSTYLE", nStyle )
   RETURN Self

METHOD SetJustify( nJustify ) CLASS TPageScript
   __PSSet( "JUSTIFY", nJustify )
   RETURN Self

METHOD SetLPI( nLPI ) CLASS TPageScript
   __PSSet( "LPI", nLPI )
   RETURN Self

METHOD SetOrientation( nOrientation ) CLASS TPageScript
   IF HB_ISNUMERIC( nOrientation ) .AND. ( nOrientation == APS_PORTRAIT .OR. nOrientation == APS_LANDSCAPE )
      __PSSet( "ORIENTATION", nOrientation )
   ENDIF
   RETURN Self

METHOD SetPageSize( nPageSize ) CLASS TPageScript
   __PSSet( "PAGESIZE", nPageSize )
   RETURN Self

METHOD SetPaperBin( nPaperBin ) CLASS TPageScript
   __PSSet( "BIN", nPaperBin )
   RETURN Self

METHOD SetPDFCharSet( nCharSet ) CLASS TPageScript
   __PSSet( "PDFCHARSET", nCharSet )
   RETURN Self

METHOD SetPDFOwnerPassword( cPassword ) CLASS TPageScript
   IF HB_ISSTRING( cPassword ) .AND. ! Empty( cPassword )
      __PSSet( "PDFPASSWORD", cPassword )
   ENDIF
   RETURN Self

/* rHarbour: the password to open PDF documents; an empty text drops it. */
METHOD SetPDFUserPassword( cPassword ) CLASS TPageScript
   IF HB_ISSTRING( cPassword )
      __PSSet( "PDFUSERPASSWORD", cPassword )
   ENDIF
   RETURN Self

METHOD SetPDFEncoding( nEncoding ) CLASS TPageScript
   __PSSet( "PDFENCODING", nEncoding )
   RETURN Self

METHOD SetPDFVersion( nVersion ) CLASS TPageScript
   __PSSet( "PDFVERSION", nVersion )
   RETURN Self

METHOD SetPDFEmbeddedFonts( nEmbedded ) CLASS TPageScript
   __PSSet( "PDFEMBEDDED", nEmbedded )
   RETURN Self

METHOD ShowPDF( lShow ) CLASS TPageScript
   __PSSet( "SHOWPDF", lShow )
   RETURN Self

/* Printers count from 1; 0 is the default printer. PRN_PREVIEW and
   PRN_PDF of PageScript for Clipper choose the preview and the PDF
   file. */
METHOD SetPrinter( nPrinter ) CLASS TPageScript
   IF HB_ISNUMERIC( nPrinter )
      DO CASE
      CASE nPrinter == PRN_PREVIEW
         __PSSet( "DEVICE", DEV_PREVIEW )
      CASE nPrinter == PRN_PDF
         __PSSet( "DEVICE", DEV_PDFFILE )
      OTHERWISE
         __PSSet( "PRINTER", Max( nPrinter - 1, -1 ) )
      ENDCASE
   ENDIF
   RETURN Self

METHOD SetRowCol( nRow, nCol ) CLASS TPageScript
   IF HB_ISNUMERIC( nRow ) .AND. HB_ISNUMERIC( nCol )
      __PSSet( "ROWS", nRow )
      __PSSet( "COLS", nCol )
   ENDIF
   RETURN Self

METHOD SetTitle( cTitle ) CLASS TPageScript
   IF HB_ISSTRING( cTitle ) .AND. ! Empty( cTitle )
      __PSSet( "TITLE", cTitle )
   ENDIF
   RETURN Self

METHOD SetUnit( nUnit ) CLASS TPageScript
   IF HB_ISNUMERIC( nUnit )
      ::nUnit := nUnit
      __PSSet( "UNIT", nUnit )
   ENDIF
   RETURN Self

METHOD SetUseDIB( lUseDIB ) CLASS TPageScript
   __PSSet( "USEDIB", lUseDIB )
   RETURN Self

METHOD SetXerox( lXerox ) CLASS TPageScript
   __PSSet( "XEROX", lXerox )
   RETURN Self

/* lClipper: the order of PageScript for Clipper, style before size. */
METHOD TextBox( nTop, nLeft, nBottom, nRight, cText, nJustify, cFont, nSize, nStyle, nFColor, nBColor, nThick ) CLASS TPageScript
   LOCAL xSwap
   IF HB_ISSTRING( cText ) .AND. Len( cText ) < 65001
      IF ::lClipper
         xSwap := nSize
         nSize := nStyle
         nStyle := xSwap
      ENDIF
      __PSTextBox( nTop, nLeft, nBottom, nRight, cText, nJustify, cFont, nSize, nStyle, nFColor, nBColor, nThick )
   ENDIF
   RETURN NIL

METHOD TextBoxEx( nTop, nLeft, nBottom, nRight, cText ) CLASS TPageScript
   IF HB_ISSTRING( cText ) .AND. Len( cText ) < 65001 .AND. ! cText == ""
      __PSTextBox( nTop, nLeft, nBottom, nRight, cText )
   ENDIF
   RETURN NIL

/* The text of a value: the picture, or @N, @D, @Y, @X by its type. */
STATIC FUNCTION ValueText( xValue, cPicture )
   IF Empty( cPicture )
      SWITCH ValType( xValue )
      CASE "N"
         cPicture := "@N"
         EXIT
      CASE "D"
         cPicture := "@D"
         EXIT
      CASE "L"
         cPicture := "@Y"
         EXIT
      OTHERWISE
         cPicture := "@X"
      ENDSWITCH
   ENDIF
   RETURN Transform( xValue, cPicture )

METHOD TextOut( nTop, nLeft, xValue, cPicture, nJustify, cFont, nSize, nStyle, nTFColor, nTBColor, nAngle ) CLASS TPageScript
   LOCAL cText := ValueText( xValue, cPicture )
   LOCAL xSwap
   IF HB_ISNUMERIC( nAngle ) .AND. nAngle != APS_DEFAULT .AND. ( nAngle < 0 .OR. nAngle > 360 )
      nAngle := 0
   ENDIF
   IF ::lClipper
      xSwap := nSize
      nSize := nStyle
      nStyle := xSwap
   ENDIF
   IF ! cText == ""
      __PSTextOut( nTop, nLeft, cText, nJustify, cFont, nSize, nStyle, nTFColor, nTBColor, nAngle )
   ENDIF
   RETURN NIL

METHOD TextOutEx( nTop, nLeft, xValue, cPicture ) CLASS TPageScript
   LOCAL cText := ValueText( xValue, cPicture )
   IF ! cText == ""
      __PSTextOut( nTop, nLeft, cText )
   ENDIF
   RETURN NIL

/* Sets the watermark block (evaluated with the object) and when it is
   drawn; returns the previous block and moment. */
METHOD WaterMark( bWaterMark, nWaterMark ) CLASS TPageScript
   LOCAL aOld := { ::bWaterMark, ::nWaterMark }
   IF ValType( bWaterMark ) $ "BU"
      ::bWaterMark := bWaterMark
      ::nWaterMark := hb_DefaultValue( nWaterMark, ::nWaterMark )
   ENDIF
   RETURN aOld

/* ----- the PS* functions over one object --------------------------- */

FUNCTION PSInit()
   IF ! s_lInit
      s_oPS := TPageScript():New()
      s_lInit := ( s_oPS:nError == PSE_NOERROR )
   ENDIF
   RETURN s_oPS:nError

/* The object of the PS* functions (rHarbour). */
FUNCTION PSObject()
   RETURN s_oPS

FUNCTION PSShutDown()
   IF s_lInit
      __PSAbort()
      __PSSet( "INIT", .F. )
   ENDIF
   s_lInit := .F.
   s_oPS := NIL
   RETURN NIL

FUNCTION PSAbort()
   IF s_lInit
      s_oPS:Abort()
   ENDIF
   RETURN NIL

FUNCTION PSAsciiToAnsi( lValue )
   LOCAL lOld := .F.
   IF s_lInit
      lOld := s_oPS:GetAsciiToAnsi()
      s_oPS:SetAsciiToAnsi( lValue )
   ENDIF
   RETURN lOld

FUNCTION PSBarCode( nTop, nLeft, cCode, nHeight, nThick, lPrintText, nType, lVertical )
   IF s_lInit
      s_oPS:BarCode( nTop, nLeft, cCode, nHeight, nThick, lPrintText, nType, lVertical )
   ENDIF
   RETURN NIL

FUNCTION PSBarCodeEx( nTop, nLeft, cCode, nHeight, nThick, nType, lValidate )
   IF s_lInit
      s_oPS:BarCodeEx( nTop, nLeft, cCode, nHeight, nThick, nType, lValidate )
   ENDIF
   RETURN NIL

FUNCTION PSQRCode( nTop, nLeft, cCode, nVersion, nSize, nModuleWidth )
   IF s_lInit
      s_oPS:QRCode( nTop, nLeft, cCode, nVersion, nSize, nModuleWidth )
   ENDIF
   RETURN NIL

FUNCTION PSBeginDoc( nPrinter, cTitle, nOrientation, nCopies, nPageSize, nDuplex, nPaperBin )
   IF s_lInit
      RETURN s_oPS:BeginDoc( nPrinter, cTitle, nOrientation, nCopies, nPageSize, nDuplex, nPaperBin )
   ENDIF
   RETURN PSE_NOTINITIALIZED

FUNCTION PSBeginDocEx()
   IF s_lInit
      RETURN s_oPS:BeginDocEx()
   ENDIF
   RETURN PSE_NOTINITIALIZED

FUNCTION PSBeginEmuDoc( nPrinter, cTitle, nOrientation, nCopies, cFont )
   IF s_lInit
      RETURN s_oPS:BeginEmuDoc( nPrinter, cTitle, nOrientation, nCopies, cFont )
   ENDIF
   RETURN PSE_NOTINITIALIZED

FUNCTION PSBeginRawDoc( nPrinter, cTitle )
   IF s_lInit
      RETURN s_oPS:BeginRawDoc( nPrinter, cTitle )
   ENDIF
   RETURN PSE_NOTINITIALIZED

FUNCTION PSBitmap( nTop, nLeft, nBottom, nRight, cBitmap, nTransColor, lKeepRatio )
   IF s_lInit
      s_oPS:Bitmap( nTop, nLeft, nBottom, nRight, cBitmap, nTransColor, lKeepRatio )
   ENDIF
   RETURN NIL

FUNCTION PSEllipse( nTop, nLeft, nBottom, nRight, nThick, nBorderColor, nFillColor, nPattern )
   IF s_lInit
      s_oPS:Ellipse( nTop, nLeft, nBottom, nRight, nThick, nBorderColor, nFillColor, nPattern )
   ENDIF
   RETURN NIL

FUNCTION PSEllipseEx( nTop, nLeft, nBottom, nRight )
   IF s_lInit
      s_oPS:EllipseEx( nTop, nLeft, nBottom, nRight )
   ENDIF
   RETURN NIL

FUNCTION PSEndDoc()
   IF s_lInit
      s_oPS:EndDoc()
   ENDIF
   RETURN NIL

FUNCTION PSEndEmuDoc()
   IF s_lInit
      s_oPS:EndEmuDoc()
   ENDIF
   RETURN NIL

FUNCTION PSEndRawDoc()
   IF s_lInit
      s_oPS:EndRawDoc()
   ENDIF
   RETURN NIL

FUNCTION PSFindPrinter( cPrinter )
   IF s_lInit
      RETURN s_oPS:FindPrinter( cPrinter )
   ENDIF
   RETURN -1

FUNCTION PSFrame( nTop, nLeft, nBottom, nRight, nThick, nBorderColor, nFillColor, nPattern, nRadius )
   IF s_lInit
      s_oPS:Frame( nTop, nLeft, nBottom, nRight, nThick, nBorderColor, nFillColor, nPattern, nRadius )
   ENDIF
   RETURN NIL

FUNCTION PSFrameEx( nTop, nLeft, nBottom, nRight, nRadius )
   IF s_lInit
      s_oPS:FrameEx( nTop, nLeft, nBottom, nRight, nRadius )
   ENDIF
   RETURN NIL

/* A value of the object, or the default when PSInit() did not run. */
STATIC FUNCTION Get( cMethod, xDefault, xArg )
   IF s_lInit
      RETURN iif( PCount() > 2, __objSendMsg( s_oPS, cMethod, xArg ), __objSendMsg( s_oPS, cMethod ) )
   ENDIF
   RETURN xDefault

FUNCTION PSGetAsciiToAnsi()
   RETURN Get( "GetAsciiToAnsi", .F. )

FUNCTION PSGetBorderColor()
   RETURN Get( "GetBorderColor", -1 )

FUNCTION PSGetBorderThickness()
   RETURN Get( "GetBorderThickness", -1 )

FUNCTION PSGetCaps()
   RETURN PSGetPrinterCaps()

FUNCTION PSGetCoorSystem()
   RETURN Get( "GetCoorSystem", -1 )

FUNCTION PSGetCopies()
   RETURN Get( "GetCopies", -1 )

FUNCTION PSGetCPI()
   RETURN Get( "GetCPI", -1 )

FUNCTION PSGetDecimalSep()
   RETURN Get( "GetDecimalSep", "?" )

FUNCTION PSGetDefPrinter()
   RETURN PSGetDefaultPrinter()

FUNCTION PSGetDefaultPrinter()
   RETURN Get( "GetDefaultPrinter", -1 )

FUNCTION PSGetDuplex()
   RETURN Get( "GetDuplex", -1 )

FUNCTION PSGetFillColor()
   RETURN Get( "GetFillColor", -1 )

FUNCTION PSGetFillPattern()
   RETURN Get( "GetFillPattern", -1 )

FUNCTION PSGetFontAngle()
   RETURN Get( "GetFontAngle", -1 )

FUNCTION PSGetFontCount()
   RETURN Get( "GetFontCount", -1 )

FUNCTION PSGetFonts()
   RETURN Get( "GetFonts", { "Arial", "Courier New", "System", "Times New Roman", "Verdana", "WingDings" } )

FUNCTION PSGetFontName()
   RETURN Get( "GetFontName", "" )

FUNCTION PSGetFontNames( nFontIndex )
   RETURN Get( "GetFontNames", "", nFontIndex )

FUNCTION PSGetFontStyle()
   RETURN Get( "GetFontStyle", -1 )

FUNCTION PSGetFontSize()
   RETURN Get( "GetFontSize", -1 )

FUNCTION PSGetFontBColor()
   RETURN Get( "GetFontBColor", -1 )

FUNCTION PSGetFontFColor()
   RETURN Get( "GetFontFColor", -1 )

FUNCTION PSGetJustify()
   RETURN Get( "GetJustify", -1 )

FUNCTION PSGetFontJustify()
   RETURN Get( "GetFontJustify", -1 )

FUNCTION PSGetLPI()
   RETURN Get( "GetLPI", -1 )

FUNCTION PSGetMaxHeight()
   RETURN Get( "GetMaxHeight", -1 )

FUNCTION PSGetMaxWidth()
   RETURN Get( "GetMaxWidth", -1 )

FUNCTION PSGetOrientation()
   RETURN Get( "GetOrientation", -1 )

FUNCTION PSGetPageSize()
   RETURN Get( "GetPageSize", -1 )

FUNCTION PSGetPaperBin()
   RETURN Get( "GetPaperBin", -1 )

FUNCTION PSGetPaperBins()
   RETURN Get( "GetPaperBins", {} )

FUNCTION PSGetPaperBinCount()
   RETURN Get( "GetPaperBinCount", -1 )

FUNCTION PSGetPaperBinNames( nIndex )
   RETURN Get( "GetPaperBinNames", "", nIndex )

FUNCTION PSGetPaperBinNumbers( nIndex )
   RETURN Get( "GetPaperBinNumbers", -1, nIndex )

FUNCTION PSGetPaperCount()
   RETURN Get( "GetPaperCount", -1 )

FUNCTION PSGetPaperNames( nIndex )
   RETURN Get( "GetPaperNames", "", nIndex )

FUNCTION PSGetPaperNumbers( nIndex )
   RETURN Get( "GetPaperNumbers", -1, nIndex )

FUNCTION PSGetPrinter()
   RETURN Get( "GetPrinter", -1 )

FUNCTION PSGetPrinterCount()
   RETURN Get( "GetPrinterCount", -1 )

FUNCTION PSGetPrinterNames( nIndex )
   RETURN Get( "GetPrinterNames", "", nIndex )

FUNCTION PSGetPrinterName( nPrinter )
   IF ! HB_ISNUMERIC( nPrinter )
      nPrinter := PSGetPrinter()
   ENDIF
   RETURN Get( "GetPrinterNames", "", nPrinter )

FUNCTION PSGetPrinters()
   RETURN Get( "GetPrinters", {} )

FUNCTION PSGetPrinterCaps()
   RETURN Get( "GetPrinterCaps", { -1, -1, -1, -1, -1, -1, -1, -1, -1 } )

FUNCTION PSGetPrinterCapsEx( nCap )
   RETURN Get( "GetPrinterCapsEx", -1, nCap )

FUNCTION PSGetPrinterHandle()
   RETURN Get( "GetPrinterHandle", -1 )

FUNCTION PSGetTextHeight( cText )
   RETURN Get( "GetTextHeight", 0, cText )

FUNCTION PSGetTextWidth( cText )
   RETURN Get( "GetTextWidth", 0, cText )

FUNCTION PSGetTitle()
   RETURN Get( "GetTitle", "" )

FUNCTION PSGetUnit()
   RETURN Get( "GetUnit", -1 )

FUNCTION PSGetUseDIB()
   RETURN Get( "GetUseDIB", .T. )

FUNCTION PSGetVersion()
   RETURN __PSSet( "VERSION" )

FUNCTION PSVersion()
   RETURN __PSSet( "VERSION" )

FUNCTION PSGetXerox()
   RETURN Get( "GetXerox", .F. )

FUNCTION PSIsPreviewVisible()
   RETURN Get( "IsPreviewVisible", .F. )

FUNCTION PSLine( nTop, nLeft, nBottom, nRight, nThick, nBorderColor )
   IF s_lInit
      s_oPS:Line( nTop, nLeft, nBottom, nRight, nThick, nBorderColor )
   ENDIF
   RETURN NIL

FUNCTION PSLineEx( nTop, nLeft, nBottom, nRight )
   IF s_lInit
      s_oPS:LineEx( nTop, nLeft, nBottom, nRight )
   ENDIF
   RETURN NIL

FUNCTION PSNewPage()
   IF s_lInit
      s_oPS:NewPage()
   ENDIF
   RETURN NIL

FUNCTION PSPrintDialog()
   RETURN Get( "PrintDialog", .F. )

FUNCTION PSPrintFile( cFileName, lDelete, nPrinter, cTitle, nOrientation, nCopies, cFont )
   IF s_lInit
      RETURN s_oPS:PrintEmuFile( cFileName, lDelete, nPrinter, cTitle, nOrientation, nCopies, cFont )
   ENDIF
   RETURN .F.

FUNCTION PSPrintEmuFile( cFileName, lDelete, nPrinter, cTitle, nOrientation, nCopies, cFont )
   IF s_lInit
      RETURN s_oPS:PrintEmuFile( cFileName, lDelete, nPrinter, cTitle, nOrientation, nCopies, cFont )
   ENDIF
   RETURN .F.

FUNCTION PSPrintRawFile( cFileName, lDelete, nPrinter, cTitle )
   IF s_lInit
      RETURN s_oPS:PrintRawFile( cFileName, lDelete, nPrinter, cTitle )
   ENDIF
   RETURN .F.

/* The setters return the previous value. */
STATIC FUNCTION Set1( cGet, cSet, xValue )
   LOCAL xOld := Get( cGet, NIL )
   IF s_lInit
      __objSendMsg( s_oPS, cSet, xValue )
   ENDIF
   RETURN xOld

FUNCTION PSSetAsciiToAnsi( lValue )
   RETURN Set1( "GetAsciiToAnsi", "SetAsciiToAnsi", lValue )

FUNCTION PSSetBin( nPaperBin )
   RETURN Set1( "GetPaperBin", "SetPaperBin", nPaperBin )

FUNCTION PSSetBorder( nThickness, nBorderColor )
   LOCAL aOld := { PSGetBorderThickness(), PSGetBorderColor() }
   IF s_lInit
      s_oPS:SetBorder( nThickness, nBorderColor )
   ENDIF
   RETURN aOld

FUNCTION PSSetBorderColor( nBorderColor )
   RETURN Set1( "GetBorderColor", "SetBorderColor", nBorderColor )

FUNCTION PSSetBorderThickness( nThickness )
   RETURN Set1( "GetBorderThickness", "SetBorderThickness", nThickness )

FUNCTION PSSetClipperComp( lClipper )
   IF s_lInit
      s_oPS:SetClipperComp( lClipper )
   ENDIF
   RETURN NIL

FUNCTION PSSetCoorSystem( nCoor )
   RETURN Set1( "GetCoorSystem", "SetCoorSystem", nCoor )

FUNCTION PSSetCopies( nCopies )
   RETURN Set1( "GetCopies", "SetCopies", nCopies )

FUNCTION PSSetCPI( nCPI )
   RETURN Set1( "GetCPI", "SetCPI", nCPI )

FUNCTION PSSetDecimalSep( cSep )
   RETURN Set1( "GetDecimalSep", "SetDecimalSep", cSep )

FUNCTION PSSetDevice( nDevice )
   IF s_lInit
      s_oPS:SetDevice( nDevice )
   ENDIF
   RETURN NIL

FUNCTION PSSetDirectPrint( lDirect )
   IF s_lInit
      s_oPS:SetDirectPrint( lDirect )
   ENDIF
   RETURN NIL

FUNCTION PSSetDuplex( nDuplex )
   RETURN Set1( "GetDuplex", "SetDuplex", nDuplex )

FUNCTION PSSetFileName( cFileName )
   IF s_lInit
      s_oPS:SetFileName( cFileName )
   ENDIF
   RETURN NIL

FUNCTION PSSetFill( nFillColor, nFillPattern )
   LOCAL aOld := { PSGetFillColor(), PSGetFillPattern() }
   IF s_lInit
      s_oPS:SetFill( nFillColor, nFillPattern )
   ENDIF
   RETURN aOld

FUNCTION PSSetFillColor( nFillColor )
   RETURN Set1( "GetFillColor", "SetFillColor", nFillColor )

FUNCTION PSSetFillPattern( nFillPattern )
   RETURN Set1( "GetFillPattern", "SetFillPattern", nFillPattern )

FUNCTION PSSetFont( cFont, nStyle, nSize, nTFColor, nTBColor, nAngle )
   RETURN PSSetFontAttributes( cFont, nStyle, nSize, nTFColor, nTBColor, nAngle )

FUNCTION PSSetFontAttributes( cFont, nStyle, nSize, nTFColor, nTBColor, nAngle )
   LOCAL aOld := { PSGetFontName(), PSGetFontStyle(), PSGetFontSize(), ;
                   PSGetFontFColor(), PSGetFontBColor(), PSGetFontAngle() }
   IF s_lInit
      s_oPS:SetFontAttributes( cFont, nStyle, nSize, nTFColor, nTBColor, nAngle )
   ENDIF
   RETURN aOld

FUNCTION PSSetFontAngle( nValue )
   RETURN Set1( "GetFontAngle", "SetFontAngle", nValue )

FUNCTION PSSetFontBColor( nValue )
   RETURN Set1( "GetFontBColor", "SetFontBColor", nValue )

FUNCTION PSSetFontFColor( nValue )
   RETURN Set1( "GetFontFColor", "SetFontFColor", nValue )

FUNCTION PSSetFontName( cValue )
   RETURN Set1( "GetFontName", "SetFontName", cValue )

FUNCTION PSSetFontSize( nValue )
   RETURN Set1( "GetFontSize", "SetFontSize", nValue )

FUNCTION PSSetFontStyle( nValue )
   RETURN Set1( "GetFontStyle", "SetFontStyle", nValue )

FUNCTION PSSetJustify( nJustify )
   RETURN Set1( "GetJustify", "SetJustify", nJustify )

FUNCTION PSSetLPI( nLPI )
   RETURN Set1( "GetLPI", "SetLPI", nLPI )

FUNCTION PSSetOrientation( nOrientation )
   RETURN Set1( "GetOrientation", "SetOrientation", nOrientation )

FUNCTION PSSetPaperBin( nPaperBin )
   RETURN Set1( "GetPaperBin", "SetPaperBin", nPaperBin )

FUNCTION PSSetPageSize( nPageSize )
   RETURN Set1( "GetPageSize", "SetPageSize", nPageSize )

FUNCTION PSSetPDFCharSet( nCharSet )
   IF s_lInit
      s_oPS:SetPDFCharSet( nCharSet )
   ENDIF
   RETURN NIL

FUNCTION PSSetPDFOwnerPassword( cPassword )
   IF s_lInit
      s_oPS:SetPDFOwnerPassword( cPassword )
   ENDIF
   RETURN NIL

FUNCTION PSSetPDFUserPassword( cPassword )
   IF s_lInit
      s_oPS:SetPDFUserPassword( cPassword )
   ENDIF
   RETURN NIL

FUNCTION PSSetPDFEncoding( nEncoding )
   IF s_lInit
      s_oPS:SetPDFEncoding( nEncoding )
   ENDIF
   RETURN NIL

FUNCTION PSSetPDFVersion( nVersion )
   IF s_lInit
      s_oPS:SetPDFVersion( nVersion )
   ENDIF
   RETURN NIL

FUNCTION PSShowPDF( lShow )
   IF s_lInit
      s_oPS:ShowPDF( lShow )
   ENDIF
   RETURN NIL

FUNCTION PSSetPDFEmbeddedFonts( nEmbedded )
   IF s_lInit
      s_oPS:SetPDFEmbeddedFonts( nEmbedded )
   ENDIF
   RETURN NIL

FUNCTION PSSetPrinter( nPrinter )
   RETURN Set1( "GetPrinter", "SetPrinter", nPrinter )

FUNCTION PSSetPWState( nState )
   HB_SYMBOL_UNUSED( nState )
   RETURN NIL

FUNCTION PSSetPWPosition( nLeft, nTop )
   HB_SYMBOL_UNUSED( nLeft )
   HB_SYMBOL_UNUSED( nTop )
   RETURN NIL

FUNCTION PSSetPWSize( nWidth, nHeight )
   HB_SYMBOL_UNUSED( nWidth )
   HB_SYMBOL_UNUSED( nHeight )
   RETURN NIL

FUNCTION PSSetPWBounds( nLeft, nTop, nWidth, nHeight )
   HB_SYMBOL_UNUSED( nLeft )
   HB_SYMBOL_UNUSED( nTop )
   HB_SYMBOL_UNUSED( nWidth )
   HB_SYMBOL_UNUSED( nHeight )
   RETURN NIL

FUNCTION PSSetPWZoomLevel( nZoomLevel )
   HB_SYMBOL_UNUSED( nZoomLevel )
   RETURN NIL

FUNCTION PSSetPWColors( nBackground, nPaper, nShadow, nToolbar )
   HB_SYMBOL_UNUSED( nBackground )
   HB_SYMBOL_UNUSED( nPaper )
   HB_SYMBOL_UNUSED( nShadow )
   HB_SYMBOL_UNUSED( nToolbar )
   RETURN NIL

/* In APS_CLIP the page is divided into the rows and columns; otherwise
   the columns choose the characters per inch and the rows the lines per
   inch of APS_TEXT. */
FUNCTION PSSetRowCol( nRow, nCol )
   LOCAL nCPI := 10, nLPI := 6
   IF s_lInit .AND. HB_ISNUMERIC( nRow ) .AND. HB_ISNUMERIC( nCol )
      IF s_oPS:nUnit == APS_CLIP
         s_oPS:SetRowCol( nRow, nCol )
      ELSE
         DO CASE
         CASE nCol >= 145
            nCPI := 20
         CASE nCol >= 137
            nCPI := 18
         CASE nCol >= 121
            nCPI := 17
         CASE nCol >= 97
            nCPI := 15
         CASE nCol >= 81
            nCPI := 12
         CASE nCol >= 65
            nCPI := 10
         CASE nCol >= 1
            nCPI := 8
         ENDCASE
         IF nRow > 66
            nLPI := 8
         ENDIF
         PSSetCPI( nCPI )
         PSSetLPI( nLPI )
      ENDIF
   ENDIF
   RETURN { 60, 80 }

FUNCTION PSSetTitle( cTitle )
   RETURN Set1( "GetTitle", "SetTitle", cTitle )

FUNCTION PSSetUnit( nUnit )
   RETURN Set1( "GetUnit", "SetUnit", nUnit )

FUNCTION PSSetUseDIB( lUseDIB )
   RETURN Set1( "GetUseDIB", "SetUseDIB", lUseDIB )

FUNCTION PSSetXerox( lXerox )
   RETURN Set1( "GetXerox", "SetXerox", lXerox )

FUNCTION PSTextBox( nTop, nLeft, nBottom, nRight, cText, nJustify, cFont, nSize, nStyle, nFColor, nBColor, nThick )
   IF s_lInit
      s_oPS:TextBox( nTop, nLeft, nBottom, nRight, cText, nJustify, cFont, nSize, nStyle, nFColor, nBColor, nThick )
   ENDIF
   RETURN NIL

FUNCTION PSTextBoxEx( nTop, nLeft, nBottom, nRight, cText )
   IF s_lInit
      s_oPS:TextBoxEx( nTop, nLeft, nBottom, nRight, cText )
   ENDIF
   RETURN NIL

FUNCTION PSTextOut( nTop, nLeft, xValue, cPicture, nJustify, cFont, nSize, nStyle, nTFColor, nTBColor, nAngle )
   IF s_lInit
      s_oPS:TextOut( nTop, nLeft, xValue, cPicture, nJustify, cFont, nSize, nStyle, nTFColor, nTBColor, nAngle )
   ENDIF
   RETURN NIL

FUNCTION PSTextOutEx( nTop, nLeft, xValue, cPicture )
   IF s_lInit
      s_oPS:TextOutEx( nTop, nLeft, xValue, cPicture )
   ENDIF
   RETURN NIL

/* lWaterMark: .T. foreground, .F. background, NIL none. */
FUNCTION PSWaterMark( bWaterMark, lWaterMark )
   LOCAL nWhen := AWM_NONE
   IF s_lInit
      IF HB_ISLOGICAL( lWaterMark )
         nWhen := iif( lWaterMark, AWM_FOREGROUND, AWM_BACKGROUND )
      ENDIF
      RETURN s_oPS:WaterMark( bWaterMark, nWhen )
   ENDIF
   RETURN { {|| NIL }, .F. }

/* Functions of older versions that do nothing. */

FUNCTION PSPrnChanged()
   RETURN .F.

FUNCTION PSRefreshPrinters()
   RETURN NIL

FUNCTION PSSendMail()
   RETURN { .F., "" }

FUNCTION PSSetTimeSlice()
   RETURN {|| NIL }

FUNCTION PSShowIcon()
   RETURN NIL
