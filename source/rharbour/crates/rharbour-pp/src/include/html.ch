// Commands for HTML pages: DEFINE HTML, TABLE, FONT, LINK, IMAGE and others
// over the class THtml.
/*
 * SPDX-License-Identifier: GPL-2.0-or-later
 *
 * Parts of this file come from xHarbour (source/cgi/include/html.ch) and
 * were changed for rHarbour in 2026:
 *
 * Copyright 2000 Luiz Rafael Culik <culik@sl.conex.net>
 * Copyright 2000 Manos Aspradakis <maspr@otenet.gr>
 *
 * They keep the license of xHarbour: the GNU GPL version 2 or any later
 * version, with the special exception of the Harbour Project. See the
 * files LICENSE, LICENSE-EXCEPTION and NOTICE.md.
 */

#ifndef _HTML_CH
#define _HTML_CH

#include "simpleio.ch"
#include "cgi.ch"
#include "htmlform.ch"
#include "htmlclrs.ch"

#xtranslate CRLF( <str> ) => ( <str> + Chr( 13 ) + Chr( 10 ) )

#xcommand DEFINE HTML ;
      [FILE <file>] ;
      [TITLE <title>] ;
      [LINKTITLE <linktitle>] ;
      [CHARSET <charset>] ;
      [JAVASOURCE <javasrc,...>] ;
      [JAVACODE <javacode,...>] ;
      [BGIMAGE <bgimg>] ;
      [BGCOLOR <bgcolor>] ;
      [TEXTCOLOR <txtcolor>] ;
      [ONLOAD <onload>] ;
      [ONOPEN <onload>] ;
      [ONUNLOAD <onunload>] ;
      [ONCLOSE <onunload>] ;
      [LINKCOLOR <lcolor>] ;
      [VLINKCOLOR <vlcolor>] ;
      [ALINKCOLOR <alcolor>] ;
      [STYLE <style>] ;
      [IMAGES <images>] ;
      [SERVERSOURCE <srvr,...>] ;
      [BASEURL <baseurl>] ;
      [BASETARGET <basetarget>] ;
      [REFRESH <refresh> [REFRESHURL <refreshurl>]] ;
      [STYLESHEET <sheet>] ;
      [<nocache:NOCACHE>] ;
      [NOF <nof>] ;
      [TOPMARGIN <mtop>] ;
      [LEFTMARGIN <mleft>] ;
      [MARGINHEIGHT <mheight>] ;
      [MARGINWIDTH <mwidth>] ;
      OF <oHtm> ;
   => <oHtm> := THtml():New( <title>, <linktitle>, <charset>, [{<(javasrc)>}], [<bgimg>], [<bgcolor>], ;
         [<txtcolor>], [{<(javacode)>}], [<(onload)>], [<(onunload)>], [<(lcolor)>], [<(vlcolor)>], [<(alcolor)>], ;
         [<(style)>], [<images>], [{<(srvr)>}], [<baseurl>], [<basetarget>], <refresh>, <refreshurl>, <sheet>, ;
         <.nocache.>, <nof>, <mtop>, <mheight>, <mwidth>, <mleft>, .F., <file> )

