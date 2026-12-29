// Commands for HTML forms: DEFINE FORM, DEFINE <control>, CONTROL and others
// over the classes THtmlForm and THtmlControl.
/*
 * SPDX-License-Identifier: GPL-2.0-or-later
 *
 * Parts of this file come from xHarbour (source/cgi/include/htmlform.ch)
 * and were changed for rHarbour in 2026:
 *
 * Copyright 2000 Luiz Rafael Culik <culik@sl.conex.net>
 * Copyright 2000 Manos Aspradakis <maspr@otenet.gr>
 *
 * They keep the license of xHarbour: the GNU GPL version 2 or any later
 * version, with the special exception of the Harbour Project. See the
 * files LICENSE, LICENSE-EXCEPTION and NOTICE.md.
 */

#ifndef _FORMS_CH
#define _FORMS_CH

#xcommand DEFINE FORM <oFrm> ;
      [NAME <name>] ;
      [METHOD <method>] ;
      [<frame:FRAME>] ;
      [CAPTION <cap>] ;
      [WIDTH <width>] ;
      [TARGET <target>] ;
      [ENCTYPE <enctype>] ;
      [CAPCOLOR <capclr>] ;
      [CAPFONTCOLOR <capfntclr>] ;
      [CAPIMAGE <capimage>] ;
      [BGIMAGE <bgimg>] ;
      [FONTCOLOR <fntclr>] ;
      [COLOR <clr>] ;
      [ACTION <action>] ;
      [ONSUBMIT <onsubmit>] ;
      [ONRESET <onreset>] ;
   => <oFrm> := THtmlForm():New( [<name>], , [<method>], <.frame.>, <cap>, <width> ) ;
      [; <oFrm>:SetTarget( <(target)> )] ;
      [; <oFrm>:SetEncType( <(enctype)> )] ;
      [; <oFrm>:SetCapClr( <(capclr)> )] ;
      [; <oFrm>:SetCapFntClr( <(capfntclr)> )] ;
      [; <oFrm>:SetCapImage( <(capimage)> )] ;
      [; <oFrm>:SetBgImage( <(bgimg)> )] ;
      [; <oFrm>:SetFontColor( <(fntclr)> )] ;
      [; <oFrm>:SetFrmColor( <(clr)> )] ;
      [; <oFrm>:SetAction( <(action)> )] ;
      [; <oFrm>:SetOnSubmit( <(onsubmit)> )] ;
      [; <oFrm>:SetOnReset( <(onreset)> )]

#xcommand ACTIVATE <oFrm> => <oFrm>:Put( .T. ) ; <oFrm>:End()

#xcommand CONTROL ;
      [OF <oCtr>] ;
      [<typ:EDIT,TEXT,TEXTAREA,PASSWORD,BUTTON,IMAGE,CHECKBOX,CHECK,HIDDEN,RADIO,FILE,RESET,SUBMIT,SELECT,LISTBOX>] ;
      [ALIGN <aln:LEFT,RIGHT,CENTER,MIDDLE,TOP,TEXTTOP,BOTTOM,ABSMIDDLE,ABSCENTER,ABSBOTTOM,BASELINE>] ;
      [WRAP <wrap:OFF,VIRTUAL,PHYSICAL,NORMAL>] ;
      [NAME <name>] ;
      [VALUE <value>] ;
      [SIZE <size>] ;
      [MAXCHARS <maxchars>] ;
      [ROWS <rows>] ;
      [COLS <cols>] ;
      [ONCHANGE <onchange>] ;
      [ONSELECT <onselect>] ;
      [ONFOCUS <onfocus>] ;
      [ONBLUR <onblur>] ;
      [ONCLICK <onclick>] ;
      [ONMOUSEOVER <onover>] ;
      [ONMOUSEOUT <onout>] ;
      [ONMOUSEUP <onup>] ;
      [ONMOUSEDOWN <ondown>] ;
      [ONKEYDOWN <onkdown>] ;
      [ONKEYUP <onkup>] ;
      [ONKEYPRESS <onkpress>] ;
      [PICTURE <pic>] ;
      [<chk:CHECKED>] ;
      [<dis:DISABLED>] ;
      [<ro:READONLY>] ;
      [<mult:MULTIPLE>] ;
      [CAPTION <cap>] ;
      [STYLE <style>] ;
      [ID <id>] ;
      [<lab:LABEL>] ;
      IN <oFrm> ;
   => <oFrm>:AddControl( [<oCtr> :=] THtmlControl():SetControl( <(name)>, <rows>, <cols>, <size>, <maxchars>, ;
         <(value)>, <(onfocus)>, <(onblur)>, <(onchange)>, <(onselect)>, <(onclick)>, <(onover)>, <(onout)>, ;
         <(ondown)>, <(onup)>, <(onkdown)>, <(onkup)>, <(onkpress)>, <(pic)>, <(cap)>, <.dis.>, <.ro.>, ;
         <.mult.>, <.chk.>, __ALIGN__ [<aln>], __WRAP__ [<wrap>], __TYPE__ [<typ>], <style>, <id>, <.lab.> ) )

