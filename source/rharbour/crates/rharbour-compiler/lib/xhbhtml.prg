/*
 * xhbhtml.prg – HTML pages of the xhb library: class THtml and the functions
 * around it (part of the rHarbour runtime library).
 *
 * Written for rHarbour after the behavior of xHarbour. The page is collected
 * in ::cStr and written when 2 KB are ready; everything written to the handle
 * of the open page through these functions keeps its order. Typing errors in
 * the attributes of the original (ALING, vlnk, missing quotes) are corrected.
 * See docs/rtl.md, section L16.
 */
/*
 * SPDX-License-Identifier: GPL-2.0-or-later
 *
 * Parts of this file come from xHarbour (source/cgi/thtm.prg, htmutil.prg)
 * and were changed for rHarbour in 2026:
 *
 * Copyright 2000 Luiz Rafael Culik <culik@sl.conex.net>
 * Copyright 2000 Manos Aspradakis <maspr@otenet.gr>
 *
 * They keep the license of xHarbour: the GNU GPL version 2 or any later
 * version, with the special exception of the Harbour Project. See the
 * files LICENSE, LICENSE-EXCEPTION and NOTICE.md.
 */

#include "hbclass.ch"
#include "common.ch"

#define EOL      ( Chr( 13 ) + Chr( 10 ) )
#define STD_OUT  1
#define FLUSH_AT 2048
#define NBSP     "&nbsp;"

STATIC s_nHandle
STATIC s_oPage := 0
STATIC s_cForm := 0
STATIC s_lOpen := .F.
STATIC s_aGreek

