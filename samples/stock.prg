// Stock records: a sample application of rHarbour.
//
// Shows CT windows, MENU TO, DBF tables with CDX indexes and a memo field,
// TBrowse with searching, a filter and the mouse, forms with GET (PICTURE,
// VALID, WHEN), stock movements in a second table, a report to a file and
// Alert().
//
// The source is in the code page CP852. To run it (Windows):
//    rharbour run samples\stock.prg --source-codepage CS852
// One executable file stock.exe:
//    rharbour build samples\stock.prg --source-codepage CS852
// or by the project stock.hbp:
//    rharbour build samples\stock.hbp
// The tables goods.dbf and moves.dbf are created with sample data in the
// folder of the program (hb_DirBase(): the folder of the EXE, with "run" the
// folder of this source).

#include "inkey.ch"
#include "box.ch"
#include "setcurs.ch"

#define CLR_DESK   "W/B"
#define CLR_MENU   "N/W,W+/R,,,N/W"
#define CLR_BROWSE "W+/B,N/BG,,,W/B"
#define CLR_FORM   "W+/BG,W+/R,,,N/BG"
#define CLR_HEAD   "GR+/B"

PROCEDURE Main()
   LOCAL nChoice := 1

   hb_SetCodepage( "CS852" )
   SET DATE FORMAT TO "dd.mm.yyyy"
   SET DELETED ON
   SET SCOREBOARD OFF
   SET CONFIRM ON
   SET EVENTMASK TO INKEY_ALL
   rddSetDefault( "DBFCDX" )

   OpenData()
   Desk()

   DO WHILE .T.
      nChoice := MainMenu( nChoice )
      DO CASE
      CASE nChoice == 1
         Goods()
      CASE nChoice == 2
         Movement( "I" )
      CASE nChoice == 3
         Movement( "O" )
      CASE nChoice == 4
         Report()
      OTHERWISE
         IF Ask( "Really quit?" )
            EXIT
         ENDIF
         nChoice := 1
      ENDCASE
   ENDDO

   WAClose()
   CLOSE DATABASES
   SetColor( "W/N" )
   CLS
   RETURN

/* ------------------------------------------------------------------ */
/* Data                                                                */
/* ------------------------------------------------------------------ */

/* The data files lie in the folder of the program. */
STATIC FUNCTION DataFile( cName )
   RETURN hb_DirBase() + cName

STATIC PROCEDURE OpenData()
   LOCAL lNew := ! File( DataFile( "goods.dbf" ) )

   IF lNew
      dbCreate( DataFile( "goods" ), { ;
         { "CODE",  "C",  6, 0 }, ;
         { "NAME",  "C", 30, 0 }, ;
         { "UNIT",  "C",  3, 0 }, ;
         { "PRICE", "N", 10, 2 }, ;
         { "STOCK", "N", 10, 0 }, ;
         { "NOTE",  "M", 10, 0 } } )
      dbCreate( DataFile( "moves" ), { ;
         { "CODE",     "C",  6, 0 }, ;
         { "MOVEDATE", "D",  8, 0 }, ;
         { "KIND",     "C",  1, 0 }, ;
         { "QUANTITY", "N", 10, 0 }, ;
         { "DOCUMENT", "C", 20, 0 } } )
   ENDIF

   USE ( DataFile( "goods" ) ) ALIAS GOODS NEW EXCLUSIVE
   IF lNew .OR. ! File( DataFile( "goods.cdx" ) )
      INDEX ON CODE TAG CODE
      INDEX ON Upper( NAME ) TAG NAME
   ENDIF
   USE ( DataFile( "moves" ) ) ALIAS MOVES NEW EXCLUSIVE
   IF lNew .OR. ! File( DataFile( "moves.cdx" ) )
      INDEX ON CODE + DToS( MOVEDATE ) TAG CODE
   ENDIF

   SELECT GOODS
   SET ORDER TO TAG CODE
   IF lNew
      SampleData()
   ENDIF
   GO TOP
   RETURN

