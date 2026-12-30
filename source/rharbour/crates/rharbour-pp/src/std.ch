/*
 * Standard rules of rHarbour, built into the compiler (xHarbour also builds
 * its std.ch in). Written for rHarbour from the documented command syntax;
 * more commands arrive with the functions they need.
 */
/*
 * SPDX-License-Identifier: GPL-2.0-or-later
 *
 * Parts of this file come from xHarbour (include/std.ch) and were changed
 * for rHarbour in 2026:
 *
 * Copyright 2006 Przemyslaw Czerpak <druzus / at / priv.onet.pl>
 *
 * They keep the license of xHarbour: the GNU GPL version 2 or any later
 * version, with the special exception of the Harbour Project. See the
 * files LICENSE, LICENSE-EXCEPTION and NOTICE.md.
 */

/* Set() specifiers: set.ch is built in ahead of these rules. */

/* An argument that is not used (std.ch of Harbour). */
#define HB_SYMBOL_UNUSED( symbol )  ( ( symbol ) )

/* Console output */
#command ?  [<list,...>]              => QOut( <list> )
#command ?? [<list,...>]              => QQOut( <list> )

/* Screen */
#command CLS                          => Scroll() ; SetPos( 0, 0 )
#command CLEAR SCREEN                 => CLS
#command CLEAR                        => CLEAR SCREEN ; CLEAR GETS
#command SAVE SCREEN                  => __XSaveScreen()
#command RESTORE SCREEN               => __XRestScreen()
#command SAVE SCREEN TO <v>           => <v> := SaveScreen( 0, 0, MaxRow(), MaxCol() )
#command RESTORE SCREEN FROM <v>      => RestScreen( 0, 0, MaxRow(), MaxCol(), <v> )
#command @ <row>, <col>               => Scroll( <row>, <col>, <row> ) ; SetPos( <row>, <col> )
#command @ <top>, <left> CLEAR        => Scroll( <top>, <left> ) ; SetPos( <top>, <left> )
#command @ <top>, <left> CLEAR TO <bottom>, <right> => ;
         Scroll( <top>, <left>, <bottom>, <right> ) ; SetPos( <top>, <left> )
#command @ <top>, <left>, <bottom>, <right> BOX <frame> [COLOR <clr>] => ;
         DispBox( <top>, <left>, <bottom>, <right>, <frame> [, <clr>] )
#command @ <top>, <left> TO <bottom>, <right> DOUBLE [COLOR <clr>] => ;
         DispBox( <top>, <left>, <bottom>, <right>, 2 [, <clr>] )
#command @ <top>, <left> TO <bottom>, <right> [COLOR <clr>] => ;
         DispBox( <top>, <left>, <bottom>, <right>, 1 [, <clr>] )
#command @ <row>, <col> SAY <exp> PICTURE <pic> [COLOR <clr>] => ;
         DevPos( <row>, <col> ) ; DevOutPict( <exp>, <pic> [, <clr>] )
#command @ <row>, <col> SAY <exp> [COLOR <clr>] => ;
         DevPos( <row>, <col> ) ; DevOut( <exp> [, <clr>] )
#command @ <row>, <col> PROMPT <prompt> [MESSAGE <msg>] [COLOR <clr>] => ;
         __AtPrompt( <row>, <col>, <prompt>, <msg>, <clr> )
