/*
 * dbu.prg - DBU, the table manager of rHarbour: the main program with the
 * menu.
 *
 *    dbu [table.dbf ...]
 *
 * Build:  rharbour build tools\dbu\dbu.hbp      makes tools\dbu\dbu.exe
 * Run:    rharbour run tools\dbu\dbu.hbp -- goods.dbf
 *
 * The sources are in UTF-8, the program works in the code page CS852
 * (see dbu.hbp and DBU_PAGE in dbu.ch). A table keeps its own code page.
 *
 * Modules: dbu.prg (start, menu), dbumenu.prg (menu and commands of a
 * table), dbutab.prg (open tables), dbubrw.prg (the browser, editing,
 * searching), dbuops.prg (structure, indexes, copies, import and export),
 * dbuui.prg (windows and dialogs), dbucore.prg (the work with data, no
 * screen; tested by tests/golden/dbu_core.prg). All but dbu.prg are used
 * by rTab (tools/rtab), too.
 */

#include "inkey.ch"
#include "setcurs.ch"
#include "button.ch"
#include "dbu.ch"

PROCEDURE Main( ... )

   LOCAL n, cFile, nKey, lMore := .T., aFiles := {}

   /* A file name may come in the code page of the system. */
   FOR n := 1 TO PCount()
      AAdd( aFiles, PValue( n ) )
   NEXT

   hb_SetCodepage( DBU_PAGE )
   SET DATE FORMAT TO "dd.mm.yyyy"
   SET EPOCH TO Year( Date() ) - 70
   SET DELETED OFF
   SET SCOREBOARD OFF
   SET CONFIRM ON
   SET CENTURY ON
   SET EVENTMASK TO INKEY_ALL
   SetCancel( .F. )
   SetCursor( SC_NONE )
   Desk()

   FOR EACH cFile IN aFiles
      IF DbuExt( cFile ) == ""
         cFile += ".dbf"
      ENDIF
      Guard( {|| OpenTable( cFile ) }, "Open a table" )
   NEXT

   DO WHILE lMore
      IF Len( Tables() ) == 0
         Welcome()
         nKey := WaitKey()
      ELSE
         nKey := BrowseTable( Table() )
      ENDIF
      Guard( {|| lMore := Command( nKey ) } )
   ENDDO

   CLOSE DATABASES
   SetColor( "W/N" )
   CLS
   SetCursor( SC_NORMAL )
   RETURN

/* The name of the program, for the log and the messages. */
FUNCTION AppName()

   RETURN "DBU"

/* .T. when the changes of a table are kept to be taken back. */
FUNCTION KeepsUndo()

   RETURN .F.

/* ------------------------------------------------------------------ */
/* Screen                                                              */
/* ------------------------------------------------------------------ */

PROCEDURE Desk()

   WSelect( 0 )
   DispBegin()
   SetColor( CLR_DESK )
   CLS
   TopMenu():Display()
   DispEnd()

   RETURN

STATIC PROCEDURE Welcome()

   LOCAL nRow := Int( MaxRow() / 2 ) - 3, cLine

   Desk()
   DispBox( 1, 0, MaxRow() - 1, MaxCol(), Replicate( Chr( 176 ), 9 ), CLR_DESK )
   FOR EACH cLine IN { "", "DBU - the table manager of rHarbour", "", "O     open a table", "N     new table", ;
      "F10   menu", "" }
      DispOutAt( nRow++, 22, PadC( iif( HB_EnumIndex() < 4, cLine, PadR( cLine, 22 ) ), 36 ), "N/W" )
   NEXT
   Status( "O open  N new  F1 help  F10 menu  Alt+X exit" )

   RETURN

/* ------------------------------------------------------------------ */
/* Menu                                                                */
/* ------------------------------------------------------------------ */

FUNCTION TopMenu()

   LOCAL oTop, oPop, hTab := Table()

   oTop := TopBar( 0, 0, MaxCol() )
   oTop:ColorSpec := CLR_MENU

   oPop := NewPopup( oTop, "&File" )
   Item( oPop, "&Open table...", CMD_OPEN, .T., "Opens another DBF table" )
   Item( oPop, "&New table...", CMD_NEW, .T., "Designs the structure and creates a table" )
   Item( oPop, "New table from &CSV...", CMD_CSVTABLE, .T., "Guesses the structure from a CSV file and loads it" )
   Item( oPop, MENU_SEPARATOR )
   Item( oPop, "Open &tables     F8", CMD_NEXT, Len( Tables() ) > 1, "Goes to another open table" )
   Item( oPop, "C&lose table", CMD_CLOSE, hTab != NIL, "Closes the current table" )
   Item( oPop, MENU_SEPARATOR )
   Item( oPop, "E&xit         Alt+X", CMD_QUIT, .T., "Ends DBU" )

   TablePopups( oTop, hTab )

   oPop := NewPopup( oTop, "&Help" )
   Item( oPop, "&Keys             F1", CMD_HELP, .T., "List of keys" )
   Item( oPop, "&Error log", CMD_LOG, .T., "What failed, when and why" )
   Item( oPop, "&About", CMD_ABOUT, .T., "Version of the program and folders" )

   RETURN oTop