STATIC PROCEDURE SampleData()
   LOCAL aItem, n := 0
   LOCAL aData := { ;
      { "A001", "Bolt M6ž20 zinc-plated",  "pc",    1.20, "Packed by 100 pieces." }, ;
      { "A002", "Nut M6",                  "pc",    0.45, "" }, ;
      { "A003", "Washer 6.4",              "pc",    0.30, "" }, ;
      { "B010", "Wood glue 250 g",         "pc",   89.00, "Mind the shelf life." }, ;
      { "B011", "Silicone sanitary white", "pc",  129.50, "" }, ;
      { "C100", "Cable 3ž2.5",             "m",    42.90, "Sold by the metre;" + Chr( 13 ) + Chr( 10 ) + "whole drums at a discount." }, ;
      { "C101", "LED bulb 9 W warm",       "pc",   79.00, "" }, ;
      { "D200", "Fa‡ade paint black 5 l",  "pc",  649.00, "" }, ;
      { "D201", "Thinner C 6000",          "l",    98.00, "Flammable, store separately." }, ;
      { "E300", "Spruce timber 50ž100",    "m",    65.00, "" }, ;
      { "E301", "Nails 70 mm",             "kg",  118.00, "" }, ;
      { "F400", "Steel angle 40 mm",       "pc",   12.50, "" } }

   SELECT GOODS
   FOR EACH aItem IN aData
      APPEND BLANK
      REPLACE CODE WITH aItem[ 1 ], NAME WITH aItem[ 2 ], UNIT WITH aItem[ 3 ], ;
              PRICE WITH aItem[ 4 ], NOTE WITH aItem[ 5 ]
      AddMove( aItem[ 1 ], Date() - 30, "I", 10 * ( ++n % 4 + 1 ), "opening stock" )
   NEXT
   AddMove( "A001", Date() - 3, "O", 15, "invoice 2026/118" )
   AddMove( "C100", Date() - 1, "O", 12, "invoice 2026/121" )
   RETURN

/* A movement of a goods item: the stock of the item follows it. */
STATIC PROCEDURE AddMove( cCode, dDate, cKind, nQty, cDoc )
   LOCAL nArea := Select()

   SELECT MOVES
   APPEND BLANK
   REPLACE CODE WITH cCode, MOVEDATE WITH dDate, KIND WITH cKind, ;
           QUANTITY WITH nQty, DOCUMENT WITH cDoc
   SELECT GOODS
   IF GOODS->CODE == PadR( cCode, 6 ) .OR. dbSeek( cCode )
      REPLACE STOCK WITH STOCK + iif( cKind == "I", nQty, -nQty )
   ENDIF
   dbSelectArea( nArea )
   RETURN

/* ------------------------------------------------------------------ */
/* Screen                                                              */
/* ------------------------------------------------------------------ */

STATIC PROCEDURE Desk()
   SetColor( CLR_DESK )
   CLS
   DispBox( 1, 0, MaxRow() - 1, MaxCol(), Replicate( Chr( 176 ), 9 ) )
   @ 0, 0 SAY PadC( "Stock records - a sample of rHarbour", MaxCol() + 1 ) COLOR "N/W"
   Status( "" )
   RETURN

STATIC PROCEDURE Status( cText )
   LOCAL nWin := WSelect()

   WSelect( 0 )
   @ MaxRow(), 0 SAY PadR( " " + cText, MaxCol() + 1 ) COLOR "N/W"
   WSelect( nWin )
   RETURN

/* A window with a frame and a title; returns its handle. */
STATIC FUNCTION Window( nTop, nLeft, nBottom, nRight, cTitle, cColor )
   LOCAL nWin

   WSetShadow( 8 )
   nWin := WOpen( nTop, nLeft, nBottom, nRight, .T. )
   SetColor( cColor )
   CLS
   WBox( 1 )
   IF ! Empty( cTitle )
      @ -1, ( MaxCol() - Len( cTitle ) ) / 2 SAY " " + cTitle + " "
   ENDIF
   SetPos( 0, 0 )
   RETURN nWin

/* Alert() over the whole screen, whichever window is current. */
STATIC FUNCTION Ask( cText )
   LOCAL nWin := WSelect(), nAnswer

   WSelect( 0 )
   nAnswer := Alert( cText, { "Yes", "No" }, "W+/R" )
   WSelect( nWin )
   RETURN nAnswer == 1

STATIC PROCEDURE Message( cText )
   LOCAL nWin := WSelect()

   WSelect( 0 )
   Alert( cText, { "OK" } )
   WSelect( nWin )
   RETURN

STATIC FUNCTION MainMenu( nChoice )
   Window( 6, 27, 14, 52, "Main menu", CLR_MENU )

   Status( "Arrows and Enter select, Esc quits" )
   @ 1, 2 PROMPT " Goods               "
   @ 2, 2 PROMPT " Goods received      "
   @ 3, 2 PROMPT " Goods issued        "
   @ 4, 2 PROMPT " Stock report        "
   @ 5, 2 PROMPT " Quit                "
   MENU TO nChoice
   WClose()
   RETURN iif( nChoice == 0, 5, nChoice )

