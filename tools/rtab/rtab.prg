/*
 * rtab.prg - rTab, the table manager of rHarbour with more tables on the
 * screen, relations, chosen columns and saved views.
 *
 *    rtab [table.dbf | view.rtv ...]
 *    rtab [-l log] -b script.rts [parameters]     without a screen
 *    rtab [-l log] -c command [-c command ...]
 *
 * Build:  rharbour build tools\rtab\rtab.hbp      makes tools\rtab\rtab.exe
 * Run:    rharbour run tools\rtab\rtab.hbp -- goods.dbf moves.dbf
 *
 * Modules: rtab.prg (start, menu, the tables on the screen), rtabdlg.prg
 * (columns, relations, opening and saving views), rtabview.prg (layout and
 * view files without a screen), rtabana.prg (windows with duplicates and
 * values), rtabstat.prg (their computing), rtabcmd.prg (commands as texts),
 * rtabcon.prg (the command line and scripts), rtabout.prg (Excel, HTML,
 * JSON and SQL), rtabprn.prg (print and PDF), rtabexp.prg (the windows for
 * both). The work with one table is in tools/dbu,
 * shared with DBU.
 */

#include "inkey.ch"
#include "setcurs.ch"
#include "button.ch"
#include "dbu.ch"

#define CMD_VIEWOPEN   81
#define CMD_VIEWSAVE   82
#define CMD_COLUMNS    83
#define CMD_RELATIONS  84
#define CMD_NEXTPANE   85
#define CMD_ZOOM       86
#define CMD_HIDEPANE   87
#define CMD_AUTO       88
#define CMD_ROWS       89
#define CMD_COLS       90
#define CMD_DUPLICATES 91
#define CMD_VALUES     92
#define CMD_STATISTICS 93
#define CMD_CONSOLE    94
#define CMD_SCRIPT     95
#define CMD_EXPORT     96
#define CMD_PRINT      97

/* The layout ("auto", "rows", "cols"); .T. when the current table has the
   whole screen; .T. when all tables must be drawn again. */
STATIC s_cLayout := "auto", s_lZoom := .F., s_lPaint := .T.

PROCEDURE Main( ... )

   LOCAL n, cFile, nKey, lMore := .T., aFiles := {}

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
   IF IsBatch( aFiles )
      ErrorLevel( RunBatch( aFiles ) )
      RETURN
   ENDIF
   SET EVENTMASK TO INKEY_ALL
   SetCancel( .F. )
   SetCursor( SC_NONE )
   Desk()

   FOR EACH cFile IN aFiles
      IF Lower( DbuExt( cFile ) ) == ".rtv"
         Guard( {|| LoadView( cFile ) }, "Open a view" )
      ELSE
         IF DbuExt( cFile ) == ""
            cFile += ".dbf"
         ENDIF
         Guard( {|| OpenTable( cFile ) }, "Open a table" )
      ENDIF
   NEXT

   DO WHILE lMore
      nKey := 0
      IF Len( Tables() ) == 0
         Welcome()
         nKey := WaitKey()
      ELSEIF ! Guard( {|| nKey := Browse() }, "Show the table " + Table()[ "alias" ] )
         Repair( Table() )
      ENDIF
      Guard( {|| lMore := Command( nKey ) } )
   ENDDO

   CLOSE DATABASES
   SetColor( "W/N" )
   CLS
   SetCursor( SC_NORMAL )
   RETURN

/* A table cannot be shown: takes away what may be the reason. */
STATIC PROCEDURE Repair( hTab )

   s_lPaint := .T.
   IF ! Empty( hTab[ "filter" ] ) .OR. hTab[ "columns" ] != NIL .OR. ! Empty( hTab[ "relations" ] )
      dbSelectArea( hTab[ "alias" ] )
      dbClearFilter()
      hTab[ "filter" ] := ""
      hTab[ "columns" ] := NIL
      hTab[ "relations" ] := {}
      hTab[ "brw" ] := NIL
      ConnectTables()
      dbGoTop()
   ELSE
      CloseTable()
   ENDIF

   RETURN

/* The name of the program, for the log and the messages. */
FUNCTION AppName()

   RETURN "rTab"

/* .T. when the changes of a table are kept to be taken back. */
FUNCTION KeepsUndo()

   RETURN ! Quiet()

