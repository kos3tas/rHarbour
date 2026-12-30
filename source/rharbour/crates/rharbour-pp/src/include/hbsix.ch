/*
 * hbsix.ch – commands of SIx Driver over the functions sx_*.
 * Part of rHarbour.
 */
/*
 * SPDX-License-Identifier: GPL-2.0-or-later
 *
 * Parts of this file come from xHarbour (include/hbsix.ch) and were
 * changed for rHarbour in 2026:
 *
 * Copyright 2007 Przemyslaw Czerpak <druzus / at / priv.onet.pl>
 *
 * They keep the license of Harbour: the GNU GPL version 2 or any later
 * version, with the special exception of the Harbour Project. See the
 * files LICENSE, LICENSE-EXCEPTION and NOTICE.md.
 */

#ifndef RH_HBSIX_CH
#define RH_HBSIX_CH

#include "hbsxdef.ch"

/* Older names of functions. */
#xtranslate sx_IndexFilter( [<n>] )               => ordFor( [<n>] )
#xtranslate sx_TagName( [<n>] )                   => iif( Used(), ordName( [<n>] ), "" )
#xtranslate sx_SetTagOrder( [<x>] [, <bag>] )     => sx_SetTag( [<x>] [, <bag>] )
#xtranslate sx_SetTagOrd( [<x>] [, <bag>] )       => sx_SetTag( [<x>] [, <bag>] )
#xtranslate sx_SetTagNo( [<x>] [, <bag>] )        => sx_SetTag( [<x>] [, <bag>] )
#xtranslate sx_SetDirty( [<x>] )                  => sx_SetTurbo( [<x>] )
#xtranslate sx_DirtyArea( [<x>] )                 => sx_TurboArea( [<x>] )
#xtranslate SetRDD( [<rdd>] )                     => rddSetDefault( [<rdd>] )

#xcommand WILDSEEK <str>                          => sx_WildSeek( <str> )
#xcommand WILDSEEKNEXT <str>                      => sx_WildSeek( <str>, .T. )

#command CLEAR ORDER <x>                          => sx_ClearOrder( <x> )
#command SET TAGORDER TO <x>                      => ordSetFocus( <x> )
#command SET TAGORDER TO                          => ordSetFocus( 0 )
#command SET TAG TO <tag> [OF <(bag)>]            => ordSetFocus( <(tag)> [, <(bag)>] )
#command SET TAG TO                               => ordSetFocus( 0 )
#command DELETE TAG ALL [OF <(bag)>]              => sx_KillTag( .T., <(bag)> )
#command REINDEX OPTION <eval> [STEP <n>]         => REINDEX EVAL <eval> [EVERY <n>]
#command CLEAR SCOPE                              => sx_ClrScope()

#command SET TURBOREAD ON                         => sx_SetTurbo( .T. )
#command SET TURBOREAD OFF                        => sx_SetTurbo( .F. )
#command SET DIRTYREAD ON                         => sx_SetTurbo( .T. )
#command SET DIRTYREAD OFF                        => sx_SetTurbo( .F. )

#command MEMOPACK [BLOCK <size>] [OPTION <opt> [STEP <n>]] => ;
         sx_MemoPack( <size>, <{opt}>, <n> )
#command SET MEMOBLOCK TO <x>                     => sx_SetMemoBlock( <x> )

#endif