/* ------------------------------------------------------------------ */
/* Goods list                                                          */
/* ------------------------------------------------------------------ */

STATIC PROCEDURE Goods()
   LOCAL oBrw, nKey, lMore := .T., cFilter := ""

   Window( 2, 1, MaxRow() - 2, MaxCol() - 1, "Goods", CLR_BROWSE )
   SELECT GOODS

   oBrw := TBrowseDB( 0, 0, MaxRow() - 1, MaxCol() )
   oBrw:headSep := Chr( 205 ) + Chr( 209 ) + Chr( 205 )
   oBrw:colSep  := " " + Chr( 179 ) + " "
   oBrw:footSep := Chr( 205 ) + Chr( 207 ) + Chr( 205 )
   oBrw:addColumn( TBColumnNew( "Code", {|| GOODS->CODE } ) )
   oBrw:addColumn( TBColumnNew( "Name", {|| GOODS->NAME } ) )
   oBrw:addColumn( TBColumnNew( "Unit", {|| GOODS->UNIT } ) )
   oBrw:addColumn( TBColumnNew( "Price", {|| Transform( GOODS->PRICE, "999 999.99" ) } ) )
   oBrw:addColumn( TBColumnNew( "Stock", {|| Transform( GOODS->STOCK, "99 999 999" ) } ) )
   oBrw:getColumn( 5 ):colorBlock := {| x | iif( Val( StrTran( x, " " ) ) <= 0, { 5, 2 }, { 1, 2 } ) }
   oBrw:getColumn( 5 ):defColor := { 1, 2 }
   oBrw:freeze := 1

   DO WHILE lMore
      Status( "Enter edit  Ins new  Del delete  F2 find  F3 filter  F4 order  F5 card  Esc" )
      oBrw:forceStable()
      IF GOODS->( Eof() ) .AND. GOODS->( LastRec() ) > 0 .AND. Empty( cFilter )
         oBrw:goTop()
         LOOP
      ENDIF
      nKey := Inkey( 0 )
      DO CASE
      CASE nKey == K_ESC
         lMore := .F.
      CASE nKey == K_ENTER .OR. nKey == K_LDBLCLK
         IF ! GOODS->( Eof() )
            EditItem( .F. )
            oBrw:refreshAll()
         ENDIF
      CASE nKey == K_INS
         EditItem( .T. )
         oBrw:refreshAll()
      CASE nKey == K_DEL
         IF ! GOODS->( Eof() ) .AND. Ask( "Delete " + RTrim( GOODS->NAME ) + "?" )
            GOODS->( dbDelete() )
            GOODS->( dbSkip() )
            IF GOODS->( Eof() )
               GOODS->( dbGoBottom() )
            ENDIF
            oBrw:refreshAll()
         ENDIF
      CASE nKey == K_F2
         FindItem( oBrw )
      CASE nKey == K_F3
         cFilter := SetFilter( cFilter )
         oBrw:goTop()
         oBrw:refreshAll()
      CASE nKey == K_F4
         IF GOODS->( OrdSetFocus() ) == "CODE"
            GOODS->( OrdSetFocus( "NAME" ) )
         ELSE
            GOODS->( OrdSetFocus( "CODE" ) )
         ENDIF
         oBrw:refreshAll()
      CASE nKey == K_F5
         IF ! GOODS->( Eof() )
            StockCard( GOODS->CODE )
         ENDIF
      OTHERWISE
         // Arrows, pages, Home/End, mouse clicks and the wheel.
         oBrw:applyKey( nKey )
      ENDCASE
   ENDDO

   IF ! Empty( cFilter )
      GOODS->( dbClearFilter() )
   ENDIF
   GOODS->( OrdSetFocus( "CODE" ) )
   WClose()
   RETURN

/* F2: a code or the start of a name, by the current order. */
STATIC PROCEDURE FindItem( oBrw )
   LOCAL cText, nRec := GOODS->( RecNo() ), lByCode := GOODS->( OrdSetFocus() ) == "CODE"
   LOCAL GetList := {}

   cText := Space( iif( lByCode, 6, 30 ) )
   Window( 10, 15, 14, 64, "Find " + iif( lByCode, "code", "name" ), CLR_FORM )
   @ 1, 2 SAY iif( lByCode, "Code:", "Name:" ) GET cText PICTURE "@!"
   READ
   WClose()
   IF LastKey() != K_ESC .AND. ! Empty( cText )
      IF ! GOODS->( dbSeek( RTrim( cText ), .T. ) )
         IF GOODS->( Eof() )
            GOODS->( dbGoto( nRec ) )
         ENDIF
         Message( "No exact match, showing the nearest record." )
      ENDIF
      oBrw:refreshAll()
   ENDIF
   RETURN