/* ------------------------------------------------------------------ */
/* Screen                                                              */
/* ------------------------------------------------------------------ */

PROCEDURE Desk()

   IF Quiet()
      RETURN
   ENDIF
   WSelect( 0 )
   DispBegin()
   SetColor( CLR_DESK )
   CLS
   TopMenu():Display()
   DispEnd()
   s_lPaint := .T.

   RETURN

STATIC PROCEDURE Welcome()

   LOCAL nRow := Int( MaxRow() / 2 ) - 4, cLine

   Desk()
   DispBox( 1, 0, MaxRow() - 1, MaxCol(), Replicate( Chr( 176 ), 9 ), CLR_DESK )
   FOR EACH cLine IN { "", "rTab - the table manager of rHarbour", "", "O     open a table", "V     open a view", ;
      "N     new table", "F10   menu", "" }
      DispOutAt( nRow++, 22, PadC( iif( HB_EnumIndex() < 4, cLine, PadR( cLine, 22 ) ), 36 ), "N/W" )
   NEXT
   Status( "O open  V view  N new  F1 help  F10 menu  Alt+X exit" )

   RETURN

/* The tables on the screen, in the order of opening; the current one is
   always among them. */
STATIC FUNCTION Shown()

   LOCAL aShown := {}, hTab, hNow := Table(), nMax

   IF s_lZoom
      RETURN { hNow }
   ENDIF
   hNow[ "show" ] := .T.
   AEval( Tables(), {| h | iif( h[ "show" ], AAdd( aShown, h ), NIL ) } )
   nMax := Len( RtLayout( Len( aShown ), s_cLayout, 1, 0, MaxRow() - 1 - ConsoleRows(), MaxCol() ) )
   DO WHILE Len( aShown ) > nMax
      /* Too many: without the first one that is not current. */
      hTab := iif( aShown[ 1 ][ "alias" ] == hNow[ "alias" ], 2, 1 )
      hb_ADel( aShown, hTab, .T. )
   ENDDO

   RETURN aShown

STATIC PROCEDURE PaintAll()

   LOCAL aShown := Shown(), aPanes := RtLayout( Len( aShown ), s_cLayout, 1, 0, MaxRow() - 1 - ConsoleRows(), MaxCol() ), hTab, n, hNow := Table()
   LOCAL aRecords := {}, aDone := {}, aOld := {}, cAlias, aWas

   WSelect( 0 )
   /* Drawing a table moves the tables related to it. */
   FOR EACH hTab IN Tables()
      AAdd( aRecords, ( hTab[ "alias" ] )->( iif( Eof(), 0, RecNo() ) ) )
      AAdd( aOld, hTab[ "pane" ] )
      hTab[ "pane" ] := NIL
   NEXT
   DispBegin()
   FOR n := 1 TO Len( aShown )
      aShown[ n ][ "pane" ] := aPanes[ n ]
      cAlias := aShown[ n ][ "alias" ]
      aWas := aOld[ AScan( Tables(), {| h | h[ "alias" ] == cAlias } ) ]
      IF aShown[ n ][ "brw" ] != NIL .AND. aWas != NIL .AND. hb_jsonEncode( aWas ) == hb_jsonEncode( aPanes[ n ] )
         /* The same place: the current row stays where it was. */
         aShown[ n ][ "brw" ]:invalidate()
      ELSE
         aShown[ n ][ "brw" ] := NIL
      ENDIF
      IF aPanes[ n ][ 2 ] > 0
         DispBox( aPanes[ n ][ 1 ], aPanes[ n ][ 2 ] - 1, aPanes[ n ][ 3 ], aPanes[ n ][ 2 ] - 1, Replicate( Chr( 179 ), 9 ), "W/B" )
      ENDIF
   NEXT
   FOR EACH hTab IN Tables()
      PaintTree( hTab, aShown, aRecords, aDone )
   NEXT
   FOR EACH hTab IN Tables()
      hTab[ "synced" ] := ( hTab[ "alias" ] )->( RecNo() )
      hTab[ "changed" ] := .F.
   NEXT
   dbSelectArea( hNow[ "alias" ] )
   DispEnd()
   s_lPaint := .F.

   RETURN