#xcommand DEFINE <typ:EDIT,TEXT,TEXTAREA,PASSWORD,BUTTON,IMAGE,CHECKBOX,CHECK,HIDDEN,RADIO,FILE,RESET,SUBMIT,SELECT,LISTBOX> <oCtr> ;
      [WRAP <wrap:OFF,VIRTUAL,PHYSICAL,NORMAL>] ;
      [ALIGN <aln:LEFT,RIGHT,CENTER,MIDDLE,TOP,TEXTTOP,BOTTOM,ABSMIDDLE,ABSCENTER,ABSBOTTOM,BASELINE>] ;
      [SOURCE <source>] ;
      [NAME <name>] ;
      [VALUE <value>] ;
      [SIZE <size>] ;
      [MAXCHARS <maxchars>] ;
      [ROWS <rows>] ;
      [COLS <cols>] ;
      [ONCHANGE <onchange>] ;
      [ONSELECT <onselect>] ;
      [ONFOCUS <onfocus>] ;
      [ONBLUR <onblur>] ;
      [ONCLICK <onclick>] ;
      [ONMOUSEOVER <onover>] ;
      [ONMOUSEOUT <onout>] ;
      [ONMOUSEUP <onup>] ;
      [ONMOUSEDOWN <ondown>] ;
      [ONKEYDOWN <onkdown>] ;
      [ONKEYUP <onkup>] ;
      [ONKEYPRESS <onkpress>] ;
      [PICTURE <pic>] ;
      [<chk:CHECKED>] ;
      [<dis:DISABLED>] ;
      [<ro:READONLY>] ;
      [<mult:MULTIPLE>] ;
      [CAPTION <cap>] ;
      [STYLE <style>] ;
      [ID <id>] ;
      [<lab:LABEL>] ;
      IN <oFrm> ;
   => <oCtr> := THtmlControl() ;
      [; <oCtr>:SetName( <(name)> )] ;
      [; <oCtr>:SetSize( <size> )] ;
      [; <oCtr>:SetRows( <rows> )] ;
      [; <oCtr>:SetCols( <cols> )] ;
      [; <oCtr>:SetSource( <(source)> )] ;
      [; <oCtr>:SetMaxChars( <maxchars> )] ;
      [; <oCtr>:SetValue( <(value)> )] ;
      [; <oCtr>:SetOnFocus( <(onfocus)> )] ;
      [; <oCtr>:SetOnBlur( <(onblur)> )] ;
      [; <oCtr>:SetOnChange( <(onchange)> )] ;
      [; <oCtr>:SetOnSelect( <(onselect)> )] ;
      [; <oCtr>:SetOnClick( <(onclick)> )] ;
      [; <oCtr>:SetOnMsOver( <(onover)> )] ;
      [; <oCtr>:SetOnMsOut( <(onout)> )] ;
      [; <oCtr>:SetOnMsDown( <(ondown)> )] ;
      [; <oCtr>:SetOnMsUp( <(onup)> )] ;
      [; <oCtr>:SetOnKDown( <(onkdown)> )] ;
      [; <oCtr>:SetOnKUp( <(onkup)> )] ;
      [; <oCtr>:SetOnKPress( <(onkpress)> )] ;
      [; <oCtr>:SetPicture( <(pic)> )] ;
      [; <oCtr>:SetCaption( <cap> )] ;
      [; <oCtr>:SetStyle( <(style)> )] ;
      [; <oCtr>:SetId( <(id)> )] ;
      [; <oCtr>:SetAlign( __ALIGN__ <aln> )] ;
      [; <oCtr>:SetWrap( __WRAP__ <wrap> )] ;
      [; <oCtr>:SetChecked( <.chk.> )] ;
      [; <oCtr>:SetMultiple( <.mult.> )] ;
      [; <oCtr>:SetDisabled( <.dis.> )] ;
      [; <oCtr>:SetReadOnly( <.ro.> )] ;
      [; <oCtr>:SetLabel( <.lab.> )] ;
      ; <oCtr>:Type := __TYPE__ <typ> ;
      ; <oFrm>:AddControl( <oCtr> )