/* F3: only the goods whose name contains a text; an empty text clears it. */
STATIC FUNCTION SetFilter( cFilter )
   LOCAL cText := PadR( cFilter, 20 )
   LOCAL GetList := {}

   Window( 10, 15, 14, 64, "Filter by name", CLR_FORM )
   @ 1, 2 SAY "Contains:" GET cText PICTURE "@!"
   READ
   WClose()
   IF LastKey() != K_ESC
      cFilter := AllTrim( cText )
      IF Empty( cFilter )
         GOODS->( dbClearFilter() )
      ELSE
         GOODS->( dbSetFilter( &( "{|| '" + cFilter + "' $ Upper( GOODS->NAME ) }" ), ;
                  "'" + cFilter + "' $ Upper( GOODS->NAME )" ) )
      ENDIF
   ENDIF
   RETURN cFilter

/* The form of a goods item; the code can only be set for a new one. */
STATIC PROCEDURE EditItem( lNew )
   LOCAL cCode, cName, cUnit, nPrice, cNote
   LOCAL GetList := {}

   IF lNew
      cCode := Space( 6 )
      cName := Space( 30 )
      cUnit := "PC "
      nPrice := 0
      cNote := Space( 60 )
   ELSE
      cCode := GOODS->CODE
      cName := GOODS->NAME
      cUnit := GOODS->UNIT
      nPrice := GOODS->PRICE
      cNote := PadR( StrTran( GOODS->NOTE, Chr( 13 ) + Chr( 10 ), " " ), 60 )
   ENDIF

   Window( 6, 8, 16, 71, iif( lNew, "New item", "Edit item" ), CLR_FORM )
   Status( "Enter next field  Esc back without saving" )
   @ 1, 2 SAY "Code     " GET cCode PICTURE "@!" ;
      WHEN lNew VALID CheckCode( cCode )
   @ 2, 2 SAY "Name     " GET cName VALID ! Empty( cName )
   @ 3, 2 SAY "Unit     " GET cUnit PICTURE "@!" VALID AScan( { "PC", "M", "L", "KG" }, Upper( RTrim( cUnit ) ) ) > 0
   @ 4, 2 SAY "Price    " GET nPrice PICTURE "999 999.99" VALID nPrice >= 0
   @ 5, 2 SAY "Note     " GET cNote PICTURE "@S40"
   @ 7, 2 SAY "In stock: " + LTrim( Str( iif( lNew, 0, GOODS->STOCK ) ) ) + " " + Lower( RTrim( cUnit ) )
   READ
   WClose()

   IF LastKey() != K_ESC .AND. Updated()
      IF lNew
         GOODS->( dbAppend() )
         GOODS->CODE := cCode
      ENDIF
      GOODS->NAME := cName
      GOODS->UNIT := Lower( cUnit )
      GOODS->PRICE := nPrice
      GOODS->NOTE := RTrim( cNote )
      GOODS->( dbCommit() )
   ENDIF
   RETURN

/* VALID of a new code: not empty and not used yet. */
STATIC FUNCTION CheckCode( cCode )
   LOCAL nRec := GOODS->( RecNo() ), lFree, cOrder := GOODS->( OrdSetFocus( "CODE" ) )

   IF Empty( cCode )
      Message( "The code must be filled in." )
      RETURN .F.
   ENDIF
   lFree := ! GOODS->( dbSeek( cCode ) )
   GOODS->( OrdSetFocus( cOrder ) )
   GOODS->( dbGoto( nRec ) )
   IF ! lFree
      Message( "The code " + RTrim( cCode ) + " already exists." )
   ENDIF
   RETURN lFree

/* F5: the movements of one item, from its stock card. */
STATIC PROCEDURE StockCard( cCode )
   LOCAL oBrw, nKey

   Window( 5, 6, MaxRow() - 4, MaxCol() - 6, "Card of " + RTrim( cCode ), CLR_BROWSE )
   SELECT MOVES
   SET SCOPE TO cCode
   GO TOP
   oBrw := TBrowseDB( 0, 0, MaxRow(), MaxCol() )
   oBrw:headSep := Chr( 196 )
   oBrw:addColumn( TBColumnNew( "Date", {|| MOVES->MOVEDATE } ) )
   oBrw:addColumn( TBColumnNew( "Kind", {|| iif( MOVES->KIND == "I", "received", "issued  " ) } ) )
   oBrw:addColumn( TBColumnNew( "Quantity", {|| MOVES->QUANTITY } ) )
   oBrw:addColumn( TBColumnNew( "Document", {|| MOVES->DOCUMENT } ) )
   Status( "Arrows and the mouse scroll  Esc back" )
   DO WHILE .T.
      oBrw:forceStable()
      nKey := Inkey( 0 )
      IF nKey == K_ESC
         EXIT
      ENDIF
      oBrw:applyKey( nKey )
   ENDDO
   SET SCOPE TO
   SELECT GOODS
   WClose()
   RETURN

