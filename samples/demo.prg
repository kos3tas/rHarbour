// Interactive demo of screen I/O: GET/READ and TBrowse.
// Run:  rharbour run samples/demo.prg
#include "inkey.ch"
#include "box.ch"
#include "setcurs.ch"

PROCEDURE Main()
   LOCAL nChoice := 1

   SET SCOREBOARD OFF
   SET DATE FORMAT TO "dd.mm.yyyy"
   SetColor( "W+/B,N/W,,,W/B" )

   DO WHILE .T.
      CLS
      DispBox( 0, 0, MaxRow(), MaxCol(), B_DOUBLE + " " )
      @ 1, 3 SAY "rHarbour screen demo" COLOR "GR+/B"
      @ MaxRow() - 1, 3 SAY "Arrows/Enter = choose, Esc = quit"

      @  4, 6 PROMPT " 1. GET form (types, PICTURE, VALID, WHEN, RANGE) " MESSAGE "Edit a record with @ GET and READ"
      @  5, 6 PROMPT " 2. TBrowse over an array                         " MESSAGE "Browse an array with TBrowseNew()"
      @  6, 6 PROMPT " 3. TBrowse over a DBF table                      " MESSAGE "Browse a table with TBrowseDB()"
      @  7, 6 PROMPT " 4. AChoice and Alert                             " MESSAGE "Pick from a list"
      @  8, 6 PROMPT " 5. Quit                                          "
      SET MESSAGE TO MaxRow() - 3 CENTER
      MENU TO nChoice

      DO CASE
      CASE nChoice == 1
         GetForm()
      CASE nChoice == 2
         ArrayBrowse()
      CASE nChoice == 3
         DbfBrowse()
      CASE nChoice == 4
         ListPick()
      OTHERWISE
         EXIT
      ENDCASE
   ENDDO

   SetColor( "W/N" )
   CLS
   RETURN

// ---------------------------------------------------------------------------

STATIC PROCEDURE GetForm()
   LOCAL GetList := {}
   LOCAL cName   := PadR( "John Smith", 25 )
   LOCAL cCity   := PadR( "Prague", 20 )
   LOCAL cZip    := "11000"
   LOCAL dBirth  := SToD( "19800415" )
   LOCAL nSalary := 45250.50
   LOCAL nAge    := 46
   LOCAL lActive := .T.
   LOCAL cPhone  := Space( 12 )
   LOCAL cNote   := PadR( "lower case is turned upper", 30 )
   LOCAL cOldScr := SaveScreen()

   DispBox( 3, 8, 19, 71, B_SINGLE + " ", "W+/BG" )
   SetColor( "W+/BG,GR+/R,,,W/BG" )
   @  3, 30 SAY " Customer "
   @  5, 10 SAY "Name ......" GET cName   VALID ! Empty( cName )
   @  6, 10 SAY "City ......" GET cCity
   @  7, 10 SAY "ZIP ......." GET cZip    PICTURE "@R 999 99"
   @  8, 10 SAY "Birth date " GET dBirth
   @  9, 10 SAY "Age (0-120)" GET nAge    PICTURE "999" RANGE 0, 120
   @ 10, 10 SAY "Salary ...." GET nSalary PICTURE "@E 999,999.99"
   @ 11, 10 SAY "Active ...." GET lActive PICTURE "Y"
   @ 12, 10 SAY "Phone ....." GET cPhone  PICTURE "@R 999 999 999" WHEN lActive
   @ 13, 10 SAY "Note ......" GET cNote   PICTURE "@!"
   @ 15, 10 SAY "Phone only when Active = Y, Name must not be empty."
   @ 16, 10 SAY "Up/Down, Enter, PgDn = save, Esc = cancel, Ins = insert mode"
   READ

   SetColor( "W+/B,N/W,,,W/B" )
   IF LastKey() == K_ESC
      Alert( "Cancelled" )
   ELSE
      Alert( "Saved;" + ;
             AllTrim( cName ) + ", " + AllTrim( cCity ) + " " + cZip + ";" + ;
             "born " + DToC( dBirth ) + ", age " + LTrim( Str( nAge ) ) + ";" + ;
             "salary " + LTrim( Transform( nSalary, "@E 999,999.99" ) ) + ;
             ", active " + iif( lActive, "yes", "no" ) + ";" + ;
             "phone " + cPhone + ";" + AllTrim( cNote ) )
   ENDIF
   RestScreen( ,,,, cOldScr )
   RETURN