#xcommand DEFINE OPTION <text> ;
      [OF <oSel>] ;
      [VALUE <value>] ;
      [LABEL <label>] ;
      [<sel:SELECTED>] ;
      [<dis:DISABLED>] ;
   => <oSel>:AddOption( <text>, <value>, <label>, <.sel.>, <.dis.> )

#xcommand ADD OPTION <text> ;
      [OF <oSel>] ;
      [VALUE <value>] ;
      [LABEL <label>] ;
      [<sel:SELECTED>] ;
      [<dis:DISABLED>] ;
   => <oSel>:AddOption( <text>, <value>, <label>, <.sel.>, <.dis.> )

// Parts of a form which are only text.
#xcommand LINE BREAK IN <oFrm>  => <oFrm>:AddControl( "<br />" + Chr( 13 ) + Chr( 10 ) )
#xcommand LINE IN <oFrm>        => <oFrm>:AddControl( "<hr width = 100%>" + Chr( 13 ) + Chr( 10 ) )
#xcommand SPACE <n> IN <oFrm>   => <oFrm>:AddControl( Replicate( "&nbsp;", <n> ) )
#xcommand TEXT <text> IN <oFrm> => <oFrm>:AddControl( <text> )
#xcommand SCRIPT <text> IN <oFrm> => <oFrm>:AddControl( <text> )
#xcommand START GROUP <text> IN <oFrm> ;
   => <oFrm>:AddControl( "<fieldset><legend>" + <text> + "</legend>" + Chr( 13 ) + Chr( 10 ) )
#xcommand END GROUP IN <oFrm>   => <oFrm>:AddControl( "</fieldset>" + Chr( 13 ) + Chr( 10 ) )

#xtranslate __TYPE__ => "TEXT"
#xtranslate __TYPE__ <x:EDIT> => "TEXT"
#xtranslate __TYPE__ <x:TEXT> => "TEXT"
#xtranslate __TYPE__ <x:TEXTAREA> => "TEXTAREA"
#xtranslate __TYPE__ <x:PASSWORD> => "PASSWORD"
#xtranslate __TYPE__ <x:BUTTON> => "BUTTON"
#xtranslate __TYPE__ <x:IMAGE> => "IMAGE"
#xtranslate __TYPE__ <x:CHECKBOX> => "CHECKBOX"
#xtranslate __TYPE__ <x:CHECK> => "CHECKBOX"
#xtranslate __TYPE__ <x:HIDDEN> => "HIDDEN"
#xtranslate __TYPE__ <x:RADIO> => "RADIO"
#xtranslate __TYPE__ <x:FILE> => "FILE"
#xtranslate __TYPE__ <x:RESET> => "RESET"
#xtranslate __TYPE__ <x:SUBMIT> => "SUBMIT"
#xtranslate __TYPE__ <x:SELECT> => "SELECT"
#xtranslate __TYPE__ <x:LISTBOX> => "SELECT"

#xtranslate __WRAP__ => NIL
#xtranslate __WRAP__ <x:OFF> => "OFF"
#xtranslate __WRAP__ <x:VIRTUAL> => "VIRTUAL"
#xtranslate __WRAP__ <x:PHYSICAL> => "PHYSICAL"
#xtranslate __WRAP__ <x:NORMAL> => "NORMAL"

#xtranslate __ALIGN__ => NIL
#xtranslate __ALIGN__ <x:LEFT> => "LEFT"
#xtranslate __ALIGN__ <x:RIGHT> => "RIGHT"
#xtranslate __ALIGN__ <x:CENTER> => "MIDDLE"
#xtranslate __ALIGN__ <x:MIDDLE> => "MIDDLE"
#xtranslate __ALIGN__ <x:TOP> => "TOP"
#xtranslate __ALIGN__ <x:TEXTTOP> => "TEXTTOP"
#xtranslate __ALIGN__ <x:BOTTOM> => "BOTTOM"
#xtranslate __ALIGN__ <x:ABSMIDDLE> => "ABSMIDDLE"
#xtranslate __ALIGN__ <x:ABSCENTER> => "ABSMIDDLE"
#xtranslate __ALIGN__ <x:ABSBOTTOM> => "ABSBOTTOM"
#xtranslate __ALIGN__ <x:BASELINE> => "BASELINE"

#endif
