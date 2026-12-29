/*
 * xhbjs.prg – frames, windows and lists of JavaScript of the xhb library:
 * THtmlFrameSet, JWindow, TJSWindow, TJSList (part of the rHarbour runtime
 * library).
 *
 * Written for rHarbour after the behavior of xHarbour.
 */
/*
 * SPDX-License-Identifier: GPL-2.0-or-later
 *
 * Parts of this file come from xHarbour (source/cgi/tframe.prg,
 * hjwindow.prg, htjlist.prg) and were changed for rHarbour in 2026:
 *
 * Copyright 2000 Luiz Rafael Culik <culik@sl.conex.net>
 * Copyright 2000 Manos Aspradakis <maspr@otenet.gr>
 *
 * They keep the license of xHarbour: the GNU GPL version 2 or any later
 * version, with the special exception of the Harbour Project. See the
 * files LICENSE, LICENSE-EXCEPTION and NOTICE.md.
 */

#include "hbclass.ch"
#include "cgi.ch"

#define EOL  ( Chr( 13 ) + Chr( 10 ) )

// --- Frames ---------------------------------------------------------------

CLASS THtmlFrameSet
   DATA nH
   DATA FName
   DATA cStr  INIT ""
   DATA Title INIT "FrameSet01"

   METHOD New( cFile, cTitle )
   METHOD StartSet( aRows, aCols, cOnLoad, cOnUnload )
   METHOD EndSet() INLINE ::cStr += " </FRAMESET>" + EOL, Self
   METHOD Frame( cName, cUrl, lBorder, lResize, lScrolling, nMarginWidth, nMarginHeight, cTarget, cScrolling )
   METHOD End()
ENDCLASS

METHOD New( cFile, cTitle ) CLASS THtmlFrameSet

   ::FName := cFile
   ::Title := hb_defaultValue( cTitle, "" )
   IF cFile == NIL
      ::cStr += "Content-Type: text/html" + EOL + EOL
      ::nH := STD_OUT
   ELSE
      ::nH := FCreate( cFile )
   ENDIF
   ::cStr += "<HTML>" + EOL + " <HEAD>" + EOL + "  <TITLE>" + ::Title + "</TITLE>" + EOL + " </HEAD>" + EOL

   RETURN Self

METHOD StartSet( aRows, aCols, cOnLoad, cOnUnload ) CLASS THtmlFrameSet

   ::cStr += EOL + " <FRAMESET " + Sizes( "rows", aRows ) + Sizes( "cols", aCols ) + ;
      iif( cOnLoad == NIL, "", Space( 7 ) + ' onLoad="' + cOnLoad + '"' ) + ;
      iif( cOnUnload == NIL, "", Space( 5 ) + ' onUnLoad="' + cOnUnload + '"' ) + " >" + EOL

   RETURN Self

STATIC FUNCTION Sizes( cName, aSizes )

   LOCAL cList := ""

   IF ! HB_ISARRAY( aSizes ) .OR. Empty( aSizes )
      RETURN ""
   ENDIF
   AEval( aSizes, {| c, i | cList += iif( i > 1, ",", "" ) + c } )

   RETURN " " + cName + '="' + cList + '"'

METHOD Frame( cName, cUrl, lBorder, lResize, lScrolling, nMarginWidth, nMarginHeight, cTarget, ;
              cScrolling ) CLASS THtmlFrameSet

   IF cScrolling == NIL
      cScrolling := iif( lScrolling == NIL, "AUTO", iif( lScrolling, "yes", "no" ) )
   ENDIF
   ::cStr += "  <FRAME " + ;
      iif( cName == NIL, "", ' name="' + cName + '"' ) + ;
      iif( cUrl == NIL, "", ' src="' + cUrl + '"' ) + ;
      ' TARGET="' + hb_defaultValue( cTarget, "_self" ) + '"' + ;
      ' frameborder="' + iif( hb_defaultValue( lBorder, .T. ), "1", "0" ) + '"' + ;
      iif( hb_defaultValue( lResize, .T. ), "", " NORESIZE" ) + ;
      ' SCROLLING="' + cScrolling + '"' + ;
      iif( nMarginWidth == NIL, "", " MARGINWIDTH= " + LTrim( Str( nMarginWidth ) ) ) + ;
      iif( nMarginHeight == NIL, "", " MARGINHEIGHT= " + LTrim( Str( nMarginHeight ) ) ) + ">" + EOL

   RETURN Self

METHOD End() CLASS THtmlFrameSet

   ::cStr += "</HTML>" + EOL
   FWrite( ::nH, ::cStr )
   IF ::FName != NIL
      FClose( ::nH )
   ENDIF

   RETURN Self