#xcommand DEFINE CGI ;
      [FILE <file>] ;
      [TITLE <title>] ;
      [LINKTITLE <linktitle>] ;
      [CHARSET <charset>] ;
      [JAVASOURCE <javasrc,...>] ;
      [JAVACODE <javacode,...>] ;
      [BGIMAGE <bgimg>] ;
      [BGCOLOR <bgcolor>] ;
      [TEXTCOLOR <txtcolor>] ;
      [ONLOAD <onload>] ;
      [ONOPEN <onload>] ;
      [ONUNLOAD <onunload>] ;
      [ONCLOSE <onunload>] ;
      [LINKCOLOR <lcolor>] ;
      [VLINKCOLOR <vlcolor>] ;
      [ALINKCOLOR <alcolor>] ;
      [STYLE <style>] ;
      [IMAGES <images>] ;
      [SERVERSOURCE <srvr,...>] ;
      [BASEURL <baseurl>] ;
      [BASETARGET <basetarget>] ;
      [REFRESH <refresh> [REFRESHURL <refreshurl>]] ;
      [STYLESHEET <sheet>] ;
      [<nocache:NOCACHE>] ;
      [NOF <nof>] ;
      [TOPMARGIN <mtop>] ;
      [LEFTMARGIN <mleft>] ;
      [MARGINHEIGHT <mheight>] ;
      [MARGINWIDTH <mwidth>] ;
      OF <oHtm> ;
   => <oHtm> := THtml():New( <title>, <linktitle>, <charset>, [{<(javasrc)>}], [<bgimg>], [<bgcolor>], ;
         [<txtcolor>], [{<(javacode)>}], [<(onload)>], [<(onunload)>], [<(lcolor)>], [<(vlcolor)>], [<(alcolor)>], ;
         [<(style)>], [<images>], [{<(srvr)>}], [<baseurl>], [<basetarget>], <refresh>, <refreshurl>, <sheet>, ;
         <.nocache.>, <nof>, <mtop>, <mheight>, <mwidth>, <mleft>, .T., <file> )

#xcommand DEFINE TABLE ;
      [COLS <cols>] ;
      [BORDER <border>] ;
      [WIDTH <width>] ;
      [HEIGHT <height>] ;
      [COLORFORE <clrfore>] ;
      [BGCOLOR <clrbg>] ;
      [COLORBG <clrbg>] ;
      [COLORDARK <clrdark>] ;
      [COLORLIGHT <clrlight>] ;
      [BORDERCOLOR <clrborder>] ;
      [BGIMAGE <bgimage>] ;
      [<aln:LEFT,RIGHT,CENTER,MIDDLE,TOP,TEXTTOP,BOTTOM,ABSMIDDLE,ABSCENTER,ABSBOTTOM,BASELINE>] ;
      [CELLPADDING <padding>] ;
      [CELLSPACING <spacing>] ;
      [STYLE <style>] ;
      [<d:3D>] ;
      [<c:RCOLS>] ;
      [<r:RROWS>] ;
      [<x:RALL>] ;
      [ID <id>] ;
      [NOF <nof>] ;
      OF <oHtm> ;
   => <oHtm>:DefineTable( <cols>, <border>, <width>, <height>, <clrfore>, <clrbg>, <.d.>, <.c.>, <.r.>, ;
         <clrdark>, <clrlight>, <clrborder>, <padding>, <spacing>, __HTML_ALIGN__ [<aln>], <.x.>, <bgimage>, ;
         <style>, <id>, <nof> )

#xcommand DEFINE TABLE HEADER ;
      [TEXT <head>] ;
      [COLOR <color>] ;
      [<aln:LEFT,RIGHT,CENTER,MIDDLE,TOP,TEXTTOP,BOTTOM,ABSMIDDLE,ABSCENTER,ABSBOTTOM,BASELINE>] ;
      [FONT <font>] ;
      [SIZE <size>] ;
      [FONTCOLOR <fntcolor>] ;
      [HEIGHT <height>] ;
      OF <oHtm> ;
   => <oHtm>:TableHead( <head>, <color>, __HTML_ALIGN__ [<aln>], <font>, <size>, <fntcolor>, <height> )

