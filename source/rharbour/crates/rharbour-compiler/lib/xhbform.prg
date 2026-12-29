/*
 * xhbform.prg – HTML forms of the xhb library: THtmlForm, THtmlControl
 * (part of the rHarbour runtime library).
 *
 * Written for rHarbour after the behavior of xHarbour. The commands are in
 * htmlform.ch. TEXTAREA is a real <TEXTAREA>, MULTIPLE is written and the
 * color of the caption is used, which the original does not do.
 */
/*
 * SPDX-License-Identifier: GPL-2.0-or-later
 *
 * Parts of this file come from xHarbour (source/cgi/tedit.prg) and were
 * changed for rHarbour in 2026:
 *
 * Copyright 2000 Luiz Rafael Culik <culik@sl.conex.net>
 * Copyright 2000 Manos Aspradakis <maspr@otenet.gr>
 *
 * They keep the license of xHarbour: the GNU GPL version 2 or any later
 * version, with the special exception of the Harbour Project. See the
 * files LICENSE, LICENSE-EXCEPTION and NOTICE.md.
 */

#include "hbclass.ch"

#define EOL  ( Chr( 13 ) + Chr( 10 ) )

STATIC s_oForm

CLASS THtmlControl
   DATA nH
   DATA Document
   DATA Form
   DATA oHtm
   DATA Caption
   DATA lBreak    INIT .F.
   DATA Type      INIT "TEXT"
   DATA Name
   DATA Value
   DATA Size
   DATA Rows
   DATA Cols
   DATA cOutPut   INIT ""
   DATA Picture   INIT "@X"
   DATA aOptions  INIT {}        // { { cText, cValue, cLabel, lSelected, lDisabled }, … }
   DATA TabIndex  INIT 0
   DATA Disabled  INIT .F.
   DATA ReadOnly  INIT .F.
   DATA Multiple  INIT .F.
   DATA Style
   DATA Id
   DATA MaxLength
   DATA MaxChars
   DATA Checked   INIT .F.
   DATA lLabel    INIT .F.
   DATA Source
   DATA Align
   DATA Wrap
   DATA onBlur
   DATA onChange
   DATA onFocus
   DATA onSelect
   DATA onClick
   DATA onMouseOver
   DATA onMouseOut
   DATA onMouseDown
   DATA onMouseUp
   DATA onKeyPress
   DATA onKeyDown
   DATA onKeyUp
   DATA cLink
   DATA cImage

   METHOD SetName( x )     INLINE ::Name := x
   METHOD SetValue( x )    INLINE ::Value := x
   METHOD SetStyle( x )    INLINE ::Style := x
   METHOD SetId( x )       INLINE ::Id := x
   METHOD SetRows( x )     INLINE ::Rows := x
   METHOD SetCols( x )     INLINE ::Cols := x
   METHOD SetSize( x )     INLINE ::Size := x
   METHOD SetMaxChars( x ) INLINE ::MaxChars := x
   METHOD SetCaption( x )  INLINE ::Caption := x
   METHOD SetPicture( x )  INLINE ::Picture := x
   METHOD SetChecked( x )  INLINE ::Checked := x
   METHOD SetAlign( x )    INLINE ::Align := x
   METHOD SetWrap( x )     INLINE ::Wrap := x
   METHOD SetSource( x )   INLINE ::Source := x
   METHOD SetReadOnly( x ) INLINE ::ReadOnly := x
   METHOD SetDisabled( x ) INLINE ::Disabled := x
   METHOD SetMultiple( x ) INLINE ::Multiple := x
   METHOD SetLabel( x )    INLINE ::lLabel := x
   METHOD SetLink( x )     INLINE ::cLink := x
   METHOD SetImage( x )    INLINE ::cImage := x
   METHOD SetOnBlur( x )   INLINE ::onBlur := x
   METHOD SetOnChange( x ) INLINE ::onChange := x
   METHOD SetOnFocus( x )  INLINE ::onFocus := x
   METHOD SetOnSelect( x ) INLINE ::onSelect := x
   METHOD SetOnClick( x )  INLINE ::onClick := x
   METHOD SetOnMsOver( x ) INLINE ::onMouseOver := x
   METHOD SetOnMsOut( x )  INLINE ::onMouseOut := x
   METHOD SetOnMsDown( x ) INLINE ::onMouseDown := x
   METHOD SetOnMsUp( x )   INLINE ::onMouseUp := x
   METHOD SetOnKPress( x ) INLINE ::onKeyPress := x
   METHOD SetOnKDown( x )  INLINE ::onKeyDown := x
   METHOD SetOnKUp( x )    INLINE ::onKeyUp := x

   METHOD AddOption( cText, cValue, cLabel, lSelected, lDisabled ) INLINE ;
      AAdd( ::aOptions, { cText, cValue, cLabel, lSelected, lDisabled } ), Self
   METHOD SetControl( cName, nRows, nCols, nSize, nMaxChars, xValue, cOnFocus, cOnBlur, cOnChange, ;
               cOnSelect, cOnClick, cOnMsOver, cOnMsOut, cOnMsDown, cOnMsUp, cOnKDown, cOnKUp, cOnKPress, ;
               cPicture, cCaption, lDisabled, lReadOnly, lMultiple, lChecked, cAlign, cWrap, cType, ;
               cStyle, cId, lLabel )
   METHOD Put()