#command MENU TO <v>                  => ;
         <v> := __MenuTo( {|_1| IIf( PCount() == 0, <v>, <v> := _1 )}, #<v> )

/* GET and READ (getsys.prg, tget.prg; Clipper 5.3 forms) */
#command READ [MENU <oMenu>] [MSG AT <row>, <left>, <right> [MSG COLOR <color>]] => ;
         ReadModal( GetList, NIL, <oMenu>, <row>, <left>, <right>, <color> ) ;;
         GetList := {} ; ( GetList )
#command READ SAVE [MENU <oMenu>] [MSG AT <row>, <left>, <right> [MSG COLOR <color>]] => ;
         ReadModal( GetList, NIL, <oMenu>, <row>, <left>, <right>, <color> )
#command CLEAR GETS                   => ReadKill( .T. ) ; GetList := {} ; ( GetList )
#xcommand @ [<exp,...>] COLOUR [<nextexp,...>] => @ [ <exp>] COLOR [ <nextexp>]
#command @ <row>, <col> SAY <say> [<sayexp,...>] GET <get> [<getexp,...>] => ;
         @ <row>, <col> SAY <say> [ <sayexp>] ;;
         @ Row(), Col() + 1 GET <get> [ <getexp>]
#command @ <row>, <col> GET <v> [<exp,...>] RANGE <l>, <h> [<nextexp,...>] => ;
         @ <row>, <col> GET <v> [ <exp>] ;
                        VALID {|_1| RangeCheck( _1, , <l>, <h> ) } [ <nextexp>]
#command @ <row>, <col> GET <v> [<exp,...>] COLOR <clr> [<nextexp,...>] => ;
         @ <row>, <col> GET <v> [ <exp>] SEND ColorDisp( <clr> ) [ <nextexp>]
#command @ <row>, <col> GET <v> [PICTURE <pic>] [VALID <valid>] [WHEN <when>] ;
                        [SEND <snd>] [CAPTION <cap>] [MESSAGE <msg>] => ;
         SetPos( <row>, <col> ) ;;
         AAdd( GetList, _GET_( <v>, <"v">, <pic>, <{valid}>, <{when}> ) ) ;;
       [ ATail( GetList ):Caption := <cap> ;;
         ATail( GetList ):CapRow := ATail( GetList ):Row ;;
         ATail( GetList ):CapCol := ATail( GetList ):Col - __CapLength( <cap> ) - 1 ;] ;
       [ ATail( GetList ):Message := <msg> ;] [ ATail( GetList ):<snd> ;] ;
         ATail( GetList ):Display()
#command @ <row>, <col> GET <v> CHECKBOX [VALID <valid>] [WHEN <when>] ;
                        [CAPTION <cap>] [MESSAGE <msg>] [COLOR <clr>] ;
                        [FOCUS <fb>] [STATE <sb>] [STYLE <stl>] ;
                        [SEND <snd>] [GUISEND <gsnd>] [BITMAPS <bmaps>] => ;
         SetPos( <row>, <col> ) ;;
         AAdd( GetList, _GET_( <v>, <(v)>, NIL, <{valid}>, <{when}> ) ) ;;
         ATail( GetList ):Control := _CheckBox_( <v>, <cap>, ;
                     <msg>, <clr>, <{fb}>, <{sb}>, <stl>, <bmaps> ) ;;
         ATail( GetList ):Reader := {| a, b, c, d | GuiReader( a, b, c, d ) } ;;
       [ ATail( GetList ):<snd> ;] [ ATail( GetList ):Control:<gsnd> ;] ;
         ATail( GetList ):Control:Display()
#command @ <row>, <col> GET <v> PUSHBUTTON [VALID <valid>] [WHEN <when>] ;
                        [CAPTION <cap>] [MESSAGE <msg>] [COLOR <clr>] ;
                        [FOCUS <fb>] [STATE <sb>] [STYLE <stl>] ;
                        [SEND <snd>] [GUISEND <gsnd>] [BITMAP <bmap>] ;
                        [SIZE X <sX> Y <sY>] [CAPOFF X <cX> Y <cY>] ;
                        [BMPOFF X <bX> Y <bY>] => ;
         SetPos( <row>, <col> ) ;;
         AAdd( GetList, _GET_( <v>, <(v)>, NIL, <{valid}>, <{when}> ) ) ;;
         ATail( GetList ):Control := _PushButt_( <cap>, <msg>, <clr>, <{fb}>, ;
               <{sb}>, <stl>, <sX>, <sY>, <cX>, <cY>, <bmap>, <bX>, <bY> ) ;;
         ATail( GetList ):Reader := {| a, b, c, d | GuiReader( a, b, c, d ) } ;;
       [ ATail( GetList ):<snd> ;] [ ATail( GetList ):Control:<gsnd> ;] ;
         ATail( GetList ):Control:Display()
#command @ <top>, <left>, <bottom>, <right> GET <v> LISTBOX <items> ;
                        [VALID <valid>] [WHEN <when>] ;
                        [CAPTION <cap>] [MESSAGE <msg>] [COLOR <clr>] ;
                        [FOCUS <fb>] [STATE <sb>] [<dd:DROPDOWN>] [<sbar:SCROLLBAR>] ;
                        [SEND <snd>] [GUISEND <gsnd>] [BITMAP <bmap>] => ;
         SetPos( <top>, <left> ) ;;
         AAdd( GetList, _GET_( <v>, <(v)>, NIL, <{valid}>, <{when}> ) ) ;;
         ATail( GetList ):Control := _ListBox_( ATail( GetList ):Row, ;
               ATail( GetList ):Col, <bottom>, <right>, <v>, <items>, <cap>, ;
               <msg>, <clr>, <{fb}>, <{sb}>, <.dd.>, <.sbar.>, <bmap> ) ;;
         ATail( GetList ):Reader := {| a, b, c, d | GuiReader( a, b, c, d ) } ;;
       [ ATail( GetList ):<snd> ;] [ ATail( GetList ):Control:<gsnd> ;] ;
         ATail( GetList ):Control:Display()
#command @ <top>, <left>, <bottom>, <right> GET <v> TBROWSE <oBrowse> ;
                        [VALID <valid>] [WHEN <when>] ;
                        [MESSAGE <msg>] [SEND <snd>] [GUISEND <gsnd>] => ;
         SetPos( <top>, <left> ) ;;
         AAdd( GetList, _GET_( <v>, <(v)>, NIL, <{valid}>, <{when}> ) ) ;;
         <oBrowse>:nTop := ATail( GetList ):Row ;;
         <oBrowse>:nLeft := ATail( GetList ):Col ;;
         <oBrowse>:nBottom := <bottom> ; <oBrowse>:nRight := <right> ;;
         <oBrowse>:Configure() ; ATail( GetList ):Control := <oBrowse> ;;
         ATail( GetList ):Reader := {| a, b, c, d | TBReader( a, b, c, d ) } ;
       [ ; ATail( GetList ):Control:Message := <msg>] ;
       [ ; ATail( GetList ):<snd>] [ ; ATail( GetList ):Control:<gsnd>]
#command @ <top>, <left>, <bottom>, <right> GET <v> TBROWSE <oBrowse> ;
                        ALIAS <a> [VALID <valid>] [WHEN <when>] ;
                        [MESSAGE <msg>] [SEND <snd>] [GUISEND <gsnd>] => ;
         SetPos( <top>, <left> ) ;;
         AAdd( GetList, _GET_( <v>, <(v)>, NIL, <{valid}>, <{when}> ) ) ;;
         <oBrowse>:nTop := ATail( GetList ):Row ;;
         <oBrowse>:nLeft := ATail( GetList ):Col ;;
         <oBrowse>:nBottom := <bottom> ; <oBrowse>:nRight := <right> ;;
         <oBrowse>:Configure() ; ATail( GetList ):Control := <oBrowse> ;;
         ATail( GetList ):Reader := {| a, b, c, d | <a>->( TBReader( a, b, c, d ) ) } ;
       [ ; ATail( GetList ):Control:Message := <msg>] ;
       [ ; ATail( GetList ):<snd>] [ ; ATail( GetList ):Control:<gsnd>]
#command @ <top>, <left>, <bottom>, <right> GET <v> RADIOGROUP <buttons> ;
                        [VALID <valid>] [WHEN <when>] ;
                        [CAPTION <cap>] [MESSAGE <msg>] [COLOR <clr>] ;
                        [FOCUS <fb>] [STYLE <stl>] ;
                        [SEND <snd>] [GUISEND <gsnd>] => ;
         SetPos( <top>, <left> ) ;;
         AAdd( GetList, _GET_( <v>, <(v)>, NIL, <{valid}>, <{when}> ) ) ;;
         ATail( GetList ):Control := _RadioGrp_( ATail( GetList ):Row, ;
               ATail( GetList ):Col, <bottom>, <right>, <v>, <buttons>, <cap>, ;
               <msg>, <clr>, <{fb}>, <stl> ) ;;
         ATail( GetList ):Reader := {| a, b, c, d | GuiReader( a, b, c, d ) } ;;
       [ ATail( GetList ):<snd> ;] [ ATail( GetList ):Control:<gsnd> ;] ;
         ATail( GetList ):Control:Display()

/* Keyboard */
#command KEYBOARD <x>                 => __Keyboard( <x> )
#command CLEAR TYPEAHEAD              => __Keyboard()
#command SET TYPEAHEAD TO <x>         => Set( _SET_TYPEAHEAD, <x> )
#command ACCEPT [<msg>] TO <v>        => <v> := __Accept( <msg> )
#command INPUT [<msg>] TO <v>         => ;
         IF !Empty( __Accept( <msg> ) ) ; <v> := &( __AcceptStr() ) ; END
#command WAIT [<msg>]                 => __Wait( <msg> )
#command WAIT [<msg>] TO <v>          => <v> := __Wait( <msg> )
#command SET KEY <n> TO <f>           => SetKey( <n>, {|p, l, v| <f>( p, l, v )} )
#command SET KEY <n> TO <f>( [<p,...>] ) => SET KEY <n> TO <f>
#command SET KEY <n> TO <f:&>         => ;
         IF Empty( <(f)> ) ; SetKey( <n>, NIL ) ; ELSE ; SetKey( <n>, {|p, l, v| <f>( p, l, v )} ) ; END
#command SET KEY <n> [TO]             => SetKey( <n>, NIL )
#command SET FUNCTION <n> [TO] [<f>]  => __SetFunction( <n>, <f> )

/* Assignment */
#command STORE <v> TO <v1> [, <vN>]   => <v1> := [<vN> :=] <v>

/* Sequences */
#command END SEQUENCE                 => end
#command ENDSEQUENCE                  => end

/* Program end */
#command QUIT                         => __Quit()
#command CANCEL                       => __Quit()

/* Settings */
#command SET EXACT <x:ON,OFF,&>       => Set( _SET_EXACT, <(x)> )
#command SET EXACT (<x>)              => Set( _SET_EXACT, <x> )
#command SET FIXED <x:ON,OFF,&>       => Set( _SET_FIXED, <(x)> )
#command SET FIXED (<x>)              => Set( _SET_FIXED, <x> )
#command SET DECIMALS TO <x>          => Set( _SET_DECIMALS, <x> )
#command SET DECIMALS TO              => Set( _SET_DECIMALS, 0 )

/* Dates: the format follows SET CENTURY */
#command SET DATE [TO] AMERICAN       => Set( _SET_DATEFORMAT, IIf( __SetCentury(), "mm/dd/yyyy", "mm/dd/yy" ) )
#command SET DATE [TO] ANSI           => Set( _SET_DATEFORMAT, IIf( __SetCentury(), "yyyy.mm.dd", "yy.mm.dd" ) )
#command SET DATE [TO] BRITISH        => Set( _SET_DATEFORMAT, IIf( __SetCentury(), "dd/mm/yyyy", "dd/mm/yy" ) )
#command SET DATE [TO] FRENCH         => Set( _SET_DATEFORMAT, IIf( __SetCentury(), "dd/mm/yyyy", "dd/mm/yy" ) )
#command SET DATE [TO] GERMAN         => Set( _SET_DATEFORMAT, IIf( __SetCentury(), "dd.mm.yyyy", "dd.mm.yy" ) )
#command SET DATE [TO] ITALIAN        => Set( _SET_DATEFORMAT, IIf( __SetCentury(), "dd-mm-yyyy", "dd-mm-yy" ) )
#command SET DATE [TO] JAPANESE       => Set( _SET_DATEFORMAT, IIf( __SetCentury(), "yyyy/mm/dd", "yy/mm/dd" ) )
#command SET DATE [TO] USA            => Set( _SET_DATEFORMAT, IIf( __SetCentury(), "mm-dd-yyyy", "mm-dd-yy" ) )
#command SET DATE FORMAT [TO] <f>     => Set( _SET_DATEFORMAT, <f> )
#command SET TIME FORMAT [TO] <f>     => Set( _SET_TIMEFORMAT, <f> )
#command SET CENTURY <x:ON,OFF,&>     => __SetCentury( <(x)> )
#command SET CENTURY (<x>)            => __SetCentury( <x> )
#command SET EPOCH TO <y>             => Set( _SET_EPOCH, <y> )

/* Databases: work areas */
#command SET EXCLUSIVE <x:ON,OFF,&>   => Set( _SET_EXCLUSIVE, <(x)> )
#command SET EXCLUSIVE (<x>)          => Set( _SET_EXCLUSIVE, <x> )
#command SET DELETED <x:ON,OFF,&>     => Set( _SET_DELETED, <(x)> )
#command SET DELETED (<x>)            => Set( _SET_DELETED, <x> )
#command SET MBLOCKSIZE TO <x>         => Set( _SET_MBLOCKSIZE, <x> )
#command SET MEMOBLOCK TO <x>          => Set( _SET_MBLOCKSIZE, <x> )
#command SET MFILEEXT TO <x>           => Set( _SET_MFILEEXT, <x> )
#command SET DBFLOCKSCHEME TO <x>      => Set( _SET_DBFLOCKSCHEME, <x> )
#command SET DBFLOCKSCHEME TO          => Set( _SET_DBFLOCKSCHEME, 0 )
#command SET AUTORDER TO              => Set( _SET_AUTORDER, 0 )
#command SET AUTORDER TO <x>          => Set( _SET_AUTORDER, <x> )
#command SET AUTOPEN <x:ON,OFF,&>     => Set( _SET_AUTOPEN, <(x)> )
#command SET AUTOPEN (<x>)            => Set( _SET_AUTOPEN, <x> )
#command SET CONSOLE <x:ON,OFF,&>     => Set( _SET_CONSOLE, <(x)> )
#command SET CONSOLE (<x>)            => Set( _SET_CONSOLE, <x> )
#command SET BELL <x:ON,OFF,&>        => Set( _SET_BELL, <(x)> )
#command SET BELL (<x>)               => Set( _SET_BELL, <x> )
#command SET CONFIRM <x:ON,OFF,&>     => Set( _SET_CONFIRM, <(x)> )
#command SET CONFIRM (<x>)            => Set( _SET_CONFIRM, <x> )
#command SET ESCAPE <x:ON,OFF,&>      => Set( _SET_ESCAPE, <(x)> )
#command SET ESCAPE (<x>)             => Set( _SET_ESCAPE, <x> )
#command SET INTENSITY <x:ON,OFF,&>   => Set( _SET_INTENSITY, <(x)> )
#command SET INTENSITY (<x>)          => Set( _SET_INTENSITY, <x> )
#command SET SCOREBOARD <x:ON,OFF,&>  => Set( _SET_SCOREBOARD, <(x)> )
#command SET SCOREBOARD (<x>)         => Set( _SET_SCOREBOARD, <x> )
#command SET WRAP <x:ON,OFF,&>        => Set( _SET_WRAP, <(x)> )
#command SET WRAP (<x>)               => Set( _SET_WRAP, <x> )
#command SET DELIMITERS <x:ON,OFF,&>  => Set( _SET_DELIMITERS, <(x)> )
#command SET DELIMITERS (<x>)         => Set( _SET_DELIMITERS, <x> )
#command SET DELIMITERS TO <c>        => Set( _SET_DELIMCHARS, <c> )
#command SET DELIMITERS TO [DEFAULT]  => Set( _SET_DELIMCHARS, "::" )
#command SET ALTERNATE <x:ON,OFF,&>   => Set( _SET_ALTERNATE, <(x)> )
#command SET ALTERNATE (<x>)          => Set( _SET_ALTERNATE, <x> )
#command SET ALTERNATE TO             => Set( _SET_ALTFILE, "" )
#command SET ALTERNATE TO <(file)> [<add: ADDITIVE>] => ;
         Set( _SET_ALTFILE, <(file)>, <.add.> )
#command SET PRINTER <x:ON,OFF,&>     => Set( _SET_PRINTER, <(x)> )
#command SET PRINTER (<x>)            => Set( _SET_PRINTER, <x> )
#command SET PRINTER TO               => Set( _SET_PRINTFILE, "" )
#command SET PRINTER TO <(file)> [<add: ADDITIVE>] => ;
         Set( _SET_PRINTFILE, <(file)>, <.add.> )
#command EJECT                        => __Eject()
#command SET CURSOR <x:ON,OFF,&>      => SetCursor( IIf( Upper( <(x)> ) == "ON", 1, 0 ) )
#command SET CURSOR (<x>)             => SetCursor( IIf( <x>, 1, 0 ) )
#command SET MARGIN TO <x>            => Set( _SET_MARGIN, <x> )
#command SET MARGIN TO                => Set( _SET_MARGIN, 0 )
#command SET DEVICE TO SCREEN         => Set( _SET_DEVICE, "SCREEN" )
#command SET DEVICE TO PRINTER        => Set( _SET_DEVICE, "PRINTER" )
#command SET COLOR TO [<*c*>]         => SetColor( #<c> )
#command SET COLOR TO ( <c> )         => SetColor( <c> )
#command SET COLOUR TO [<*c*>]        => SET COLOR TO [<c>]
#command SET MESSAGE TO <n> [<cent: CENTER, CENTRE>] => ;
         Set( _SET_MESSAGE, <n> ) ; Set( _SET_MCENTER, <.cent.> )
#command SET MESSAGE TO               => Set( _SET_MESSAGE, 0 ) ; Set( _SET_MCENTER, .F. )
#command SET EVENTMASK TO <x>         => Set( _SET_EVENTMASK, <x> )

#command SELECT <area>                => dbSelectArea( <(area)> )
#command SELECT <f>([<args,...>])     => dbSelectArea( <f>( <args> ) )

/* SHARED and EXCLUSIVE override SET EXCLUSIVE; neither keeps it (NIL) */
#command USE                          => dbCloseArea()
#command USE <(file)> [VIA <driver>] [ALIAS <a>] [<new: NEW>] ;
             [<excl: EXCLUSIVE>] [<shr: SHARED>] [<ro: READONLY>] ;
             [CODEPAGE <cp>] [INDEX <(index1)> [, <(indexN)>]] => ;
         dbUseArea( <.new.>, <driver>, <(file)>, <(a)>, ;
                    IIf( <.shr.> .OR. <.excl.>, ! <.excl.>, NIL ), <.ro.>, [<cp>] ) ;
         [; dbSetIndex( <(index1)> )] [; dbSetIndex( <(indexN)> )]

#command CLOSE                        => dbCloseArea()
#command CLOSE <a>                    => <a>->( dbCloseArea() )
#command CLOSE DATABASES              => dbCloseAll()
#command CLOSE ALL                    => dbCloseAll() ; dbSelectArea( 1 ) ; __SetFormat()
#command CLOSE FORMAT                 => __SetFormat()
#command SET FORMAT TO <proc>.<ext>   => __SetFormat( {|| <proc>() } )
#command SET FORMAT TO <proc>         => __SetFormat( {|| <proc>() } )
#command SET FORMAT TO [<*x*>]        => __SetFormat()
#command CLOSE INDEXES                => dbClearIndex()
#command CLOSE ALTERNATE              => Set( _SET_ALTFILE, "" )

#command PACK                         => __dbPack()
#command ZAP                          => __dbZap()
#command COMMIT                       => dbCommitAll()
#command UNLOCK                       => dbUnlock()
#command UNLOCK ALL                   => dbUnlockAll()

/* Moving */
#command GO <rec>                     => dbGoto( <rec> )
#command GOTO <rec>                   => dbGoto( <rec> )
#command GO TOP                       => dbGoTop()
#command GOTO TOP                     => dbGoTop()
#command GO BOTTOM                    => dbGoBottom()
#command GOTO BOTTOM                  => dbGoBottom()
#command SKIP                         => dbSkip( 1 )
#command SKIP <n>                     => dbSkip( <n> )
#command SKIP ALIAS <a>               => <a>->( dbSkip( 1 ) )
#command SKIP <n> ALIAS <a>           => <a>->( dbSkip( <n> ) )

/* Orders (indexes) */
#command SET SOFTSEEK <x:ON,OFF,&>    => Set( _SET_SOFTSEEK, <(x)> )
#command SET SOFTSEEK (<x>)           => Set( _SET_SOFTSEEK, <x> )
#command SET UNIQUE <x:ON,OFF,&>      => Set( _SET_UNIQUE, <(x)> )
#command SET UNIQUE (<x>)             => Set( _SET_UNIQUE, <x> )
#command SET ORDER TO <tg> [IN <(bg)>] => ordSetFocus( <tg> [, <(bg)>] )
#command SET ORDER TO TAG <(tg)> [IN <(bg)>] => ordSetFocus( <(tg)> [, <(bg)>] )
#command SET ORDER TO                 => ordSetFocus( 0 )
#command SET INDEX TO [<(i1)> [, <(iN)>]] [<add: ADDITIVE>] => ;
         IF ! <.add.> ; ordListClear() ; ENDIF ;
         [ ; ordListAdd( <(i1)> )] [ ; ordListAdd( <(iN)> )]
#command FIND <*text*>                => dbSeek( <(text)> )
#command SEEK <exp> [<soft: SOFTSEEK>] [<last: LAST>] => ;
         dbSeek( <exp>, IIf( <.soft.>, .T., NIL ), IIf( <.last.>, .T., NIL ) )
#command INDEX ON <key> [TAG <(tag)>] TO <(bag)> ;
               [FOR <for>] [WHILE <while>] [NEXT <next>] ;
               [RECORD <rec>] [<rest: REST>] [<all: ALL>] ;
               [EVAL <eval>] [EVERY <every>] [<unique: UNIQUE>] ;
               [<ascend: ASCENDING>] [<descend: DESCENDING>] ;
               [<add: ADDITIVE>] [<cur: USECURRENT>] [<cust: CUSTOM>] ;
               [<noopt: NOOPTIMIZE>] [<mem: MEMORY, TEMPORARY>] ;
               [<filter: USEFILTER>] [<ex: EXCLUSIVE>] => ;
         ordCondSet( <"for">, <{for}>, [<.all.>], <{while}>, ;
                     <{eval}>, <every>, RecNo(), <next>, <rec>, ;
                     [<.rest.>], [<.descend.>],, ;
                     [<.add.>], [<.cur.>], [<.cust.>], [<.noopt.>], ;
                     <"while">, [<.mem.>], [<.filter.>], [<.ex.>] ) ;;
         ordCreate( <(bag)>, <(tag)>, <"key">, <{key}>, [<.unique.>] )
#command INDEX ON <key> TAG <(tag)> [TO <(bag)>] ;
               [FOR <for>] [WHILE <while>] [NEXT <next>] ;
               [RECORD <rec>] [<rest: REST>] [<all: ALL>] ;
               [EVAL <eval>] [EVERY <every>] [<unique: UNIQUE>] ;
               [<ascend: ASCENDING>] [<descend: DESCENDING>] ;
               [<add: ADDITIVE>] [<cur: USECURRENT>] [<cust: CUSTOM>] ;
               [<noopt: NOOPTIMIZE>] [<mem: MEMORY, TEMPORARY>] ;
               [<filter: USEFILTER>] [<ex: EXCLUSIVE>] => ;
         ordCondSet( <"for">, <{for}>, [<.all.>], <{while}>, ;
                     <{eval}>, <every>, RecNo(), <next>, <rec>, ;
                     [<.rest.>], [<.descend.>],, ;
                     [<.add.>], [<.cur.>], [<.cust.>], [<.noopt.>], ;
                     <"while">, [<.mem.>], [<.filter.>], [<.ex.>] ) ;;
         ordCreate( <(bag)>, <(tag)>, <"key">, <{key}>, [<.unique.>] )
#command INDEX ON <key> TO <(file)> [<u: UNIQUE>] => ;
         dbCreateIndex( <(file)>, <"key">, <{key}>, IIf( <.u.>, .T., NIL ) )
#command REINDEX [EVAL <eval>] [EVERY <every>] [<lNoOpt: NOOPTIMIZE>] => ;
         ordCondSet(,,,, <{eval}>, <every>,,,,,,,,,, <.lNoOpt.>) ;;
         ordListRebuild()
#command REINDEX                      => ordListRebuild()
#command SET SCOPETOP TO               => ordScope( 0, nil )
#command SET SCOPETOP TO <x>           => ordScope( 0, <x> )
#command SET SCOPEBOTTOM TO            => ordScope( 1, nil )
#command SET SCOPEBOTTOM TO <x>        => ordScope( 1, <x> )
#command SET SCOPE TO                  => ordScope( 0, nil ) ; ordScope( 1, nil )
#command SET SCOPE TO <x>, <y>         => ordScope( 0, <x> ) ; ordScope( 1, <y> )
#command SET SCOPE TO <x>              => ordScope( 0, <x> ) ; ordScope( 1, <x> )
#command SET SCOPE TO , <x>            => ordScope( 1, <x> )
#command SET DESCENDING ON             => ordDescend( ,, .T. )
#command SET DESCENDING OFF            => ordDescend( ,, .F. )
#command DELETE TAG <(tag1)> [IN <(bag1)>] [, <(tagN)> [IN <(bagN)>]] => ;
         ordDestroy( <(tag1)>, <(bag1)> )[ ; ordDestroy( <(tagN)>, <(bagN)> ) ]

#command SET RELATION TO              => dbClearRelation()
#command SET RELATION [<add: ADDITIVE>] ;
         [TO <exp1> INTO <(alias1)> [<scoped1: SCOPED>] ;
         [, [TO] <expN> INTO <(aliasN)> [<scopedN: SCOPED>]]] => ;
         IF !<.add.> ; dbClearRelation() ; END ;
         ; dbSetRelation( <(alias1)>, <{exp1}>, <"exp1">, <.scoped1.> ) ;
         [ ; dbSetRelation( <(aliasN)>, <{expN}>, <"expN">, <.scopedN.> ) ]

#command SET FILTER TO                => dbClearFilter()
#command SET FILTER TO <cond>         => dbSetFilter( <{cond}>, <"cond"> )
#command SET FILTER TO <x:&>          => IIf( Empty( <(x)> ), dbClearFilter(), ;
                                              dbSetFilter( <{x}>, <(x)> ) )