#xcommand DEFINE CELL ;
      [COLOR <color>] ;
      [ALIGN <aln:LEFT,RIGHT,CENTER,MIDDLE,TOP,TEXTTOP,BOTTOM,ABSMIDDLE,ABSCENTER,ABSBOTTOM,BASELINE>] ;
      [FONT <font>] ;
      [SIZE <size>] ;
      [FONTCOLOR <fntcolor>] ;
      [HEIGHT <height>] ;
      [IMAGE <img>] ;
      [BGIMAGE <img>] ;
      [WIDTH <width>] ;
      [COLORDARK <clrdark>] ;
      [COLORLIGHT <clrlight>] ;
      [ROWSPAN <rspan>] ;
      [COLSPAN <cspan>] ;
      [<nowrap:NOWRAP>] ;
      [<valn:LEFT,RIGHT,CENTER,MIDDLE,TOP,TEXTTOP,BOTTOM,ABSMIDDLE,ABSCENTER,ABSBOTTOM,BASELINE>] ;
      [BORDERCOLOR <clrborder>] ;
      [CLASS <class>] ;
      OF <oHtm> ;
   => <oHtm>:NewTableCell( __HTML_ALIGN__ [<aln>], <color>, <font>, <size>, <fntcolor>, <height>, <img>, <width>, ;
         ! <.nowrap.>, <cspan>, <rspan>, __HTML_ALIGN__ [<valn>], <clrdark>, <clrlight>, <clrborder>, <class> )

#xcommand TABLE CELL ;
      [COLOR <color>] ;
      [FONT <font>] ;
      [SIZE <size>] ;
      [FONTCOLOR <fntcolor>] ;
      [HEIGHT <height>] ;
      [IMAGE <img>] ;
      [WIDTH <width>] ;
      [ROWSPAN <rspan>] ;
      [COLSPAN <cspan>] ;
      [<nowrap:NOWRAP>] ;
      [<aln:LEFT,RIGHT,CENTER,MIDDLE,TOP,TEXTTOP,BOTTOM,ABSMIDDLE,ABSCENTER,ABSBOTTOM,BASELINE>] ;
      OF <oHtm> ;
   => <oHtm>:NewTableCell( __HTML_ALIGN__ [<aln>], <color>, <font>, <size>, <fntcolor>, <height>, <img>, <width>, ;
         ! <.nowrap.>, <cspan>, <rspan> )

#xcommand TABLE ROW ;
      [COLOR <color>] ;
      [<valn:LEFT,RIGHT,CENTER,MIDDLE,TOP,TEXTTOP,BOTTOM,ABSMIDDLE,ABSCENTER,ABSBOTTOM,BASELINE>] ;
      [ALIGN <aln:LEFT,RIGHT,CENTER,MIDDLE,TOP,TEXTTOP,BOTTOM,ABSMIDDLE,ABSCENTER,ABSBOTTOM,BASELINE>] ;
      OF <oHtm> ;
   => <oHtm>:NewTableRow( <color>, __HTML_ALIGN__ [<valn>], __HTML_ALIGN__ [<aln>] )

#xcommand CELLEND OF <oHtm>  => <oHtm>:EndTableCell()
#xcommand ROWEND OF <oHtm>   => <oHtm>:EndTableRow()
#xcommand TABLEEND OF <oHtm> => <oHtm>:EndTable()

#xcommand DEFINE FONT [<font>] ;
      [<ftype:BOLD,ITALIC,ULINE,UNDERLINE>] ;
      [SIZE <size>] ;
      [COLOR <color>] ;
      [OF <oHtm>] ;
   => <oHtm>:DefineFont( [<(font)>], __HTML_FTYPE__ [<ftype>], [<size>], [<color>] )

#xcommand SET FONT [<font>] ;
      [<bold:BOLD>] ;
      [<itl:ITALIC>] ;
      [<uln:UNDERLINE>] ;
      [SIZE <size>] ;
      [COLOR <color>] ;
      [<notset:NOTSET>] ;
      [OF <oHtm>] ;
   => <oHtm>:SetFont( [<(font)>], [<.bold.>], [<.itl.>], [<.uln.>], [<size>], [<color>], ! <.notset.> )

#xcommand START FONT [<font>] ;
      [<bold:BOLD>] ;
      [<itl:ITALIC>] ;
      [<uln:UNDERLINE>] ;
      [SIZE <size>] ;
      [COLOR <color>] ;
      [<notset:NOTSET>] ;
      [OF <oHtm>] ;
   => <oHtm>:StartFont( [<(font)>], [<.bold.>], [<.itl.>], [<.uln.>], [<size>], [<color>], ! <.notset.> )