/* Draws what is above the command line. */
STATIC PROCEDURE PaintAbove()

   IF Table() == NIL
      Desk()
   ELSE
      Desk()
      IF ! Guard( {|| PaintAll() }, "Show the table " + Table()[ "alias" ] )
         Repair( Table() )
      ENDIF
   ENDIF

   RETURN

/* Draws a table after all the tables that lead to it. */
STATIC PROCEDURE PaintTree( hTab, aShown, aRecords, aDone )

   LOCAL hFrom, cAlias := hTab[ "alias" ], nRec

   IF AScan( aDone, {| c | c == cAlias } ) > 0
      RETURN
   ENDIF
   AAdd( aDone, cAlias )
   FOR EACH hFrom IN Tables()
      IF AScan( hFrom[ "relations" ], {| h | h[ "into" ] == cAlias } ) > 0
         PaintTree( hFrom, aShown, aRecords, aDone )
      ENDIF
   NEXT
   nRec := aRecords[ AScan( Tables(), {| h | h[ "alias" ] == cAlias } ) ]
   IF nRec > 0
      ( cAlias )->( dbGoto( nRec ) )
   ENDIF
   IF AScan( aShown, {| h | h[ "alias" ] == cAlias } ) > 0
      ShowPane( hTab )
   ENDIF

   RETURN

/* Works in the current table until a key for a command. */
STATIC FUNCTION Browse()

   IF s_lPaint
      PaintAll()
   ENDIF

   RETURN BrowseTable( Table(), {|| Follow( Table() ) }, .T. )

/* After each step in the current table: draws the tables that depend on
   it. Returns .T. when the current one was drawn again, too. */
STATIC FUNCTION Follow( hTab )

   LOCAL nWin

   IF hTab[ "changed" ]
      nWin := AScan( Tables(), {| h | h[ "pane" ] != NIL .AND. ! h[ "alias" ] == hTab[ "alias" ] } )
      hTab[ "changed" ] := .F.
      IF nWin > 0
         /* The browsers stay, only the records are read again. */
         PaintAll()
         RETURN .T.
      ENDIF
   ENDIF
   FollowFrom( hTab )
   dbSelectArea( hTab[ "alias" ] )

   RETURN .F.

STATIC PROCEDURE FollowFrom( hTab )

   LOCAL nRec := ( hTab[ "alias" ] )->( RecNo() ), hRel, hInto

   IF ! Empty( hTab[ "relations" ] ) .AND. ( hTab[ "synced" ] == NIL .OR. hTab[ "synced" ] != nRec )
      DispBegin()
      FOR EACH hRel IN hTab[ "relations" ]
         hInto := TableByAlias( hRel[ "into" ] )
         IF hInto != NIL
            IF hInto[ "pane" ] != NIL
               ShowPane( hInto )
            ENDIF
            hInto[ "synced" ] := NIL
            FollowFrom( hInto )
         ENDIF
      NEXT
      DispEnd()
   ENDIF
   hTab[ "synced" ] := nRec

   RETURN

/* Goes to the next or the previous table on the screen. */
STATIC PROCEDURE NextPane( nStep )

   LOCAL aShown, n, cAlias := Table()[ "alias" ]

   IF s_lZoom
      TableNumber( ( TableNumber() + nStep - 1 + Len( Tables() ) ) % Len( Tables() ) + 1 )
      s_lPaint := .T.
      RETURN
   ENDIF
   aShown := Shown()
   n := AScan( aShown, {| h | h[ "alias" ] == cAlias } )
   Activate( aShown[ ( n + nStep - 1 + Len( aShown ) ) % Len( aShown ) + 1 ] )

   RETURN

/* Makes a table on the screen the current one. */
STATIC PROCEDURE Activate( hTab )

   LOCAL cAlias := hTab[ "alias" ], hOld := Table(), nRec

   IF hOld[ "alias" ] == cAlias
      RETURN
   ENDIF
   TableNumber( AScan( Tables(), {| h | h[ "alias" ] == cAlias } ) )
   IF hOld[ "brw" ] == NIL .OR. hTab[ "brw" ] == NIL
      s_lPaint := .T.
   ELSE
      /* Drawing the old one does not move it, nor the related tables. */
      nRec := ( cAlias )->( RecNo() )
      LeavePane( hOld )
      ( cAlias )->( dbGoto( nRec ) )
   ENDIF

   RETURN