CLASS THtml
   DATA nH
   DATA FName
   DATA Title
   DATA FontFace  INIT "Verdana"
   DATA FontSize  INIT 1
   DATA FontColor INIT "black"
   DATA aImages
   DATA lCgi      INIT .F.
   DATA cStr      INIT ""
   DATA BaseURL
   DATA BaseTarget
   DATA lFont     INIT .F.

   METHOD New( cTitle, cLinkTitle, cCharSet, aScriptSrc, cBgImage, cBgColor, cTextColor, aJsCode, ;
               cOnLoad, cOnUnload, cLinkClr, cVLinkClr, cALinkClr, cStyle, aImages, aServerSrc, ;
               cBaseURL, cBaseTarget, nRefresh, cRefreshURL, cStyleSheet, lNoCache, cNof, ;
               nMarginTop, nMarginHeight, nMarginWidth, nMarginLeft, lCgi, cFile )
   METHOD CgiNew( cTitle, cLinkTitle, cCharSet, aScriptSrc, cBgImage, cBgColor, cTextColor, aJsCode, ;
               cOnLoad, cOnUnload, cLinkClr, cVLinkClr, cALinkClr, cStyle, aImages, aServerSrc, ;
               cBaseURL, cBaseTarget, nRefresh, cRefreshURL, cStyleSheet, lNoCache, cNof, ;
               nMarginTop, nMarginHeight, nMarginWidth, nMarginLeft, lCgi, cFile )
   METHOD NewAlt( cType )
   METHOD Close()
   METHOD CgiClose()
   METHOD Add( cText )
   METHOD Flush()

   METHOD SetPageColor( cColor, lBody ) INLINE ::Add( BodyAttr( "BGCOLOR", cColor, lBody ) )
   METHOD SetTextColor( cColor, lBody ) INLINE ::Add( BodyAttr( "TEXT", cColor, lBody ) )
   METHOD SetBgImage( cImage, lBody )   INLINE ::Add( BodyAttr( "BACKGROUND", cImage, lBody ) )
   METHOD SetCenter( lOn )              INLINE ::Add( iif( lOn, "<CENTER>", "</CENTER>" ) )

   METHOD SetFont( cFont, lBold, lItalic, lULine, nSize, cColor, lSet )
   METHOD StartFont( cFont, lBold, lItalic, lULine, nSize, cColor, lSet, lPut )
   METHOD DefineFont( cFont, cType, nSize, cColor, lSet )
   METHOD EndFont()                     INLINE ::Add( "</font>" + EOL )
   METHOD FontTag( cOpen, cFont, nSize, cColor, lSet )

   METHOD Say( cText, cFont, nSize, cType, cColor, cStyle )
   METHOD SayColor( cText, cColor )     INLINE ;
      ::Add( '<FONT COLOR="' + hb_defaultValue( cColor, "black" ) + '">' + Txt( cText ) + "</FONT>" )
   METHOD QQOut( cText )                INLINE ::Add( Txt( cText ) )
   METHOD QOut( cText )                 INLINE ::Add( EOL + Txt( cText ) + "<BR>" + EOL )
   METHOD Write( cText )                INLINE ::Add( Txt( cText ) )
   METHOD WriteLn( cText )              INLINE ::Add( EOL + Txt( cText ) + "<BR>" + EOL )
   METHOD FWrite( cText )               INLINE ::Flush(), FWrite( ::nH, cText )
   METHOD FWriteLn( cText )             INLINE ::Flush(), FWrite( ::nH, cText + EOL )
   METHOD Space( n )                    INLINE ::Add( Replicate( NBSP, hb_defaultValue( n, 1 ) ) )
   METHOD Text( cText, nCols, lWrap )   INLINE ;
      ::Add( '<PRE COLS="' + Txt( hb_defaultValue( nCols, 80 ) ) + '"' + ;
             iif( hb_defaultValue( lWrap, .T. ), " WRAP>", ">" ) + EOL + cText + EOL + "</PRE>" + EOL )
   METHOD MultiCol( cText, nCols, nGutter, nWidth ) INLINE ;
      ::Add( '<MULTICOL COLS="' + Txt( hb_defaultValue( nCols, 2 ) ) + ;
             '" GUTTER="' + Txt( hb_defaultValue( nGutter, 5 ) ) + ;
             '" WIDTH="' + Txt( hb_defaultValue( nWidth, 100 ) ) + '">' + Txt( cText ) + "</MULTICOL>" )
   METHOD Span( cText, cStyle )         INLINE ;
      ::Add( "<Span " + Opt( ' style ="', cStyle, '"' ) + ">" + cText + "</span>" )
   METHOD Comment( cText )              INLINE ::Add( EOL + "<!-- " + cText + " -->" )

   METHOD PutHeading( cText, nWeight, lCentered )
   METHOD HLine( nSize, nWidth, lShade, cColor )
   METHOD Paragraph( lStart, cAlign, cStyle )
   METHOD PutParagraph()                INLINE ::Add( "<P> </P>" + EOL )
   METHOD PutBreak()                    INLINE ::Add( "<BR>" + EOL )

   METHOD Marquee( cText, cFont, cFntColor, nFntSize, cAlign, nWidth, nHeight, cBgColor, cBehavior, ;
               cDirection, nScrollAmt, nScrollDelay, xLoop, cOnMsOver, cOnMsOut, cOnClick, cOnStart, cOnFinish )
   METHOD StartMarquee( cFont, cFntColor, nFntSize, cAlign, nWidth, nHeight, cBgColor, cBehavior, ;
               cDirection, nScrollAmt, nScrollDelay, xLoop, cOnMsOver, cOnMsOut, cOnClick, cOnStart, cOnFinish )
   METHOD EndMarquee()                  INLINE ::Add( "</MARQUEE>" + EOL )

   METHOD PutTextUrl( cText, cUrl, cOnClick, cOnMsOver, cOnMsOut, cTarget, cFont, cColor, nSize, cStyle, ;
               lBold, lBreak, cClass )
   METHOD PutImageUrl( cImage, xBorder, xHeight, cUrl, cOnClick, cOnMsOver, cOnMsOut, cName, cAlt, ;
               cTarget, xWidth, lBreak, cClass, cId, nHSpace, cAlign )
   METHOD PutTextImageUrl( cImage, nBorder, xHeight, cUrl, cOnClick, cOnMsOver, cOnMsOut, cName, cAlt, ;
               cTarget, xWidth, lBreak, cClass, cText )
   METHOD PutImage( cImage, xBorder, xHeight, cOnClick, cOnMsOver, cOnMsOut, cName, cAlt, cTarget, ;
               xWidth, lBreak, cId, cMap, cAlign, nHSpace )
   METHOD PutLinkName( cName )          INLINE ::Add( '<a name="' + cName + '"></a>' )

   METHOD DefineTable( nCols, nBorder, xWidth, xHeight, cColorFore, cColorBg, l3d, lRuleCols, lRuleRows, ;
               cClrDark, cClrLight, cClrBorder, nCellPadding, nCellSpacing, cAlign, lRules, cBgImage, ;
               cStyle, cId, cNof )
   METHOD TableHead( cHead, cColor, cAlign, cFont, nSize, cFntColor, nHeight, cBgPic )
   METHOD NewTableRow( cColor, cVAlign, cAlign )
   METHOD EndTableRow()                 INLINE ::Add( Space( 5 ) + "</TR>" + EOL )
   METHOD NewTableCell( cAlign, cColor, cFont, nSize, cFntColor, xHeight, cBgPic, xWidth, lWrap, ;
               xColSpan, xRowSpan, cVAlign, cClrDark, cClrLight, cBdrClr, cClass, lNoFont )
   METHOD EndTableCell()
   METHOD EndTable()                    INLINE ::Add( "</table>" + EOL + EOL + EOL + EOL )

   METHOD NewList()                     INLINE ::Add( "<UL>" + EOL )
   METHOD ListItem()                    INLINE ::Add( "<LI> " )
   METHOD EndList()                     INLINE ::Add( "</UL> " )

   METHOD NewForm( cMethod, cAction, cName )
   METHOD FormImage( cText, cName, cFile ) INLINE HB_SYMBOL_UNUSED( cText ), ;
      ::Add( '<INPUT TYPE="IMAGE" NAME="' + cName + '" SRC="' + cFile + '">' + EOL )
   METHOD FormEdit( cType, cName, xValue, nSize ) INLINE ;
      ::Add( '<INPUT Type="' + hb_defaultValue( cType, "edit" ) + '"' + Opt( ' Name="', cName, '"' ) + ;
             iif( xValue == NIL, "", ' Value="' + HtmlAny2Str( xValue ) + '"' ) + ;
             iif( nSize == NIL, "", ' Size="' + HtmlAny2Str( nSize ) + '"' ) + ">" )
   METHOD FormReset( cText )            INLINE ::Add( '<INPUT Type="Reset" Value="' + cText + '">' + EOL )
   METHOD FormSubmit( cText )           INLINE ::Add( '<INPUT Type="submit" Value="' + cText + '">' + EOL )
   METHOD FormQOut( cText )             INLINE ::Add( cText + "<BR>" + EOL )
   METHOD FormQQOut( cText )            INLINE ::Add( cText + EOL )
   METHOD EndForm()                     INLINE ::Add( EOL + "</FORM>" + EOL )

   METHOD PushButton( cName, cCaption, cCgiApp, cOnClick, cOnFocus, cOnBlur, cOnMsOver, cOnMsOut, cStyle, cId )
   METHOD Button( cName, cCaption, cOnClick, cCgiApp, cOnMsOver, cOnMsOut, cStyle, cId )
   METHOD EndButton()                   INLINE ::Add( EOL + EOL + "</BUTTON>" + EOL )

   METHOD IFrame( cName, cSrc, lBorder, nMarginWidth, nMarginHeight, lScrolling, cAlign, nWidth, nHeight )

   METHOD StartJava()                   INLINE ::Add( '<SCRIPT LANGUAGE="JavaScript">' + EOL + "<!--" + EOL )
   METHOD PutJavaSource( cUrl )         INLINE ::Add( Space( 5 ) + 'SRC="' + cUrl + '"' + EOL )
   METHOD PutJava( cCode )              INLINE ::Add( Space( 5 ) + cCode + EOL )
   METHOD EndJava()                     INLINE ::Add( Space( 18 ) + "//-->" + EOL + "</SCRIPT>" + EOL )
   METHOD ServerCode( cCode )           INLINE ;
      ::Add( "<SERVER>" + Space( 9 ) + cCode + EOL + "</SERVER>" + EOL )

   METHOD AddObject( cType, cClassId, cAlign, cCode, lDisable, cCodeBase, cName, xWidth, xHeight )
   METHOD AddParam( cName, cValue )     INLINE ;
      ::Add( '<param name="' + cName + '" value="' + cValue + '">' + EOL )
   METHOD EndObject()                   INLINE ::Add( "</OBJECT>" + EOL )

   METHOD NewMap( cName )               INLINE ::Add( "<MAP NAME=" + cName + ">" )
   METHOD MapArea( cShape, cAlt, cCoord, cUrl ) INLINE ;
      ::Add( "<AREA " + Opt( " shape=", cShape ) + Opt( " alt=", cAlt ) + Opt( " coords=", cCoord ) + ;
             Opt( " href=", cUrl ) + ">" + EOL )
   METHOD EndMap()                      INLINE ::Add( "</MAP>" )
ENDCLASS