// --- A window opened by JavaScript ----------------------------------------

CLASS TJSWindow
   DATA nH
   DATA oHtm
   DATA Name          INIT ""
   DATA VarName       INIT ""
   DATA Url           INIT ""
   DATA Features      INIT ""
   DATA ScreenX       INIT 100
   DATA ScreenY       INIT 100
   DATA Height        INIT 300
   DATA Width         INIT 300
   DATA InnerHeight   INIT 0
   DATA InnerWidth    INIT 0
   DATA OuterHeight   INIT 0
   DATA AlwaysRaised  INIT .F.
   DATA AlwaysLowered INIT .F.
   DATA Menubar       INIT .F.
   DATA PersonalBar   INIT .F.
   DATA Location      INIT .F.
   DATA Directories   INIT .F.
   DATA CopyHistory   INIT .F.
   DATA Toolbar       INIT .F.
   DATA Status        INIT .T.
   DATA TitleBar      INIT .T.
   DATA Scrollbars    INIT .T.
   DATA Resizable     INIT .T.
   DATA Dependent     INIT .T.
   DATA Title
   DATA aScriptSrc
   DATA aServerSrc
   DATA BgImage
   DATA BgColor
   DATA FontColor
   DATA Style
   DATA onLoad
   DATA onUnLoad

   METHOD New( cVarName, cUrl, cName, nX, nY, nWidth, nHeight )
   METHOD SetOnLoad( c )   INLINE ::onLoad := c
   METHOD SetOnUnLoad( c ) INLINE ::onUnLoad := c
   METHOD SetSize( nX, nY, nHeight, nWidth )
   METHOD SetFeatures( lAlwaysRaised, lAlwaysLowered, lResizable, lMenubar, lPersonalBar, lDependent, ;
               lLocation, lDirectories, lScrollbars, lStatus, lTitleBar, lToolbar, lCopyHistory )
   METHOD Put()
   METHOD Begin()
   METHOD End()
   METHOD QOut( c )        INLINE __HtmlPut( ::nH, ::VarName + ".document.write('" + c + "')" + EOL ), Self
   METHOD WriteLn( c )     INLINE ::QOut( c )
   METHOD Write( c )       INLINE HtmlJsCmd( ::nH, ::VarName + ".document.write('" + c + "')" + EOL ), Self
   METHOD Alert( c )       INLINE __HtmlPut( ::nH, ::VarName + ".alert('" + c + "')" + EOL ), Self
   METHOD Confirm( c )     INLINE __HtmlPut( ::nH, ::VarName + ".confirm('" + c + "')" + EOL ), Self
   METHOD LineBreak()      INLINE ::QOut( "<BR>" )
   METHOD Paragraph()      INLINE ::QOut( "<P></P>" )
   METHOD Center( lOn )    INLINE ::QOut( iif( lOn, "<CENTER>", "</CENTER>" ) )
   METHOD Bold( lOn )      INLINE ::QOut( iif( lOn, "<B>", "</B>" ) )
   METHOD Italic( lOn )    INLINE ::QOut( iif( lOn, "<I>", "</I>" ) )
   METHOD ULine( lOn )     INLINE ::QOut( iif( lOn, "<U>", "</U>" ) )
   METHOD ImageUrl( cImage, cUrl, nHeight, nBorder, cOnClick, cOnMsOver, cOnMsOut, cName, cAlt )
ENDCLASS

CLASS JWindow FROM TJSWindow
ENDCLASS

METHOD New( cVarName, cUrl, cName, nX, nY, nWidth, nHeight ) CLASS TJSWindow

   ::nH      := HtmlPageHandle()
   ::oHtm    := HtmlPageObject()
   ::VarName := hb_defaultValue( cVarName, "newWin" )
   ::Url     := hb_defaultValue( cUrl, " " )
   ::Name    := hb_defaultValue( cName, ::VarName )
   ::ScreenX := hb_defaultValue( nX, 100 )
   ::ScreenY := hb_defaultValue( nY, 100 )
   ::Height  := hb_defaultValue( nHeight, 300 )
   ::Width   := hb_defaultValue( nWidth, 300 )

   RETURN Self