/* Copying tables. Later rules are tried first: a plain COPY or APPEND is
   the last one. */
#command CREATE <(db)> [FROM <(src)>] [VIA <rdd>] [ALIAS <a>] ;
                [<new: NEW>] [CODEPAGE <cp>] [CONNECTION <conn>] => ;
         __dbCreate( <(db)>, <(src)>, <rdd>, <.new.>, <(a)>, <cp>, <conn> )
#command COPY [STRUCTURE] [EXTENDED] [TO <(file)>] => __dbCopyXStruct( <(file)> )
#command COPY [STRUCTURE] [TO <(file)>] [FIELDS <fields,...>] => ;
         __dbCopyStruct( <(file)>, { <(fields)> } )
#command COPY [TO <(file)>] [FIELDS <fields,...>] ;
              [FOR <for>] [WHILE <while>] [NEXT <next>] ;
              [RECORD <rec>] [<rest: REST>] [ALL] ;
              [DELIMITED [WITH <*delim*>]] [CODEPAGE <cp>] => ;
         __dbDelim( .T., <(file)>, <(delim)>, { <(fields)> }, ;
                    <{for}>, <{while}>, <next>, <rec>, <.rest.>, <cp> )
#command COPY [TO <(file)>] [SDF] [FIELDS <fields,...>] ;
              [FOR <for>] [WHILE <while>] [NEXT <next>] ;
              [RECORD <rec>] [<rest: REST>] [ALL] [CODEPAGE <cp>] => ;
         __dbSDF( .T., <(file)>, { <(fields)> }, ;
                  <{for}>, <{while}>, <next>, <rec>, <.rest.>, <cp> )
