/*
 * ftmenuto.ch – @ ... PROMPT and MENU TO of the Nanforum library: menus
 * with colors, hot keys and arrows that lead where the program says.
 *
 * Include it to replace the commands of Clipper. A menu of FT_Prompt()
 * and FT_MenuTo() may be opened from the EXECUTE block of another one.
 */

#ifndef FTMENUTO_CH_
#define FTMENUTO_CH_

#xcommand @ <row>, <col> PROMPT <prompt> [COLOR <color>] [MESSAGE <msg>] ;
      [MSGROW <msgrow>] [MSGCOL <msgcol>] [MSGCOLOR <msgcolor>] ;
      [TRIGGER <trigger>] [TRIGGERCOLOR <trigcolor>] [HOME <home>] [END <end>] ;
      [UP <up>] [DOWN <down>] [LEFT <left>] [RIGHT <right>] [EXECUTE <block>] ;
   => FT_Prompt( <row>, <col>, <prompt>, <color>, <msgrow>, <msgcol>, <msg>, ;
      <msgcolor>, <trigger>, <trigcolor>, <home>, <end>, <up>, <down>, ;
      <left>, <right>, <block> )

#xcommand MENU TO <v> [<cold: COLD>] ;
   => <v> := FT_MenuTo( {| _1 | iif( _1 == NIL, <v>, <v> := _1 ) }, #<v>, <.cold.> )

#endif