METHOD SetFeatures( lAlwaysRaised, lAlwaysLowered, lResizable, lMenubar, lPersonalBar, lDependent, ;
            lLocation, lDirectories, lScrollbars, lStatus, lTitleBar, lToolbar, lCopyHistory ) CLASS TJSWindow

   ::Features += YesNo( "alwaysraised", lAlwaysRaised, ::AlwaysRaised ) + ;
      YesNo( "alwayslowered", lAlwaysLowered, ::AlwaysLowered ) + ;
      YesNo( "resizable", lResizable, ::Resizable ) + ;
      YesNo( "menubar", lMenubar, ::Menubar ) + ;
      YesNo( "personalbar", lPersonalBar, ::PersonalBar ) + ;
      YesNo( "dependent", lDependent, ::Dependent ) + ;
      YesNo( "location", lLocation, ::Location ) + ;
      YesNo( "directories", lDirectories, ::Directories ) + ;
      YesNo( "scrollbars", lScrollbars, ::Scrollbars ) + ;
      YesNo( "status", lStatus, ::Status ) + ;
      YesNo( "titlebar", lTitleBar, ::TitleBar ) + ;
      YesNo( "toolbar", lToolbar, ::Toolbar ) + ;
      YesNo( "copyHistory", lCopyHistory, ::CopyHistory )

   RETURN Self

STATIC FUNCTION YesNo( cName, lNew, lOld )
   RETURN cName + iif( iif( lNew == NIL, lOld, lNew ), "=yes,", "=no," )

METHOD SetSize( nX, nY, nHeight, nWidth ) CLASS TJSWindow

   ::ScreenX := hb_defaultValue( nX, ::ScreenX )
   ::ScreenY := hb_defaultValue( nY, ::ScreenY )
   ::Height  := hb_defaultValue( nHeight, ::Height )
   ::Width   := hb_defaultValue( nWidth, ::Width )
   ::Features += "screenX=" + LTrim( Str( ::ScreenX ) ) + ",screenY=" + LTrim( Str( ::ScreenY ) ) + ;
      ",height=" + LTrim( Str( ::Height ) ) + ",width=" + LTrim( Str( ::Width ) ) + ","

   RETURN Self

METHOD Put() CLASS TJSWindow

   IF ::nH == NIL .AND. ( ::nH := HtmlPageHandle() ) == NIL
      RETURN Self
   ENDIF
   IF Empty( ::Features )
      ::SetSize()
      ::SetFeatures()
   ENDIF
   HtmlJsCmd( ::nH, ::VarName + " = window.open('" + ::Url + "', '" + hb_defaultValue( ::Name, "newWin" ) + ;
      "', '" + ::Features + "')" )

   RETURN Self

METHOD Begin() CLASS TJSWindow

   LOCAL cItem

   __HtmlPut( ::nH, "<SCRIPT LANGUAGE=JavaScript 1.2>" + EOL + "<!--" + EOL )
   ::QOut( "<HTML><HEAD>" )
   IF ::Title != NIL
      ::QOut( "<TITLE>" + ::Title + "</TITLE>" )
   ENDIF
   // "<\/SCRIPT>" does not end the script which writes it
   IF ::aScriptSrc != NIL
      FOR EACH cItem IN ::aScriptSrc
         ::QOut( '<SCRIPT LANGUAGE=JavaScript SRC="' + cItem + '"><\/SCRIPT>' )
      NEXT
   ENDIF
   IF ::aServerSrc != NIL
      FOR EACH cItem IN ::aServerSrc
         ::QOut( '<SCRIPT LANGUAGE=JavaScript SRC="' + cItem + '" RUNAT=SERVER><\/SCRIPT>' )
      NEXT
   ENDIF
   IF ::Style != NIL
      ::QOut( "<STYLE> " + ::Style + " </STYLE>" )
   ENDIF
   ::QOut( "</HEAD><BODY" )
   IF ::onLoad != NIL
      ::QOut( '   onLoad="' + ::onLoad + '"' )
   ENDIF
   IF ::onUnLoad != NIL
      ::QOut( ' onUnload="' + ::onUnLoad + '"' )
   ENDIF
   IF ::BgColor != NIL
      ::QOut( ' BGCOLOR="' + ::BgColor + '"' )
   ENDIF
   IF ::FontColor != NIL
      ::QOut( ' TEXT="' + ::FontColor + '"' )
   ENDIF
   IF ::BgImage != NIL
      ::QOut( ' BACKGROUND="' + ::BgImage + '"' )
   ENDIF
   ::QOut( ">" )
   __HtmlPut( ::nH, "//-->" + EOL + "</SCRIPT>" + EOL )

   RETURN Self

METHOD End() CLASS TJSWindow

   HtmlJsCmd( ::nH, ::VarName + ".document.write('</BODY></HTML>')" + EOL )

   RETURN Self