// ---------------------------------------------------------------------------

STATIC PROCEDURE ArrayBrowse()
   LOCAL aData := {}
   LOCAL nPos  := 1
   LOCAL oBrw, oCol, nKey, i
   LOCAL cOldScr := SaveScreen()

   FOR i := 1 TO 60
      AAdd( aData, { i, "Item " + StrZero( i, 3 ), i * 12.5, i % 3 == 0, ;
                     SToD( "20261201" ) + i } )
   NEXT

   DispBox( 2, 4, 21, 75, B_DOUBLE + " ", "W+/N" )
   @ 2, 30 SAY " Array browse " COLOR "W+/N"
   @ 21, 6 SAY " Arrows, PgUp/PgDn, Home/End, Ctrl+PgUp/PgDn, Esc " COLOR "W+/N"

   oBrw := TBrowseNew( 3, 5, 20, 74 )
   oBrw:ColorSpec := "W+/N,N/W,GR+/N,R+/N"
   oBrw:HeadSep   := Chr( 205 ) + Chr( 209 ) + Chr( 205 )
   oBrw:ColSep    := " " + Chr( 179 ) + " "
   oBrw:FootSep   := Chr( 205 ) + Chr( 207 ) + Chr( 205 )
   oBrw:GoTopBlock    := {|| nPos := 1 }
   oBrw:GoBottomBlock := {|| nPos := Len( aData ) }
   oBrw:SkipBlock     := {| n | ArraySkip( n, @nPos, Len( aData ) ) }

   oCol := TBColumnNew( "No.", {|| aData[ nPos, 1 ] } )
   oCol:Picture := "999"
   oBrw:AddColumn( oCol )
   oBrw:AddColumn( TBColumnNew( "Name;(text)", {|| aData[ nPos, 2 ] } ) )
   oCol := TBColumnNew( "Price", {|| aData[ nPos, 3 ] } )
   oCol:Picture := "@E 9,999.99"
   oCol:Footing := "CZK"
   // prices above 500 use colour pair 4 (R+/N)
   oCol:ColorBlock := {| x | iif( x > 500, { 4, 2 }, { 1, 2 } ) }
   oBrw:AddColumn( oCol )
   oBrw:AddColumn( TBColumnNew( "Flag", {|| aData[ nPos, 4 ] } ) )
   oBrw:AddColumn( TBColumnNew( "Date", {|| aData[ nPos, 5 ] } ) )
   oBrw:Freeze := 1

   DO WHILE .T.
      oBrw:ForceStable()
      @ 22, 6 SAY PadR( "Row " + LTrim( Str( nPos ) ) + " of " + ;
                        LTrim( Str( Len( aData ) ) ), 20 ) COLOR "W+/B"
      nKey := Inkey( 0 )
      IF nKey == K_ESC
         EXIT
      ENDIF
      oBrw:ApplyKey( nKey )
   ENDDO
   RestScreen( ,,,, cOldScr )
   RETURN

STATIC FUNCTION ArraySkip( nWant, nPos, nLen )
   LOCAL nOld := nPos
   nPos := Max( 1, Min( nLen, nPos + nWant ) )
   RETURN nPos - nOld

// ---------------------------------------------------------------------------

