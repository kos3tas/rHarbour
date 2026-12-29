/*
 * nfadder.prg – FT_Adder() of the Nanforum library: a desk calculator
 * with a tape over the program, usually SET KEY ... TO FT_Adder.
 *
 * After the documentation of Nanforum and the behaviour of Harbour's
 * `contrib/hbnf`; the code is rHarbour's own.
 */

#include "inkey.ch"
#include "set.ch"
#include "setcurs.ch"

#define BOX_SINGLE  ( Chr( 218 ) + Chr( 196 ) + Chr( 191 ) + Chr( 179 ) + ;
                      Chr( 217 ) + Chr( 196 ) + Chr( 192 ) + Chr( 179 ) + " " )
#define BOX_DOUBLE  ( Chr( 201 ) + Chr( 205 ) + Chr( 187 ) + Chr( 186 ) + ;
                      Chr( 188 ) + Chr( 205 ) + Chr( 200 ) + Chr( 186 ) + " " )

#define CLR_BOX     "W+/B"
#define CLR_TITLE   "GR+/B"
#define CLR_TEXT    "W/B"
#define CLR_TAPE    "N/W"
#define CLR_TAPEBOX "R+/W"
#define CLR_ERROR   "W+/R"

STATIC s_lOpen := .F.

/* The state of the calculator:
   total     the value so far            entry     the number being typed
   digits    typed decimals              typed     an entry is there
   point     the decimal point was typed again     the last number added
   last      the last finished total     op        "+", "-", "*" or "/"
   sub       a subtotal is shown         done      a total is shown
   cleared   Del was pressed once        decimals  shown decimals
   tape      the lines of the tape       showtape  whether it is shown
   right     the adder is on the right */

/* FT_Adder(): 0-9 . + - * / work as on a desk calculator, Enter gives a
   subtotal and the second one the total; D decimals, T tape, S scrolls
   it, M moves the adder, Del clears, F1 help, F10 puts the total into the
   active numeric GET, Esc leaves. */
FUNCTION FT_Adder()

   LOCAL hCalc, oGet := GetActive(), nKey, cKey, lLoop := .T.
   LOCAL nCursor := SetCursor( SC_NONE ), nRow := Row(), nCol := Col()
   LOCAL cColor := SetColor(), nLastKey := LastKey(), cScreen
   LOCAL bF10 := SetKey( K_F10, NIL ), nDecimals := Set( _SET_DECIMALS, 9 )
   LOCAL cDevice := Set( _SET_DEVICE, "SCREEN" ), lPrinter := Set( _SET_PRINTER, .F. )

   IF ! s_lOpen
      s_lOpen := .T.
      hCalc := { "total" => 0, "entry" => 0, "digits" => 0, "typed" => .F., ;
         "point" => .F., "again" => 0, "last" => 0, "op" => "+", "sub" => .F., ;
         "done" => .F., "cleared" => .F., "decimals" => 2, "showtape" => .F., ;
         "right" => .T., "tape" => { "                  0.00 C " }, ;
         "top" => Int( ( MaxRow() - 24 ) / 2 ), "left" => Int( ( MaxCol() - 79 ) / 2 ) }
      cScreen := SaveScreen()
      Draw( hCalc )

      DO WHILE lLoop
         nKey := FT_SInkey( 0 )
         cKey := Upper( hb_keyChar( nKey ) )
         DO CASE
         CASE nKey == K_ESC
            lLoop := .F.
         CASE nKey == K_F1
            Help()
         CASE nKey == K_DEL
            ClearKey( hCalc )
         CASE nKey == K_ENTER .OR. cKey == "="
            EnterKey( hCalc )
         CASE nKey == K_F10
            IF ! hCalc[ "done" ]
               Failed( "the calculation is not finished yet! You must have a TOTAL before you can return it to the program." )
            ELSEIF oGet == NIL .OR. !( oGet:type == "N" )
               Failed( "but I can not return the total from the adder to this variable. You must quit the adder using the <ESC> key and then enter the total manually." )
            ELSE
               lLoop := .F.
            ENDIF
         CASE cKey == ""
         CASE cKey $ "0123456789."
            DigitKey( hCalc, cKey )
         CASE cKey $ "+-"
            AddKey( hCalc, cKey )
         CASE cKey $ "*/"
            TimesKey( hCalc, cKey )
         CASE cKey == "D"
            hCalc[ "decimals" ] := AskDecimals( hCalc[ "decimals" ] )
            Draw( hCalc )
         CASE cKey == "T"
            hCalc[ "showtape" ] := ! hCalc[ "showtape" ]
            RestScreen( ,,,, cScreen )
            Draw( hCalc )
         CASE cKey == "M"
            hCalc[ "right" ] := ! hCalc[ "right" ]
            RestScreen( ,,,, cScreen )
            Draw( hCalc )
         CASE cKey == "S" .AND. hCalc[ "showtape" ]
            ScrollTape( hCalc )
         ENDCASE
      ENDDO
      RestScreen( ,,,, cScreen )
      s_lOpen := .F.
   ENDIF

   Set( _SET_DECIMALS, nDecimals )
   Set( _SET_DEVICE, cDevice )
   Set( _SET_PRINTER, lPrinter )
   SetColor( cColor )
   SetCursor( nCursor )
   SetPos( nRow, nCol )
   SetKey( K_F10, bF10 )
   hb_keySetLast( nLastKey )
   IF nKey == K_F10
      oGet:varPut( hCalc[ "last" ] )
      oGet:updateBuffer()
   ENDIF

   RETURN NIL

