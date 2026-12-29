// Numbers of hb_gtInfo(): names HB_GTI_* and the older GTI_*. rHarbour uses
// those listed in docs/terminal.md, others only keep their value.
/*
 * SPDX-License-Identifier: GPL-2.0-or-later
 *
 * Parts of this file come from xHarbour (include/hbgtinfo.ch) and were
 * changed for rHarbour in 2026:
 *
 * Copyright 2004 Mauricio Abre <maurifull@datafull.com>
 *
 * They keep the license of xHarbour: the GNU GPL version 2 or any later
 * version, with the special exception of the Harbour Project. See the
 * files LICENSE, LICENSE-EXCEPTION and NOTICE.md.
 */

#ifndef HB_GTINFO_CH_
#define HB_GTINFO_CH_

#define HB_GTI_ISGRAPHIC                0
#define HB_GTI_SCREENWIDTH              1
#define HB_GTI_SCREENHEIGHT             2
#define HB_GTI_SCREENDEPTH              3
#define HB_GTI_FONTSIZE                 4
#define HB_GTI_FONTWIDTH                5
#define HB_GTI_DESKTOPWIDTH             6
#define HB_GTI_DESKTOPHEIGHT            7
#define HB_GTI_DESKTOPDEPTH             8
#define HB_GTI_COMPATBUFFER             9
#define HB_GTI_KBDSHIFTS                10
#define HB_GTI_KBDSPECIAL               11
#define HB_GTI_KBDALT                   12
#define HB_GTI_ISSCREENPOS              13
#define HB_GTI_FULLSCREEN               HB_GTI_ISSCREENPOS
#define HB_GTI_KBDSUPPORT               14
#define HB_GTI_CLIPBOARDDATA            15
#define HB_GTI_CLIPBOARDPAST            16
#define HB_GTI_CURSORBLINKRATE          19
#define HB_GTI_DESKTOPROWS              20
#define HB_GTI_DESKTOPCOLS              21
#define HB_GTI_FONTWEIGHT               22
#define HB_GTI_FONTQUALITY              23
#define HB_GTI_FONTNAME                 24
#define HB_GTI_CODEPAGE                 25
#define HB_GTI_WINTITLE                 26
#define HB_GTI_ICONFILE                 27
#define HB_GTI_ICONRES                  28
#define HB_GTI_MOUSESTATUS              29
#define HB_GTI_INPUTFD                  30
#define HB_GTI_OUTPUTFD                 31
#define HB_GTI_ERRORFD                  32
#define HB_GTI_ESCDELAY                 33
#define HB_GTI_VIEWMAXHEIGHT            34
#define HB_GTI_VIEWMAXWIDTH             35
#define HB_GTI_VIEWPORTHEIGHT           36
#define HB_GTI_VIEWPORTWIDTH            37
#define HB_GTI_STDOUTCON                38
#define HB_GTI_STDERRCON                39
#define HB_GTI_ISCTWIN                  40
#define HB_GTI_ISMULTIWIN               41
#define HB_GTI_GETWIN                   42
#define HB_GTI_SETWIN                   43
#define HB_GTI_NEWWIN                   44
#define HB_GTI_ADDKEYMAP                45
#define HB_GTI_DELKEYMAP                46
#define HB_GTI_ISUNICODE                47
#define HB_GTI_SELECTCOPY               48
#define HB_GTI_RESIZABLE                49
#define HB_GTI_CLOSABLE                 50
#define HB_GTI_NOTIFIERBLOCK            51
#define HB_GTI_SCREENSIZE               52
#define HB_GTI_PALETTE                  53
#define HB_GTI_RESIZEMODE               54
#define HB_GTI_SETPOS_XY                55
#define HB_GTI_SETPOS_ROWCOL            56
#define HB_GTI_BOXCP                    57
#define HB_GTI_CARGO                    58
#define HB_GTI_FONTSEL                  59
#define HB_GTI_INKEYFILTER              60
#define HB_GTI_INKEYREAD                61
#define HB_GTI_ALTENTER                 62
#define HB_GTI_ISFULLSCREEN             63
#define HB_GTI_ONLINE                   64
#define HB_GTI_VERSION                  65
#define HB_GTI_MAXIMIZED                66
#define HB_GTI_FONTATTRIBUTE            67
#define HB_GTI_UNITRANS                 68
#define HB_GTI_FONTW_THIN               1
#define HB_GTI_FONTW_NORMAL             2
#define HB_GTI_FONTW_BOLD               3
#define HB_GTI_FONTQ_DRAFT              1
#define HB_GTI_FONTQ_NORMAL             2
#define HB_GTI_FONTQ_HIGH               3
#define HB_GTI_FONTA_FIXMETRIC          1
#define HB_GTI_FONTA_CLRBKG             2
#define HB_GTI_FONTA_DRAWBOX            4
#define HB_GTI_FONTA_CTRLCHARS          8
#define HB_GTI_KBD_SHIFT                1
#define HB_GTI_KBD_CTRL                 2
#define HB_GTI_KBD_ALT                  4
#define HB_GTI_KBD_LWIN                 8
#define HB_GTI_KBD_RWIN                 16
#define HB_GTI_KBD_MENU                 32
#define HB_GTI_KBD_INSERT               128
#define HB_GTI_KBD_SCROLOCK             256
#define HB_GTI_KBD_NUMLOCK              512
#define HB_GTI_KBD_CAPSLOCK             1024
#define HB_GTI_KBD_INALTSEQ             2048
#define HB_GTI_KBD_ACCENT1              4096
#define HB_GTI_KBD_ACCENT2              8192
#define HB_GTI_KBD_ACCENT3              16384
#define HB_GTI_KBD_ACCENT4              32768
#define HB_GTI_KBD_LSHIFT               65536
#define HB_GTI_KBD_RSHIFT               131072
#define HB_GTI_KBD_LCTRL                262144
#define HB_GTI_KBD_RCTRL                524288
#define HB_GTI_KBD_LALT                 1048576
#define HB_GTI_KBD_RALT                 2097572
#define HB_GTI_RESIZEMODE_FONT          0
#define HB_GTI_RESIZEMODE_ROWS          1
#define HB_GTI_CLIPBOARDPASTE           16
#define HB_GTI_WINHANDLE                69
#define HB_GTI_MOUSEPOS_XY              70
#define HB_GTI_DISPIMAGE                71
#define HB_GTI_REDRAWMAX                72
#define HB_GTI_RESIZESTEP               73
#define HB_GTI_CLOSEMODE                74
#define HB_GTI_MINIMIZED                75
#define HB_GTI_QUICKEDIT                76
#define HB_GTI_SYSMENUADD               77
#define HB_GTI_MSGBOX                   78
#define HB_GTI_SOUND                    79
#define HB_GTI_DROPPEDTEXT              80
#define HB_GTI_FONTA_NOSTRETCH          0x0010
#define HB_GTI_KBD_KEYPAD               0x000008