METHOD ImageUrl( cImage, cUrl, nHeight, nBorder, cOnClick, cOnMsOver, cOnMsOut, cName, cAlt ) CLASS TJSWindow

   LOCAL cStr := '<IMG SRC="' + cImage + '"' + ;
      iif( cName == NIL, "", ' NAME= "' + cName + '"' ) + ;
      iif( cAlt == NIL, "", ' ALT= "' + cAlt + '"' ) + ;
      iif( nBorder == NIL, "", " BORDER = " + LTrim( Str( nBorder ) ) ) + ;
      iif( nHeight == NIL, "", " HEIGHT = " + LTrim( Str( nHeight ) ) + "% " ) + ;
      iif( cOnClick == NIL, "", ' onClick="' + cOnClick + '"' ) + ;
      iif( cOnMsOver == NIL, "", ' onMouseOver="' + cOnMsOver + '"' ) + ;
      iif( cOnMsOut == NIL, "", ' onMouseOut="' + cOnMsOut + '"' ) + ">"

   RETURN ::QOut( iif( cUrl == NIL, cStr, "<A HREF=" + cUrl + ">" + cStr + "</A>" ) )

// --- A list which opens and closes (needs list.js and resize.js) ----------

CLASS TJSList
   DATA nH           INIT STD_OUT
   DATA aScript      INIT {}
   DATA aItems       INIT {}
   DATA cScript      INIT ""
   DATA nTimes       INIT 0
   DATA nItems       INIT 0
   DATA cMainNode    INIT ""
   DATA cCurrentNode INIT ""
   DATA Style        INIT _WHITE_BLACK_STYLE
   DATA Font         INIT "Verdana"
   DATA Size         INIT 2
   DATA BgColor      INIT "white"
   DATA FontColor    INIT "black"

   METHOD New( cName, lOpen, nWidth, nHeight, cBgColor, cFont, cFntColor, nFntSize, cMinusImg, cPlusImg )
   METHOD NewNode( cName, lOpen, nWidth, nHeight, cBgColor )
   METHOD SetFont( cName, cFont, cFntColor, nFntSize )
   METHOD AddItem( cName, cUrl, cBgColor )
   METHOD AddLink( cName, cUrl, cImage, cBgColor )
   METHOD EndNode( cName, cCaption )
   METHOD Build( nX, nY )
   METHOD Put( cFile )
ENDCLASS

METHOD New( cName, lOpen, nWidth, nHeight, cBgColor, cFont, cFntColor, nFntSize, cMinusImg, ;
            cPlusImg ) CLASS TJSList

   nWidth  := LTrim( Str( hb_defaultValue( nWidth, 200 ) ) )
   nHeight := LTrim( Str( hb_defaultValue( nHeight, 22 ) ) )
   ::cMainNode    := hb_defaultValue( cName, "l" )
   ::cCurrentNode := ::cMainNode
   ::BgColor   := hb_defaultValue( cBgColor, "white" )
   ::Font      := hb_defaultValue( cFont, "Verdana" )
   ::FontColor := hb_defaultValue( cFntColor, "black" )
   ::Size      := hb_defaultValue( nFntSize, 2 )
   ::nItems    := 1
   ::aScript   := { ;
      "<HTML>" + EOL + "<HEAD>" + EOL + "<STYLE>" + ::Style + "</STYLE>" + EOL + ;
      '<SCRIPT LANGUAGE="JavaScript1.2" SRC="resize.js"></SCRIPT>' + EOL + EOL + ;
      '<SCRIPT LANGUAGE="JavaScript1.2" SRC="list.js"></SCRIPT>' + EOL + EOL + ;
      '<SCRIPT LANGUAGE="JavaScript">' + EOL + "<!--" + EOL + ;
      "var " + ::cMainNode + ";" + EOL + EOL + ;
      "function listInit() {" + EOL + ;
      "var width =" + nWidth + ";var height=" + nHeight + ";" + EOL + ;
      'listSetImages( "' + hb_defaultValue( cMinusImg, "minus.gif" ) + '", "' + ;
      hb_defaultValue( cPlusImg, "plus.gif" ) + '" );' + EOL + EOL + ;
      ::cMainNode + " = " + NewList( lOpen, nWidth, nHeight, ::BgColor ) + ;
      FontLine( ::cMainNode, ::Font, ::FontColor, ::Size ) }

   RETURN Self

STATIC FUNCTION NewList( lOpen, cWidth, cHeight, cBgColor )
   RETURN "new List(" + iif( hb_defaultValue( lOpen, .F. ), "true,", "false," ) + cWidth + "," + cHeight + ;
      ',"' + cBgColor + '");' + EOL