/* ----- the keys ------------------------------------------------------ */

STATIC FUNCTION IsZero( hCalc, nNumber )
   RETURN Round( nNumber, hCalc[ "decimals" ] ) == 0

STATIC PROCEDURE NextEntry( hCalc )

   hCalc[ "digits" ] := 0
   hCalc[ "point" ] := hCalc[ "cleared" ] := .F.

   RETURN

STATIC PROCEDURE DigitKey( hCalc, cKey )

   hCalc[ "done" ] := hCalc[ "cleared" ] := .F.
   IF cKey == "."
      IF hCalc[ "point" ]
         Tone( 800, 1 )
      ENDIF
      hCalc[ "point" ] := .T.
   ELSEIF ! hCalc[ "point" ]
      hCalc[ "typed" ] := .T.
      hCalc[ "entry" ] := hCalc[ "entry" ] * 10 + Val( cKey )
   ELSEIF hCalc[ "digits" ] < hCalc[ "decimals" ]
      hCalc[ "typed" ] := .T.
      hCalc[ "digits" ]++
      hCalc[ "entry" ] += Val( cKey ) / 10 ^ hCalc[ "digits" ]
   ENDIF
   ShowNumber( hCalc, hCalc[ "entry" ] )

   RETURN

/* The number for an operation: the typed one, after a total that total
   and with + and - pressed again the last one. */
STATIC FUNCTION Operand( hCalc, lRepeat )

   IF IsZero( hCalc, hCalc[ "entry" ] ) .AND. IsZero( hCalc, hCalc[ "total" ] )
      hCalc[ "entry" ] := hCalc[ "last" ]
      hCalc[ "typed" ] := .T.
   ENDIF
   IF lRepeat .AND. ! hCalc[ "typed" ]
      hCalc[ "entry" ] := hCalc[ "again" ]
   ENDIF

   RETURN hCalc[ "entry" ]

STATIC PROCEDURE AddKey( hCalc, cKey )

   LOCAL nNumber := Operand( hCalc, .T. )

   NextEntry( hCalc )
   hCalc[ "op" ] := cKey
   hCalc[ "sub" ] := hCalc[ "done" ] := hCalc[ "typed" ] := .F.
   Tape( hCalc, nNumber, cKey )
   hCalc[ "total" ] += iif( cKey == "+", nNumber, -nNumber )
   hCalc[ "again" ] := nNumber
   hCalc[ "entry" ] := 0
   ShowNumber( hCalc, hCalc[ "total" ] )

   RETURN

STATIC PROCEDURE TimesKey( hCalc, cKey )

   LOCAL nNumber := Operand( hCalc, .F. )

   NextEntry( hCalc )
   hCalc[ "sub" ] := hCalc[ "done" ] := .F.
   Tape( hCalc, nNumber, iif( cKey == "*", "X", "/" ) )
   IF IsZero( hCalc, hCalc[ "total" ] )
      hCalc[ "total" ] := nNumber
   ELSEIF hCalc[ "typed" ]
      Calculate( hCalc, nNumber )
   ENDIF
   hCalc[ "op" ] := cKey
   hCalc[ "entry" ] := 0
   hCalc[ "typed" ] := .F.
   ShowNumber( hCalc, hCalc[ "total" ] )

   RETURN

