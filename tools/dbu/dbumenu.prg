/*
 * dbumenu.prg - the table managers DBU and rTab: the part of the menu, the
 * keys and the commands that work with the current table. The program itself
 * (dbu.prg, rtab.prg) has TopMenu(), Desk() and its own commands.
 */

#include "inkey.ch"
#include "button.ch"
#include "dbu.ch"

/* Adds the popups for the records, the structure, the indexes and the data
   of a table; hTab is NIL when none is open. */
PROCEDURE TablePopups( oTop, hTab )

   LOCAL oPop, lTab := hTab != NIL, lIndex := .F., lFilter := .F.

   IF lTab
      dbSelectArea( hTab[ "alias" ] )
      lIndex := OrdCount() > 0
      lFilter := ! Empty( hTab[ "filter" ] )
   ENDIF

   oPop := NewPopup( oTop, "&Records" )
   Item( oPop, "&Add record          Ins", CMD_APPEND, lTab, "Adds an empty record at the end" )
   Item( oPop, "&Delete / recall     Del", CMD_DELETE, lTab, "Marks the record as deleted, or removes the mark" )
   Item( oPop, "Record &card         F5", CMD_CARD, lTab, "All fields of one record, one below another" )
   IF KeepsUndo()
      Item( oPop, MENU_SEPARATOR )
      Item( oPop, "&Undo change      Ctrl+U", CMD_UNDO, lTab .AND. DbuUndoNext( hTab[ "undo" ], .F. ) != NIL, "Takes back the last change of data" )
      Item( oPop, "&Redo             Ctrl+Y", CMD_REDO, lTab .AND. DbuUndoNext( hTab[ "undo" ], .T. ) != NIL, "Makes again the change that was taken back" )
      Item( oPop, "&History of changes...", CMD_HISTORY, lTab .AND. DbuUndoNext( hTab[ "undo" ], .F. ) != NIL, "Shows the changes and takes them back at once" )
   ENDIF
   Item( oPop, MENU_SEPARATOR )
   Item( oPop, "&Find...             F2", CMD_FIND, lTab, "Finds by an index, a text or a condition" )
   Item( oPop, "Find &next           F3", CMD_FINDNEXT, lTab .AND. hTab[ "search" ] != NIL, "Finds the next match" )
   Item( oPop, "&Go to record...     F9", CMD_GOTO, lTab, "Goes to a record by its number" )
   Item( oPop, MENU_SEPARATOR )
   Item( oPop, "Fi&lter...           F6", CMD_FILTER, lTab, "Shows only the records that meet a condition" )
   Item( oPop, "Filter &by cell", CMD_CELL, lTab, "Shows only the records with the same value in this column" )
   Item( oPop, "Cl&ear filter", CMD_NOFILTER, lFilter, "Shows all records again" )
   Item( oPop, "Hide dele&ted", CMD_HIDE, lTab, "Hides or shows the records marked as deleted", Set( _SET_DELETED ) )
   Item( oPop, MENU_SEPARATOR )
   Item( oPop, "Re&place values...", CMD_REPLACE, lTab, "Changes a field in all chosen records" )
   Item( oPop, "Colu&mn totals...", CMD_TOTALS, lTab, "Count, sum, average, smallest and largest value" )
   Item( oPop, "Remove deleted (PAC&K)", CMD_PACK, lTab, "Removes the records marked as deleted for good" )
   Item( oPop, "Empty the table (&ZAP)", CMD_ZAP, lTab, "Removes all records for good" )

   oPop := NewPopup( oTop, "&Structure" )
   Item( oPop, "&Change structure...  F7", CMD_STRUCT, lTab, "Shows and changes the fields of the table, converts the data" )
   Item( oPop, MENU_SEPARATOR )
   Item( oPop, "&Read as code page...", CMD_SHOWPAGE, lTab, "Says in which code page the table is; does not change the data" )
   Item( oPop, "C&onvert code page...", CMD_CONVERT, lTab, "Rewrites the texts of the table to another code page" )

   oPop := NewPopup( oTop, "&Indexes" )
   Item( oPop, "&Order...         F4", CMD_ORDER, lIndex, "Chooses the index by which the table is ordered" )
   Item( oPop, "&New index...", CMD_NEWINDEX, lTab, "Creates an index or a tag by an expression" )
   Item( oPop, "&Delete index...", CMD_DELINDEX, lIndex, "Deletes a tag or an index file" )
   Item( oPop, "&Reindex", CMD_REINDEX, lIndex, "Creates all open indexes again" )
   Item( oPop, "Open index &file...", CMD_OPENINDEX, lTab, "Opens one more NTX or CDX file" )

   oPop := NewPopup( oTop, "&Data" )
   Item( oPop, "&Copy to...", CMD_COPY, lTab, "Copies the records to a new table, SDF or DELIMITED" )
   Item( oPop, "&Sort to a new table...", CMD_SORT, lTab, "Writes the records sorted by fields" )
   Item( oPop, "&Export to CSV...", CMD_CSVOUT, lTab, "Writes the shown records to a CSV file" )
   Item( oPop, MENU_SEPARATOR )
   Item( oPop, "&Append from a table...", CMD_APPENDDBF, lTab, "Adds records of another table by the names of fields" )
   Item( oPop, "&Import from CSV...", CMD_CSVIN, lTab, "Adds records from a CSV file" )
   Item( oPop, "Import SDF or &DELIMITED...", CMD_TEXTIN, lTab, "Adds records from a text file" )

   RETURN

FUNCTION NewPopup( oTop, cCaption )

   LOCAL oPop := Popup()

   oPop:ColorSpec := CLR_MENU
   oTop:AddItem( MenuItem( cCaption, oPop ) )

   RETURN oPop

