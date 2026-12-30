/*
 * hbzlib.ch – result codes of hb_ZCompress(), hb_ZUncompress() and hb_gz*.
 * Part of rHarbour.
 */
/*
 * SPDX-License-Identifier: GPL-2.0-or-later
 *
 * Parts of this file come from Harbour (include/hbzlib.ch) and were
 * changed for rHarbour in 2026:
 *
 * Copyright 2008 Mindaugas Kavaliauskas <dbtopas.at.dbtopas.lt>
 *
 * They keep the license of Harbour: the GNU GPL version 2 or any later
 * version, with the special exception of the Harbour Project. See the
 * files LICENSE, LICENSE-EXCEPTION and NOTICE.md.
 */

#ifndef RH_HBZLIB_CH
#define RH_HBZLIB_CH

#define HB_ZLIB_COMPRESSION_NONE       0
#define HB_ZLIB_COMPRESSION_SPEED      1
#define HB_ZLIB_COMPRESSION_SIZE       9
#define HB_ZLIB_COMPRESSION_DEFAULT    ( -1 )
#define HB_ZLIB_COMPRESSION_DISABLE    ( -2 )

#define HB_ZLIB_RES_OK                 0
#define HB_ZLIB_RES_STREAM_END         1
#define HB_ZLIB_RES_NEED_DICT          2
#define HB_ZLIB_RES_ERRNO              ( -1 )
#define HB_ZLIB_RES_STREAM_ERROR       ( -2 )
#define HB_ZLIB_RES_DATA_ERROR         ( -3 )
#define HB_ZLIB_RES_MEM_ERROR          ( -4 )
#define HB_ZLIB_RES_BUF_ERROR          ( -5 )
#define HB_ZLIB_RES_VERSION_ERROR      ( -6 )
#define HB_ZLIB_RES_UNSUPPORTED        ( -10 )

#endif
