// Commands of the log: INIT LOG, SET LOG STYLE, LOG and CLOSE LOG.
/*
 * SPDX-License-Identifier: GPL-2.0-or-later
 *
 * Parts of this file come from xHarbour (include/hblog.ch) and were
 * changed for rHarbour in 2026:
 *
 * Copyright 2003 Giancarlo Niccolai <gian@niccolai.ws>
 *
 * They keep the license of xHarbour: the GNU GPL version 2 or any later
 * version, with the special exception of the Harbour Project. See the
 * files LICENSE, LICENSE-EXCEPTION and NOTICE.md.
 */

#ifndef HB_LOG_CH
#define HB_LOG_CH

#include "hblogdef.ch"

#define HB_LOG_ALL          9999

#define HB_LOG_ST_DATE      0x0001
#define HB_LOG_ST_TIME      0x0002
#define HB_LOG_ST_SECS      0x0004
#define HB_LOG_ST_LEVEL     0x0008
#define HB_LOG_ST_ISODATE   0x0010
#define HB_LOG_ST_NAME      0x0020

#xcommand INIT LOG [ON] ;
      [<file: FILE> ([<nFilePrio> [,<cFile> [,<nSize> [,<nCount>]]]])] ;
      [<con: CONSOLE> ([<nConPrio>])] ;
      [<mon: MONITOR> ([<nMonPrio> [,<nMonPort>]])] ;
      [<sys: SYSLOG> ([<nSysPrio> [,<nSysId>]])] ;
      [<mail: EMAIL> ([<nMailPrio> [,<cHelo> [,<cServer> [,<cTo> [,<cSubject> [,<cFrom>]]]]]])] ;
      [<dbg: DEBUG> ([<nDbgPrio> [,<nDbgMax>]])] ;
      [NAME <cName>] => ;
   hb_InitStandardLog() ;
   ; iif( <.con.>, hb_StandardLogAdd( hb_LogConsole():New( <nConPrio> ) ), ) ;
   ; iif( <.file.>, hb_StandardLogAdd( hb_LogFile():New( <nFilePrio>, <cFile>, <nSize>, <nCount> ) ), ) ;
   ; iif( <.mon.>, hb_StandardLogAdd( hb_LogInetPort():New( <nMonPrio>, <nMonPort> ) ), ) ;
   ; iif( <.sys.>, hb_StandardLogAdd( hb_LogSyslog():New( <nSysPrio>, <nSysId> ) ), ) ;
   ; iif( <.mail.>, hb_StandardLogAdd( hb_LogEmail():New( <nMailPrio>, <cHelo>, <cServer>, <cTo>, <cSubject>, <cFrom> ) ), ) ;
   ; iif( <.dbg.>, hb_StandardLogAdd( hb_LogDebug():New( <nDbgPrio>, <nDbgMax> ) ), ) ;
   ; hb_StandardLogName( <cName> ) ;
   ; hb_OpenStandardLog()

#xcommand SET LOG STYLE <nStyle> => hb_SetStandardLogStyle( <nStyle> )

#xcommand LOG <data,...> [PRIORITY <nPrio>] => hb_StandardLog( hb_BldLogMsg( <data> ), <nPrio> )
#xcommand LOG <data,...> [PRIO <nPrio>] => hb_StandardLog( hb_BldLogMsg( <data> ), <nPrio> )

#xcommand CLOSE LOG => hb_CloseStandardLog()

#xtranslate PRIO DEFAULT => PRIO HB_LOG_DEFAULT
#xtranslate PRIO CRITICAL => PRIO HB_LOG_CRITICAL
#xtranslate PRIO ERROR => PRIO HB_LOG_ERROR
#xtranslate PRIO WARNING => PRIO HB_LOG_WARNING
#xtranslate PRIO WARN => PRIO HB_LOG_WARN
#xtranslate PRIO INFO => PRIO HB_LOG_INFO
#xtranslate PRIO DEBUG => PRIO HB_LOG_DEBUG
#xtranslate PRIORITY DEFAULT => PRIORITY HB_LOG_DEFAULT
#xtranslate PRIORITY CRITICAL => PRIORITY HB_LOG_CRITICAL
#xtranslate PRIORITY ERROR => PRIORITY HB_LOG_ERROR
#xtranslate PRIORITY WARNING => PRIORITY HB_LOG_WARNING
#xtranslate PRIORITY WARN => PRIORITY HB_LOG_WARN
#xtranslate PRIORITY INFO => PRIORITY HB_LOG_INFO
#xtranslate PRIORITY DEBUG => PRIORITY HB_LOG_DEBUG

#endif