#xcommand END FONT [OF <oHtm>] => <oHtm>:EndFont()
#xcommand FONTEND [<font>] [OF <oHtm>] => <oHtm>:EndFont()

#xcommand SAY <text> ;
      [FONT <font>] ;
      [TYPE <type>] ;
      [SIZE <size>] ;
      [STYLE <style>] ;
      [COLOR <color>] ;
      <of:OF,IN> <oHtm> ;
   => <oHtm>:Say( <text>, <font>, <size>, <type>, <color>, <style> )

#xcommand PUSH BUTTON ;
      [NAME <name>] ;
      [CAPTION <caption>] ;
      [ONCLICK <onclick>] ;
      [ONFOCUS <onfocus>] ;
      [ONBLUR <onblur>] ;
      [ONMSOVER <onover>] ;
      [ONMSOUT <onout>] ;
      [CGIAPP <cgiapp>] ;
      [STYLE <style>] ;
      [ID <id>] ;
      [OF <oHtm>] ;
   => <oHtm>:PushButton( <(name)>, <(caption)>, [<(cgiapp)>], [<(onclick)>], [<(onfocus)>], [<(onblur)>], ;
         [<(onover)>], [<(onout)>], [<(style)>], [<(id)>] )

#xcommand BUTTON ;
      [NAME <name>] ;
      [CAPTION <caption>] ;
      [ONCLICK <onclick>] ;
      [ONMSOVER <onover>] ;
      [ONMSOUT <onout>] ;
      [CGIAPP <cgiapp>] ;
      [STYLE <style>] ;
      [ID <id>] ;
      [OF <oHtm>] ;
   => <oHtm>:Button( <(name)>, <(caption)>, [<(onclick)>], [<(cgiapp)>], [<(onover)>], [<(onout)>], ;
         [<(style)>], [<(id)>] )

#xcommand END BUTTON OF <oHtm> => <oHtm>:EndButton()

#xcommand IMAGE <image> ;
      [BORDER <border>] ;
      [HEIGHT <height>] ;
      [WIDTH <width>] ;
      [ONCLICK <onclick>] ;
      [ONMOUSEOVER <onover>] ;
      [ONMOUSEOUT <onout>] ;
      [NAME <name>] ;
      [TARGET <target>] ;
      [ALT <alt>] ;
      [<break:BREAK>] ;
      [ID <id>] ;
      [MAP <map>] ;
      [HSPACE <hspace>] ;
      [ALIGN <aln:LEFT,RIGHT,CENTER,MIDDLE,TOP,TEXTTOP,BOTTOM,ABSMIDDLE,ABSCENTER,ABSBOTTOM,BASELINE>] ;
      OF <oHtm> ;
   => <oHtm>:PutImage( <image>, <border>, <height>, <onclick>, <onover>, <onout>, <name>, <alt>, <target>, ;
         <width>, <.break.>, <id>, <map>, __HTML_ALIGN__ [<aln>], <hspace> )

#xcommand IMAGE <image> URL <url> ;
      [BORDER <border>] ;
      [HEIGHT <height>] ;
      [WIDTH <width>] ;
      [ONCLICK <onclick>] ;
      [ONMOUSEOVER <onover>] ;
      [ONMOUSEOUT <onout>] ;
      [NAME <name>] ;
      [TARGET <target>] ;
      [ALT <alt>] ;
      [<break:BREAK>] ;
      OF <oHtm> ;
   => <oHtm>:PutImageUrl( <image>, <border>, <height>, <url>, <onclick>, <onover>, <onout>, <name>, <alt>, ;
         <target>, <width>, <.break.> )