METHOD CgiNew( cTitle, cLinkTitle, cCharSet, aScriptSrc, cBgImage, cBgColor, cTextColor, aJsCode, ;
               cOnLoad, cOnUnload, cLinkClr, cVLinkClr, cALinkClr, cStyle, aImages, aServerSrc, ;
               cBaseURL, cBaseTarget, nRefresh, cRefreshURL, cStyleSheet, lNoCache, cNof, ;
               nMarginTop, nMarginHeight, nMarginWidth, nMarginLeft, lCgi, cFile ) CLASS THtml

   HB_SYMBOL_UNUSED( lCgi )

   RETURN ::New( cTitle, cLinkTitle, cCharSet, aScriptSrc, cBgImage, cBgColor, cTextColor, aJsCode, ;
      cOnLoad, cOnUnload, cLinkClr, cVLinkClr, cALinkClr, cStyle, aImages, aServerSrc, ;
      cBaseURL, cBaseTarget, nRefresh, cRefreshURL, cStyleSheet, lNoCache, cNof, ;
      nMarginTop, nMarginHeight, nMarginWidth, nMarginLeft, .T., cFile )

METHOD New( cTitle, cLinkTitle, cCharSet, aScriptSrc, cBgImage, cBgColor, cTextColor, aJsCode, ;
            cOnLoad, cOnUnload, cLinkClr, cVLinkClr, cALinkClr, cStyle, aImages, aServerSrc, ;
            cBaseURL, cBaseTarget, nRefresh, cRefreshURL, cStyleSheet, lNoCache, cNof, ;
            nMarginTop, nMarginHeight, nMarginWidth, nMarginLeft, lCgi, cFile ) CLASS THtml

   LOCAL cItem

   HB_SYMBOL_UNUSED( cLinkTitle )

   ::lCgi := hb_defaultValue( lCgi, .F. )
   IF ::lCgi
      ::FName := "cgiout.htm"
      ::nH    := STD_OUT
      ::Title := hb_defaultValue( cTitle, "New CGI-HTML page" )
   ELSE
      ::FName := hb_defaultValue( cFile, "file1.htm" )
      ::nH    := FCreate( ::FName )
      ::Title := hb_defaultValue( cTitle, "New HTML page" )
   ENDIF
   ::BaseURL    := cBaseURL
   ::BaseTarget := cBaseTarget
   s_nHandle := ::nH
   s_oPage   := Self
   s_lOpen   := .T.

   ::cStr := iif( ::lCgi, "Content-Type: text/html" + EOL + EOL, "" )
   ::Add( "<HTML>" + EOL + "<HEAD>" + EOL + "   <TITLE>" + ::Title + " </TITLE>" + EOL )
   IF cBaseURL != NIL
      ::Add( "<BASE HREF='" + cBaseURL + "'" + Opt( " TARGET='", cBaseTarget, "'" ) + ">" + EOL )
   ENDIF
   IF cCharSet != NIL
      ::Add( '   <META HTTP-EQUIV="Content-Type" content="text/html; charset=' + cCharSet + '">' + EOL )
   ENDIF
   IF cStyleSheet != NIL
      ::Add( '   <LINK HREF="' + cStyleSheet + '"' + " rel='STYLESHEET' type='text/css'>" + EOL )
   ENDIF
   IF nRefresh != NIL
      ::Add( '   <META HTTP-EQUIV="Refresh" CONTENT="' + Txt( nRefresh ) + "; URL=" + Txt( cRefreshURL ) + '">' )
   ENDIF
   IF hb_defaultValue( lNoCache, .F. )
      ::Add( '   <META HTTP-EQUIV="pragma" CONTENT="no-cache"> ' )
   ENDIF
   IF aJsCode != NIL
      AEval( aJsCode, {| c | HtmlJsCmd( ::nH, c ) } )
   ENDIF
   IF aScriptSrc != NIL
      FOR EACH cItem IN aScriptSrc
         ::Add( '<SCRIPT LANGUAGE=JavaScript SRC="' + cItem + '"></SCRIPT>' + EOL )
      NEXT
   ENDIF
   IF aServerSrc != NIL
      FOR EACH cItem IN aServerSrc
         ::Add( '<SCRIPT LANGUAGE=JavaScript SRC="' + cItem + '" RUNAT=SERVER></SCRIPT>' + EOL )
      NEXT
   ENDIF
   IF aImages != NIL
      ::aImages := aImages
      ::Add( ImageScript( aImages ) )
   ENDIF
   IF cStyle != NIL
      ::Add( "<STYLE> " + cStyle + " </STYLE>" + EOL )
   ENDIF

   ::Add( "</HEAD>" + EOL + "<BODY" + ;
      Opt( '   onLoad="', cOnLoad, '"' ) + ;
      Opt( '   NOF="', cNof, '"' ) + ;
      Opt( ' onUnload="', cOnUnload, '"' ) + ;
      Opt( ' link="', cLinkClr, '"' ) + ;
      Opt( ' vlink="', cVLinkClr, '"' ) + ;
      Opt( ' alink="', cALinkClr, '"' ) )
   IF cBgImage != NIL
      ::SetBgImage( cBgImage, .F. )
   ENDIF
   IF cBgColor != NIL
      ::SetPageColor( cBgColor, .F. )
   ENDIF
   IF cTextColor != NIL
      ::SetTextColor( cTextColor, .F. )
   ENDIF
   ::Add( Opt( " topMargin=", nMarginTop ) + Opt( " LeftMargin=", nMarginLeft ) + ;
      Opt( " MARGINHEIGHT=", nMarginHeight ) + Opt( " MARGINWIDTH=", nMarginWidth ) + ">" + EOL )

   RETURN Self

METHOD NewAlt( cType ) CLASS THtml

   ::nH   := STD_OUT
   ::lCgi := .T.
   ::cStr += "Content-Type: " + cType + EOL + EOL
   s_nHandle := ::nH
   s_oPage   := Self
   s_lOpen   := .T.

   RETURN Self

METHOD Add( cText ) CLASS THtml

   ::cStr += cText
   IF Len( ::cStr ) >= FLUSH_AT .AND. ::nH != NIL
      ::Flush()
   ENDIF

   RETURN Self

METHOD Flush() CLASS THtml

   IF ! ( ::cStr == "" ) .AND. ::nH != NIL
      FWrite( ::nH, ::cStr )
      ::cStr := ""
   ENDIF

   RETURN Self

METHOD Close() CLASS THtml

   ::cStr += "</body>" + EOL + "</html>" + EOL
   ::Flush()
   IF ! ::lCgi
      FClose( ::nH )
   ENDIF
   s_lOpen := .F.

   RETURN Self

METHOD CgiClose() CLASS THtml

   ::cStr += "</body>" + EOL + "</html>" + EOL + EOL
   ::Flush()
   s_lOpen := .F.

   RETURN Self

