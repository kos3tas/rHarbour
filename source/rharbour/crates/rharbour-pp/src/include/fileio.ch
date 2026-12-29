/*
 * fileio.ch – constants of the low-level file functions (FOpen(),
 * FCreate(), FSeek() and the rest). Built into rHarbour; the values are
 * those of the Clipper and xHarbour interface.
 */
/*
 * SPDX-License-Identifier: GPL-2.0-or-later
 *
 * Parts of this file come from xHarbour (include/fileio.ch) and were
 * changed for rHarbour in 2026:
 *
 * Copyright 1999 David G. Holm <dholm@jsd-llc.com>
 *
 * They keep the license of xHarbour: the GNU GPL version 2 or any later
 * version, with the special exception of the Harbour Project. See the
 * files LICENSE, LICENSE-EXCEPTION and NOTICE.md.
 */

#ifndef _FILEIO_CH
#define _FILEIO_CH

/* FCreate() attributes */
#define FC_NORMAL      0
#define FC_READONLY    1
#define FC_HIDDEN      2
#define FC_SYSTEM      4
#define FC_TEMPORARY   8

/* FOpen() access modes */
#define FO_READ        0
#define FO_WRITE       1
#define FO_READWRITE   2

/* FOpen() creation flags */
#define FO_CREAT       0x0100
#define FO_TRUNC       0x0200
#define FO_EXCL        0x0400

/* FOpen() share modes */
#define FO_COMPAT      0
#define FO_EXCLUSIVE   16
#define FO_DENYWRITE   32
#define FO_DENYREAD    48
#define FO_DENYNONE    64
#define FO_SHARED      FO_DENYNONE

/* FSeek() origins */
#define FS_SET         0
#define FS_RELATIVE    1
#define FS_END         2

/* Device modes */
#define FD_BINARY      1
#define FD_RAW         FD_BINARY
#define FD_TEXT        2
#define FD_COOKED      FD_TEXT
#define FD_ASCII       FD_TEXT

/* Result of a failed file function */
#define F_ERROR        ( -1 )

/* DiskSpace() kinds */
#define HB_DISK_AVAIL  0
#define HB_DISK_FREE   1
#define HB_DISK_USED   2
#define HB_DISK_TOTAL  3

#endif