/* The table under the mouse, or NIL. */
STATIC FUNCTION PaneAt( nRow, nCol )

   LOCAL n := AScan( Tables(), {| h | h[ "pane" ] != NIL .AND. nRow >= h[ "pane" ][ 1 ] .AND. nRow <= h[ "pane" ][ 3 ] .AND. ;
      nCol >= h[ "pane" ][ 2 ] .AND. nCol <= h[ "pane" ][ 4 ] } )

   RETURN iif( n == 0, NIL, Tables()[ n ] )

/* The state for a view file, and back from it. */
FUNCTION ScreenState( hNew )

   IF hNew != NIL
      s_cLayout := hNew[ "layout" ]
      s_lZoom := hNew[ "zoom" ]
      s_lPaint := .T.
   ENDIF

   RETURN { "layout" => s_cLayout, "zoom" => s_lZoom, "current" => TableNumber(), "deleted" => Set( _SET_DELETED ) }

/* ------------------------------------------------------------------ */
/* Menu                                                                */
/* ------------------------------------------------------------------ */

FUNCTION TopMenu()

   LOCAL oTop, oPop, hTab := Table(), lTab := hTab != NIL

   oTop := TopBar( 0, 0, MaxCol() )
   oTop:ColorSpec := CLR_MENU

   oPop := NewPopup( oTop, "&File" )
   Item( oPop, "&Open table...", CMD_OPEN, .T., "Opens another DBF table" )
   Item( oPop, "&New table...", CMD_NEW, .T., "Designs the structure and creates a table" )
   Item( oPop, "New table from &CSV...", CMD_CSVTABLE, .T., "Guesses the structure from a CSV file and loads it" )
   Item( oPop, MENU_SEPARATOR )
   Item( oPop, "Open &view...", CMD_VIEWOPEN, .T., "Opens a saved set of tables with relations, filters and columns" )
   Item( oPop, "&Save view...", CMD_VIEWSAVE, lTab, "Saves the open tables, relations, filters, columns and layout" )
   Item( oPop, MENU_SEPARATOR )
   Item( oPop, "Open &tables     F8", CMD_NEXT, Len( Tables() ) > 1, "Goes to another open table" )
   Item( oPop, "C&lose table", CMD_CLOSE, lTab, "Closes the current table" )
   Item( oPop, MENU_SEPARATOR )
   Item( oPop, "E&xit         Alt+X", CMD_QUIT, .T., "Ends rTab" )

   TablePopups( oTop, hTab )
   /* The last one of them is Data. */
   oPop := oTop:GetItem( oTop:ItemCount ):Data
   Item( oPop, MENU_SEPARATOR )
   Item( oPop, "Export to &XLSX, HTML, JSON, SQL...", CMD_EXPORT, lTab, "Writes the shown records and columns to a file" )
   Item( oPop, "&Print and PDF...  Ctrl+P", CMD_PRINT, lTab, "Prints the shown records, also with groups and totals" )

   oPop := NewPopup( oTop, "&View" )
   Item( oPop, "&Columns...", CMD_COLUMNS, lTab, "Chooses the columns, their order and calculations" )
   Item( oPop, "&Relations...", CMD_RELATIONS, lTab, "Connects the table with another one by an expression" )
   Item( oPop, MENU_SEPARATOR )
   Item( oPop, "&Next table         Tab", CMD_NEXTPANE, Len( Tables() ) > 1, "Goes to the next table on the screen" )
   Item( oPop, "&Full screen        F12", CMD_ZOOM, lTab, "Enlarges the table to the whole screen, or puts it back", s_lZoom )
   Item( oPop, "&Hide table", CMD_HIDEPANE, Len( Tables() ) > 1 .AND. ! s_lZoom, "The table stays open, F8 brings it back" )
   Item( oPop, MENU_SEPARATOR )
   Item( oPop, "Arrange &automatically", CMD_AUTO, lTab, "Divides the screen by the number of tables", s_cLayout == "auto" )
   Item( oPop, "Arrange &one below another", CMD_ROWS, lTab, "Every table has the full width", s_cLayout == "rows" )
   Item( oPop, "Arrange &side by side", CMD_COLS, lTab, "Every table has the full height", s_cLayout == "cols" )

   oPop := NewPopup( oTop, "&Analysis" )
   Item( oPop, "&Duplicates...", CMD_DUPLICATES, lTab, "Finds records with the same values of the chosen fields" )
   Item( oPop, "Value &frequencies...", CMD_VALUES, lTab, "Which values are in the column and how many times" )
   Item( oPop, "Column &statistics...", CMD_STATISTICS, lTab, "Median, average, deviation, empty and different values" )
   Item( oPop, MENU_SEPARATOR )
   Item( oPop, "&Command line      F11", CMD_CONSOLE, .T., "Commands as in FoxPro: LIST, REPLACE, COUNT and others" )
   Item( oPop, "&Run script...", CMD_SCRIPT, .T., "Runs the commands of an .rts file" )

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

   LOCAL hTab := Table(), nCmd := 0, nItem, hAt, lMore := .T.

   DO CASE
   CASE nKey == K_F1
      nCmd := CMD_HELP
   CASE nKey == K_ALT_X
      nCmd := CMD_QUIT
   CASE nKey == K_F11 .OR. nKey == K_CTRL_F2
      nCmd := CMD_CONSOLE
   CASE nKey == K_F10 .OR. nKey == K_ESC
      nCmd := RunMenu( 1, .F. )
   CASE nKey == K_LBUTTONDOWN .OR. nKey == K_LDBLCLK
      IF ( nItem := TopMenu():HitTest( MRow(), MCol() ) ) > 0
         nCmd := RunMenu( nItem, .T. )
      ELSEIF hTab != NIL .AND. ( hAt := PaneAt( MRow(), MCol() ) ) != NIL .AND. ! hAt[ "alias" ] == hTab[ "alias" ]
         Activate( hAt )
         IF MRow() > hAt[ "pane" ][ 1 ]
            /* The click selects the cell there, too. */
            hb_KeyPut( K_LBUTTONDOWN )
         ENDIF
      ENDIF
   CASE ( nItem := TopMenu():GetAccel( nKey ) ) > 0
      nCmd := RunMenu( nItem, .F. )
   CASE hTab == NIL
      DO CASE
      CASE nKey == Asc( "O" ) .OR. nKey == Asc( "o" ) .OR. nKey == K_ENTER
         nCmd := CMD_OPEN
      CASE nKey == Asc( "P" ) .OR. nKey == Asc( "p" )
         nCmd := CMD_VIEWOPEN
      CASE nKey == Asc( "N" ) .OR. nKey == Asc( "n" )
         nCmd := CMD_NEW
      ENDCASE
   CASE nKey == K_TAB
      nCmd := CMD_NEXTPANE
   CASE nKey == K_SH_TAB
      NextPane( -1 )
   CASE nKey == K_F8
      nCmd := CMD_NEXT
   CASE nKey == K_CTRL_P
      nCmd := CMD_PRINT
   CASE nKey == K_F12
      nCmd := CMD_ZOOM
   OTHERWISE
      nCmd := TableKey( nKey, hTab )
   ENDCASE

   IF nCmd == CMD_QUIT
      RETURN .F.
   ENDIF
   IF nCmd > 0
      IF hTab != NIL
         dbSelectArea( hTab[ "alias" ] )
      ENDIF
      IF nCmd != CMD_NEXTPANE
         s_lPaint := .T.
      ENDIF
      IF nCmd == CMD_CONSOLE .OR. nCmd == CMD_SCRIPT
         Guard( {|| lMore := RunConsole( nCmd == CMD_SCRIPT, hTab ) }, CommandName( nCmd ) )
      ELSE
         Guard( {|| RunCommand( nCmd, hTab ) }, CommandName( nCmd ) )
      ENDIF
      SetCursor( SC_NONE )
   ENDIF

   RETURN lMore

