// Orders: the numbers of scopes, commands SET SCOPE and ORDCOND().
/*
 * SPDX-License-Identifier: GPL-2.0-or-later
 *
 * Parts of this file come from xHarbour (include/ord.ch) and were changed
 * for rHarbour in 2026:
 *
 * Copyright 2000 {list of individual authors and e-mail addresses}
 *
 * They keep the license of xHarbour: the GNU GPL version 2 or any later
 * version, with the special exception of the Harbour Project. See the
 * files LICENSE, LICENSE-EXCEPTION and NOTICE.md.
 */

#ifndef HB_ORD_CH_
#define HB_ORD_CH_

#define TOPSCOPE     0
#define BOTTOMSCOPE  1

#command SET SCOPETOP TO         => ordScope( TOPSCOPE, NIL )
#command SET SCOPETOP TO <x>     => ordScope( TOPSCOPE, <x> )
#command SET SCOPEBOTTOM TO      => ordScope( BOTTOMSCOPE, NIL )
#command SET SCOPEBOTTOM TO <x>  => ordScope( BOTTOMSCOPE, <x> )
#command SET SCOPE TO            => ordScope( TOPSCOPE, NIL ) ; ordScope( BOTTOMSCOPE, NIL )
#command SET SCOPE TO <x>, <y>   => ordScope( TOPSCOPE, <x> ) ; ordScope( BOTTOMSCOPE, <y> )
#command SET SCOPE TO <x>        => ordScope( TOPSCOPE, <x> ) ; ordScope( BOTTOMSCOPE, <x> )
#command SET SCOPE TO , <x>      => ordScope( BOTTOMSCOPE, <x> )

#xtranslate ORDCOND( [FOR <for>] [<all: ALL>] [WHILE <while>] [EVAL <eval>] [EVERY <every>] ;
      [RECORD <rec>] [NEXT <next>] [<rest: REST>] [<desc: DESCENDING>] ) => ;
   ordCondSet( <"for">, <{for}>, [<.all.>], <{while}>, <{eval}>, <every>, ;
      RecNo(), <next>, <rec>, [<.rest.>], [<.desc.>] )

#include "dbinfo.ch"

#endif