STATIC FUNCTION FontLine( cNode, cFont, cColor, nSize )
   RETURN cNode + ".setFont(" + '"' + "<FONT FACE='" + cFont + "' SIZE=" + LTrim( Str( nSize ) ) + ;
      " COLOR='" + cColor + "'>" + '","</FONT>");' + EOL

METHOD NewNode( cName, lOpen, nWidth, nHeight, cBgColor ) CLASS TJSList

   ::cCurrentNode := cName
   ::nItems++
   AAdd( ::aScript, cName + "= " + NewList( lOpen, LTrim( Str( hb_defaultValue( nWidth, 200 ) ) ), ;
      LTrim( Str( hb_defaultValue( nHeight, 22 ) ) ), hb_defaultValue( cBgColor, "white" ) ) )

   RETURN ::SetFont()

METHOD SetFont( cName, cFont, cFntColor, nFntSize ) CLASS TJSList

   AAdd( ::aScript, FontLine( hb_defaultValue( cName, ::cCurrentNode ), hb_defaultValue( cFont, ::Font ), ;
      hb_defaultValue( cFntColor, ::FontColor ), hb_defaultValue( nFntSize, ::Size ) ) )

   RETURN Self

STATIC FUNCTION ItemLine( cNode, cText, cBgColor )
   RETURN cNode + '.addItem( "' + cText + '"' + iif( cBgColor == NIL, "", ',"' + cBgColor + '"' ) + ");" + EOL

METHOD AddItem( cName, cUrl, cBgColor ) CLASS TJSList

   ::nItems++
   AAdd( ::aScript, ItemLine( ::cCurrentNode, "<A HREF='" + hb_defaultValue( cUrl, "" ) + "'>&nbsp;&nbsp;" + ;
      hb_defaultValue( cName, "o" ) + "&nbsp;&nbsp;</A>", cBgColor ) )

   RETURN Self

METHOD AddLink( cName, cUrl, cImage, cBgColor ) CLASS TJSList

   ::nItems++
   AAdd( ::aScript, ItemLine( ::cCurrentNode, "<A HREF='" + hb_defaultValue( cUrl, "" ) + "'><IMG SRC='" + ;
      hb_defaultValue( cImage, "webpage.jpg" ) + "' border=0 align=absmiddle>&nbsp;&nbsp;" + ;
      hb_defaultValue( cName, "o" ) + "&nbsp;&nbsp;</A>", cBgColor ) )

   RETURN Self

METHOD EndNode( cName, cCaption ) CLASS TJSList

   ::cCurrentNode := ::cMainNode
   ::nItems++
   AAdd( ::aScript, ::cMainNode + ".addList( " + cName + ", '<B>" + cCaption + "</B>' );" + EOL )

   RETURN Self

METHOD Build( nX, nY ) CLASS TJSList

   LOCAL cStr := ::cMainNode + ".build(" + LTrim( Str( hb_defaultValue( nX, 5 ) ) ) + "," + ;
      LTrim( Str( hb_defaultValue( nY, 5 ) ) ) + ");" + EOL + "}" + EOL + "// -->" + EOL + "</SCRIPT>" + EOL + ;
      '<STYLE TYPE="text/css">' + EOL + "#spacer { position: absolute; height: 1120; }" + EOL + "</STYLE>" + EOL + ;
      '<STYLE TYPE="text/css">' + EOL
   LOCAL cItem, i

   FOR i := 0 TO ::nItems + 6
      cStr += "#" + ::cMainNode + "Item" + LTrim( Str( i ) ) + " { position:absolute; }" + EOL
   NEXT
   cStr += "</STYLE>" + EOL + "<TITLE>" + ::cMainNode + "</TITLE>" + EOL + "</HEAD>" + EOL + ;
      '<BODY ONLOAD="listInit();" BGCOLOR="#FFFFFF">' + EOL + '<DIV ID="spacer"></DIV>' + EOL
   FOR i := 0 TO ::nItems
      cItem := ::cMainNode + "Item" + LTrim( Str( i ) )
      cStr += '<DIV ID="' + cItem + '" NAME="' + cItem + '"></DIV>' + EOL
   NEXT
   AAdd( ::aScript, cStr + "</BODY></HTML>" + EOL )

   RETURN Self

METHOD Put( cFile ) CLASS TJSList

   ::nH := iif( cFile == NIL, STD_OUT, FCreate( cFile ) )
   AEval( ::aScript, {| c | FWrite( ::nH, c ) } )
   IF cFile != NIL
      FClose( ::nH )
   ENDIF

   RETURN Self