/* The command line; a script chosen from a list is its first command. */
STATIC FUNCTION RunConsole( lScript, hTab )

   LOCAL cFile

   IF lScript
      cFile := ChooseFile( "Run a script", { ".rts" }, iif( hTab == NIL, "", DbuPath( hTab[ "file" ] ) ) )
      IF cFile == NIL
         RETURN .T.
      ENDIF
      cFile := 'DO "' + cFile + '"'
   ENDIF

   RETURN Console( {|| PaintAbove() }, cFile )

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
   CASE CMD_VIEWOPEN
      cFile := ChooseFile( "Open a view", { ".rtv" }, iif( hTab == NIL, "", DbuPath( hTab[ "file" ] ) ) )
      IF cFile != NIL
         LoadView( cFile )
      ENDIF
      EXIT
   CASE CMD_VIEWSAVE
      SaveView( hTab )
      EXIT
   CASE CMD_NEXT
      NextTable()
      EXIT
   CASE CMD_CLOSE
      CloseTable()
      EXIT
   CASE CMD_COLUMNS
      EditColumns( hTab )
      EXIT
   CASE CMD_RELATIONS
      EditRelations( hTab )
      EXIT
   CASE CMD_NEXTPANE
      NextPane( 1 )
      EXIT
   CASE CMD_ZOOM
      s_lZoom := ! s_lZoom
      EXIT
   CASE CMD_HIDEPANE
      HideTable( hTab )
      EXIT
   CASE CMD_AUTO
      s_cLayout := "auto"
      EXIT
   CASE CMD_ROWS
      s_cLayout := "rows"
      EXIT
   CASE CMD_COLS
      s_cLayout := "cols"
      EXIT
   CASE CMD_EXPORT
      ExportTable( hTab )
      EXIT
   CASE CMD_PRINT
      PrintTable( hTab )
      EXIT
   CASE CMD_DUPLICATES
      Duplicates( hTab )
      EXIT
   CASE CMD_VALUES
      ColumnValues( hTab )
      EXIT
   CASE CMD_STATISTICS
      ColumnStatistics( hTab )
      EXIT
   CASE CMD_HELP
      Help()
      EXIT
   CASE CMD_LOG
      ShowLog()
      EXIT
   CASE CMD_ABOUT
      Message( "rTab - the table manager of rHarbour;" + Version() + ";Folder: " + Right( hb_DirBase(), 60 ) )
      EXIT
   DEFAULT
      TableCommand( nCmd, hTab )
   END

   RETURN