// A link with a picture; the next rule, a link with a text, is tried first.
#xcommand LINK <url> ;
      [IMAGE <image>] ;
      [BORDER <border>] ;
      [HEIGHT <height>] ;
      [WIDTH <width>] ;
      [ONCLICK <onclick>] ;
      [ONMOUSEOVER <onover>] ;
      [ONMOUSEOUT <onout>] ;
      [NAME <name>] ;
      [TARGET <target>] ;
      [ALT <alt>] ;
      [<break:BREAK>] ;
      [CLASS <class>] ;
      [ID <id>] ;
      [HSPACE <hspace>] ;
      [ALIGN <aln:LEFT,RIGHT,CENTER,MIDDLE,TOP,TEXTTOP,BOTTOM,ABSMIDDLE,ABSCENTER,ABSBOTTOM,BASELINE>] ;
      OF <oHtm> ;
   => <oHtm>:PutImageUrl( <image>, <border>, <height>, <url>, <onclick>, <onover>, <onout>, <name>, <alt>, ;
         <target>, <width>, <.break.>, <class>, <id>, <hspace>, __HTML_ALIGN__ [<aln>] )

#xcommand LINK <url> ;
      [TEXT <text>] ;
      [FONT <font>] ;
      [FONTCOLOR <color>] ;
      [SIZE <size>] ;
      [STYLE <style>] ;
      [<bold:BOLD>] ;
      [ONCLICK <onclick>] ;
      [ONMOUSEOVER <onover>] ;
      [ONMOUSEOUT <onout>] ;
      [TARGET <target>] ;
      [<break:BREAK>] ;
      [CLASS <class>] ;
      OF <oHtm> ;
   => <oHtm>:PutTextUrl( <text>, <url>, <onclick>, <onover>, <onout>, <target>, <font>, <color>, <size>, ;
         <style>, <.bold.>, <.break.>, <class> )

#xcommand LINKS <url> ;
      [TEXT <text>] ;
      [IMAGE <image>] ;
      [BORDER <border>] ;
      [HEIGHT <height>] ;
      [WIDTH <width>] ;
      [ONCLICK <onclick>] ;
      [ONMOUSEOVER <onover>] ;
      [ONMOUSEOUT <onout>] ;
      [NAME <name>] ;
      [TARGET <target>] ;
      [ALT <alt>] ;
      [<break:BREAK>] ;
      [CLASS <class>] ;
      OF <oHtm> ;
   => <oHtm>:PutTextImageUrl( <image>, <border>, <height>, <url>, <onclick>, <onover>, <onout>, <name>, ;
         <alt>, <target>, <width>, <.break.>, <class>, <text> )

#xcommand LINKNAME <name> OF <oHtm> => <oHtm>:PutLinkName( <name> )

#xcommand NEW FRAMEPAGE ;
      [TITLE <title>] ;
      [FILE <file>] ;
      OF <oFrm> ;
   => <oFrm> := THtmlFrameSet():New( <file>, <title> )

#xcommand FRAMESET ;
      [TITLE <title>] ;
      [FILE <file>] ;
      [ROWS <rows,...>] ;
      [COLS <cols,...>] ;
      [ONLOAD <onload>] ;
      [ONUNLOAD <onunload>] ;
      OF <oFrm> ;
   => <oFrm>:StartSet( [{<(rows)>}], [{<(cols)>}], [<(onload)>], [<(onunload)>] )

#xcommand FRAME ;
      [NAME <name>] ;
      [URL <url>] ;
      [<brd:NOBORDER>] ;
      [<res:NORESIZE>] ;
      [<scr:SCROLLBAR>] ;
      [SCROLLING <scrl:YES,NO,ON,OFF,AUTO>] ;
      [TARGET <target>] ;
      [MARGINWIDTH <mwidth>] ;
      [MARGINHEIGHT <mheight>] ;
      OF <oFrm> ;
   => <oFrm>:Frame( [<name>], [<url>], ! <.brd.>, ! <.res.>, [<.scr.>], [<mwidth>], [<mheight>], [<target>], ;
         __HTML_SCROLL__ [<scrl>] )

#xcommand ENDSET <oFrm>        => <oFrm>:EndSet()
#xcommand END FRAMEPAGE <oFrm> => <oFrm>:End()