ENDCLASS

METHOD SetControl( cName, nRows, nCols, nSize, nMaxChars, xValue, cOnFocus, cOnBlur, cOnChange, ;
            cOnSelect, cOnClick, cOnMsOver, cOnMsOut, cOnMsDown, cOnMsUp, cOnKDown, cOnKUp, cOnKPress, ;
            cPicture, cCaption, lDisabled, lReadOnly, lMultiple, lChecked, cAlign, cWrap, cType, ;
            cStyle, cId, lLabel ) CLASS THtmlControl

   ::Name        := cName
   ::Rows        := nRows
   ::Cols        := nCols
   ::Size        := nSize
   ::MaxChars    := nMaxChars
   ::Value       := xValue
   ::onFocus     := cOnFocus
   ::onBlur      := cOnBlur
   ::onChange    := cOnChange
   ::onSelect    := cOnSelect
   ::onClick     := cOnClick
   ::onMouseOver := cOnMsOver
   ::onMouseOut  := cOnMsOut
   ::onMouseDown := cOnMsDown
   ::onMouseUp   := cOnMsUp
   ::onKeyDown   := cOnKDown
   ::onKeyUp     := cOnKUp
   ::onKeyPress  := cOnKPress
   ::Picture     := cPicture
   ::Caption     := cCaption
   ::Disabled    := lDisabled
   ::ReadOnly    := lReadOnly
   ::Multiple    := lMultiple
   ::Checked     := lChecked
   ::Align       := cAlign
   ::Wrap        := cWrap
   ::Type        := hb_defaultValue( cType, "TEXT" )
   ::Style       := cStyle
   ::Id          := cId
   ::lLabel      := lLabel

   RETURN Self

METHOD Put() CLASS THtmlControl

   LOCAL lArea   := ::Type == "TEXTAREA"
   LOCAL lSelect := ::Type == "SELECT"
   LOCAL cOut, cText, aOption

   ::nH   := HtmlPageHandle()
   ::Form := HtmlFormName()
   ::oHtm := HtmlPageObject()

   cText := iif( ::Value == NIL, NIL, Transform( ::Value, iif( ::Picture == NIL, "@X", ::Picture ) ) )

   cOut := EOL + iif( ::lBreak, "<BR>", "" ) + ;
      iif( Empty( ::lLabel ), "", EOL + "<LABEL>" + EOL )
   IF ::Caption != NIL
      cOut += ::Caption + "&nbsp;&nbsp; <!-- " + ::Type + " Control Caption -->" + EOL
   ENDIF
   cOut += EOL + iif( lArea .OR. lSelect, " <" + ::Type + " ", ' <INPUT TYPE="' + ::Type + '"' ) + EOL
   cOut += Attr( "NAME", ::Name )
   IF lArea
      cOut += Attr( "ROWS", ::Rows ) + Attr( "COLS", ::Cols ) + Attr( "WRAP", ::Wrap )
   ELSE
      cOut += Attr( "VALUE", cText )
   ENDIF
   cOut += Attr( "MAXLENGTH", ::MaxChars ) + Attr( "SIZE", ::Size ) + Attr( "ID", ::Id ) + ;
      Attr( "STYLE", ::Style )
   IF ::Type == "IMAGE"
      cOut += Attr( "SRC", ::Source )
   ENDIF
   cOut += Attr( "ALIGN", ::Align )
   IF ::Type == "RADIO" .OR. ::Type == "CHECKBOX"
      cOut += Flag( "CHECKED", ::Checked )
   ENDIF
   IF lSelect
      cOut += Flag( "MULTIPLE", ::Multiple )
   ENDIF
   cOut += Flag( "DISABLED", ::Disabled ) + Flag( "READONLY", ::ReadOnly )
   cOut += Attr( "onChange", ::onChange ) + Attr( "onFocus", ::onFocus ) + ;
      Attr( "onBlur", ::onBlur ) + Attr( "onSelect", ::onSelect ) + Attr( "onClick", ::onClick ) + ;
      Attr( "onMouseOver", ::onMouseOver ) + Attr( "onMouseOut", ::onMouseOut ) + ;
      Attr( "onMouseDown", ::onMouseDown ) + Attr( "onMouseUp", ::onMouseUp ) + ;
      Attr( "onKeyDown", ::onKeyDown ) + Attr( "onKeyUp", ::onKeyUp ) + Attr( "onKeyPress", ::onKeyPress )
   cOut += " >"
   DO CASE
   CASE lArea
      cOut += iif( cText == NIL, "", cText ) + "</TEXTAREA>" + EOL
   CASE lSelect
      cOut += EOL
      FOR EACH aOption IN ::aOptions
         cOut += "<OPTION" + ;
            iif( aOption[ 2 ] == NIL, "", " value=" + aOption[ 2 ] ) + ;
            iif( aOption[ 3 ] == NIL, "", " label=" + aOption[ 3 ] ) + ;
            iif( Empty( aOption[ 4 ] ), "", " SELECTED " ) + ;
            iif( Empty( aOption[ 5 ] ), "", " DISABLED " ) + ;
            ">" + aOption[ 1 ] + "</OPTION>" + EOL
      NEXT
      cOut += "</SELECT>"
   OTHERWISE
      cOut += EOL
   ENDCASE
   IF ! Empty( ::lLabel )
      cOut += EOL + "</LABEL>" + EOL
   ENDIF
   IF ! Empty( ::cLink ) .AND. ! Empty( ::cImage )
      cOut += '<A HREF="' + ::cLink + '"><IMG SRC="' + ::cImage + '"></A>'
   ENDIF

   ::cOutPut := cOut
   ::oHtm:Write( cOut )

   RETURN Self