STATIC PROCEDURE HideTable( hTab )

   LOCAL n

   hTab[ "show" ] := .F.
   n := AScan( Tables(), {| h | h[ "show" ] } )
   IF n == 0
      n := TableNumber() % Len( Tables() ) + 1
   ENDIF
   TableNumber( n )

   RETURN

STATIC PROCEDURE Help()

   ShowText( "Keys of rTab", { ;
      "Tab, Shift+Tab       next and previous table on the screen", ;
      "F12                  the table on the whole screen and back", ;
      "F8                   another open table, also a hidden one", ;
      "", ;
      "Arrows, PgUp, PgDn   move in records and columns", ;
      "Ctrl+PgUp, Ctrl+PgDn first and last record", ;
      "Home, End            first and last column on the screen", ;
      "Ctrl+Home, Ctrl+End  first and last column of the table", ;
      "Enter or a letter    edits the cell, Esc cancels it", ;
      "", ;
      "Ins                  adds a record; fills the key under a relation", ;
      "Del                  marks a record as deleted, or recalls it", ;
      "F2                   find", ;
      "F3                   find next", ;
      "F4                   order by an index", ;
      "F5                   record card (fields one below another)", ;
      "F6                   filter by a condition", ;
      "F7                   structure of the table", ;
      "F9                   go to a record by its number", ;
      "Ctrl+U, Ctrl+Y       undo the last change, redo it", ;
      "Ctrl+P               print to a printer or to a PDF", ;
      "F11, Ctrl+F2         command line", ;
      "F10, Esc, Alt+letter menu", ;
      "Alt+X                exit", ;
      "", ;
      "In a memo:           F2 or Ctrl+W saves, Esc goes back", ;
      "In expressions:      F2 inserts the name of a field", ;
      "Mouse:               click selects, also in another table, double click", ;
      "                     edits, wheel scrolls", ;
      "", ;
      "Conditions and expressions are written as in a program, for example:", ;
      "   PRICE > 100 .AND. ! Empty( NAME )", ;
      '   "water" $ Lower( NAME )', ;
      '   CHANGED >= CToD( "01.01.2026" )', ;
      "   GOODS->NAME            a field of another open table" } )

   RETURN
