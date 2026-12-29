// Commands and constants of table objects (TableNew(), HBTable) and of the
// network functions Net*().
/*
 * SPDX-License-Identifier: GPL-2.0-or-later
 *
 * Parts of this file come from xHarbour (include/ttable.ch) and were
 * changed for rHarbour in 2026:
 *
 * Copyright 1999 {list of individual authors and e-mail addresses}
 *
 * They keep the license of xHarbour: the GNU GPL version 2 or any later
 * version, with the special exception of the Harbour Project. See the
 * files LICENSE, LICENSE-EXCEPTION and NOTICE.md.
 */

#ifndef _OTABLE_CH_
#define _OTABLE_CH_

#define _NET_USE_FAIL_MSG    "Net Open Fail !!!"
#define RETRY_MSG            "NETWORK ERROR;Continue Attempt to Lock Record/File ?"
#define YESNO_COLOR          "R/W"
#define MAX_TABLE_AREAS      680

// oTable:dbMove()
#define _DB_TOP              -999999999999
#define _DB_BOTTOM           -888888888888
#define _DB_BOF              -777777777777
#define _DB_EOF              -666666666666

// NetLock()
#define NET_RECLOCK          1
#define NET_FILELOCK         2
#define NET_APPEND           3

#define NET_OPEN_MODE        .T.
#define EXCLUSIVE_OPEN_MODE  .F.

// oTable:Undo()
#define _WRITE_BUFFER        1
#define _DELETE_BUFFER       2
#define _RECALL_BUFFER       3

#xcommand DEFAULT <v> := <x> [, <vn> := <xn>] => ;
   <v> := iif( <v> == NIL, <x>, <v> ) [; <vn> := iif( <vn> == NIL, <xn>, <vn> )]
#xcommand DEFAULT <v> TO <x> [, <vn> TO <xn>] => ;
   IF <v> == NIL ; <v> := <x> ; END [; IF <vn> == NIL ; <vn> := <xn> ; END]

#xtranslate BYNAME <v> [, <vn>] => ::<v> := <v> [; ::<vn> := <vn>]
#xtranslate BYNAME <v> DEFAULT <x> => ::<v> := BYDEFAULT <v>, <x>
#xtranslate BYDEFAULT <v>, <x> => iif( <v> == NIL, <x>, <v> )

#xcommand NETUSE <(cFile)> [ALIAS <cAlias>] [VIA <cDriver>] [TIMER <nSecs>] ;
      [<new: NEW>] [<ro: READONLY>] => ;
   NetDbUse( <(cFile)>, <(cAlias)>, <nSecs>, <cDriver>, <.new.>, NET_OPEN_MODE, <.ro.> )

#xcommand DEFINE TABLE <oTable> [FILE <cFile>] [INDEX <cBag>] [ALIAS <cAlias>] ;
      [VIA <cDriver>] [PATH <cPath>] [<shared: SHARED>] [<new: NEW>] [<ro: READONLY>] => ;
   <oTable> := TableNew( <(cFile)>, <"cAlias">, <(cBag)>, <(cDriver)>, <.shared.>, ;
      <(cPath)>, <.new.>, <.ro.> )

#xcommand DEFINE ORDER [<oOrder>] ON [KEY] <key> [TAG <cTag>] [LABEL <cLabel>] ;
      [FOR <for>] [WHILE <while>] [EVAL <eval>] [EVERY <every>] [<unique: UNIQUE>] ;
      [TO <cBag>] IN <oTable> => ;
   [<oOrder> :=] <oTable>:AddOrder( <(cTag)>, <"key">, <(cLabel)>, <"for">, <"while">, ;
      [<.unique.>], <{eval}>, <every>, <(cBag)> )

#xcommand ADD FIELD <cField> DATA [<x,...>] TO <o> => <o>:ClassAdd( <"cField">,, {| Self | [<x>] },, )
#xcommand DEFINE FIELD <cField> DATA [<x,...>] TO <o> => <o>:ClassAdd( <"cField">,, {| Self | [<x>] },, )

#xcommand BEGIN TRANSACTION IN <o> => <o>:SetMonitor( .T. )
#xcommand END TRANSACTION IN <o> => <o>:SetMonitor( .F. )
#xcommand ROLLBACK <nType> [STEP <n>] IN <o> => <o>:Undo( <nType>, [<n>] )

#command SKIP IN <o> => <o>:dbSkip( 1 )
#command SKIP <n> IN <o> => <o>:dbSkip( <n> )
#command SEEK <x> [<soft: SOFTSEEK>] [<last: LAST>] IN <o> => ;
   <o>:dbSeek( <x>, iif( <.soft.>, .T., NIL ), iif( <.last.>, .T., NIL ) )

#xtranslate CSY_TYPE Character => "C"
#xtranslate CSY_TYPE Numeric   => "N"
#xtranslate CSY_TYPE Date      => "D"
#xtranslate CSY_TYPE Memo      => "M"
#xtranslate CSY_TYPE Logical   => "L"
#xtranslate CSY_TYPE Auto      => "A"

#xcommand CREATE DATABASE <o> FILE <file> => <o> := HBTable():CreateTable( <(file)> ) ; #define _TABLE_ <o>
#xtranslate FIELD [<oField>] [NAME <(cName)>] [TYPE <cType>] [LEN <nLen>] [DEC <nDec>] OF <oTable> => ;
   [<oField> :=] _TABLE_:AddField( <(cName)>, CSY_TYPE <cType>, <nLen>, <nDec> )
#xcommand BUILD TABLE <o> => _TABLE_:GenTable()

#endif