#define GTI_ISGRAPHIC                   HB_GTI_ISGRAPHIC
#define GTI_SCREENWIDTH                 HB_GTI_SCREENWIDTH
#define GTI_SCREENHEIGHT                HB_GTI_SCREENHEIGHT
#define GTI_SCREENDEPTH                 HB_GTI_SCREENDEPTH
#define GTI_FONTSIZE                    HB_GTI_FONTSIZE
#define GTI_FONTWIDTH                   HB_GTI_FONTWIDTH
#define GTI_DESKTOPWIDTH                HB_GTI_DESKTOPWIDTH
#define GTI_DESKTOPHEIGHT               HB_GTI_DESKTOPHEIGHT
#define GTI_DESKTOPDEPTH                HB_GTI_DESKTOPDEPTH
#define GTI_COMPATBUFFER                HB_GTI_COMPATBUFFER
#define GTI_KBDSHIFTS                   HB_GTI_KBDSHIFTS
#define GTI_KBDSPECIAL                  HB_GTI_KBDSPECIAL
#define GTI_KBDALT                      HB_GTI_KBDALT
#define GTI_FULLSCREEN                  HB_GTI_FULLSCREEN
#define GTI_KBDSUPPORT                  HB_GTI_KBDSUPPORT
#define GTI_CLIPBOARDDATA               HB_GTI_CLIPBOARDDATA
#define GTI_CLIPBOARDPAST               HB_GTI_CLIPBOARDPAST
#define GTI_CURSORBLINKRATE             HB_GTI_CURSORBLINKRATE
#define GTI_DESKTOPROWS                 HB_GTI_DESKTOPROWS
#define GTI_DESKTOPCOLS                 HB_GTI_DESKTOPCOLS
#define GTI_FONTWEIGHT                  HB_GTI_FONTWEIGHT
#define GTI_FONTQUALITY                 HB_GTI_FONTQUALITY
#define GTI_FONTNAME                    HB_GTI_FONTNAME
#define GTI_CODEPAGE                    HB_GTI_CODEPAGE
#define GTI_WINTITLE                    HB_GTI_WINTITLE
#define GTI_ICONFILE                    HB_GTI_ICONFILE
#define GTI_ICONRES                     HB_GTI_ICONRES
#define GTI_MOUSESTATUS                 HB_GTI_MOUSESTATUS
#define GTI_INPUTFD                     HB_GTI_INPUTFD
#define GTI_OUTPUTFD                    HB_GTI_OUTPUTFD
#define GTI_ERRORFD                     HB_GTI_ERRORFD
#define GTI_ESCDELAY                    HB_GTI_ESCDELAY
#define GTI_VIEWMAXHEIGHT               HB_GTI_VIEWMAXHEIGHT
#define GTI_VIEWMAXWIDTH                HB_GTI_VIEWMAXWIDTH
#define GTI_VIEWPORTHEIGHT              HB_GTI_VIEWPORTHEIGHT
#define GTI_VIEWPORTWIDTH               HB_GTI_VIEWPORTWIDTH
#define GTI_STDOUTCON                   HB_GTI_STDOUTCON
#define GTI_STDERRCON                   HB_GTI_STDERRCON
#define GTI_ISCTWIN                     HB_GTI_ISCTWIN
#define GTI_ISMULTIWIN                  HB_GTI_ISMULTIWIN
#define GTI_GETWIN                      HB_GTI_GETWIN
#define GTI_SETWIN                      HB_GTI_SETWIN
#define GTI_NEWWIN                      HB_GTI_NEWWIN
#define GTI_ADDKEYMAP                   HB_GTI_ADDKEYMAP
#define GTI_DELKEYMAP                   HB_GTI_DELKEYMAP
#define GTI_ISUNICODE                   HB_GTI_ISUNICODE
#define GTI_FONTW_THIN                  HB_GTI_FONTW_THIN
#define GTI_FONTW_NORMAL                HB_GTI_FONTW_NORMAL
#define GTI_FONTW_BOLD                  HB_GTI_FONTW_BOLD
#define GTI_FONTQ_DRAFT                 HB_GTI_FONTQ_DRAFT
#define GTI_FONTQ_NORMAL                HB_GTI_FONTQ_NORMAL
#define GTI_FONTQ_HIGH                  HB_GTI_FONTQ_HIGH
#define GTI_KBD_SHIFT                   HB_GTI_KBD_SHIFT
#define GTI_KBD_CTRL                    HB_GTI_KBD_CTRL
#define GTI_KBD_ALT                     HB_GTI_KBD_ALT
#define GTI_KBD_LWIN                    HB_GTI_KBD_LWIN
#define GTI_KBD_RWIN                    HB_GTI_KBD_RWIN
#define GTI_KBD_MENU                    HB_GTI_KBD_MENU
#define GTI_KBD_INSERT                  HB_GTI_KBD_INSERT
#define GTI_KBD_SCROLOCK                HB_GTI_KBD_SCROLOCK
#define GTI_KBD_NUMLOCK                 HB_GTI_KBD_NUMLOCK
#define GTI_KBD_CAPSLOCK                HB_GTI_KBD_CAPSLOCK
#define GTI_KBD_INALTSEQ                HB_GTI_KBD_INALTSEQ
#define GTI_KBD_ACCENT1                 HB_GTI_KBD_ACCENT1
#define GTI_KBD_ACCENT2                 HB_GTI_KBD_ACCENT2
#define GTI_KBD_ACCENT3                 HB_GTI_KBD_ACCENT3
#define GTI_KBD_ACCENT4                 HB_GTI_KBD_ACCENT4

#endif
