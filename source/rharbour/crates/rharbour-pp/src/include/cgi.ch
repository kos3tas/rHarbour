// CGI and HTML programs: short names, styles of links and colors.
/*
 * SPDX-License-Identifier: GPL-2.0-or-later
 *
 * Parts of this file come from xHarbour (source/cgi/include/cgi.ch) and
 * were changed for rHarbour in 2026:
 *
 * Copyright 2000 Luiz Rafael Culik <culik@sl.conex.net>
 * Copyright 2000 Manos Aspradakis <maspr@otenet.gr>
 *
 * They keep the license of xHarbour: the GNU GPL version 2 or any later
 * version, with the special exception of the Harbour Project. See the
 * files LICENSE, LICENSE-EXCEPTION and NOTICE.md.
 */

#ifndef _CGI_CH
#define _CGI_CH

#xtranslate Default( <p>, <v> )  => <p> := iif( <p> == NIL, <v>, <p> )
#xtranslate HTMLSpace( <n> )     => Replicate( "&nbsp;", <n> )
#xtranslate CRLF()               => ( Chr( 13 ) + Chr( 10 ) )
#xtranslate NTRIM( <n> )         => LTrim( Str( <n> ) )

#define STD_IN              0
#define STD_OUT             1
#define _HTML_SPACE         "&nbsp;"

// Styles of links: the color of the page and of the text.
#define _WHITE_BLUE_STYLE   "<!-- A:visited {text-decoration:none;color:blue;background:none;} A:link {text-decoration:none;color:blue;background:none;} A:active {text-decoration:none;color:blue;background:none;} A:hover {text-decoration:none;color:white;background:blue;} -->"
#define _BLUE_WHITE_STYLE   "<!-- A:visited {text-decoration:none;color:white;background:none;} A:link {text-decoration:none;color:white;background:none;} A:active {text-decoration:none;color:white;background:none;} A:hover {text-decoration:none;color:blue;background:white;} -->"
#define _WHITE_RED_STYLE    "<!-- A:visited {text-decoration:none;color:red;background:none;} A:link {text-decoration:none;color:red;background:none;} A:active {text-decoration:none;color:red;background:none;} A:hover {text-decoration:none;color:white;background:red;} -->"
#define _WHITE_BLACK_STYLE  "<!-- A:visited {text-decoration:none;color:black;background:none;} A:link {text-decoration:none;color:black;background:none;} A:active {text-decoration:none;color:black;background:none;} A:hover {text-decoration:none;color:white;background:black;} -->"

#define CLR_LIGHT_YELLOW    "#fffffc0"
#define CLR_DARK_YELLOW     "#fffffcc"
#define CLR_DARKER_YELLOW   "#fffff80"
#define CLR_LIGHT_BLUE      "#DEEFEF"
#define CLR_MAGENTA         "#FFD0FF"
#define CLR_CYAN            "#D0FFFFF"
#define CLR_LIGHT_GRAY      "#F0F0F0"
#define CLR_BLACK           "black"
#define CLR_MAROON          "maroon"
#define CLR_GREEN           "green"
#define CLR_OLIVE           "olive"
#define CLR_NAVY            "navy"
#define CLR_PURPLE          "purple"
#define CLR_TEAL            "teal"
#define CLR_GRAY            "gray"
#define CLR_SILVER          "silver"
#define CLR_RED             "red"
#define CLR_LIME            "lime"
#define CLR_YELLOW          "yellow"
#define CLR_BLUE            "blue"
#define CLR_FUCHSIA         "fuchsia"
#define CLR_AQUA            "aqua"
#define CLR_WHITE           "white"

#endif