STATIC PROCEDURE DbfBrowse()
   LOCAL aNames := { "Novak", "Svoboda", "Novotna", "Dvorak", "Cerny", ;
                     "Prochazka", "Kucera", "Vesela", "Horak", "Nemcova" }
   LOCAL oBrw, oCol, nKey, i
   LOCAL cFile := "rhdemo.dbf"
   LOCAL cOldScr := SaveScreen()

   DbCreate( cFile, { { "ID",    "N",  5, 0 }, ;
                      { "NAME",  "C", 15, 0 }, ;
                      { "SALARY","N", 10, 2 }, ;
                      { "HIRED", "D",  8, 0 }, ;
                      { "ACTIVE","L",  1, 0 } } )
   USE ( cFile ) NEW EXCLUSIVE ALIAS demo
   FOR i := 1 TO 40
      APPEND BLANK
      demo->ID     := i
      demo->NAME   := aNames[ ( i - 1 ) % Len( aNames ) + 1 ]
      demo->SALARY := 20000 + ( i * 731 ) % 15000
      demo->HIRED  := SToD( "20200101" ) + i * 37
      demo->ACTIVE := i % 4 != 0
   NEXT
   GO TOP

   DispBox( 2, 2, 20, 77, B_SINGLE + " ", "W+/B" )
   @ 2, 30 SAY " TBrowseDB: " + cFile + " "
   @ 20, 4 SAY " Arrows, PgUp/PgDn, Ctrl+Home/End, Enter = edit cell, Esc " 

   oBrw := TBrowseDB( 3, 3, 19, 76 )
   oBrw:ColorSpec := "W+/B,N/BG"
   oBrw:HeadSep   := Chr( 196 )
   oBrw:ColSep    := Chr( 179 )
   oCol := TBColumnNew( "Rec#", {|| RecNo() } )
   oCol:Picture := "9999"
   oBrw:AddColumn( oCol )
   FOR i := 1 TO FCount()
      oBrw:AddColumn( TBColumnNew( FieldName( i ), FieldBlock( FieldName( i ) ) ) )
   NEXT

   DO WHILE .T.
      oBrw:ForceStable()
      nKey := Inkey( 0 )
      DO CASE
      CASE nKey == K_ESC
         EXIT
      CASE nKey == K_ENTER
         EditCell( oBrw )
      OTHERWISE
         oBrw:ApplyKey( nKey )
      ENDCASE
   ENDDO

   USE
   FErase( cFile )
   RestScreen( ,,,, cOldScr )
   RETURN

STATIC PROCEDURE EditCell( oBrw )
   LOCAL GetList := {}
   LOCAL oCol := oBrw:GetColumn( oBrw:ColPos )
   LOCAL xValue, nCursor

   IF oCol:Heading == "Rec#"
      RETURN
   ENDIF
   xValue  := Eval( oCol:Block )
   nCursor := SetCursor( SC_NORMAL )
   // @K clears a text field when the first key is a character
   @ Row(), Col() GET xValue PICTURE iif( ValType( xValue ) == "C", "@K", NIL ) ;
      COLOR "GR+/R"
   READ
   SetCursor( nCursor )
   IF LastKey() != K_ESC
      Eval( oCol:Block, xValue )
   ENDIF
   oBrw:RefreshCurrent()
   RETURN

// ---------------------------------------------------------------------------

STATIC PROCEDURE ListPick()
   LOCAL aItems := { "Apples", "Pears", "Plums", "Cherries", "Grapes", ;
                     "Lemons", "Oranges", "Bananas", "Kiwis", "Melons" }
   LOCAL nItem, cOldScr := SaveScreen()

   DispBox( 5, 30, 13, 47, B_SINGLE + " ", "W+/R" )
   SetColor( "W+/R,N/W" )
   nItem := AChoice( 6, 31, 12, 46, aItems )
   SetColor( "W+/B,N/W,,,W/B" )
   IF nItem > 0
      Alert( "You picked " + aItems[ nItem ], { "OK" } )
   ENDIF
   RestScreen( ,,,, cOldScr )
   RETURN