#command COPY [TO <(file)>] [FIELDS <fields,...>] ;
              [FOR <for>] [WHILE <while>] [NEXT <next>] ;
              [RECORD <rec>] [<rest: REST>] [ALL] [VIA <rdd>] ;
              [CODEPAGE <cp>] [CONNECTION <conn>] => ;
         __dbCopy( <(file)>, { <(fields)> }, ;
                   <{for}>, <{while}>, <next>, <rec>, <.rest.>, <rdd>, <conn>, <cp> )
#command APPEND [FROM <(file)>] [FIELDS <fields,...>] ;
                [FOR <for>] [WHILE <while>] [NEXT <next>] ;
                [RECORD <rec>] [<rest: REST>] [ALL] ;
                [DELIMITED [WITH <*delim*>]] [CODEPAGE <cp>] => ;
         __dbDelim( .F., <(file)>, <(delim)>, { <(fields)> }, ;
                    <{for}>, <{while}>, <next>, <rec>, <.rest.>, <cp> )
#command APPEND [FROM <(file)>] [SDF] [FIELDS <fields,...>] ;
                [FOR <for>] [WHILE <while>] [NEXT <next>] ;
                [RECORD <rec>] [<rest: REST>] [ALL] [CODEPAGE <cp>] => ;
         __dbSDF( .F., <(file)>, { <(fields)> }, ;
                  <{for}>, <{while}>, <next>, <rec>, <.rest.>, <cp> )