/* ------------------------------------------------------------------ */
/* Commands                                                            */
/* ------------------------------------------------------------------ */

/* A key that the browser did not use. Returns .F. to end the program. */
STATIC FUNCTION Command( nKey )

   LOCAL hTab := Table(), lTab := hTab != NIL, nCmd := 0, nItem

   DO CASE
   CASE nKey == K_F1
      nCmd := CMD_HELP
   CASE nKey == K_ALT_X
      nCmd := CMD_QUIT
   CASE nKey == K_F10 .OR. nKey == K_ESC
      nCmd := RunMenu( 1, .F. )
   CASE nKey == K_LBUTTONDOWN .OR. nKey == K_LDBLCLK
      IF ( nItem := TopMenu():HitTest( MRow(), MCol() ) ) > 0
         nCmd := RunMenu( nItem, .T. )
      ENDIF
   CASE ( nItem := TopMenu():GetAccel( nKey ) ) > 0
      nCmd := RunMenu( nItem, .F. )
   CASE ! lTab
      DO CASE
      CASE nKey == Asc( "O" ) .OR. nKey == Asc( "o" ) .OR. nKey == K_ENTER
         nCmd := CMD_OPEN
      CASE nKey == Asc( "N" ) .OR. nKey == Asc( "n" )
         nCmd := CMD_NEW
      ENDCASE
   CASE nKey == K_F8
      nCmd := CMD_NEXT
   OTHERWISE
      nCmd := TableKey( nKey, hTab )
   ENDCASE

   IF nCmd == CMD_QUIT
      RETURN .F.
   ENDIF
   IF nCmd > 0
      IF lTab
         dbSelectArea( hTab[ "alias" ] )
      ENDIF
      Guard( {|| RunCommand( nCmd, hTab ) }, CommandName( nCmd ) )
      SetCursor( SC_NONE )
   ENDIF

   RETURN .T.

STATIC PROCEDURE RunCommand( nCmd, hTab )

   LOCAL cFile

   SWITCH nCmd
   CASE CMD_OPEN
      cFile := ChooseFile( "Open a table", { ".dbf" }, iif( hTab == NIL, "", DbuPath( hTab[ "file" ] ) ) )
      IF cFile != NIL
         OpenTable( cFile )
      ENDIF
      EXIT
   CASE CMD_NEW
      NewTable()
      EXIT
   CASE CMD_CSVTABLE
      TableFromCsv()
      EXIT
   CASE CMD_NEXT
      NextTable()
      EXIT
   CASE CMD_CLOSE
      CloseTable()
      EXIT
   CASE CMD_HELP
      Help()
      EXIT
   CASE CMD_LOG
      ShowLog()
      EXIT
   CASE CMD_ABOUT
      Message( "DBU - the table manager of rHarbour;" + Version() + ";Folder: " + ProgramFolder() )
      EXIT
   DEFAULT
      TableCommand( nCmd, hTab )
   END

   RETURN

STATIC FUNCTION ProgramFolder()

   RETURN Right( hb_DirBase(), 60 )

STATIC PROCEDURE Help()

   ShowText( "Keys of DBU", { ;
      "Arrows, PgUp, PgDn   move in records and columns", ;
      "Ctrl+PgUp, Ctrl+PgDn first and last record", ;
      "Home, End            first and last column on the screen", ;
      "Ctrl+Home, Ctrl+End  first and last column of the table", ;
      "Enter or a letter    edits the cell, Esc cancels it", ;
      "", ;
      "Ins                  adds a record", ;
      "Del                  marks a record as deleted, or recalls it", ;
      "F2                   find", ;
      "F3                   find next", ;
      "F4                   order by an index", ;
      "F5                   record card (fields one below another)", ;
      "F6                   filter by a condition", ;
      "F7                   structure of the table", ;
      "F8                   another open table", ;
      "F9                   go to a record by its number", ;
      "F10, Esc, Alt+letter menu", ;
      "Alt+X                exit", ;
      "", ;
      "In a memo:           F2 or Ctrl+W saves, Esc goes back", ;
      "In expressions:      F2 inserts the name of a field", ;
      "Mouse:               click selects, double click edits, wheel scrolls", ;
      "", ;
      "Conditions and expressions are written as in a program, for example:", ;
      "   PRICE > 100 .AND. ! Empty( NAME )", ;
      '   "water" $ Lower( NAME )', ;
      '   CHANGED >= CToD( "01.01.2026" )' } )

   RETURN