// The tag <FONT …> with the attributes given; lSet makes them the default of
// the page.
METHOD FontTag( cOpen, cFont, nSize, cColor, lSet ) CLASS THtml

   IF lSet
      IF cFont != NIL
         ::FontFace := cFont
      ENDIF
      IF nSize != NIL
         ::FontSize := nSize
      ENDIF
      IF cColor != NIL
         ::FontColor := cColor
      ENDIF
   ENDIF

   RETURN cOpen + Opt( ' FACE="', cFont, '"' ) + Opt( ' SIZE="', nSize, '"' ) + ;
      Opt( ' COLOR= "', cColor, '"' ) + ">"

METHOD SetFont( cFont, lBold, lItalic, lULine, nSize, cColor, lSet ) CLASS THtml

   DEFAULT cFont TO ::FontFace
   DEFAULT nSize TO ::FontSize
   DEFAULT cColor TO ::FontColor
   DEFAULT lSet TO cFont != NIL

   RETURN ::Add( ::FontTag( EOL + "<FONT", cFont, nSize, cColor, lSet ) + ;
      OnOff( "B", lBold ) + OnOff( "I", lItalic ) + OnOff( "U", lULine ) + "</FONT>" + EOL )

METHOD StartFont( cFont, lBold, lItalic, lULine, nSize, cColor, lSet, lPut ) CLASS THtml

   DEFAULT lSet TO .T.
   DEFAULT lPut TO nSize != NIL .OR. cColor != NIL
   DEFAULT cFont TO ::FontFace
   DEFAULT nSize TO ::FontSize
   DEFAULT cColor TO ::FontColor
   IF ! lPut
      nSize := cColor := NIL
   ENDIF

   RETURN ::Add( ::FontTag( "<FONT ", cFont, nSize, cColor, lSet ) + ;
      OnOff( "B", lBold ) + OnOff( "I", lItalic ) + OnOff( "U", lULine ) + EOL )

METHOD DefineFont( cFont, cType, nSize, cColor, lSet ) CLASS THtml

   DEFAULT cFont TO ::FontFace
   DEFAULT nSize TO ::FontSize
   DEFAULT cColor TO ::FontColor
   DEFAULT lSet TO cFont != NIL

   RETURN ::Add( ::FontTag( "<FONT ", cFont, nSize, cColor, lSet ) + Txt( cType ) + EOL )

METHOD Say( cText, cFont, nSize, cType, cColor, cStyle ) CLASS THtml

   LOCAL cOut, cTag
   LOCAL cEnd := ""

   DEFAULT cFont TO ::FontFace
   DEFAULT nSize TO ::FontSize
   DEFAULT cColor TO ::FontColor

   cOut := "<FONT " + Opt( 'FACE="', cFont, '"' ) + Opt( " COLOR=", cColor ) + Opt( " SIZE=", nSize ) + ;
      Opt( ' Style="', cStyle, '"' ) + ">"
   IF HB_ISSTRING( cType )
      FOR EACH cTag IN { "B", "I", "U", "EM", "STRONG" }
         IF "<" + cTag + ">" $ Upper( cType )
            cOut += "<" + cTag + ">"
            cEnd := "</" + cTag + ">" + cEnd
         ENDIF
      NEXT
   ENDIF

   RETURN ::Add( cOut + Txt( cText ) + cEnd + "</FONT>" + EOL )

METHOD Paragraph( lStart, cAlign, cStyle ) CLASS THtml

   IF hb_defaultValue( lStart, .T. )
      ::Add( "<P ALIGN='" + hb_defaultValue( cAlign, "LEFT" ) + "'" + Opt( ' STYLE="', cStyle, '"' ) + ">" + EOL )
   ELSE
      ::Add( "</P>" + EOL )
   ENDIF

   RETURN Self

METHOD HLine( nSize, nWidth, lShade, cColor ) CLASS THtml

   RETURN ::Add( EOL + "<HR" + iif( hb_defaultValue( lShade, .T. ), "", " NOSHADE" ) + ;
      " SIZE = " + Txt( hb_defaultValue( nSize, 3 ) ) + Opt( " COLOR = ", cColor ) + ;
      " WIDTH = " + Txt( hb_defaultValue( nWidth, 100 ) ) + "%>" + EOL )

METHOD PutHeading( cText, nWeight, lCentered ) CLASS THtml

   LOCAL cTag := "H" + Txt( hb_defaultValue( nWeight, 3 ) )

   lCentered := hb_defaultValue( lCentered, .F. )

   RETURN ::Add( iif( lCentered, "<CENTER>", "" ) + "<" + cTag + ">" + cText + "</" + cTag + ">" + EOL + ;
      iif( lCentered, "</CENTER>", "" ) )

METHOD PutTextUrl( cText, cUrl, cOnClick, cOnMsOver, cOnMsOut, cTarget, cFont, cColor, nSize, cStyle, ;
                   lBold, lBreak, cClass ) CLASS THtml

   LOCAL lFont := cFont != NIL .OR. cColor != NIL .OR. nSize != NIL .OR. cStyle != NIL
   LOCAL cPad  := Space( 5 )

   lBold := hb_defaultValue( lBold, .F. )

   RETURN ::Add( '<A HREF="' + hb_defaultValue( cUrl, "" ) + '"' + EOL + ;
      Opt( cPad + 'onClick="', cOnClick, '"' + EOL ) + ;
      Opt( cPad + 'onMouseOver="', cOnMsOver, '"' + EOL ) + ;
      Opt( cPad + 'onMouseOut="', cOnMsOut, '"' + EOL ) + ;
      Opt( cPad + "TARGET=", cTarget, EOL ) + ;
      Opt( cPad + "CLASS=", cClass, EOL ) + ">" + ;
      iif( lBold, "<B>" + EOL, "" ) + ;
      iif( lFont, " <FONT " + EOL + Opt( ' face="', cFont, '"' ) + Opt( " color=", cColor ) + ;
         Opt( " size=", nSize ) + Opt( ' style="', cStyle, '"' ) + ">", "" ) + ;
      Txt( cText ) + iif( lFont, "</font>", "" ) + iif( lBold, "</B>", "" ) + "</A>" + ;
      iif( hb_defaultValue( lBreak, .F. ), "<br>", "" ) + EOL )