/* ------------------------------------------------------------------ */
/* Movements                                                           */
/* ------------------------------------------------------------------ */

STATIC PROCEDURE Movement( cKind )
   LOCAL cCode := Space( 6 ), dDate := Date(), nQty := 0, cDoc := Space( 20 )
   LOCAL GetList := {}
   LOCAL cTitle := iif( cKind == "I", "Goods received", "Goods issued" )

   SELECT GOODS
   Window( 7, 10, 15, 69, cTitle, CLR_FORM )
   Status( "Item code, date, quantity and document  Esc back" )
   @ 1, 2 SAY "Item code " GET cCode PICTURE "@!" VALID KnownCode( cCode )
   @ 2, 2 SAY "Date      " GET dDate VALID ! Empty( dDate )
   @ 3, 2 SAY "Quantity  " GET nQty PICTURE "9999999" ;
      VALID nQty > 0 .AND. ( cKind == "I" .OR. EnoughStock( cCode, nQty ) )
   @ 4, 2 SAY "Document  " GET cDoc
   READ
   WClose()
   IF LastKey() != K_ESC
      AddMove( cCode, dDate, cKind, nQty, cDoc )
      Message( cTitle + ": " + RTrim( GOODS->NAME ) + ", in stock " + LTrim( Str( GOODS->STOCK ) ) )
   ENDIF
   RETURN

/* VALID of a code in a movement: shows the name of the item. */
STATIC FUNCTION KnownCode( cCode )
   IF ! GOODS->( dbSeek( cCode ) )
      Message( "There is no item with the code " + RTrim( cCode ) + "." )
      RETURN .F.
   ENDIF
   @ 1, 20 SAY GOODS->NAME COLOR "GR+/BG"
   @ 6, 2 SAY "In stock: " + Str( GOODS->STOCK, 8 ) + " " + GOODS->UNIT
   RETURN .T.

STATIC FUNCTION EnoughStock( cCode, nQty )
   IF GOODS->( dbSeek( cCode ) ) .AND. GOODS->STOCK < nQty
      Message( "There are only " + LTrim( Str( GOODS->STOCK ) ) + " " + RTrim( GOODS->UNIT ) + " in stock." )
      RETURN .F.
   ENDIF
   RETURN .T.

/* ------------------------------------------------------------------ */
/* Report                                                              */
/* ------------------------------------------------------------------ */

/* The stock with its value, in a window and in stock.txt. */
STATIC PROCEDURE Report()
   LOCAL nTotal := 0, nLines := 0

   Window( 2, 2, MaxRow() - 2, MaxCol() - 2, "Stock on " + DToC( Date() ), CLR_BROWSE )
   SELECT GOODS
   SET ALTERNATE TO ( DataFile( "stock.txt" ) )
   SET ALTERNATE ON
   ?? PadR( "Code", 7 ) + PadR( "Name", 31 ) + PadL( "Stock", 8 ) + PadL( "Price", 11 ) + PadL( "Value", 13 )
   ? Replicate( "-", 70 )
   GO TOP
   DO WHILE ! Eof()
      ? CODE + " " + NAME + " " + Str( STOCK, 7 ) + " " + Str( PRICE, 10, 2 ) + " " + Str( STOCK * PRICE, 12, 2 )
      nTotal += STOCK * PRICE
      nLines++
      SKIP
   ENDDO
   ? Replicate( "-", 70 )
   ? PadR( "Total " + LTrim( Str( nLines ) ) + " items", 57 ) + Str( nTotal, 13, 2 )
   SET ALTERNATE OFF
   SET ALTERNATE TO
   Status( "The report is also in the file stock.txt  press a key" )
   /* Only a key or a click: with SET EVENTMASK TO INKEY_ALL the release
      of the mouse button that chose the menu item would end the wait. */
   Inkey( 0, INKEY_KEYBOARD + INKEY_LDOWN )
   GO TOP
   WClose()
   RETURN
