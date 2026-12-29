/*
 * tbrowse.ch – return codes of TBrowse:ApplyKey() and styles of TBrowse
 * and TBColumn, as in Clipper 5.3 and xHarbour (part of rHarbour).
 */
/*
 * SPDX-License-Identifier: GPL-2.0-or-later
 *
 * Parts of this file come from xHarbour (include/tbrowse.ch) and were
 * changed for rHarbour in 2026:
 *
 * Copyright 2002 {list of individual authors and e-mail addresses}
 *
 * They keep the license of xHarbour: the GNU GPL version 2 or any later
 * version, with the special exception of the Harbour Project. See the
 * files LICENSE, LICENSE-EXCEPTION and NOTICE.md.
 */

#ifndef _TBROWSE_CH
#define _TBROWSE_CH

/* TBrowse:ApplyKey() */
#define TBR_EXIT        -1
#define TBR_CONTINUE     0
#define TBR_EXCEPTION    1

/* TBrowse:SetStyle() */
#define TBR_APPEND       1
#define TBR_APPENDING    2
#define TBR_MODIFY       3
#define TBR_MOVE         4
#define TBR_SIZE         5
#define TBR_CUSTOM       6

/* TBColumn:SetStyle() */
#define TBC_READWRITE    1
#define TBC_MOVE         2
#define TBC_SIZE         3
#define TBC_CUSTOM       4

#endif