PROCEDURE Item( oPop, cCaption, nCmd, lEnabled, cMsg, lChecked )

   LOCAL oItem := MenuItem( cCaption, {|| NIL },, cMsg, nCmd )

   IF ! cCaption == MENU_SEPARATOR
      oItem:Enabled := lEnabled
      oItem:Checked := ( lChecked == .T. )
   ENDIF
   oPop:AddItem( oItem )

   RETURN

/* Runs the menu; nItem is the popup to open, lMouse: after a click. */
FUNCTION RunMenu( nItem, lMouse )

   LOCAL oTop, nCmd

   WSelect( 0 )
   SetColor( CLR_DESK )
   oTop := TopMenu()
   IF ! lMouse
      hb_KeyPut( K_DOWN )
   ENDIF
   nCmd := MenuModal( oTop, nItem, MaxRow(), 0, MaxCol(), CLR_BAR )
   TopMenu():Display()

   RETURN nCmd

/* What a command does, from its text in the menu. */
FUNCTION CommandName( nCmd )

   LOCAL oTop := TopMenu(), oPop, n, i, cText

   FOR n := 1 TO oTop:ItemCount
      oPop := oTop:GetItem( n ):Data
      FOR i := 1 TO oPop:ItemCount
         IF oPop:GetItem( i ):ID == nCmd
            cText := StrTran( StrTran( oPop:GetItem( i ):Caption, "&" ), "..." )
            /* The key stands after two spaces or more. */
            RETURN RTrim( Left( cText, At( "  ", cText + "  " ) - 1 ) )
         ENDIF
      NEXT
   NEXT

   RETURN ""

/* The command of a key that works with the current table, or 0. */
FUNCTION TableKey( nKey, hTab )

   LOCAL nCmd := 0

   DO CASE
   CASE nKey == K_INS
      nCmd := CMD_APPEND
   CASE nKey == K_DEL
      nCmd := CMD_DELETE
   CASE nKey == K_F2
      nCmd := CMD_FIND
   CASE nKey == K_F3
      nCmd := iif( hTab[ "search" ] == NIL, CMD_FIND, CMD_FINDNEXT )
   CASE nKey == K_F4
      nCmd := CMD_ORDER
   CASE nKey == K_F5
      nCmd := CMD_CARD
   CASE nKey == K_F6
      nCmd := CMD_FILTER
   CASE nKey == K_F7
      nCmd := CMD_STRUCT
   CASE nKey == K_F9
      nCmd := CMD_GOTO
   CASE ( nKey == K_CTRL_U .OR. nKey == K_ALT_BS ) .AND. KeepsUndo()
      nCmd := CMD_UNDO
   CASE nKey == K_CTRL_Y .AND. KeepsUndo()
      nCmd := CMD_REDO
   ENDCASE

   RETURN nCmd

/* Runs a command of the popups above. */
PROCEDURE TableCommand( nCmd, hTab )

   SWITCH nCmd
   CASE CMD_APPEND
      AppendRecord( hTab )
      EXIT
   CASE CMD_DELETE
      DeleteRecord( hTab )
      EXIT
   CASE CMD_CARD
      RecordCard( hTab )
      EXIT
   CASE CMD_UNDO
      UndoChange( hTab, .F. )
      EXIT
   CASE CMD_REDO
      UndoChange( hTab, .T. )
      EXIT
   CASE CMD_HISTORY
      UndoHistory( hTab )
      EXIT
   CASE CMD_FIND
      FindRecord( hTab )
      EXIT
   CASE CMD_FINDNEXT
      FindNext( hTab )
      EXIT
   CASE CMD_GOTO
      GotoRecord( hTab )
      EXIT
   CASE CMD_FILTER
      AskFilter( hTab )
      EXIT
   CASE CMD_CELL
      FilterByCell( hTab )
      EXIT
   CASE CMD_NOFILTER
      SetTableFilter( hTab, "" )
      EXIT
   CASE CMD_HIDE
      Set( _SET_DELETED, ! Set( _SET_DELETED ) )
      AEval( Tables(), {| h | h[ "brw" ] := NIL } )
      EXIT
   CASE CMD_REPLACE
      ReplaceValues( hTab )
      EXIT
   CASE CMD_TOTALS
      ColumnTotals( hTab )
      EXIT
   CASE CMD_PACK
      PackTable( hTab )
      EXIT
   CASE CMD_ZAP
      ZapTable( hTab )
      EXIT
   CASE CMD_STRUCT
      ModifyStructure( hTab )
      EXIT
   CASE CMD_SHOWPAGE
      ShowInPage( hTab )
      EXIT
   CASE CMD_CONVERT
      ConvertPage( hTab )
      EXIT
   CASE CMD_ORDER
      ChooseOrder( hTab )
      EXIT
   CASE CMD_NEWINDEX
      NewIndex( hTab )
      EXIT
   CASE CMD_DELINDEX
      DeleteIndex( hTab )
      EXIT
   CASE CMD_REINDEX
      Reindex( hTab )
      EXIT
   CASE CMD_OPENINDEX
      OpenIndex( hTab )
      EXIT
   CASE CMD_COPY
      CopyRecords( hTab )
      EXIT
   CASE CMD_SORT
      SortTable( hTab )
      EXIT
   CASE CMD_CSVOUT
      ExportCsv( hTab )
      EXIT
   CASE CMD_APPENDDBF
      AppendTable( hTab )
      EXIT
   CASE CMD_CSVIN
      ImportCsv( hTab )
      EXIT
   CASE CMD_TEXTIN
      ImportText( hTab )
      EXIT
   END

   RETURN
