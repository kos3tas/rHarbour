/*
 * hbver.ch – numbers of hb_Version(). What rHarbour does not have, such as the
 *            flags of the C compiler, gives an empty string.
 * Part of rHarbour.
 */
/*
 * SPDX-License-Identifier: GPL-2.0-or-later
 *
 * Parts of this file come from Harbour (include/hbver.ch) and were
 * changed for rHarbour in 2026:
 *
 * Copyright 2008-2015 Viktor Szakats (vszakats.net/harbour)
 *
 * They keep the license of Harbour: the GNU GPL version 2 or any later
 * version, with the special exception of the Harbour Project. See the
 * files LICENSE, LICENSE-EXCEPTION and NOTICE.md.
 */

#ifndef RH_HBVER_CH
#define RH_HBVER_CH

#define HB_VERSION_HARBOUR                 0
#define HB_VERSION_COMPILER                1
#define HB_VERSION_MAJOR                   2
#define HB_VERSION_MINOR                   3
#define HB_VERSION_RELEASE                 4
#define HB_VERSION_STATUS                  5
#define HB_VERSION_REVISION                6
#define HB_VERSION_COMMIT_INFO             7
#define HB_VERSION_ID                      8
#define HB_VERSION_PCODE_VER               9
#define HB_VERSION_PCODE_VER_STR           10
#define HB_VERSION_BUILD_DATE_STR          11
#define HB_VERSION_BUILD_DATE              12
#define HB_VERSION_BUILD_TIME              13
#define HB_VERSION_FLAG_PRG                14
#define HB_VERSION_FLAG_C                  15
#define HB_VERSION_FLAG_LINKER             16
#define HB_VERSION_BITWIDTH                17
#define HB_VERSION_ENDIANNESS              18
#define HB_VERSION_MT                      19
#define HB_VERSION_UNIX_COMPAT             20
#define HB_VERSION_PLATFORM                21
#define HB_VERSION_BUILD_PLAT              22
#define HB_VERSION_BUILD_COMP              23
#define HB_VERSION_CPU                     24
#define HB_VERSION_COMPILER_CPP            25
#define HB_VERSION_SHARED                  26
#define HB_VERSION_URL_BASE                27
#define HB_VERSION_URL_SOURCE              28
#define HB_VERSION_OPTIONS                 29
#define HB_VERSION_BUILD_TIMESTAMP_UTC     30
#define HB_VERSION_INTWIDTH                31
#define HB_VERSION_MAX_                    31

#define HB_VERSION_ENDIAN_LITTLE           1
#define HB_VERSION_ENDIAN_BIG              2
#define HB_VERSION_ENDIAN_PDP              3

#endif