#command APPEND [FROM <(file)>] [FIELDS <fields,...>] ;
                [FOR <for>] [WHILE <while>] [NEXT <next>] ;
                [RECORD <rec>] [<rest: REST>] [ALL] [VIA <rdd>] ;
                [CODEPAGE <cp>] [CONNECTION <conn>] => ;
         __dbApp( <(file)>, { <(fields)> }, ;
                  <{for}>, <{while}>, <next>, <rec>, <.rest.>, <rdd>, <conn>, <cp> )
#command APPEND BLANK                 => dbAppend()
#command SORT [TO <(file)>] [ON <fields,...>] ;
              [FOR <for>] [WHILE <while>] [NEXT <next>] ;
              [RECORD <rec>] [<rest: REST>] [ALL] ;
              [CODEPAGE <cp>] [CONNECTION <conn>] [VIA <rdd>] => ;
         __dbSort( <(file)>, { <(fields)> }, ;
                   <{for}>, <{while}>, <next>, <rec>, <.rest.>, <rdd>, <conn>, <cp> )
#command TOTAL [TO <(file)>] [ON <key>] [FIELDS <fields,...>] ;
               [FOR <for>] [WHILE <while>] [NEXT <next>] ;
               [RECORD <rec>] [<rest: REST>] [ALL] ;
               [CODEPAGE <cp>] [CONNECTION <conn>] => ;
         __dbTotal( <(file)>, <{key}>, { <(fields)> }, ;
                    <{for}>, <{while}>, <next>, <rec>, <.rest.>,, <conn>, <cp> )