#xcommand MARQUEE <text> ;
      [FONT <font>] ;
      [FONTCOLOR <fntcolor>] ;
      [FONTSIZE <fntsize>] ;
      [<pos:TOP,MIDDLE,BOTTOM>] ;
      [WIDTH <width>] ;
      [HEIGHT <height>] ;
      [BGCOLOR <bgcolor>] ;
      [<bhv:SCROLL,SLIDE,ALT,ALTERNATE>] ;
      [<dir:LEFT,RIGHT>] ;
      [SCROLLAMT <amount>] ;
      [SCROLLDELAY <delay>] ;
      [LOOP <loop>] ;
      [ONMSOVER <onover>] ;
      [ONMSOUT <onout>] ;
      [ONCLICK <onclick>] ;
      [ONSTART <onstart>] ;
      [ONFINISH <onfinish>] ;
      OF <oHtm> ;
   => <oHtm>:Marquee( <text>, <font>, <fntcolor>, <fntsize>, __HTML_POS__ [<pos>], <width>, <height>, <bgcolor>, ;
         __HTML_BEHAVE__ [<bhv>], __HTML_DIR__ [<dir>], <amount>, <delay>, <loop>, [<(onover)>], [<(onout)>], ;
         [<(onclick)>], [<(onstart)>], [<(onfinish)>] )

#xcommand START MARQUEE ;
      [FONT <font>] ;
      [FONTCOLOR <fntcolor>] ;
      [FONTSIZE <fntsize>] ;
      [<pos:TOP,MIDDLE,BOTTOM>] ;
      [WIDTH <width>] ;
      [HEIGHT <height>] ;
      [BGCOLOR <bgcolor>] ;
      [<bhv:SCROLL,SLIDE,ALT,ALTERNATE>] ;
      [<dir:LEFT,RIGHT>] ;
      [SCROLLAMT <amount>] ;
      [SCROLLDELAY <delay>] ;
      [LOOP <loop>] ;
      [ONMSOVER <onover>] ;
      [ONMSOUT <onout>] ;
      [ONCLICK <onclick>] ;
      [ONSTART <onstart>] ;
      [ONFINISH <onfinish>] ;
      OF <oHtm> ;
   => <oHtm>:StartMarquee( <font>, <fntcolor>, <fntsize>, __HTML_POS__ [<pos>], <width>, <height>, <bgcolor>, ;
         __HTML_BEHAVE__ [<bhv>], __HTML_DIR__ [<dir>], <amount>, <delay>, <loop>, [<(onover)>], [<(onout)>], ;
         [<(onclick)>], [<(onstart)>], [<(onfinish)>] )

#xcommand END MARQUEE OF <oHtm> => <oHtm>:EndMarquee()

#xcommand INLINE FRAME ;
      [NAME <name>] ;
      [SRC <url>] ;
      [URL <url>] ;
      [HEIGHT <height>] ;
      [WIDTH <width>] ;
      [MARGINHEIGHT <mheight>] ;
      [MARGINWIDTH <mwidth>] ;
      [<scr:SCROLLING>] ;
      [<brd:NOBORDER>] ;
      [ALIGN <align>] ;
      OF <oHtm> ;
   => <oHtm>:IFrame( <name>, <url>, ! <.brd.>, <mwidth>, <mheight>, <.scr.>, <align>, <width>, <height> )

#xcommand COUNTER ;
      [NUMBER <number>] ;
      [DIGITS <digits>] ;
      [COLOR <color>] ;
      [WIDTH <width>] ;
      [BORDER <border>] ;
      [FOLDER <folder>] ;
      OF <oHtm> ;
   => PutCounter( <oHtm>, <number>, <folder>, <digits>, <width>, <color>, <border> )

#xcommand SPAN <text> [STYLE <style>] OF <oHtm> => <oHtm>:Span( <text>, <style> )
#xcommand COMMENT <text> OF <oHtm> => <oHtm>:Comment( <text> )

