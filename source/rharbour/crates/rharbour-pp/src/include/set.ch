/*
 * set.ch – specifiers of the Set() function. Built into rHarbour; the
 * values are those of the Clipper and xHarbour interface.
 */
/*
 * SPDX-License-Identifier: GPL-2.0-or-later
 *
 * Parts of this file come from xHarbour (include/set.ch) and were changed
 * for rHarbour in 2026:
 *
 * Copyright 1999-2003 David G. Holm <dholm@jsd-llc.com>
 *
 * They keep the license of xHarbour: the GNU GPL version 2 or any later
 * version, with the special exception of the Harbour Project. See the
 * files LICENSE, LICENSE-EXCEPTION and NOTICE.md.
 */

#ifndef _SET_CH
#define _SET_CH

/* Clipper 5.2 and 5.3 */
#define _SET_EXACT                 1
#define _SET_FIXED                 2
#define _SET_DECIMALS              3
#define _SET_DATEFORMAT            4
#define _SET_EPOCH                 5
#define _SET_PATH                  6
#define _SET_DEFAULT               7
#define _SET_EXCLUSIVE             8
#define _SET_SOFTSEEK              9
#define _SET_UNIQUE                10
#define _SET_DELETED               11
#define _SET_CANCEL                12
#define _SET_DEBUG                 13
#define _SET_TYPEAHEAD             14
#define _SET_COLOR                 15
#define _SET_CURSOR                16
#define _SET_CONSOLE               17
#define _SET_ALTERNATE             18
#define _SET_ALTFILE               19
#define _SET_DEVICE                20
#define _SET_EXTRA                 21
#define _SET_EXTRAFILE             22
#define _SET_PRINTER               23
#define _SET_PRINTFILE             24
#define _SET_MARGIN                25
#define _SET_BELL                  26
#define _SET_CONFIRM               27
#define _SET_ESCAPE                28
#define _SET_INSERT                29
#define _SET_EXIT                  30
#define _SET_INTENSITY             31
#define _SET_SCOREBOARD            32
#define _SET_DELIMITERS            33
#define _SET_DELIMCHARS            34
#define _SET_WRAP                  35
#define _SET_MESSAGE               36
#define _SET_MCENTER               37
#define _SET_SCROLLBREAK           38
#define _SET_EVENTMASK             39
#define _SET_VIDEOMODE             40
#define _SET_MBLOCKSIZE            41
#define _SET_MFILEEXT              42
#define _SET_STRICTREAD            43
#define _SET_OPTIMIZE              44
#define _SET_AUTOPEN               45
#define _SET_AUTORDER              46
#define _SET_AUTOSHARE             47
#define _SET_COUNT                 47

/* Harbour extensions */
#define _SET_LANGUAGE              100
#define _SET_IDLEREPEAT            101
#define _SET_FILECASE              102
#define _SET_DIRCASE               103
#define _SET_DIRSEPARATOR          104
#define _SET_EOF                   105
#define _SET_HARDCOMMIT            106
#define _SET_FORCEOPT              107
#define _SET_DBFLOCKSCHEME         108
#define _SET_DEFEXTENSIONS         109
#define _SET_EOL                   110
#define _SET_TRIMFILENAME          111
#define _SET_CODEPAGE              112
#define _SET_OSCODEPAGE            113
#define HB_SET_BASE                100
#define HB_SET_COUNT               14

/* xHarbour extensions */
#define _SET_BACKGROUNDTASKS       200
#define _SET_BACKGROUNDTICK        201
#define _SET_ERRORLOG              202
#define _SET_ERRORLOOP             203
#define _SET_MACROBLOCKVARS        204
#define _SET_OUTPUTSAFETY          205
#define _SET_PRINTERJOB            206
#define _SET_TIMEFORMAT            207
#define _SET_TRACE                 208
#define _SET_TRACEFILE             209
#define _SET_TRACESTACK            210
#define _SET_WORKAREAS_SHARED      211

/* _SET_TRACESTACK values */
#define HB_SET_TRACESTACK_NONE     0
#define HB_SET_TRACESTACK_CURRENT  1
#define HB_SET_TRACESTACK_ALL      2
#define HB_SET_XHB_BASE            200
#define HB_SET_XHB_COUNT           12

#endif /* _SET_CH */