STATIC PROCEDURE Calculate( hCalc, nNumber )

   SWITCH hCalc[ "op" ]
   CASE "+"
      hCalc[ "total" ] += nNumber
      EXIT
   CASE "-"
      hCalc[ "total" ] -= nNumber
      EXIT
   CASE "*"
      hCalc[ "total" ] *= nNumber
      EXIT
   CASE "/"
      IF nNumber == 0
         Failed( "you can't divide by ZERO!" )
         hCalc[ "total" ] := 0
      ELSE
         hCalc[ "total" ] /= nNumber
      ENDIF
   ENDSWITCH

   RETURN

/* Enter: after a sum the subtotal and then the total, after a product or
   a quotient the total at once. */
STATIC PROCEDURE EnterKey( hCalc )

   LOCAL lTimes := hCalc[ "op" ] $ "*/"

   NextEntry( hCalc )
   IF hCalc[ "sub" ] .OR. lTimes .OR. ;
      ( IsZero( hCalc, hCalc[ "total" ] ) .AND. IsZero( hCalc, hCalc[ "entry" ] ) )
      IF hCalc[ "done" ]
         RETURN
      ENDIF
      IF lTimes .AND. hCalc[ "typed" ]
         Tape( hCalc, hCalc[ "entry" ], iif( hCalc[ "op" ] == "*", "X", "/" ) )
         Calculate( hCalc, hCalc[ "entry" ] )
      ENDIF
      Tape( hCalc, hCalc[ "total" ], iif( lTimes, "=", "*" ) )
      hCalc[ "sub" ] := .F.
      hCalc[ "done" ] := .T.
      hCalc[ "last" ] := hCalc[ "total" ]
      hCalc[ "op" ] := "+"
      ShowNumber( hCalc, hCalc[ "total" ] )
      hCalc[ "total" ] := 0
   ELSE
      IF ! IsZero( hCalc, hCalc[ "entry" ] )
         Tape( hCalc, hCalc[ "entry" ], hCalc[ "op" ] )
         Calculate( hCalc, hCalc[ "entry" ] )
      ENDIF
      hCalc[ "sub" ] := .T.
      Tape( hCalc, hCalc[ "total" ], "S" )
      ShowNumber( hCalc, hCalc[ "total" ] )
   ENDIF
   hCalc[ "entry" ] := 0
   hCalc[ "typed" ] := .F.

   RETURN

/* Del clears the entry, the second one everything. */
STATIC PROCEDURE ClearKey( hCalc )

   LOCAL lAll := hCalc[ "cleared" ]

   NextEntry( hCalc )
   hCalc[ "sub" ] := hCalc[ "done" ] := hCalc[ "typed" ] := .F.
   hCalc[ "entry" ] := 0
   IF lAll
      hCalc[ "total" ] := hCalc[ "last" ] := hCalc[ "again" ] := 0
      hCalc[ "op" ] := "+"
      Tape( hCalc, 0, "C" )
   ELSE
      hCalc[ "cleared" ] := .T.
   ENDIF
   ShowNumber( hCalc, 0 )

   RETURN

/* ----- the screen ---------------------------------------------------- */

STATIC FUNCTION AdderCol( hCalc )
   RETURN hCalc[ "left" ] + iif( hCalc[ "right" ], 40, 0 )

STATIC FUNCTION TapeCol( hCalc )
   RETURN hCalc[ "left" ] + iif( hCalc[ "right" ], 0, 40 )

STATIC PROCEDURE Draw( hCalc )

   LOCAL nTop := hCalc[ "top" ], nLeft := AdderCol( hCalc ), aKey

   DispBegin()
   hb_Shadow( nTop + 2, nLeft + 2, nTop + 22, nLeft + 30 )
   hb_DispBox( nTop + 2, nLeft + 2, nTop + 22, nLeft + 30, BOX_DOUBLE, CLR_BOX )
   hb_DispOutAt( nTop + 2, nLeft + 11, "   Adder   ", CLR_TITLE )
   hb_DispOutAt( nTop + 22, nLeft + 9, "<F-1> for Help", CLR_TITLE )
   hb_DispBox( nTop + 3, nLeft + 6, nTop + 5, nLeft + 27, BOX_DOUBLE, CLR_BOX )
   /* the keys: row, column, height, width, text */
   FOR EACH aKey IN { { 7, 11, 1, 3, "/" }, { 7, 17, 1, 3, "X" }, { 7, 23, 1, 3, "-" }, ;
         { 10, 5, 1, 3, "7" }, { 10, 11, 1, 3, "8" }, { 10, 17, 1, 3, "9" }, { 10, 23, 4, 3, "+" }, ;
         { 13, 5, 1, 3, "4" }, { 13, 11, 1, 3, "5" }, { 13, 17, 1, 3, "6" }, ;
         { 16, 5, 1, 3, "1" }, { 16, 11, 1, 3, "2" }, { 16, 17, 1, 3, "3" }, { 16, 23, 4, 3, "=" }, ;
         { 19, 5, 1, 9, "0" }, { 19, 17, 1, 3, "." } }
      hb_DispBox( nTop + aKey[ 1 ], nLeft + aKey[ 2 ], nTop + aKey[ 1 ] + aKey[ 3 ] + 1, ;
         nLeft + aKey[ 2 ] + aKey[ 4 ] + 1, BOX_SINGLE, CLR_TEXT )
      hb_DispOutAt( nTop + aKey[ 1 ] + 1 + Int( aKey[ 3 ] / 2 ), ;
         nLeft + aKey[ 2 ] + 1 + Int( aKey[ 4 ] / 2 ), aKey[ 5 ], CLR_TITLE )
   NEXT
   IF hCalc[ "showtape" ]
      DrawTape( hCalc )
   ENDIF
   ShowNumber( hCalc, iif( hCalc[ "typed" ], hCalc[ "entry" ], ;
      iif( hCalc[ "done" ], hCalc[ "last" ], hCalc[ "total" ] ) ) )
   DispEnd()

   RETURN