#xcommand CREATE OBJECT ;
      [NAME <name>] ;
      [TYPE <type>] ;
      [CLASSID <classid>] ;
      [CODE <code>] ;
      [CODEBASE <codebase>] ;
      [HEIGHT <height>] ;
      [WIDTH <width>] ;
      [<dis:DISABLED>] ;
      [<aln:LEFT,RIGHT,CENTER,MIDDLE,TOP,TEXTTOP,BOTTOM,ABSMIDDLE,ABSCENTER,ABSBOTTOM,BASELINE>] ;
      OF <oHtm> ;
   => <oHtm>:AddObject( <type>, <classid>, __HTML_ALIGN__ [<aln>], <code>, <.dis.>, <codebase>, <name>, <width>, <height> )

#xcommand OBJECT PARAM NAME <name> VALUE <value> OF <oHtm> => <oHtm>:AddParam( <name>, <value> )
#xcommand END OBJECT OF <oHtm> => <oHtm>:EndObject()

#xcommand MAP <name> OF <oHtm> => <oHtm>:NewMap( <(name)> )
#xcommand AREA [SHAPE <shape>] [ALT <alt>] [COORD <coord>] [URL <url>] OF <oHtm> ;
   => <oHtm>:MapArea( <(shape)>, <alt>, <coord>, <url> )
#xcommand MAPEND OF <oHtm> => <oHtm>:EndMap()

// Words of the commands in the page.
#xtranslate __HTML_SCROLL__ => "auto"
#xtranslate __HTML_SCROLL__ <x:NO> => "no"
#xtranslate __HTML_SCROLL__ <x:OFF> => "no"
#xtranslate __HTML_SCROLL__ <x:ON> => "yes"
#xtranslate __HTML_SCROLL__ <x:YES> => "yes"
#xtranslate __HTML_SCROLL__ <x:AUTO> => "auto"

#xtranslate __HTML_ALIGN__ => NIL
#xtranslate __HTML_ALIGN__ <x:LEFT> => "left"
#xtranslate __HTML_ALIGN__ <x:RIGHT> => "right"
#xtranslate __HTML_ALIGN__ <x:CENTER> => "center"
#xtranslate __HTML_ALIGN__ <x:MIDDLE> => "middle"
#xtranslate __HTML_ALIGN__ <x:TOP> => "top"
#xtranslate __HTML_ALIGN__ <x:TEXTTOP> => "texttop"
#xtranslate __HTML_ALIGN__ <x:BOTTOM> => "bottom"
#xtranslate __HTML_ALIGN__ <x:ABSMIDDLE> => "absmiddle"
#xtranslate __HTML_ALIGN__ <x:ABSCENTER> => "absmiddle"
#xtranslate __HTML_ALIGN__ <x:ABSBOTTOM> => "absbottom"
#xtranslate __HTML_ALIGN__ <x:BASELINE> => "baseline"

#xtranslate __HTML_POS__ => NIL
#xtranslate __HTML_POS__ <x:TOP> => "top"
#xtranslate __HTML_POS__ <x:MIDDLE> => "middle"
#xtranslate __HTML_POS__ <x:BOTTOM> => "bottom"

#xtranslate __HTML_DIR__ => NIL
#xtranslate __HTML_DIR__ <x:LEFT> => "left"
#xtranslate __HTML_DIR__ <x:RIGHT> => "right"

#xtranslate __HTML_BEHAVE__ => NIL
#xtranslate __HTML_BEHAVE__ <x:SCROLL> => "scroll"
#xtranslate __HTML_BEHAVE__ <x:SLIDE> => "slide"
#xtranslate __HTML_BEHAVE__ <x:ALTERNATE> => "alternate"
#xtranslate __HTML_BEHAVE__ <x:ALT> => "alternate"

#xtranslate __HTML_FTYPE__ => NIL
#xtranslate __HTML_FTYPE__ <x:ITALIC> => "<i>"
#xtranslate __HTML_FTYPE__ <x:BOLD> => "<b>"
#xtranslate __HTML_FTYPE__ <x:ULINE> => "<u>"
#xtranslate __HTML_FTYPE__ <x:UNDERLINE> => "<u>"

#endif