CLASS THtmlForm
   DATA nH
   DATA oHtm
   DATA aControls    INIT {}
   DATA Name         INIT ""
   DATA Action
   DATA Method
   DATA EncType      INIT "multipart/form-data"
   DATA onSubmit
   DATA onReset
   DATA Target
   DATA Frame        INIT .F.
   DATA Caption      INIT ""
   DATA CaptionColor INIT "black"
   DATA CapFontColor INIT "white"
   DATA CaptionImage
   DATA BgImage
   DATA FontColor    INIT "black"
   DATA Color        INIT "#9196A0"
   DATA Width        INIT 90
   DATA cOutput      INIT ""

   METHOD New( cName, cAction, cMethod, lFrame, cCaption, nWidth )

   METHOD SetHandle( x )    INLINE ::nH := x
   METHOD SetName( x )      INLINE ::Name := x
   METHOD SetAction( x )    INLINE ::Action := x
   METHOD SetMethod( x )    INLINE ::Method := x
   METHOD SetEncType( x )   INLINE ::EncType := x
   METHOD SetOnSubmit( x )  INLINE ::onSubmit := x
   METHOD SetOnReset( x )   INLINE ::onReset := x
   METHOD SetTarget( x )    INLINE ::Target := x
   METHOD SetCapClr( x )    INLINE ::CaptionColor := x
   METHOD SetCapFntClr( x ) INLINE ::CapFontColor := x
   METHOD SetCapImage( x )  INLINE ::CaptionImage := x
   METHOD SetBgImage( x )   INLINE ::BgImage := x
   METHOD SetFontColor( x ) INLINE ::FontColor := x
   METHOD SetFrmColor( x )  INLINE ::Color := x
   METHOD SetWidth( x )     INLINE ::Width := x

   METHOD AddControl( xControl )
   METHOD GetControl( cName )
   METHOD PutControls()
   METHOD Put( lPutControls )
   METHOD End()
ENDCLASS

METHOD New( cName, cAction, cMethod, lFrame, cCaption, nWidth ) CLASS THtmlForm

   ::nH        := HtmlPageHandle()
   ::oHtm      := HtmlPageObject()
   ::aControls := {}
   ::Name      := hb_defaultValue( cName, "Form1" )
   ::Action    := cAction
   ::Method    := hb_defaultValue( cMethod, "POST" )
   ::Frame     := hb_defaultValue( lFrame, .F. )
   ::Caption   := hb_defaultValue( cCaption, "" )
   ::Width     := hb_defaultValue( nWidth, 90 )
   s_oForm := Self

   RETURN Self

// A control, or a text which is written as it is.
METHOD AddControl( xControl ) CLASS THtmlForm

   IF HB_ISOBJECT( xControl )
      xControl:nH   := ::nH
      xControl:Form := Self
   ENDIF

   RETURN AAdd( ::aControls, xControl )

