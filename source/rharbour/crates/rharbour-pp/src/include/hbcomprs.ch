/*
 * hbcomprs.ch – result codes and levels of hb_Compress() and hb_Uncompress()
 *               of xHarbour.
 * Part of rHarbour.
 */
/*
 * SPDX-License-Identifier: GPL-2.0-or-later
 *
 * Parts of this file come from xHarbour (include/hbcomprs.ch) and were
 * changed for rHarbour in 2026:
 *
 * Copyright 2003 Giancarlo Niccolai <giancarlo@niccolai.ws>
 *
 * They keep the license of Harbour: the GNU GPL version 2 or any later
 * version, with the special exception of the Harbour Project. See the
 * files LICENSE, LICENSE-EXCEPTION and NOTICE.md.
 */

#ifndef RH_HBCOMPRS_CH
#define RH_HBCOMPRS_CH

#define HB_Z_OK                        0
#define HB_Z_STREAM_END                1
#define HB_Z_NEED_DICT                 2
#define HB_Z_ERRNO                     ( -1 )
#define HB_Z_STREAM_ERROR              ( -2 )
#define HB_Z_DATA_ERROR                ( -3 )
#define HB_Z_MEM_ERROR                 ( -4 )
#define HB_Z_BUF_ERROR                 ( -5 )
#define HB_Z_VERSION_ERROR             ( -6 )

#define HB_Z_NO_COMPRESSION            0
#define HB_Z_BEST_SPEED                1
#define HB_Z_BEST_COMPRESSION          9
#define HB_Z_DEFAULT_COMPRESSION       ( -1 )

#endif