METHOD PutImageUrl( cImage, xBorder, xHeight, cUrl, cOnClick, cOnMsOver, cOnMsOut, cName, cAlt, ;
                    cTarget, xWidth, lBreak, cClass, cId, nHSpace, cAlign ) CLASS THtml

   RETURN ::Add( "<A HREF=" + cUrl + Opt( ' class="', cClass, '"' ) + '><IMG SRC="' + cImage + '"' + ;
      Opt( ' NAME= "', cName, '"' + EOL ) + ;
      Opt( ' ALT= "', cAlt, '"' + EOL ) + ;
      Opt( " border = ", xBorder, EOL ) + ;
      Opt( " height = ", xHeight, " " + EOL ) + ;
      Opt( " width = ", xWidth, " " + EOL ) + ;
      Opt( ' onClick="', cOnClick, '"' + EOL ) + ;
      Opt( ' onMouseOver="', cOnMsOver, '"' + EOL ) + ;
      Opt( ' onMouseOut="', cOnMsOut, '"' + EOL ) + ;
      Opt( " TARGET=", cTarget, EOL ) + ;
      Opt( " id=", cId ) + ;
      Opt( ' align="', cAlign, '"' ) + ;
      Opt( " hSpace= ", nHSpace, " " ) + "></A>" + ;
      iif( hb_defaultValue( lBreak, .F. ), "<br>" + EOL, "" ) )

METHOD PutTextImageUrl( cImage, nBorder, xHeight, cUrl, cOnClick, cOnMsOver, cOnMsOut, cName, cAlt, ;
                        cTarget, xWidth, lBreak, cClass, cText ) CLASS THtml

   RETURN ::Add( "<A HREF=" + cUrl + Opt( ' class="', cClass, '"' ) + ">" + Txt( cText ) + ;
      '<IMG SRC="' + cImage + '"' + ;
      Opt( ' NAME= "', cName, '"' ) + Opt( ' ALT= "', cAlt, '"' ) + Opt( " border = ", nBorder ) + ;
      Opt( " height = ", xHeight, " " ) + Opt( " width = ", xWidth, " " ) + ;
      Opt( ' onClick="', cOnClick, '"' ) + Opt( ' onMouseOver="', cOnMsOver, '"' ) + ;
      Opt( ' onMouseOut="', cOnMsOut, '"' ) + Opt( " TARGET=", cTarget ) + "></A>" + ;
      iif( hb_defaultValue( lBreak, .F. ), "<br>" + EOL, "" ) )

METHOD PutImage( cImage, xBorder, xHeight, cOnClick, cOnMsOver, cOnMsOut, cName, cAlt, cTarget, ;
                 xWidth, lBreak, cId, cMap, cAlign, nHSpace ) CLASS THtml

   RETURN ::Add( '<IMG SRC="' + cImage + '"' + ;
      Opt( ' NAME= "', cName, '"' ) + Opt( ' ALT= "', cAlt, '"' ) + ;
      Dim( " BORDER = ", xBorder ) + ;
      Dim( " HEIGHT = ", xHeight ) + iif( HB_ISNUMERIC( xHeight ), " ", "" ) + ;
      Opt( " width = ", xWidth, " " ) + ;
      Opt( ' onClick="', cOnClick, '"' ) + Opt( ' onMouseOver="', cOnMsOver, '"' ) + ;
      Opt( ' onMouseOut="', cOnMsOut, '"' ) + Opt( " usemap=", cMap ) + ;
      Opt( ' TARGET="', cTarget, '"' ) + Opt( " id=", cId ) + Opt( ' align="', cAlign, '"' ) + ;
      Opt( " hSpace= ", nHSpace, " " ) + ">" + iif( hb_defaultValue( lBreak, .F. ), "<br>" + EOL, "" ) )

METHOD DefineTable( nCols, nBorder, xWidth, xHeight, cColorFore, cColorBg, l3d, lRuleCols, lRuleRows, ;
                    cClrDark, cClrLight, cClrBorder, nCellPadding, nCellSpacing, cAlign, lRules, cBgImage, ;
                    cStyle, cId, cNof ) CLASS THtml

   LOCAL cRules := ""

   DO CASE
   CASE hb_defaultValue( lRuleCols, .F. )
      cRules := " RULES=COLS"
   CASE hb_defaultValue( lRuleRows, .F. )
      cRules := " RULES=ROWS"
   CASE hb_defaultValue( lRules, .F. )
      cRules := " RULES=ALL"
   ENDCASE

   RETURN ::Add( EOL + EOL + "<TABLE " + ;
      Opt( " bordercolor=", cColorFore, " " ) + ;
      Opt( " bgcolor=", cColorBg, " " ) + ;
      iif( nBorder == NIL, "border ", "border=" + Txt( nBorder ) + " " ) + ;
      Opt( " CellPadding=", nCellPadding ) + ;
      Opt( " CellSpacing=", nCellSpacing ) + ;
      Opt( ' align="', cAlign, '"' ) + ;
      Opt( " COLS=", nCols ) + ;
      Dim( " WIDTH=", xWidth ) + ;
      Dim( " HEIGHT=", xHeight ) + ;
      iif( hb_defaultValue( l3d, .T. ), " bordercolorlight=#000000  bordercolordark=#FFFFFF ", "" ) + ;
      Opt( " bordercolordark=", cClrDark ) + ;
      Opt( " bordercolorlight=", cClrLight ) + ;
      Opt( " bordercolor=", cClrBorder ) + cRules + ;
      Opt( ' background="', cBgImage, '" ' ) + ;
      Opt( ' style ="', cStyle, '" ' ) + ;
      Opt( " id=", cId ) + ;
      Opt( ' NOF="', cNof, '"' ) + ">" + EOL + EOL )

METHOD TableHead( cHead, cColor, cAlign, cFont, nSize, cFntColor, nHeight, cBgPic ) CLASS THtml

   DEFAULT cFont TO ::FontFace
   DEFAULT nSize TO ::FontSize
   DEFAULT cFntColor TO ::FontColor

   RETURN ::Add( "   <TH" + Opt( ' bgcolor="', cColor, '"' ) + Opt( ' align="', cAlign, '"' ) + ;
      Opt( ' height="', nHeight, '"' ) + Opt( ' background="', cBgPic, '"' ) + ">" + ;
      iif( cFont == NIL, "", '<font face="' + cFont + '"' + Opt( ' size="', nSize, '"' ) + ;
         Opt( ' color="', cFntColor, '"' ) + ">" ) + ;
      Txt( cHead ) + iif( cFont == NIL, "", "</font>" ) + "</th>" + EOL )

METHOD NewTableRow( cColor, cVAlign, cAlign ) CLASS THtml

   RETURN ::Add( Space( 5 ) + "<TR" + Opt( " bgcolor=", cColor ) + Opt( " valign=", cVAlign ) + ;
      Opt( " align=", cAlign ) + ">" + EOL )