METHOD GetControl( cName ) CLASS THtmlForm

   LOCAL nPos := AScan( ::aControls, {| o | HB_ISOBJECT( o ) .AND. HB_ISSTRING( o:Name ) .AND. o:Name = cName } )

   RETURN iif( nPos > 0, ::aControls[ nPos ], NIL )

METHOD PutControls() CLASS THtmlForm

   AEval( ::aControls, {| x | iif( HB_ISOBJECT( x ), x:Put(), ::oHtm:Write( x ) ) } )

   RETURN Self

METHOD Put( lPutControls ) CLASS THtmlForm

   LOCAL cOut := ""

   IF ::Frame
      cOut += EOL + EOL + EOL + "<!--  Start of Form -->" + EOL + EOL + ;
         '<TABLE BGCOLOR="#9196A0" ' + EOL + ;
         "       COLS=1 " + EOL + ;
         "       ROWS=1 " + EOL + ;
         "       CELLPADDING=3 " + EOL + ;
         "       CELLSPACING=3 " + EOL + ;
         "       WIDTH=" + LTrim( Str( hb_defaultValue( ::Width, 90 ) ) ) + "% " + EOL + ;
         '       BORDERCOLORLIGHT="#000000" ' + EOL + ;
         '       BORDERCOLORDARK="#FFFFFF" ' + EOL + ;
         "       BORDER " + EOL + ;
         "       >" + EOL
      IF ::Caption != NIL
         cOut += '<TR BGCOLOR="' + hb_defaultValue( ::CaptionColor, "black" ) + '">' + EOL + "<TD" + ;
            iif( ::CaptionImage == NIL, "", ' BACKGROUND="' + ::CaptionImage + '"' + EOL ) + ">" + ;
            '<FONT COLOR="' + hb_defaultValue( ::CapFontColor, "white" ) + '">' + EOL + ;
            "<B>" + ::Caption + "</B>" + EOL + "</FONT></TD></TR>"
      ENDIF
      cOut += '<TR BGCOLOR="' + hb_defaultValue( ::Color, "#9196A0" ) + '">' + EOL + "<TD" + ;
         iif( ::BgImage == NIL, "", ' BACKGROUND="' + ::BgImage + '"' + EOL ) + ">" + ;
         '<FONT COLOR="' + hb_defaultValue( ::FontColor, "black" ) + '">' + EOL
   ENDIF
   cOut += EOL + "<FORM " + EOL + ;
      Attr( "NAME", ::Name ) + ;
      Attr( "METHOD", ::Method ) + ;
      iif( ::Action == NIL, "", PadL( "ACTION", 14 ) + "=" + ::Action + EOL ) + ;
      iif( ::Target == NIL, "", PadL( "TARGET", 14 ) + "=" + ::Target + EOL ) + ;
      Attr( "ENCTYPE", ::EncType ) + ;
      Attr( "onSubmit", ::onSubmit ) + ;
      Attr( "onReset", ::onReset ) + ">" + EOL

   ::cOutput := cOut
   ::oHtm:Write( cOut )
   IF ! Empty( lPutControls )
      ::PutControls()
   ENDIF

   RETURN Self

METHOD End() CLASS THtmlForm

   ::oHtm:Write( "</FORM>" + EOL + ;
      iif( ::Frame, "</FONT></TD>" + EOL + "</TR>" + EOL + "</TABLE>" + EOL, "" ) + ;
      EOL + EOL + "<!--  End of Form -->" + EOL + EOL + EOL )

   RETURN Self

// One attribute on its line.
STATIC FUNCTION Attr( cName, xValue )

   IF xValue == NIL
      RETURN ""
   ENDIF

   RETURN PadL( cName, Max( 14, Len( cName ) ) ) + '="' + ;
      iif( HB_ISNUMERIC( xValue ), LTrim( Str( xValue ) ), xValue ) + '"' + EOL

STATIC FUNCTION Flag( cName, lOn )
   RETURN iif( Empty( lOn ), "", PadL( cName, 14 ) + EOL )

FUNCTION HtmlFormObject()
   RETURN s_oForm

PROCEDURE BackFormButton( cImage, oForm )

   LOCAL oButton := THtmlControl()

   oButton:SetName( "BackButton" )
   oButton:SetOnClick( "history.back()" )
   IF cImage == NIL
      oButton:SetValue( "go Back" )
      oButton:Type := "BUTTON"
   ELSE
      oButton:SetSource( cImage )
      oButton:Type := "IMAGE"
   ENDIF
   iif( oForm == NIL, s_oForm, oForm ):AddControl( oButton )

   RETURN