STATIC PROCEDURE DrawTape( hCalc )

   LOCAL nTop := hCalc[ "top" ], nLeft := TapeCol( hCalc ), i, nFirst

   DispBegin()
   hb_Shadow( nTop + 4, nLeft + 6, nTop + 21, nLeft + 33 )
   hb_DispBox( nTop + 4, nLeft + 6, nTop + 21, nLeft + 33, BOX_SINGLE, CLR_TAPEBOX )
   hb_DispOutAt( nTop + 4, nLeft + 17, " TAPE ", "GR+/W" )
   nFirst := Max( 1, Len( hCalc[ "tape" ] ) - 15 )
   FOR i := nFirst TO Len( hCalc[ "tape" ] )
      hb_DispOutAt( nTop + 20 - Len( hCalc[ "tape" ] ) + i, nLeft + 7, hCalc[ "tape", i ], CLR_TAPE )
   NEXT
   DispEnd()

   RETURN

STATIC PROCEDURE Tape( hCalc, nNumber, cSign )

   AAdd( hCalc[ "tape" ], PadL( Commas( nNumber, hCalc[ "decimals" ] ), 22 ) + " " + cSign )
   IF hCalc[ "showtape" ]
      DrawTape( hCalc )
   ENDIF

   RETURN

/* "-1,234,567.89" */
STATIC FUNCTION Commas( nNumber, nDecimals )

   LOCAL cNumber := LTrim( Str( Abs( Round( nNumber, nDecimals ) ), 30, nDecimals ) )
   LOCAL cRest := iif( nDecimals > 0, Right( cNumber, nDecimals + 1 ), "" ), nAt

   cNumber := Left( cNumber, Len( cNumber ) - Len( cRest ) )
   FOR nAt := Len( cNumber ) - 3 TO 1 STEP -3
      cNumber := Stuff( cNumber, nAt + 1, 0, "," )
   NEXT

   RETURN iif( Round( nNumber, nDecimals ) < 0, "-", "" ) + cNumber + cRest

STATIC PROCEDURE ShowNumber( hCalc, nNumber )

   LOCAL cNumber := Commas( nNumber, hCalc[ "decimals" ] )
   LOCAL nTop := hCalc[ "top" ], nLeft := AdderCol( hCalc )

   hb_DispOutAt( nTop + 6, nLeft + 18, iif( hCalc[ "done" ], "   <TOTAL>", ;
      iif( hCalc[ "sub" ], "<SUBTOTAL>", Space( 10 ) ) ), CLR_TEXT )
   IF Len( cNumber ) > 19
      hb_DispOutAt( nTop + 4, nLeft + 7, "  ****  ERROR  **** ", CLR_BOX )
      Failed( "that number is too big to display! I believe the answer was " + cNumber + "." )
      hCalc[ "total" ] := hCalc[ "entry" ] := hCalc[ "last" ] := 0
      cNumber := "0"
   ENDIF
   hb_DispOutAt( nTop + 4, nLeft + 7, PadL( cNumber, 19 ) + " ", CLR_BOX )

   RETURN