METHOD NewTableCell( cAlign, cColor, cFont, nSize, cFntColor, xHeight, cBgPic, xWidth, lWrap, ;
                     xColSpan, xRowSpan, cVAlign, cClrDark, cClrLight, cBdrClr, cClass, lNoFont ) CLASS THtml

   LOCAL cStr

   DEFAULT lNoFont TO cFont == NIL .AND. nSize == NIL .AND. cFntColor == NIL

   cStr := Space( 10 ) + "<TD" + ;
      Opt( " BORDERCOLOR=", cBdrClr ) + ;
      Opt( " BGCOLOR=", cColor ) + ;
      Opt( " ALIGN=", cAlign ) + ;
      Opt( " VALIGN=", cVAlign ) + ;
      Dim( " HEIGHT=", xHeight ) + ;
      Opt( ' BACKGROUND="', cBgPic, '"' ) + ;
      Dim( " WIDTH=", xWidth ) + ;
      Dim( " COLSPAN=", xColSpan ) + ;
      Opt( " borderColorDark=", cClrDark ) + ;
      Opt( " bordercolorlight=", cClrLight ) + ;
      Opt( ' Class ="', cClass, '" ' ) + ;
      Dim( " ROWSPAN=", xRowSpan ) + ;
      iif( hb_defaultValue( lWrap, .T. ), "", " NOWRAP" ) + ">"
   IF ! lNoFont
      DEFAULT cFont TO ::FontFace
      cStr += "<FONT SIZE=" + Txt( iif( nSize == NIL, ::FontSize, nSize ) ) + ;
         Opt( " COLOR=", iif( cFntColor == NIL, ::FontColor, cFntColor ) ) + ;
         iif( Empty( cFont ), "", ' FACE="' + cFont + '"' ) + ">"
      ::lFont := .T.
   ENDIF

   RETURN ::Add( cStr )

METHOD EndTableCell() CLASS THtml

   ::Add( iif( ::lFont, "</font></td>", "</td>" ) + EOL )
   ::lFont := .F.

   RETURN Self

METHOD NewForm( cMethod, cAction, cName ) CLASS THtml

   s_cForm := hb_defaultValue( cName, "newForm" )

   RETURN ::Add( EOL + '<FORM METHOD="' + hb_defaultValue( cMethod, "POST" ) + '" NAME="' + s_cForm + '"' + ;
      Opt( ' ACTION="', cAction, '"' ) + ">" + EOL )

METHOD PushButton( cName, cCaption, cCgiApp, cOnClick, cOnFocus, cOnBlur, cOnMsOver, cOnMsOut, ;
                   cStyle, cId ) CLASS THtml

   DEFAULT cOnMsOver TO "window.status=this.name;"
   DEFAULT cOnMsOut TO "window.status='';"

   RETURN ::Add( EOL + "<INPUT TYPE=BUTTON " + EOL + ;
      Opt( "        NAME=", cName ) + ;
      Opt( "       VALUE=", cCaption ) + ;
      Opt( '       STYLE="', cStyle, '"' ) + ;
      Opt( '          ID="', cId, '"' ) + ;
      Opt( '     onClick="', cOnClick, '"' ) + ;
      Opt( '     onFocus="', cOnFocus, '"' ) + ;
      Opt( '      onBlur="', cOnBlur, '"' ) + ;
      Opt( ' onMouseOver="', cOnMsOver, '"' ) + ;
      Opt( '  onMouseOut="', cOnMsOut, '"' ) + ;
      Opt( '     onClick="location.href=', cCgiApp, ';"' ) + ">" )

METHOD Button( cName, cCaption, cOnClick, cCgiApp, cOnMsOver, cOnMsOut, cStyle, cId ) CLASS THtml

   DEFAULT cOnMsOver TO "window.status=this.name;"
   DEFAULT cOnMsOut TO "window.status='';"

   RETURN ::Add( EOL + "<BUTTON " + EOL + ;
      Opt( "        NAME=", cName ) + ;
      Opt( "       TITLE=", cCaption ) + ;
      Opt( '       STYLE="', cStyle, '"' ) + ;
      Opt( '          ID="', cId, '"' ) + ;
      Opt( '     onClick="', cOnClick, '"' ) + ;
      Opt( ' onMouseOver="', cOnMsOver, '"' ) + ;
      Opt( '  onMouseOut="', cOnMsOut, '"' ) + ;
      Opt( '     onClick="location.href=', cCgiApp, ';"' ) + ">" + EOL )

METHOD Marquee( cText, cFont, cFntColor, nFntSize, cAlign, nWidth, nHeight, cBgColor, cBehavior, ;
                cDirection, nScrollAmt, nScrollDelay, xLoop, cOnMsOver, cOnMsOut, cOnClick, cOnStart, ;
                cOnFinish ) CLASS THtml

   ::StartFont( hb_defaultValue( cFont, "Verdana" ), , , , hb_defaultValue( nFntSize, 3 ), ;
      hb_defaultValue( cFntColor, "white" ) )
   ::Add( MarqueeTag( cAlign, nWidth, nHeight, cBgColor, cBehavior, cDirection, nScrollAmt, nScrollDelay, ;
      xLoop, cOnMsOver, cOnMsOut, cOnClick, cOnStart, cOnFinish ) + Txt( cText ) )
   ::EndMarquee()

   RETURN ::EndFont()

METHOD StartMarquee( cFont, cFntColor, nFntSize, cAlign, nWidth, nHeight, cBgColor, cBehavior, ;
                     cDirection, nScrollAmt, nScrollDelay, xLoop, cOnMsOver, cOnMsOut, cOnClick, cOnStart, ;
                     cOnFinish ) CLASS THtml

   ::StartFont( hb_defaultValue( cFont, "Verdana" ), , , , hb_defaultValue( nFntSize, 3 ), ;
      hb_defaultValue( cFntColor, "white" ) )
   ::Add( MarqueeTag( cAlign, nWidth, nHeight, cBgColor, cBehavior, cDirection, nScrollAmt, nScrollDelay, ;
      xLoop, cOnMsOver, cOnMsOut, cOnClick, cOnStart, cOnFinish ) + EOL )

   RETURN ::EndFont()

METHOD IFrame( cName, cSrc, lBorder, nMarginWidth, nMarginHeight, lScrolling, cAlign, nWidth, ;
               nHeight ) CLASS THtml

   LOCAL cEnd := "'" + EOL

   RETURN ::Add( "<IFRAME " + EOL + ;
      Opt( '             NAME="', hb_defaultValue( cName, "Frame01" ), '"' + EOL ) + ;
      Opt( '              SRC="', cSrc, '"' + EOL ) + ;
      "      FRAMEBORDER='" + iif( hb_defaultValue( lBorder, .T. ), "1", "0" ) + cEnd + ;
      "        SCROLLING='" + iif( hb_defaultValue( lScrolling, .F. ), "yes", "no" ) + cEnd + ;
      Opt( "      MARGINWIDTH='", nMarginWidth, cEnd ) + ;
      Opt( "     MARGINHEIGHT='", nMarginHeight, cEnd ) + ;
      Opt( "            WIDTH='", nWidth, cEnd ) + ;
      Opt( "           HEIGHT='", nHeight, cEnd ) + ;
      Opt( "            ALIGN='", cAlign, cEnd ) + ;
      ">" + EOL + "</IFRAME>" + EOL )