#command UPDATE [FROM <(alias)>] [ON <key>] [<rand: RANDOM>] ;
                [REPLACE <f1> WITH <x1> [, <fN> WITH <xN>]] => ;
         __dbUpdate( <(alias)>, <{key}>, <.rand.>, ;
                     {|| _FIELD-><f1> := <x1> [, _FIELD-><fN> := <xN>]} )
#command JOIN [WITH <(alias)>] [TO <file>] [FIELDS <fields,...>] [FOR <for>] => ;
         __dbJoin( <(alias)>, <(file)>, { <(fields)> }, ;
                   IIf( Empty( #<for> ), {|| .T. }, <{for}> ) )

/* Scope clauses: FOR, WHILE, NEXT, RECORD, REST, ALL. The plain forms
   come after the scoped ones: later rules are tried first. */
#command LOCATE [FOR <for>] [WHILE <while>] [NEXT <next>] ;
                [RECORD <rec>] [<rest: REST>] [ALL] => ;
         __dbLocate( <{for}>, <{while}>, <next>, <rec>, <.rest.> )
#command CONTINUE                     => __dbContinue()

#command REPLACE [<f1> WITH <v1> [, <fN> WITH <vN>]] ;
                 [FOR <for>] [WHILE <while>] [NEXT <next>] ;
                 [RECORD <rec>] [<rest: REST>] [ALL] => ;
         dbEval( {|| _FIELD-><f1> := <v1> [, _FIELD-><fN> := <vN>]}, ;
                 <{for}>, <{while}>, <next>, <rec>, <.rest.> )
#command REPLACE <f1> WITH <v1> [, <fN> WITH <vN>] => ;
         _FIELD-><f1> := <v1> [; _FIELD-><fN> := <vN>]

#command DELETE [FOR <for>] [WHILE <while>] [NEXT <next>] ;
                [RECORD <rec>] [<rest: REST>] [ALL] => ;
         dbEval( {|| dbDelete()}, <{for}>, <{while}>, <next>, <rec>, <.rest.> )
#command DELETE                       => dbDelete()
#command RECALL [FOR <for>] [WHILE <while>] [NEXT <next>] ;
                [RECORD <rec>] [<rest: REST>] [ALL] => ;
         dbEval( {|| dbRecall()}, <{for}>, <{while}>, <next>, <rec>, <.rest.> )
#command RECALL                       => dbRecall()

#command COUNT [TO <var>] [FOR <for>] [WHILE <while>] [NEXT <next>] ;
               [RECORD <rec>] [<rest: REST>] [ALL] => ;
         <var> := 0 ; dbEval( {|| <var> := <var> + 1}, ;
                              <{for}>, <{while}>, <next>, <rec>, <.rest.> )
#command SUM [<e1> [, <eN>] TO <v1> [, <vN>]] ;
             [FOR <for>] [WHILE <while>] [NEXT <next>] ;
             [RECORD <rec>] [<rest: REST>] [ALL] => ;
         <v1> := [<vN> :=] 0 ; ;
         dbEval( {|| <v1> := <v1> + <e1> [, <vN> := <vN> + <eN>]}, ;
                 <{for}>, <{while}>, <next>, <rec>, <.rest.> )
#command AVERAGE [<e1> [, <eN>] TO <v1> [, <vN>]] ;
                 [FOR <for>] [WHILE <while>] [NEXT <next>] ;
                 [RECORD <rec>] [<rest: REST>] [ALL] => ;
         M->__Avg := <v1> := [<vN> :=] 0 ; ;
         dbEval( {|| M->__Avg := M->__Avg + 1, ;
                     <v1> := <v1> + <e1> [, <vN> := <vN> + <eN>]}, ;
                 <{for}>, <{while}>, <next>, <rec>, <.rest.> ) ; ;
         <v1> := <v1> / M->__Avg [; <vN> := <vN> / M->__Avg]

/* Paths, switches without effect and the SETs of Clipper 5.3 and Harbour */
#command SET DEFAULT TO <(path)>      => Set( _SET_DEFAULT, <(path)> )
#command SET DEFAULT TO               => Set( _SET_DEFAULT, "" )
#command SET PATH TO <*path*>         => Set( _SET_PATH, <(path)> )
#command SET PATH TO                  => Set( _SET_PATH, "" )
#command SET ECHO <*x*>               =>
#command SET HEADING <*x*>            =>
#command SET MENU <*x*>               =>
#command SET STATUS <*x*>             =>
#command SET STEP <*x*>               =>
#command SET SAFETY <*x*>             =>
#command SET TALK <*x*>               =>
#command SET PROCEDURE TO             =>
#command SET PROCEDURE TO <f>         =>
#command CLOSE PROCEDURE              =>
#command SET INSERT <x:ON,OFF,&>      => Set( _SET_INSERT, <(x)> )
#command SET INSERT (<x>)             => Set( _SET_INSERT, <x> )
#command SET EXIT <x:ON,OFF,&>        => Set( _SET_EXIT, <(x)> )
#command SET EXIT (<x>)               => Set( _SET_EXIT, <x> )
#command SET CANCEL <x:ON,OFF,&>      => Set( _SET_CANCEL, <(x)> )
#command SET CANCEL (<x>)             => Set( _SET_CANCEL, <x> )
#command SET DEBUG <x:ON,OFF,&>       => Set( _SET_DEBUG, <(x)> )
#command SET DEBUG (<x>)              => Set( _SET_DEBUG, <x> )
#command SET SCROLLBREAK <x:ON,OFF,&> => Set( _SET_SCROLLBREAK, <(x)> )
#command SET SCROLLBREAK (<x>)        => Set( _SET_SCROLLBREAK, <x> )
#command SET MCENTER <x:ON,OFF,&>     => Set( _SET_MCENTER, <(x)> )
#command SET MCENTER (<x>)            => Set( _SET_MCENTER, <x> )
#command SET EXTRA <x:ON,OFF,&>       => Set( _SET_EXTRA, <(x)> )
#command SET EXTRA (<x>)              => Set( _SET_EXTRA, <x> )
#command SET EXTRA TO                 => Set( _SET_EXTRAFILE, "" )
#command SET EXTRA TO <(file)> [<add: ADDITIVE>] => ;
         Set( _SET_EXTRAFILE, <(file)>, <.add.> )
#command SET STRICTREAD <x:ON,OFF,&>  => Set( _SET_STRICTREAD, <(x)> )
#command SET STRICTREAD (<x>)         => Set( _SET_STRICTREAD, <x> )
#command SET OPTIMIZE <x:ON,OFF,&>    => Set( _SET_OPTIMIZE, <(x)> )
#command SET OPTIMIZE (<x>)           => Set( _SET_OPTIMIZE, <x> )
#command SET AUTOSHARE TO             => Set( _SET_AUTOSHARE, 0 )
#command SET AUTOSHARE TO <x>         => Set( _SET_AUTOSHARE, <x> )
#command SET VIDEOMODE TO <x>         => Set( _SET_VIDEOMODE, <x> )
#command SET HARDCOMMIT <x:ON,OFF,&>  => Set( _SET_HARDCOMMIT, <(x)> )
#command SET HARDCOMMIT (<x>)         => Set( _SET_HARDCOMMIT, <x> )
#command SET FILECASE <x:LOWER,UPPER,MIXED> => Set( _SET_FILECASE, <(x)> )
#command SET FILECASE (<x>)           => Set( _SET_FILECASE, <x> )
#command SET DIRCASE <x:LOWER,UPPER,MIXED>  => Set( _SET_DIRCASE, <(x)> )
#command SET DIRCASE (<x>)            => Set( _SET_DIRCASE, <x> )
#command SET DIRSEPARATOR TO <x>      => Set( _SET_DIRSEPARATOR, <x> )
#command SET DIRSEPARATOR <x>         => Set( _SET_DIRSEPARATOR, <x> )
#command SET EOL TO <x>               => Set( _SET_EOL, <x> )
#command SET TRIMFILENAME <x:ON,OFF,&> => Set( _SET_TRIMFILENAME, <(x)> )
#command SET TRIMFILENAME (<x>)       => Set( _SET_TRIMFILENAME, <x> )
#command SET DEFEXTENSIONS <x:ON,OFF,&> => Set( _SET_DEFEXTENSIONS, <(x)> )
#command SET DEFEXTENSIONS (<x>)      => Set( _SET_DEFEXTENSIONS, <x> )
#command SET CODEPAGE TO <x>          => Set( _SET_CODEPAGE, <x> )
#command SET CODEPAGE TO              => Set( _SET_CODEPAGE, "EN" )
#command SET LANGUAGE TO <x>          => Set( _SET_LANGUAGE, <x> )
#command SET ERRORLOG TO [<(x)>] [<add: ADDITIVE>] => Set( _SET_ERRORLOG, <(x)>, <.add.> )
#command SET ERRORLOOP TO <x>         => Set( _SET_ERRORLOOP, <x> )
#command SET OUTPUT SAFETY <x:ON,OFF,&> => Set( _SET_OUTPUTSAFETY, <(x)> )
#command SET OUTPUT SAFETY (<x>)      => Set( _SET_OUTPUTSAFETY, <x> )
#command SET BACKGROUND TASKS <x:ON,OFF,&> => Set( _SET_BACKGROUNDTASKS, <(x)> )
#command SET BACKGROUND TASKS (<x>)   => Set( _SET_BACKGROUNDTASKS, <x> )
#command SET BACKGROUNDTICK <x>       => Set( _SET_BACKGROUNDTICK, <x> )
#command SET MACRO BLOCK VARS <x:ON,OFF,&> => Set( _SET_MACROBLOCKVARS, <(x)> )
#command SET MACRO BLOCK VARS (<x>)   => Set( _SET_MACROBLOCKVARS, <x> )
#command SET TRACE <x:ON,OFF,&>       => Set( _SET_TRACE, <(x)> )
#command SET TRACE (<x>)              => Set( _SET_TRACE, <x> )
#command SET TRACE TO <x>             => Set( _SET_TRACEFILE, <x> )
#command SET TRACESTACK <x:NONE,CURRENT,ALL> => Set( _SET_TRACESTACK, <(x)> )
#command SET WORKAREAS SHARED         => Set( _SET_WORKAREAS_SHARED, .T. )
#command SET WORKAREAS PRIVATE        => Set( _SET_WORKAREAS_SHARED, .F. )

/* Memory variables (memvars.c) */
#command CLEAR MEMORY                 => __MVClear()
#command RELEASE <v,...>              => __MVXRelease( <"v"> )
#command RELEASE ALL                  => __MVRelease( "*", .T. )
#command RELEASE ALL LIKE <p>         => __MVRelease( #<p>, .T. )
#command RELEASE ALL EXCEPT <p>       => __MVRelease( #<p>, .F. )
#command RESTORE [FROM <(f)>] [<a: ADDITIVE>] [<b: EXTENDED>] => ;
         __MVRestore( <(f)>, <.a.>, <.b.> )
#command SAVE TO <(f)> ALL LIKE <(p)> [<b: EXTENDED>] => __MVSave( <(f)>, <(p)>, .T., <.b.> )
#command SAVE TO <(f)> [<b: EXTENDED>] ALL LIKE <(p)> => __MVSave( <(f)>, <(p)>, .T., <.b.> )
#command SAVE ALL LIKE <(p)> TO <(f)> [<b: EXTENDED>] => __MVSave( <(f)>, <(p)>, .T., <.b.> )
#command SAVE ALL EXCEPT <(p)> TO <(f)> [<b: EXTENDED>] => __MVSave( <(f)>, <(p)>, .F., <.b.> )
#command SAVE TO <(f)> [<b: EXTENDED>] ALL EXCEPT <(p)> => __MVSave( <(f)>, <(p)>, .F., <.b.> )
#command SAVE [TO <(f)>] [ALL] [<b: EXTENDED>] => __MVSave( <(f)>, "*", .T., <.b.> )
#command CLEAR ALL                    => CLOSE DATABASES ; CLOSE FORMAT ;;
                                         CLEAR MEMORY ; CLEAR GETS ;;
                                         SET ALTERNATE OFF ; SET ALTERNATE TO

/* Files and the operating system */
#command ERASE <(f)>                  => FErase( <(f)> )
#command DELETE FILE <(f)>            => FErase( <(f)> )
#command RENAME <(old)> TO <(new)>    => FRename( <(old)>, <(new)> )
#command COPY FILE <(src)> TO <(dst)> => __CopyFile( <(src)>, <(dst)> )
#command DIR [<(mask)>]               => __Dir( <(mask)> )
#command TYPE <(f)> [<prn: TO PRINTER>] [TO FILE <(dst)>] => ;
         __TypeFile( <(f)>, <.prn.> ) [ ; COPY FILE <(f)> TO <(dst)> ]
#command TYPE <(f)> [<prn: TO PRINTER>] => __TypeFile( <(f)>, <.prn.> )
#command RUN <*cmd*>                  => __Run( #<cmd> )
#command RUN ( <cmd> )                => __Run( <cmd> )
#command ! <*cmd*>                    => RUN <cmd>
#command RUN = <xpr>                  => ( run := <xpr> )
#command RUN := <xpr>                 => ( run := <xpr> )
#command DO <proc>.prg [WITH <p,...>] => DO <proc> [ WITH <p>]


/* Lists and the report and label forms (Clipper's frmrun.prg, lblrun.prg) */
#command LIST [<v,...>] [<off: OFF>] [<prn: TO PRINTER>] [TO FILE <(f)>] ;
              [FOR <for>] [WHILE <while>] [NEXT <next>] ;
              [RECORD <rec>] [<rest: REST>] [ALL] => ;
         __dbList( <.off.>, { <{v}> }, .T., ;
                   <{for}>, <{while}>, <next>, <rec>, <.rest.>, <.prn.>, <(f)> )
#command DISPLAY [<v,...>] [<off: OFF>] [<prn: TO PRINTER>] [TO FILE <(f)>] ;
                 [FOR <for>] [WHILE <while>] [NEXT <next>] ;
                 [RECORD <rec>] [<rest: REST>] [<all: ALL>] => ;
         __dbList( <.off.>, { <{v}> }, <.all.>, ;
                   <{for}>, <{while}>, <next>, <rec>, <.rest.>, <.prn.>, <(f)> )
#command REPORT FORM <frm> [HEADING <head>] [<plain: PLAIN>] [<noej: NOEJECT>] ;
                           [<sum: SUMMARY>] [<nocon: NOCONSOLE>] ;
                           [<prn: TO PRINTER>] [TO FILE <(f)>] ;
                           [FOR <for>] [WHILE <while>] [NEXT <next>] ;
                           [RECORD <rec>] [<rest: REST>] [ALL] => ;
         __ReportForm( <(frm)>, <.prn.>, <(f)>, <.nocon.>, ;
                       <{for}>, <{while}>, <next>, <rec>, <.rest.>, ;
                       <.plain.>, <head>, <.noej.>, <.sum.> )
#command LABEL FORM <lbl> [<smp: SAMPLE>] [<nocon: NOCONSOLE>] ;
                          [<prn: TO PRINTER>] [TO FILE <(f)>] ;
                          [FOR <for>] [WHILE <while>] [NEXT <next>] ;
                          [RECORD <rec>] [<rest: REST>] [ALL] => ;
         __LabelForm( <(lbl)>, <.prn.>, <(f)>, <.nocon.>, ;
                      <{for}>, <{while}>, <next>, <rec>, <.rest.>, <.smp.> )