STATIC PROCEDURE ScrollTape( hCalc )

   LOCAL nTop := hCalc[ "top" ], nLeft := TapeCol( hCalc ), cColor

   IF Len( hCalc[ "tape" ] ) <= 16
      Failed( "there are only " + hb_ntos( Len( hCalc[ "tape" ] ) ) + ;
         " transactions entered so far. No need to scroll!" )
      RETURN
   ENDIF
   cColor := SetColor( "N/W,W+/N" )
   hb_DispOutAt( nTop + 21, nLeft + 8, " " + Chr( 24 ) + Chr( 25 ) + "-SCROLL  <ESC>-QUIT ", "GR+/W" )
   AChoice( nTop + 5, nLeft + 7, nTop + 20, nLeft + 32, hCalc[ "tape" ],,, Len( hCalc[ "tape" ] ) )
   SetColor( cColor )
   DrawTape( hCalc )

   RETURN

/* ----- messages ------------------------------------------------------ */

STATIC FUNCTION Window( cText, cTitle, cBottom, cColor )

   LOCAL nWidth := 0, nLines := MLCount( cText, 66 ), nTop, nLeft, cScreen, i

   FOR i := 1 TO nLines
      nWidth := Max( nWidth, Len( RTrim( MemoLine( cText, 66, i ) ) ) )
   NEXT
   nWidth := Max( nWidth, Max( Len( cTitle ), Len( cBottom ) ) + 2 )
   nTop := Int( ( MaxRow() - nLines - 1 ) / 2 )
   nLeft := Int( ( MaxCol() - nWidth - 3 ) / 2 )
   cScreen := SaveScreen()
   hb_Shadow( nTop, nLeft, nTop + nLines + 1, nLeft + nWidth + 3 )
   hb_DispBox( nTop, nLeft, nTop + nLines + 1, nLeft + nWidth + 3, BOX_SINGLE, cColor )
   hb_DispOutAt( nTop, nLeft + Int( ( nWidth + 2 - Len( cTitle ) ) / 2 ), " " + cTitle + " ", cColor )
   hb_DispOutAt( nTop + nLines + 1, nLeft + Int( ( nWidth + 2 - Len( cBottom ) ) / 2 ), " " + cBottom + " ", cColor )
   FOR i := 1 TO nLines
      hb_DispOutAt( nTop + i, nLeft + 2, RTrim( MemoLine( cText, 66, i ) ), cColor )
   NEXT
   SetPos( nTop + nLines, nLeft + 2 + Len( RTrim( MemoLine( cText, 66, nLines ) ) ) )

   RETURN cScreen

STATIC PROCEDURE Failed( cText )

   LOCAL cScreen := Window( "I'm sorry but, " + cText, "ERROR", "Press any key to continue...", CLR_ERROR )

   Tone( 70, 5 )
   FT_SInkey( 0 )
   RestScreen( ,,,, cScreen )

   RETURN

STATIC PROCEDURE Help()

   LOCAL cNL := hb_eol(), cScreen

   cScreen := Window( "This Adder works like a desk top calculator. You may add, subtract, " + ;
      "multiply, or divide." + cNL + cNL + ;
      "When adding or subtracting, <ENTER> shows the subtotal and the second " + ;
      "<ENTER> the total. When multiplying or dividing the first <ENTER> gives " + ;
      "the total." + cNL + cNL + ;
      "   <D>ecimals - change # of decimals" + cNL + ;
      "   <M>ove     - the Adder from right to left" + cNL + ;
      "   <T>ape     - turn Tape Display On or Off" + cNL + ;
      "   <S>croll   - the tape display" + cNL + ;
      "   <DEL>      - clear entry, the second time clear ADDER" + cNL + ;
      "   <ESC>      - Quit" + cNL + ;
      "   <F10>      - return a <TOTAL> to the active get", ;
      "ADDER HELP", "press any key to continue...", CLR_TEXT )
   FT_SInkey( 0 )
   RestScreen( ,,,, cScreen )

   RETURN

STATIC FUNCTION AskDecimals( nOld )

   LOCAL cScreen := Window( "How many decimals do you want to display? ", "QUESTION ?", "0 - 8", CLR_TEXT )
   LOCAL cKey := "", nKey

   hb_DispOutAt( Row(), Col() + 1, hb_ntos( nOld ), CLR_BOX )
   DO WHILE ( nKey := FT_SInkey( 0 ) ) != K_ESC .AND. nKey != K_ENTER
      cKey := hb_keyChar( nKey )
      IF ! cKey == "" .AND. cKey $ "012345678"
         nOld := Val( cKey )
         EXIT
      ENDIF
      Tone( 800, 1 )
   ENDDO
   RestScreen( ,,,, cScreen )

   RETURN nOld
