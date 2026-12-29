/*
 * hboo.ch – constants of the class engine (__ClsNew(), __ClsAddMsg()).
 * Built into rHarbour; the values are those of the xHarbour interface.
 */
/*
 * SPDX-License-Identifier: GPL-2.0-or-later
 *
 * Parts of this file come from xHarbour (include/hboo.ch) and were changed
 * for rHarbour in 2026:
 *
 * Copyright 1999-2001 Viktor Szakats <viktor.szakats@syenar.hu>
 * Copyright 2000 JF Lefebvre <jfl@mafact.com> and RA Cuylen <rac@mafact.com>
 *
 * They keep the license of xHarbour: the GNU GPL version 2 or any later
 * version, with the special exception of the Harbour Project. See the
 * files LICENSE, LICENSE-EXCEPTION and NOTICE.md.
 */

#ifndef HB_OO_CH_
#define HB_OO_CH_

/* Message scopes */
#define HB_OO_CLSTP_EXPORTED        1
#define HB_OO_CLSTP_PUBLISHED       2
#define HB_OO_CLSTP_PROTECTED       4
#define HB_OO_CLSTP_HIDDEN          8
#define HB_OO_CLSTP_CTOR           16
#define HB_OO_CLSTP_READONLY       32
#define HB_OO_CLSTP_SHARED         64
#define HB_OO_CLSTP_CLASS         128
#define HB_OO_CLSTP_SUPER         256
#define HB_OO_CLSTP_CLASSCTOR     512
#define HB_OO_CLSTP_SYNC         1024
#define HB_OO_CLSTP_SYMBOL       2048
#define HB_OO_CLSTP_PFUNC       32768

/* Message kinds */
#define HB_OO_MSG_METHOD            0
#define HB_OO_MSG_DATA              1
#define HB_OO_MSG_CLASSDATA         2
#define HB_OO_MSG_INLINE            3
#define HB_OO_MSG_VIRTUAL           4
#define HB_OO_MSG_SUPER             5
#define HB_OO_MSG_ONERROR           6
#define HB_OO_MSG_DESTRUCTOR        7
#define HB_OO_PROPERTY              8
#define HB_OO_MSG_PROPERTY          9
#define HB_OO_MSG_CLASSPROPERTY    10
#define HB_OO_MSG_DELEGATE         11

/* Items of the arrays of HBClass */
#define HB_OO_DATA_SYMBOL           1
#define HB_OO_DATA_VALUE            2
#define HB_OO_DATA_TYPE             3
#define HB_OO_DATA_SCOPE            4
#define HB_OO_DATA_PERSISTENT       5

#define HB_OO_CLSD_SYMBOL           1
#define HB_OO_CLSD_VALUE            2
#define HB_OO_CLSD_TYPE             3
#define HB_OO_CLSD_SCOPE            4

#define HB_OO_MTHD_SYMBOL           1
#define HB_OO_MTHD_PFUNCTION        2
#define HB_OO_MTHD_DELEGNAME        2
#define HB_OO_MTHD_SCOPE            3
#define HB_OO_MTHD_PERSISTENT       4
#define HB_OO_MTHD_DELEGOBJ         5

#define HB_OO_CLSM_SYMBOL           1
#define HB_OO_CLSM_PFUNCTION        2
#define HB_OO_CLSM_SCOPE            3

/* __objGetMsgList() ranges */
#define HB_MSGLISTALL               0
#define HB_MSGLISTCLASS             1
#define HB_MSGLISTPURE              2

/* First argument of a method OPERATOR "FOR EACH" */
#define FOREACH_BEGIN               1
#define FOREACH_ENUMERATE           2
#define FOREACH_END                 3

#endif