METHOD AddObject( cType, cClassId, cAlign, cCode, lDisable, cCodeBase, cName, xWidth, xHeight ) CLASS THtml

   RETURN ::Add( "<Object " + ;
      Opt( ' type="', cType, '"' + EOL ) + ;
      Opt( ' classid="', cClassId, '"' + EOL ) + ;
      Opt( ' align ="', cAlign, '"' + EOL ) + ;
      Opt( ' code ="', cCode, '"' + EOL ) + ;
      iif( hb_defaultValue( lDisable, .F. ), " DISABLED " + EOL, "" ) + ;
      Opt( ' codebase ="', cCodeBase, '"' + EOL ) + ;
      Opt( ' Name ="', cName, '"' + EOL ) + ;
      Opt( " height = ", xHeight, " " + EOL ) + ;
      Opt( " width = ", xWidth, " " + EOL ) + " >" + EOL )

// --- Parts of the page ----------------------------------------------------

STATIC FUNCTION Txt( xValue )

   DO CASE
   CASE xValue == NIL
      RETURN ""
   CASE HB_ISNUMERIC( xValue )
      RETURN LTrim( Str( xValue ) )
   ENDCASE

   RETURN xValue

// An attribute with its value, nothing without one.
STATIC FUNCTION Opt( cBefore, xValue, cAfter )
   RETURN iif( xValue == NIL, "", cBefore + Txt( xValue ) + iif( cAfter == NIL, "", cAfter ) )

// A size: a number as it is, a string ("50%") in quotes.
STATIC FUNCTION Dim( cBefore, xValue )
   RETURN iif( HB_ISSTRING( xValue ), cBefore + '"' + xValue + '"', Opt( cBefore, xValue ) )

STATIC FUNCTION OnOff( cTag, lOn )
   RETURN iif( lOn == NIL, "", iif( lOn, "<", "</" ) + cTag + ">" )

STATIC FUNCTION BodyAttr( cName, cValue, lBody )

   LOCAL cAttr := " " + cName + '="' + cValue + '"'

   RETURN iif( hb_defaultValue( lBody, .T. ), "<BODY" + cAttr + ">", cAttr + " " )

STATIC FUNCTION MarqueeTag( cAlign, nWidth, nHeight, cBgColor, cBehavior, cDirection, nScrollAmt, ;
                            nScrollDelay, xLoop, cOnMsOver, cOnMsOut, cOnClick, cOnStart, cOnFinish )
   RETURN '<MARQUEE align="' + hb_defaultValue( cAlign, "middle" ) + '" ' + ;
      'behavior="' + hb_defaultValue( cBehavior, "scroll" ) + '" ' + ;
      'width="' + Txt( hb_defaultValue( nWidth, 100 ) ) + '%" ' + ;
      Opt( "height=", nHeight, " " ) + ;
      'bgColor="' + hb_defaultValue( cBgColor, "black" ) + '" ' + ;
      'scrollamount="' + Txt( hb_defaultValue( nScrollAmt, 5 ) ) + '" ' + ;
      'scrolldelay="' + Txt( hb_defaultValue( nScrollDelay, 2 ) ) + '" ' + ;
      "loop=" + Txt( iif( xLoop == NIL, 0, xLoop ) ) + " " + ;
      'direction="' + hb_defaultValue( cDirection, "left" ) + '" ' + ;
      Opt( 'onMouseOver="', cOnMsOver, '" ' ) + ;
      Opt( 'onMouseOut="', cOnMsOut, '" ' ) + ;
      Opt( 'onClick="', cOnClick, '" ' ) + ;
      Opt( 'onStart="', cOnStart, '" ' ) + ;
      Opt( 'onFinish="', cOnFinish, '" ' ) + ">"

// The script which loads the images { { cName, cFile }, … } and changes them
// under the mouse: imageOn(), imageOff() and imagePress().
STATIC FUNCTION ImageScript( aImages )

   LOCAL cPad := Space( 5 )
   LOCAL cStr := '<SCRIPT LANGUAGE="JavaScript">' + EOL + "<!--" + EOL + "if(document.images)" + EOL + "{" + EOL
   LOCAL aItem

   FOR EACH aItem IN aImages
      cStr += cPad + aItem[ 1 ] + "=new Image(100,50);" + EOL
      cStr += cPad + aItem[ 1 ] + '.src="' + aItem[ 2 ] + '";' + EOL
   NEXT
   cStr += "}" + EOL
   FOR EACH aItem IN { { "On", "on" }, { "Off", "off" }, { "Press", "press" } }
      cStr += cPad + "function image" + aItem[ 1 ] + "(name) {" + EOL
      cStr += cPad + "   if (document.images)" + EOL
      cStr += cPad + '      document[name].src = eval(name + "' + aItem[ 2 ] + '.src");' + EOL
      cStr += cPad + "}" + EOL
   NEXT

   RETURN cStr + "//-->" + EOL + "</SCRIPT>" + EOL

// --- The page in work -----------------------------------------------------

FUNCTION HtmlPageHandle()
   RETURN s_nHandle

FUNCTION HtmlPageObject()
   RETURN s_oPage

FUNCTION HtmlFormName()
   RETURN s_cForm

// Writes to a handle; text for the open page waits in it for its turn.
PROCEDURE __HtmlPut( nHandle, cText )

   IF s_lOpen .AND. nHandle == s_nHandle
      s_oPage:Add( cText )
   ELSE
      FWrite( nHandle, cText )
   ENDIF

   RETURN

PROCEDURE HtmlJsCmd( nHandle, cCmd )

   DEFAULT nHandle TO s_nHandle
   __HtmlPut( nHandle, "<SCRIPT LANGUAGE=JavaScript 1.2>" + EOL + "<!--" + EOL + ;
      hb_defaultValue( cCmd, "" ) + EOL + "//-->" + EOL + "</SCRIPT>" + EOL )

   RETURN

