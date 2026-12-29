/*
 * hbsxdef.ch – triggers and blobs of SIx Driver.
 */
/*
 * SPDX-License-Identifier: GPL-2.0-or-later
 *
 * Parts of this file come from xHarbour (include/hbsxdef.ch) and were
 * changed for rHarbour in 2026:
 *
 * Copyright 2007 Przemyslaw Czerpak <druzus / at / priv.onet.pl>
 *
 * They keep the license of xHarbour: the GNU GPL version 2 or any later
 * version, with the special exception of the Harbour Project. See the
 * files LICENSE, LICENSE-EXCEPTION and NOTICE.md.
 */

#ifndef RH_HBSXDEF_CH
#define RH_HBSXDEF_CH

/* Events a trigger function gets: Trigger( nEvent, nArea, nField, @xValue ) */
#define EVENT_PREUSE               1
#define EVENT_POSTUSE              2
#define EVENT_UPDATE               3
#define EVENT_APPEND               4
#define EVENT_DELETE               5
#define EVENT_RECALL               6
#define EVENT_PACK                 7
#define EVENT_ZAP                  8
#define EVENT_PUT                  9
#define EVENT_GET                  10
#define EVENT_PRECLOSE             11
#define EVENT_POSTCLOSE            12
#define EVENT_PREMEMOPACK          13
#define EVENT_POSTMEMOPACK         14

/* Sx_SetTrigger( nAction, [cFunction], [cDriver] ) */
#define TRIGGER_ENABLE             1
#define TRIGGER_DISABLE            2
#define TRIGGER_REMOVE             3
#define TRIGGER_INSTALL            4
#define TRIGGER_PENDING            5

/* Sx_File2Blob( cFile, cField, nAction ) */
#define BLOB_FILECOMPRESS          1
#define BLOB_FILEENCRYPT           2

#endif