FUNCTION HtmlLinkStyle( cHoverStyle, cHoverClr, cHoverBg, cLinkStyle, cLinkClr, cLinkBg )
   RETURN "<!-- A:hover {text-decoration:" + hb_defaultValue( cHoverStyle, "normal" ) + ;
      ";color:" + hb_defaultValue( cHoverClr, "white" ) + ;
      ";background:" + hb_defaultValue( cHoverBg, "black" ) + ;
      ";} A:link {text-decoration:" + hb_defaultValue( cLinkStyle, "normal" ) + ;
      ";color:" + hb_defaultValue( cLinkClr, "black" ) + ;
      ";background:" + hb_defaultValue( cLinkBg, "white" ) + ";}-->"

// --- Text -----------------------------------------------------------------

// Decodes the text of a query: "+" is a space and %hh a byte.
FUNCTION HtmlDecodeUrl( cText )

   LOCAL cOut := ""
   LOCAL cHex, nPos

   cText := StrTran( cText, "+", " " )
   DO WHILE ( nPos := At( "%", cText ) ) > 0
      cHex := SubStr( cText, nPos + 1, 2 )
      IF Len( cHex ) == 2 .AND. IsHex( Left( cHex, 1 ) ) .AND. IsHex( Right( cHex, 1 ) )
         cOut  += Left( cText, nPos - 1 ) + Chr( hb_HexToNum( cHex ) )
         cText := SubStr( cText, nPos + 3 )
      ELSE
         cOut  += Left( cText, nPos )
         cText := SubStr( cText, nPos + 1 )
      ENDIF
   ENDDO

   RETURN cOut + cText

STATIC FUNCTION IsHex( cChar )
   RETURN Upper( cChar ) $ "0123456789ABCDEF"

FUNCTION HtmlPadL( cText, nLen )
   RETURN iif( nLen == NIL, cText, iif( nLen <= 0, "", Replicate( NBSP, Max( nLen - Len( cText ), 0 ) ) + cText ) )

FUNCTION HtmlPadR( cText, nLen )
   RETURN iif( nLen == NIL, cText, iif( nLen <= 0, "", cText + Replicate( NBSP, Max( nLen - Len( cText ), 0 ) ) ) )

FUNCTION Any2Str( xValue )
   RETURN HtmlAny2Str( xValue )

FUNCTION HtmlAny2Str( xValue )

   SWITCH ValType( xValue )
   CASE "C"
   CASE "M"
      RETURN iif( Empty( xValue ), ".", xValue )
   CASE "N"
      RETURN AllTrim( Str( xValue ) )
   CASE "O"
      RETURN "<" + xValue:ClassName() + ">"
   CASE "D"
      RETURN DToC( xValue )
   CASE "T"
      RETURN hb_TToC( xValue )
   CASE "L"
      RETURN iif( xValue, "T", "F" )
   CASE "B"
      RETURN "{||...}"
   CASE "U"
      RETURN "NIL"
   ENDSWITCH

   RETURN "<Unknown Value>"

// The Greek letters of the DOS page 737 in the Windows page 1253.
FUNCTION InitGreek()

   LOCAL aTable := Array( 255 )
   LOCAL cByte, nByte

   FOR nByte := 1 TO 255
      cByte := Chr( nByte )
      IF ( nByte >= 128 .AND. nByte <= 175 ) .OR. ( nByte >= 224 .AND. nByte <= 240 ) .OR. ;
         nByte == 244 .OR. nByte == 245
         cByte := hb_Translate( cByte, "EL737", "ELWIN" )
      ENDIF
      aTable[ nByte ] := cByte
   NEXT

   RETURN aTable

FUNCTION Greek2Html( cText )

   LOCAL cOut := ""
   LOCAL cByte

   IF s_aGreek == NIL
      s_aGreek := InitGreek()
   ENDIF
   FOR EACH cByte IN cText
      cOut += iif( Asc( cByte ) == 0, cByte, s_aGreek[ Asc( cByte ) ] )
   NEXT

   RETURN cOut

// --- Ready parts ----------------------------------------------------------

PROCEDURE BackButton( cImage, oHtm )

   DEFAULT oHtm TO s_oPage
   oHtm:PutImageUrl( hb_defaultValue( cImage, "back.gif" ), , , "", "history.back()" )

   RETURN

FUNCTION PutCounter( oHtm, nNumber, cDir, nDigits, nWidth, cBgColor, nBorder )

   LOCAL cDigit

   DEFAULT oHtm TO s_oPage
   DEFAULT nNumber TO 0
   DEFAULT cDir TO "/images/counters/"
   DEFAULT nDigits TO Len( Txt( nNumber ) )

   oHtm:Write( "<center>" )
   oHtm:DefineTable( , hb_defaultValue( nBorder, 1 ), hb_defaultValue( nWidth, 50 ), , , ;
      hb_defaultValue( cBgColor, "black" ), .F., .F., .F. )
   oHtm:NewTableRow()
   oHtm:NewTableCell( "center" )
   FOR EACH cDigit IN StrZero( nNumber, nDigits )
      oHtm:PutImage( cDir + cDigit + ".gif", 0 )
   NEXT
   oHtm:EndTableCell()
   oHtm:EndTableRow()
   oHtm:EndTable()
   oHtm:Write( "</center>" )

   RETURN NIL

// The rest of the table in the current work area as an HTML table.
PROCEDURE HtmlBrowse( oHtm, cAction, lUseLinks )

   LOCAL aFields := dbStruct()
   LOCAL lGreek  := Left( hb_cdpSelect(), 2 ) == "EL"
   LOCAL lOdd    := .T.
   LOCAL aField, cText

   DEFAULT oHtm TO s_oPage
   DEFAULT cAction TO "confirm('RECORD: '+this.name+'\nPlace your action here !!!')"
   DEFAULT lUseLinks TO .F.

   oHtm:DefineTable( FCount(), 1, 98 )
   oHtm:TableHead( " ? " )
   FOR EACH aField IN aFields
      oHtm:TableHead( aField[ 1 ] )
   NEXT
   DO WHILE ! Eof()
      oHtm:NewTableRow( iif( lOdd, "lightyellow", "#9196A0" ) )
      lOdd := ! lOdd
      oHtm:NewTableCell( "center" )
      IF lUseLinks
         oHtm:PutTextUrl( Txt( RecNo() ), cAction )
      ELSE
         oHtm:PushButton( "'B" + Txt( RecNo() ) + "'", "' ? '", , cAction )
      ENDIF
      oHtm:EndTableCell()
      FOR EACH aField IN aFields
         oHtm:NewTableCell( iif( aField[ 2 ] == "N", "RIGHT", "CENTER" ), , , , "black" )
         cText := HtmlAny2Str( FieldGet( aField:__enumIndex() ) )
         oHtm:Write( iif( lGreek, Greek2Html( cText ), cText ) )
         oHtm:EndTableCell()
      NEXT
      oHtm:EndTableRow()
      dbSkip()
   ENDDO
   oHtm:EndTable()

   RETURN
