/*
 * tbrowse.prg – the TBColumn and TBrowse classes, TBColumnNew(),
 * TBrowseNew() and TBrowseDB() (part of the rHarbour library).
 *
 * Written for rHarbour after the behaviour of xHarbour (tbrowse.prg,
 * tbcolumn.prg, browdb.prg; Clipper 5.3 compatible). The screen layout
 * (column widths, centring, headings, separator lines, colours, the
 * highlighted cell) and the cursor moves follow xHarbour; the row data is
 * kept in a cache of its own: the data source stays on the record of the
 * cursor row after each stabilization.
 */
/*
 * SPDX-License-Identifier: GPL-2.0-or-later
 *
 * Parts of this file come from xHarbour (source/rtl/tbrowse.prg,
 * tbcolumn.prg) and were changed for rHarbour in 2026:
 *
 * Copyright 1999 Antonio Linares <alinares@fivetech.com>
 * Copyright 2000, '01, '02, 2005 Maurilio Longo <maurilio.longo@libero.it>
 * Copyright 2001 Manu Exposito <maex14@dipusevilla.es>
 * Copyright 2008 Eduardo Fernandes <modalsist@yahoo.com.br>
 * Copyright 2008 xHarbour Dev Team
 *
 * They keep the license of xHarbour: the GNU GPL version 2 or any later
 * version, with the special exception of the Harbour Project. See the
 * files LICENSE, LICENSE-EXCEPTION and NOTICE.md.
 */

#include "hbclass.ch"
#include "inkey.ch"
#include "setcurs.ch"
#include "tbrowse.ch"
#include "button.ch"

/* Pending vertical moves. */
#define MOVE_NONE      0
#define MOVE_UP        1
#define MOVE_DOWN      2
#define MOVE_PGUP      3
#define MOVE_PGDN      4
#define MOVE_TOP       5
#define MOVE_BOTTOM    6
#define MOVE_HORIZ     7

/* Items of the column information arrays (::aCols). */
#define CI_OBJ         1   // the TBColumn
#define CI_TYPE        2   // ValType() of the value at configuration
#define CI_WIDTH       3   // display width
#define CI_CELL        4   // width of the value in the cell
#define CI_PICT        5   // picture
#define CI_SEP         6   // separator on the left of the column
#define CI_FIXED       7   // width cut down to fit next to frozen columns
#define CI_SCRCOL      8   // screen column of the cell
#define CI_HEAD        9   // heading
#define CI_FOOT        10  // footing
#define CI_LEN         10

/* Colour indexes of TBColumn:DefColor. */
#define CLR_STANDARD   1
#define CLR_ENHANCED   2
#define CLR_HEADING    3
#define CLR_FOOTING    4

CREATE CLASS TBColumn

   VAR Cargo

   ACCESS Block            INLINE ::bBlock
   ASSIGN Block( b )       INLINE iif( ValType( b ) == "B", ::bBlock := b, NIL ), ::bBlock
   ACCESS ColorBlock       INLINE ::bColorBlock
   ASSIGN ColorBlock( b )  INLINE iif( ValType( b ) == "B", ::bColorBlock := b, NIL ), ::bColorBlock
   ACCESS ColSep           INLINE ::cColSep
   ASSIGN ColSep( c )      INLINE iif( ValType( c ) == "C", ::cColSep := c, NIL ), ::cColSep
   ACCESS DefColor         INLINE ::aDefColor
   ASSIGN DefColor( a )    INLINE ::aDefColor := TBC_DefColor( a, ::aDefColor )
   ACCESS Footing          INLINE ::cFooting
   ASSIGN Footing( c )     INLINE iif( ValType( c ) == "C", ::cFooting := c, NIL ), ::cFooting
   ACCESS FootSep          INLINE ::cFootSep
   ASSIGN FootSep( c )     INLINE iif( ValType( c ) == "C", ::cFootSep := c, NIL ), ::cFootSep
   ACCESS Heading          INLINE ::cHeading
   ASSIGN Heading( c )     INLINE iif( ValType( c ) == "C", ::cHeading := c, NIL ), ::cHeading
   ACCESS HeadSep          INLINE ::cHeadSep
   ASSIGN HeadSep( c )     INLINE iif( ValType( c ) == "C", ::cHeadSep := c, NIL ), ::cHeadSep
   ACCESS Picture          INLINE ::cPicture
   ASSIGN Picture( c )     INLINE iif( ValType( c ) == "C", ::cPicture := c, NIL ), ::cPicture
   ACCESS Width            INLINE ::nWidth
   ASSIGN Width( n )       INLINE iif( ValType( n ) == "N", ::nWidth := n, NIL ), ::nWidth
   ACCESS PreBlock         INLINE ::bPreBlock
   ASSIGN PreBlock( b )    INLINE iif( ValType( b ) == "B", ::bPreBlock := b, NIL ), ::bPreBlock
   ACCESS PostBlock        INLINE ::bPostBlock
   ASSIGN PostBlock( b )   INLINE iif( ValType( b ) == "B", ::bPostBlock := b, NIL ), ::bPostBlock

   METHOD New( cHeading, bBlock )
   METHOD SetStyle( nStyle, lSetting )
   METHOD AddStyle( nStyle, lSetting )

   PROTECTED:

   VAR bBlock
   VAR bColorBlock
   VAR cColSep
   VAR aDefColor
   VAR cFooting
   VAR cFootSep
   VAR cHeading
   VAR cHeadSep
   VAR cPicture
   VAR nWidth
   VAR bPreBlock
   VAR bPostBlock
   VAR aStyle

ENDCLASS

METHOD New( cHeading, bBlock ) CLASS TBColumn

   ::aDefColor := { 1, 2, 1, 1 }
   ::bColorBlock := {|| NIL }
   ::cHeading := iif( cHeading == NIL .OR. ValType( cHeading ) == "C", iif( cHeading == NIL, "", cHeading ), " " )
   ::cFooting := ""
   ::bBlock := iif( ValType( bBlock ) == "B", bBlock, {|| NIL } )
   ::aStyle := { .F., .F., .F., .F. }

   RETURN Self

METHOD SetStyle( nStyle, lSetting ) CLASS TBColumn

   LOCAL lOld

   IF ValType( nStyle ) != "N" .OR. nStyle < 1 .OR. nStyle > Len( ::aStyle )
      RETURN .F.
   ENDIF
   lOld := ::aStyle[ nStyle ]
   IF ValType( lSetting ) == "L"
      ::aStyle[ nStyle ] := lSetting
   ENDIF

   RETURN lOld

/* Adds a style of the program's own (numbers after TBC_CUSTOM). */
METHOD AddStyle( nStyle, lSetting ) CLASS TBColumn

   IF ValType( nStyle ) == "N" .AND. nStyle > Len( ::aStyle )
      ASize( ::aStyle, nStyle )
      ::aStyle[ nStyle ] := iif( ValType( lSetting ) == "L", lSetting, .F. )
   ENDIF

   RETURN Len( ::aStyle )

/* A DefColor array: one to four colour indexes, the missing ones repeat
   the standard and enhanced colours. */
STATIC FUNCTION TBC_DefColor( aNew, aOld )

   LOCAL a

   IF ValType( aNew ) != "A" .OR. Len( aNew ) == 0
      RETURN aOld
   ENDIF
   a := aNew
   DO CASE
   CASE Len( a ) == 1
      AAdd( a, a[ 1 ] )
      AAdd( a, a[ 1 ] )
      AAdd( a, a[ 1 ] )
   CASE Len( a ) == 2
      AAdd( a, a[ 1 ] )
      AAdd( a, a[ 2 ] )
   CASE Len( a ) == 3
      AAdd( a, a[ 1 ] )
   CASE Len( a ) > 4
      ASize( a, 4 )
   ENDCASE

   RETURN a

FUNCTION TBColumnNew( cHeading, bBlock )
   RETURN TBColumn():New( cHeading, bBlock )

CREATE CLASS TBrowse

   VAR Cargo
   VAR aKeys
   VAR nRow INIT 0
   VAR nCol INIT 0

   ACCESS AutoLite         INLINE ::lAutoLite
   ASSIGN AutoLite( l )    INLINE iif( ValType( l ) == "L", ::lAutoLite := l, NIL ), ::lAutoLite
   ACCESS Border           INLINE ::cBorder
   ASSIGN Border( c )      INLINE ::SetBorder( c )
   ACCESS ColCount         INLINE Len( ::aCols )
   ACCESS ColorSpec        INLINE ::cColorSpec
   ASSIGN ColorSpec( c )   INLINE ::SetColorSpec( c )
   ACCESS ColPos           INLINE ::nColPos
   ASSIGN ColPos( n )      INLINE ::SetColPos( n )
   ACCESS ColSep           INLINE ::cColSep
   ASSIGN ColSep( c )      INLINE ::SetSeparator( 0, c ), c
   ACCESS FootSep          INLINE ::cFootSep
   ASSIGN FootSep( c )     INLINE ::SetSeparator( 1, c ), c
   ACCESS HeadSep          INLINE ::cHeadSep
   ASSIGN HeadSep( c )     INLINE ::SetSeparator( 2, c ), c
   ACCESS Freeze           INLINE ::nFreeze
   ASSIGN Freeze( n )      INLINE ::SetFreeze( n, .T. ), ::lConfigured := .F., ::nFreeze
   ACCESS GoTopBlock       INLINE ::bGoTop
   ASSIGN GoTopBlock( b )  INLINE ::bGoTop := b
   ACCESS GoBottomBlock    INLINE ::bGoBottom
   ASSIGN GoBottomBlock( b ) INLINE ::bGoBottom := b
   ACCESS SkipBlock        INLINE ::bSkip
   ASSIGN SkipBlock( b )   INLINE ::bSkip := iif( ValType( b ) == "B", b, {|| 0 } )
   ACCESS HitBottom        INLINE ::lHitBottom
   ASSIGN HitBottom( l )   INLINE iif( ValType( l ) == "L", ::lHitBottom := l, NIL ), ::lHitBottom
   ACCESS HitTop           INLINE ::lHitTop
   ASSIGN HitTop( l )      INLINE iif( ValType( l ) == "L", ::lHitTop := l, NIL ), ::lHitTop
   ACCESS LeftVisible      INLINE ::nLeftVis
   ACCESS RightVisible     INLINE ::nRightVis
   ACCESS RowCount         INLINE ::nRowCount
   ACCESS RowPos           INLINE ::nRowPos
   ASSIGN RowPos( n )      INLINE ::SetRowPos( n )
   ACCESS Stable           INLINE ::lStable
   ASSIGN Stable( l )      INLINE iif( ValType( l ) == "L", ::lStable := l, NIL ), ::lStable
   ACCESS nTop             INLINE Max( 0, ::nWTop - ::nBorder() )
   ASSIGN nTop( n )        INLINE ::SetCoord( 0, n )
   ACCESS nLeft            INLINE Max( 0, ::nWLeft - ::nBorder() )
   ASSIGN nLeft( n )       INLINE ::SetCoord( 1, n )
   ACCESS nBottom          INLINE Min( ::nWBottom + ::nBorder(), MaxRow() )
   ASSIGN nBottom( n )     INLINE ::SetCoord( 2, n )
   ACCESS nRight           INLINE Min( ::nWRight + ::nBorder(), MaxCol() )
   ASSIGN nRight( n )      INLINE ::SetCoord( 3, n )
   ACCESS Message          INLINE ::cMessage
   ASSIGN Message( c )     INLINE iif( ValType( c ) == "C", ::cMessage := c, NIL ), ::cMessage
   // With mouse events in SET EVENTMASK the mouse position is tested.
   ACCESS mRowPos          INLINE iif( Set( _SET_EVENTMASK ) != INKEY_KEYBOARD, ::HitTest( MRow(), MCol() ), NIL ), ::nMRowPos
   ASSIGN mRowPos( n )     INLINE iif( ValType( n ) == "N", ::nMRowPos := n, NIL ), ::nMRowPos
   ACCESS mColPos          INLINE iif( Set( _SET_EVENTMASK ) != INKEY_KEYBOARD, ::HitTest( MRow(), MCol() ), NIL ), ::nMColPos
   ASSIGN mColPos( n )     INLINE iif( ValType( n ) == "N", ::nMColPos := n, NIL ), ::nMColPos
   ACCESS Style            INLINE ::aStyle

   METHOD New( nTop, nLeft, nBottom, nRight )
   METHOD HitTest( nMRow, nMCol )

   METHOD Up()             INLINE ::MoveTo( MOVE_UP )
   METHOD Down()           INLINE ::MoveTo( MOVE_DOWN )
   METHOD PageUp()         INLINE ::MoveTo( MOVE_PGUP )
   METHOD PageDown()       INLINE ::MoveTo( MOVE_PGDN )
   METHOD GoTop()          INLINE ::MoveTo( MOVE_TOP )
   METHOD GoBottom()       INLINE ::MoveTo( MOVE_BOTTOM )
   METHOD Left()
   METHOD Right()
   METHOD Home()
   METHOD End()
   METHOD PanHome()
   METHOD PanEnd()
   METHOD PanLeft()
   METHOD PanRight()

   METHOD AddColumn( oCol )
   METHOD InsColumn( nPos, oCol )
   METHOD SetColumn( nPos, oCol )
   METHOD GetColumn( xCol )
   METHOD DelColumn( nPos )
   METHOD GetColPos( cName )
   METHOD GetColName( nPos )
   METHOD ColWidth( nPos )
   METHOD ColorRect( aRect, aColors )
   METHOD Hilite()         INLINE ::SetHilite( .T., .F. )
   METHOD DeHilite()       INLINE ::SetHilite( .F., .F. )
   METHOD Configure( nMode )
   METHOD ForceStable()
   METHOD Stabilize()
   METHOD Invalidate()
   METHOD RefreshAll()
   METHOD RefreshCurrent()
   METHOD SetKey( nKey, bBlock )
   METHOD ApplyKey( nKey )
   METHOD SetStyle( nStyle, lSetting )

   HIDDEN:

   VAR nWTop
   VAR nWLeft
   VAR nWBottom
   VAR nWRight
   VAR cBorder
   VAR cColorSpec
   VAR aColors
   VAR cColSep
   VAR cHeadSep
   VAR cFootSep
   VAR lAutoLite
   VAR lManualLite
   VAR aCols
   VAR nFreeze
   VAR nFrozenWidth
   VAR nColPos
   VAR nRowPos
   VAR nLeftVis
   VAR nRightVis
   VAR nRowCount
   VAR nVisWidth
   VAR nRowData
   VAR lHeadings
   VAR lFootings
   VAR nHeadHeight
   VAR nFootHeight
   VAR lHeadLine
   VAR lFootLine
   VAR lColHeadLine
   VAR lColFootLine
   VAR nSpacePre
   VAR nSpaceLast
   VAR nColsWidth
   VAR nColsVisible
   VAR lStable
   VAR lConfigured
   VAR lNeverShown
   VAR lFrame
   VAR aRedraw
   VAR aRowValues
   VAR aRowColors
   VAR aRowData
   VAR nDataRow
   VAR nMove
   VAR nToSkip
   VAR lHitTop
   VAR lHitBottom
   VAR bSkip
   VAR bGoTop
   VAR bGoBottom
   VAR aRects
   VAR aPendingRects
   VAR lRectPainted
   VAR nPrevColPos
   VAR cMessage
   VAR nMRowPos
   VAR nMColPos
   VAR aSepCols
   VAR aStyle

   METHOD nBorder()        INLINE iif( ::cBorder == "", 0, 1 )
   METHOD SetBorder( cBorder )
   METHOD SetColorSpec( cColor )
   METHOD SetSeparator( nType, cSep )
   METHOD SetCoord( nType, nValue )
   METHOD SetColPos( nPos )
   METHOD SetRowPos( nPos )
   METHOD SetFreeze( nCount, lLeft )
   METHOD Moved()
   METHOD MoveTo( nMove )
   METHOD Prepare( lRead )
   METHOD NaturalWidth( oCol )
   METHOD LeftFor( nRight )
   METHOD Layout()
   METHOD DrawFrame()
   METHOD DrawHeadLines()
   METHOD WriteLines( nRow, nCol, cText, nWidth, lHeading, cColor )
   METHOD DoVertical()
   METHOD GoRow( nRow )
   METHOD LoadRow( nRow )
   METHOD FillAll()
   METHOD DrawRow( nRow )
   METHOD DrawBlankRow( nRow )
   METHOD DispCell( nRow, nCol, nColor )
   METHOD CellColors( nRow, nCol )
   METHOD CursorCol()
   METHOD PosCursor()
   METHOD SetHilite( lOn, lAuto )
   METHOD ShiftRects( nShift )
   METHOD InitKeys()

ENDCLASS

METHOD New( nTop, nLeft, nBottom, nRight ) CLASS TBrowse

   nTop := Max( 0, iif( nTop == NIL, 0, nTop ) )
   nLeft := Max( 0, iif( nLeft == NIL, 0, nLeft ) )
   nBottom := Min( MaxRow(), iif( nBottom == NIL, MaxRow(), nBottom ) )
   nRight := Min( MaxCol(), iif( nRight == NIL, MaxCol(), nRight ) )

   ::nWTop := nTop
   ::nWLeft := nLeft
   ::nWBottom := nBottom
   ::nWRight := nRight
   ::nRowCount := nBottom - nTop + 1
   ::nVisWidth := nRight - nLeft + 1
   ::nRowData := nTop
   ::cBorder := ""
   ::cColorSpec := SetColor()
   ::aColors := {}
   ::cColSep := " "
   ::cHeadSep := ""
   ::cFootSep := ""
   ::lAutoLite := .T.
   ::lManualLite := .F.
   ::aCols := {}
   ::nFreeze := 0
   ::nFrozenWidth := 0
   ::nColPos := 1
   ::nRowPos := 1
   ::nLeftVis := 1
   ::nRightVis := 1
   ::lHeadings := .F.
   ::lFootings := .F.
   ::nHeadHeight := 0
   ::nFootHeight := 0
   ::lHeadLine := .F.
   ::lFootLine := .F.
   ::lColHeadLine := .F.
   ::lColFootLine := .F.
   ::nSpacePre := 0
   ::nSpaceLast := 0
   ::nColsWidth := 0
   ::nColsVisible := 0
   ::lStable := .F.
   ::lConfigured := .F.
   ::lNeverShown := .T.
   ::lFrame := .T.
   ::aRedraw := {}
   ::aRowValues := {}
   ::aRowColors := {}
   ::aRowData := {}
   ::nDataRow := 1
   ::nMove := MOVE_NONE
   ::nToSkip := 0
   ::lHitTop := .F.
   ::lHitBottom := .F.
   ::aRects := {}
   ::aPendingRects := {}
   ::lRectPainted := .F.
   ::nPrevColPos := 0
   ::cMessage := ""
   ::nMRowPos := 0
   ::nMColPos := 0
   ::aSepCols := {}
   ::aStyle := { .F., .F., .F., .F., .F., .F. }

   RETURN Self

/* ---------------------------------------------------------------------
   Columns
   --------------------------------------------------------------------- */

METHOD AddColumn( oCol ) CLASS TBrowse

   ::Moved()
   AAdd( ::aCols, TBR_ColInfo( oCol ) )
   IF Len( ::aCols ) == 1
      ::nLeftVis := 1
      ::nColPos := 1
   ENDIF
   IF ! ::lNeverShown .OR. Len( ::aCols ) == 1
      ::Prepare( ! ::lNeverShown )
   ENDIF
   ::lConfigured := .F.

   RETURN Self

METHOD InsColumn( nPos, oCol ) CLASS TBrowse

   IF nPos > 0
      ::Moved()
      IF nPos > Len( ::aCols )
         AAdd( ::aCols, TBR_ColInfo( oCol ) )
      ELSE
         AAdd( ::aCols, NIL )
         AIns( ::aCols, nPos )
         ::aCols[ nPos ] := TBR_ColInfo( oCol )
      ENDIF
      IF ! ::lNeverShown
         ::Prepare( .T. )
      ENDIF
      ::lConfigured := .F.
   ENDIF

   RETURN oCol

METHOD SetColumn( nPos, oCol ) CLASS TBrowse

   LOCAL oOld

   IF nPos > 0 .AND. nPos <= Len( ::aCols )
      ::Moved()
      oOld := ::aCols[ nPos, CI_OBJ ]
      ::aCols[ nPos ] := TBR_ColInfo( oCol )
      IF ! ::lNeverShown
         ::Prepare( .T. )
      ENDIF
      ::lConfigured := .F.
   ENDIF

   RETURN oOld

/* A column by its number or (xHarbour) by its heading. */
METHOD GetColumn( xCol ) CLASS TBrowse

   LOCAL nPos

   IF ValType( xCol ) == "N"
      IF xCol > 0 .AND. xCol <= Len( ::aCols )
         RETURN ::aCols[ xCol, CI_OBJ ]
      ENDIF
   ELSEIF ValType( xCol ) == "C"
      nPos := ::GetColPos( xCol )
      IF nPos > 0
         RETURN ::aCols[ nPos, CI_OBJ ]
      ENDIF
   ENDIF

   RETURN NIL

METHOD GetColPos( cName ) CLASS TBrowse

   LOCAL n

   IF ValType( cName ) == "C" .AND. ! Empty( cName )
      FOR n := 1 TO Len( ::aCols )
         IF Upper( TBR_Str( ::aCols[ n, CI_OBJ ]:Heading ) ) == Upper( cName )
            RETURN n
         ENDIF
      NEXT
   ENDIF

   RETURN 0

METHOD GetColName( nPos ) CLASS TBrowse

   IF ValType( nPos ) == "N" .AND. nPos > 0 .AND. nPos <= Len( ::aCols )
      RETURN TBR_Str( ::aCols[ nPos, CI_OBJ ]:Heading )
   ENDIF

   RETURN ""

METHOD DelColumn( nPos ) CLASS TBrowse

   LOCAL oCol, nCount := Len( ::aCols )

   /* A position out of range is a bound error, as in xHarbour. */
   oCol := ::aCols[ nPos, CI_OBJ ]
   IF ::nPrevColPos == 0
      ::nPrevColPos := ::nColPos
   ENDIF
   ::Moved()
   IF nPos == ::nColPos .OR. nPos == nCount .OR. ::nColPos == nCount .OR. ::nRightVis == nCount
      IF ::nLeftVis == ::nRightVis .AND. ::nLeftVis > 1
         ::nLeftVis--
      ENDIF
      ::nRightVis--
      IF ::nColPos == nCount
         ::nColPos--
      ENDIF
   ENDIF
   ADel( ::aCols, nPos )
   ASize( ::aCols, nCount - 1 )
   IF Len( ::aCols ) < ::nFreeze
      ::nFreeze := 0
   ENDIF
   IF Len( ::aCols ) == 0
      ::lNeverShown := .T.
      ::aRedraw := {}
   ENDIF
   IF ! ::lNeverShown
      ::Prepare( .T. )
   ENDIF
   ::lConfigured := .F.

   RETURN oCol

METHOD ColWidth( nPos ) CLASS TBrowse

   IF ValType( nPos ) == "N" .AND. nPos > 0 .AND. nPos <= Len( ::aCols )
      RETURN ::aCols[ nPos, CI_WIDTH ]
   ENDIF

   RETURN 0

STATIC FUNCTION TBR_ColInfo( oCol )

   LOCAL aCol := Array( CI_LEN )

   aCol[ CI_OBJ ] := oCol
   aCol[ CI_TYPE ] := ""
   aCol[ CI_WIDTH ] := 0
   aCol[ CI_CELL ] := 0
   aCol[ CI_PICT ] := ""
   aCol[ CI_SEP ] := ""
   aCol[ CI_FIXED ] := .F.
   aCol[ CI_SCRCOL ] := 0
   aCol[ CI_HEAD ] := ""
   aCol[ CI_FOOT ] := ""

   RETURN aCol

/* ---------------------------------------------------------------------
   Properties
   --------------------------------------------------------------------- */

METHOD SetBorder( cBorder ) CLASS TBrowse

   IF ValType( cBorder ) == "C" .AND. ( Len( cBorder ) == 0 .OR. Len( cBorder ) == 8 )
      IF ::cBorder == "" .AND. ! cBorder == ""
         ::nWTop := Min( ::nWTop + 1, MaxRow() )
         ::nWLeft := Min( ::nWLeft + 1, MaxCol() )
         ::nWBottom := Max( 0, ::nWBottom - 1 )
         ::nWRight := Max( 0, ::nWRight - 1 )
      ELSEIF ! ::cBorder == "" .AND. cBorder == ""
         ::nWTop := Max( 0, ::nWTop - 1 )
         ::nWLeft := Max( 0, ::nWLeft - 1 )
         ::nWBottom := Min( MaxRow(), ::nWBottom + 1 )
         ::nWRight := Min( MaxCol(), ::nWRight + 1 )
      ENDIF
      ::cBorder := cBorder
      ::Configure( 0 )
   ENDIF

   RETURN ::cBorder

METHOD SetColorSpec( cColor ) CLASS TBrowse

   IF ValType( cColor ) == "C" .AND. ! Empty( cColor )
      cColor := StrTran( cColor, " ", "" )
      ::lConfigured := .F.
      ::aColors := TBR_ColorList( cColor )
      ::cColorSpec := cColor
   ENDIF

   RETURN ::cColorSpec

METHOD SetSeparator( nType, cSep ) CLASS TBrowse

   ::lConfigured := .F.
   IF ValType( cSep ) == "C"
      DO CASE
      CASE nType == 0
         ::cColSep := cSep
      CASE nType == 1
         ::cFootSep := cSep
         ::lFootLine := Len( cSep ) > 0
      CASE nType == 2
         ::cHeadSep := cSep
         ::lHeadLine := Len( cSep ) > 0
      ENDCASE
   ENDIF

   RETURN Self

/* nTop, nLeft, nBottom, nRight: the window inside the border. */
METHOD SetCoord( nType, nValue ) CLASS TBrowse

   LOCAL nB := ::nBorder(), n

   IF nValue == NIL
      nValue := 0
   ENDIF
   ::lConfigured := .F.
   DO CASE
   CASE nType == 0
      n := ::nWTop := Max( 0, Min( nValue + nB, MaxRow() ) )
   CASE nType == 1
      n := ::nWLeft := Max( 0, Min( nValue + nB, MaxCol() ) )
   CASE nType == 2
      n := ::nWBottom := Min( MaxRow(), Max( 0, nValue - nB ) )
   OTHERWISE
      n := ::nWRight := Min( MaxCol(), Max( 0, nValue - nB ) )
   ENDCASE
   IF nType == 1 .OR. nType == 3
      ::nVisWidth := ::nWRight - ::nWLeft + 1
   ELSE
      ::nRowCount := ::nWBottom - ::nWTop + 1 - ;
         iif( ::lHeadings, ::nHeadHeight, 0 ) - iif( ::lFootings, ::nFootHeight, 0 ) - ;
         iif( ::lHeadLine .OR. ::lColHeadLine, 1, 0 ) - iif( ::lFootLine .OR. ::lColFootLine, 1, 0 )
   ENDIF

   RETURN n

/* ColPos := n: a jump to a column, shown at once when the browse is
   stable. */
METHOD SetColPos( nPos ) CLASS TBrowse

   IF nPos == NIL
      nPos := 0
   ENDIF
   IF ::lNeverShown .OR. ( ! ::lStable .AND. nPos <= ::nRightVis .AND. nPos >= ::nLeftVis )
      ::nColPos := nPos
      RETURN nPos
   ENDIF
   IF nPos != 0 .AND. nPos != ::nColPos
      ::Moved()
      IF nPos <= ::nRightVis .AND. nPos >= Max( ::nLeftVis, ::nFreeze )
         ::nColPos := nPos
      ELSE
         IF nPos > ::nColPos
            IF nPos <= Len( ::aCols )
               ::nRightVis := nPos
               ::nLeftVis := ::LeftFor( ::nRightVis )
               ::nColPos := nPos
            ENDIF
         ELSEIF nPos >= 1
            DO WHILE ::nLeftVis > nPos .AND. ::nRightVis > 1
               ::nRightVis--
               ::nLeftVis := ::LeftFor( ::nRightVis )
            ENDDO
            ::nColPos := nPos
         ENDIF
         ::Invalidate()
      ENDIF
      ::ForceStable()
   ENDIF

   RETURN ::nColPos

/* RowPos := n: the current record goes to row n. As in xHarbour, row 1
   of a stable browse means GoTop(). */
METHOD SetRowPos( nPos ) CLASS TBrowse

   IF ValType( nPos ) == "N" .AND. nPos >= 1 .AND. nPos <= ::nRowCount .AND. nPos != ::nRowPos
      ::nMove := MOVE_NONE
      ::nToSkip := 0
      IF ::lStable .AND. nPos == 1
         ::GoTop()
      ENDIF
      ::Moved()
      ::nRowPos := nPos
      ::nDataRow := nPos
   ENDIF

   RETURN ::nRowPos

/* Freeze := n: the first n columns stay on the left. */
METHOD SetFreeze( nCount, lLeft ) CLASS TBrowse

   LOCAL n, nCols := Len( ::aCols ), aCol, nGuard

   IF ValType( nCount ) != "N"
      RETURN ::nFreeze
   ENDIF
   ::nFreeze := Max( 0, Min( nCount, nCols ) )
   ::nFrozenWidth := 0
   IF ::lNeverShown
      RETURN nCount
   ENDIF
   FOR n := 1 TO ::nFreeze
      ::nFrozenWidth += ::aCols[ n, CI_WIDTH ]
      IF n < nCols .AND. ::aCols[ n, CI_WIDTH ] > 0
         ::nFrozenWidth += Len( ::aCols[ n + 1, CI_SEP ] )
      ENDIF
   NEXT
   IF ::nFrozenWidth >= ::nVisWidth
      ::nFrozenWidth := 0
      ::nFreeze := 0
      nCount := 0
      ::RefreshAll()
   ENDIF
   /* The columns after the frozen ones are cut to the space left. */
   FOR n := ::nFreeze + 1 TO nCols
      aCol := ::aCols[ n ]
      aCol[ CI_WIDTH ] := ::NaturalWidth( aCol[ CI_OBJ ] )
      aCol[ CI_FIXED ] := .F.
      IF ::nFreeze > 0 .AND. ::nFrozenWidth + aCol[ CI_WIDTH ] > ::nVisWidth
         aCol[ CI_WIDTH ] := ::nVisWidth - ::nFrozenWidth
         aCol[ CI_FIXED ] := .T.
      ENDIF
      aCol[ CI_CELL ] := Min( aCol[ CI_WIDTH ], TBR_ValLen( Eval( aCol[ CI_OBJ ]:Block ), aCol[ CI_TYPE ], aCol[ CI_PICT ] ) )
   NEXT
   IF lLeft == .T.
      nGuard := 2 * nCols + 2
      IF ::nFreeze > 0
         IF ::nColPos <= ::nFreeze
            DO WHILE nGuard-- > 0
               ::nLeftVis := ::LeftFor( ::nRightVis )
               IF ::nLeftVis == ::nFreeze + 1 .OR. nCols == ::nFreeze
                  EXIT
               ENDIF
               IF ::nRightVis > ::nFreeze .AND. ::nLeftVis > ::nFreeze + 1
                  ::nRightVis--
               ELSE
                  ::nRightVis++
               ENDIF
            ENDDO
         ELSE
            DO WHILE nGuard-- > 0
               ::nLeftVis := ::LeftFor( ::nRightVis )
               IF ::nColPos >= ::nLeftVis .AND. ::nColPos <= ::nRightVis
                  EXIT
               ENDIF
               IF ::nColPos < ::nRightVis
                  ::nRightVis--
               ELSE
                  ::nRightVis++
               ENDIF
            ENDDO
         ENDIF
      ELSE
         DO WHILE nGuard-- > 0
            ::nLeftVis := ::LeftFor( ::nRightVis )
            IF ::nColPos >= ::nLeftVis .OR. ::nRightVis <= 1
               EXIT
            ENDIF
            ::nRightVis--
         ENDDO
      ENDIF
   ENDIF

   RETURN nCount

METHOD SetStyle( nStyle, lSetting ) CLASS TBrowse

   LOCAL n

   IF ValType( nStyle ) == "N"
      FOR n := Len( ::aStyle ) + 1 TO nStyle
         AAdd( ::aStyle, .F. )
      NEXT
      IF ValType( lSetting ) == "L"
         ::aStyle[ nStyle ] := lSetting
      ENDIF
   ENDIF

   RETURN Self

/* ---------------------------------------------------------------------
   Configuration
   --------------------------------------------------------------------- */

/* Width of a column: its Width, otherwise the widest of the value, the
   heading lines and the footing lines; at most the browse width. */
METHOD NaturalWidth( oCol ) CLASS TBrowse

   LOCAL nWidth := 0, xValue

   IF oCol:Width != NIL
      RETURN Min( oCol:Width, ::nVisWidth )
   ENDIF
   IF ValType( oCol:Block ) == "B"
      xValue := Eval( oCol:Block )
      nWidth := TBR_ValLen( xValue, ValType( xValue ), oCol:Picture )
      nWidth := Max( nWidth, TBR_LinesWidth( TBR_Str( oCol:Heading ) ) )
      nWidth := Max( nWidth, TBR_LinesWidth( TBR_Str( oCol:Footing ) ) )
   ENDIF

   RETURN Min( nWidth, ::nVisWidth )

/* Column information, headings and footings, the number of data rows.
   Before the first display a new column is not read yet (as in
   xHarbour, RowCount does not count its heading then). */
METHOD Prepare( lRead ) CLASS TBrowse

   LOCAL aCol, oCol, xValue

   ::lHeadings := .F.
   ::lFootings := .F.
   ::lColHeadLine := .F.
   ::lColFootLine := .F.
   ::lFrame := .T.
   ::nHeadHeight := 0
   ::nFootHeight := 0
   FOR EACH aCol IN ::aCols
      oCol := aCol[ CI_OBJ ]
      IF ! lRead
         LOOP
      ENDIF
      xValue := Eval( oCol:Block )
      aCol[ CI_TYPE ] := ValType( xValue )
      aCol[ CI_HEAD ] := TBR_Str( oCol:Heading )
      aCol[ CI_FOOT ] := TBR_Str( oCol:Footing )
      aCol[ CI_PICT ] := iif( Empty( oCol:Picture ), "", oCol:Picture )
      IF ! aCol[ CI_FIXED ]
         aCol[ CI_WIDTH ] := ::NaturalWidth( oCol )
      ENDIF
      aCol[ CI_CELL ] := Min( aCol[ CI_WIDTH ], TBR_ValLen( xValue, aCol[ CI_TYPE ], aCol[ CI_PICT ] ) )
      aCol[ CI_SEP ] := iif( oCol:ColSep != NIL, oCol:ColSep, ::cColSep )
      IF aCol[ CI_TYPE ] == "D" .AND. Empty( aCol[ CI_PICT ] )
         aCol[ CI_PICT ] := "@D"
      ENDIF
   NEXT
   FOR EACH aCol IN ::aCols
      IF ! Empty( aCol[ CI_HEAD ] )
         ::lHeadings := .T.
         ::nHeadHeight := Max( ::nHeadHeight, TBR_LineCount( aCol[ CI_HEAD ] ) )
      ENDIF
      IF ! Empty( aCol[ CI_FOOT ] )
         ::lFootings := .T.
         ::nFootHeight := Max( ::nFootHeight, TBR_LineCount( aCol[ CI_FOOT ] ) )
      ENDIF
      IF ! Empty( aCol[ CI_OBJ ]:HeadSep )
         ::lColHeadLine := .T.
      ENDIF
      IF ! Empty( aCol[ CI_OBJ ]:FootSep )
         ::lColFootLine := .T.
      ENDIF
   NEXT
   IF Empty( ::aColors )
      ::aColors := TBR_ColorList( ::cColorSpec )
   ENDIF
   /* Too small a window drops footings, headings and separator lines. */
   DO WHILE .T.
      ::nVisWidth := ::nWRight - ::nWLeft + 1
      ::nRowCount := ::nWBottom - ::nWTop + 1 - ;
         iif( ::lHeadings, ::nHeadHeight, 0 ) - iif( ::lFootings, ::nFootHeight, 0 ) - ;
         iif( ::lHeadLine .OR. ::lColHeadLine, 1, 0 ) - iif( ::lFootLine .OR. ::lColFootLine, 1, 0 )
      IF ::nRowCount <= 0
         IF ::lFootings
            ::nFootHeight--
            IF ::nFootHeight == 0
               ::lFootings := .F.
            ENDIF
            LOOP
         ENDIF
         IF ::lHeadings
            ::nHeadHeight--
            IF ::nHeadHeight == 0
               ::lHeadings := .F.
            ENDIF
            LOOP
         ENDIF
         IF ::lFootLine
            ::lFootLine := .F.
            LOOP
         ENDIF
         IF ::lHeadLine
            ::lHeadLine := .F.
            LOOP
         ENDIF
      ENDIF
      EXIT
   ENDDO

   RETURN Self

/* Configure( [nMode] ): reads the columns again (mode 0) and lays the
   browse out anew at the next stabilization. Mode 2, which the browse uses
   itself after a change of a property, keeps the column information: as in
   xHarbour, a new ColSep or heading of a browse already shown appears only
   after Configure(). Mode 1 only reads the columns. */
METHOD Configure( nMode ) CLASS TBrowse

   LOCAL nFreeze, aRect

   IF ValType( nMode ) != "N" .OR. nMode < 0 .OR. nMode > 2
      nMode := 0
   ENDIF
   IF ::nColPos > Len( ::aCols )
      ::nColPos := Len( ::aCols )
   ENDIF
   IF nMode < 2 .OR. ::lNeverShown
      ::Prepare( nMode == 0 .OR. ! ::lNeverShown )
   ENDIF
   IF nMode == 1
      RETURN Self
   ENDIF
   ::nRowData := ::nWTop + iif( ::lHeadings, ::nHeadHeight, 0 ) + ;
      iif( ::lHeadLine .OR. ::lColHeadLine, 1, 0 ) - 1
   IF Len( ::aRedraw ) != ::nRowCount .AND. ::nRowCount > 0
      ::aRedraw := Array( ::nRowCount )
      ::aRowValues := Array( ::nRowCount )
      ::aRowColors := Array( ::nRowCount )
      ::aRowData := Array( ::nRowCount )
      AFill( ::aRowData, .F. )
      ::nDataRow := Max( 1, Min( ::nDataRow, ::nRowCount ) )
   ENDIF
   FOR EACH aRect IN ::aPendingRects
      AAdd( ::aRects, aRect )
   NEXT
   ::aPendingRects := {}
   ::Invalidate()
   nFreeze := ::nFreeze
   IF nFreeze > 0
      ::SetFreeze( 0 )
   ENDIF
   ::SetFreeze( nFreeze, .T. )
   ::lConfigured := .T.

   RETURN Self

/* The leftmost unfrozen column that lets the columns up to nRight fit. */
METHOD LeftFor( nRight ) CLASS TBrowse

   LOCAL nWidth := ::nFrozenWidth, nCol := Min( nRight, Len( ::aCols ) )

   DO WHILE nCol > ::nFreeze
      nWidth += ::aCols[ nCol, CI_WIDTH ] + iif( nCol == ::nFreeze + 1, 0, Len( ::aCols[ nCol, CI_SEP ] ) )
      IF nWidth > ::nVisWidth
         EXIT
      ENDIF
      nCol--
   ENDDO
   IF nCol < Len( ::aCols )
      nCol++
   ENDIF
   DO WHILE nCol <= nRight .AND. nCol <= Len( ::aCols ) .AND. ::aCols[ nCol, CI_WIDTH ] == 0
      nCol++
   ENDDO

   RETURN Max( 1, Min( Min( nCol, nRight ), Len( ::aCols ) ) )

/* The visible columns: the frozen ones and as many as fit from the left
   visible column, with the current column among them; the free space is
   split before and after them. */
METHOD Layout() CLASS TBrowse

   LOCAL nCols := Len( ::aCols ), nWidth := 0, nVisible := 0, nAdd := 0
   LOCAL nTryLeft, nFrozen, nLeftCol

   IF ::nFreeze > 0
      DO WHILE nVisible < ::nFreeze .AND. nVisible < nCols
         nAdd := ::aCols[ nVisible + 1, CI_WIDTH ]
         IF nVisible > 0 .AND. ::aCols[ nVisible, CI_WIDTH ] > 0
            nAdd += Len( ::aCols[ nVisible + 1, CI_SEP ] )
         ENDIF
         IF nWidth + nAdd > ::nVisWidth
            EXIT
         ENDIF
         nWidth += nAdd
         nVisible++
      ENDDO
      IF nWidth + nAdd > ::nVisWidth .AND. nVisible < ::nFreeze
         ::nFreeze := 0
         ::nColsWidth := 0
         ::nRightVis := nVisible
         ::nColsVisible := nVisible
         RETURN Self
      ENDIF
      IF ::nLeftVis <= ::nFreeze
         ::nLeftVis := ::nFreeze + 1
      ENDIF
   ENDIF
   nFrozen := nWidth
   nTryLeft := ::nLeftVis
   IF ::nFreeze == 0 .AND. nTryLeft > ::nColPos
      nTryLeft := ::nColPos
   ENDIF
   DO WHILE .T.
      nVisible := Max( 0, nTryLeft - 1 )
      DO WHILE nVisible < nCols
         nLeftCol := iif( ::nFreeze > 0 .AND. nVisible + 1 == nTryLeft, ::nFreeze, nVisible )
         nAdd := ::aCols[ nVisible + 1, CI_WIDTH ]
         IF ( nVisible >= nTryLeft .OR. ::nFreeze > 0 ) .AND. nLeftCol > 0 .AND. ;
               ::aCols[ nLeftCol, CI_WIDTH ] > 0
            nAdd += Len( ::aCols[ nVisible + 1, CI_SEP ] )
         ENDIF
         IF nWidth + nAdd > ::nVisWidth
            EXIT
         ENDIF
         nWidth += nAdd
         nVisible++
      ENDDO
      IF ::nColPos <= ::nFreeze .OR. ( nTryLeft <= ::nColPos .AND. ::nColPos <= nVisible ) .OR. ;
            nTryLeft >= nCols
         EXIT
      ENDIF
      nTryLeft++
      nWidth := nFrozen
   ENDDO
   ::nLeftVis := Max( 1, nTryLeft )
   ::nRightVis := Max( 1, nVisible )
   ::nColsVisible := Max( 1, nVisible )
   ::nColsWidth := nWidth
   ::nSpacePre := Int( ( ::nVisWidth - ::nColsWidth ) / 2 )
   ::nSpaceLast := ::nVisWidth - ::nSpacePre - ::nColsWidth

   RETURN Self

/* ---------------------------------------------------------------------
   Moves
   --------------------------------------------------------------------- */

/* Every move: the hit flags go off and a stable browse takes the
   highlight off the current cell. */
METHOD Moved() CLASS TBrowse

   ::lHitTop := .F.
   ::lHitBottom := .F.
   IF ::lStable
      IF ! ::lManualLite
         ::SetHilite( .F., .T. )
      ENDIF
      ::lStable := .F.
   ENDIF

   RETURN Self

/* Vertical moves wait for the next stabilization; several Up() or Down()
   add up. */
METHOD MoveTo( nMove ) CLASS TBrowse

   IF ::lStable
      ::nMove := MOVE_NONE
      ::nToSkip := 0
   ELSE
      IF ::nMove != MOVE_NONE .AND. ( ::nMove != nMove .OR. Abs( ::nToSkip ) >= ::nRowCount - 1 )
         ::ForceStable()
      ENDIF
      ::nColPos := Max( Min( ::nColPos, Len( ::aCols ) ), 1 )
      IF ! ::lConfigured .OR. ::lNeverShown
         IF ::lNeverShown
            ::Configure( 0 )
         ENDIF
         ::Configure( 2 )
      ENDIF
   ENDIF
   ::Moved()
   DO CASE
   CASE nMove == MOVE_UP
      ::nToSkip--
   CASE nMove == MOVE_DOWN
      ::nToSkip++
   CASE nMove == MOVE_PGUP
      ::nToSkip := -( ( ::nRowPos - 1 ) + ::nRowCount )
   CASE nMove == MOVE_PGDN
      ::nToSkip := ( ::nRowCount - ::nRowPos ) + ::nRowCount
   CASE nMove == MOVE_TOP
      IF ValType( ::bGoTop ) == "B"
         Eval( ::bGoTop )
      ENDIF
      ::nDataRow := 1
      ::nToSkip := 0
   CASE nMove == MOVE_BOTTOM
      ::nToSkip := TBR_ToBottom( ::bGoBottom, ::bSkip, ::nRowCount )
      ::nDataRow := ::nToSkip + 1
   ENDCASE
   ::nMove := nMove

   RETURN Self

/* GoBottom: the last record, then back as many rows as fit above it;
   returns how many did. */
STATIC FUNCTION TBR_ToBottom( bGoBottom, bSkip, nRows )

   LOCAL nBack

   IF ValType( bGoBottom ) == "B"
      Eval( bGoBottom )
   ENDIF
   nBack := iif( ValType( bSkip ) == "B", Eval( bSkip, -( nRows - 1 ) ), 0 )
   IF ValType( bGoBottom ) == "B"
      Eval( bGoBottom )
   ELSEIF ! Empty( nBack )
      Eval( bSkip, Abs( nBack ) )
   ENDIF

   RETURN iif( Empty( nBack ), 0, Min( Abs( nBack ), nRows - 1 ) )

METHOD Right() CLASS TBrowse

   ::MoveTo( MOVE_HORIZ )
   IF ::nColPos < ::nRightVis
      ::nColPos++
   ELSEIF ::nColPos < Len( ::aCols )
      ::nRightVis++
      ::nLeftVis := ::LeftFor( ::nRightVis )
      ::nColPos++
      ::Invalidate()
   ELSE
      ::nColPos++
   ENDIF

   RETURN Self

METHOD Left() CLASS TBrowse

   LOCAL nLeft

   ::MoveTo( MOVE_HORIZ )
   IF ::nColPos > ::nLeftVis .OR. ( ::nColPos <= ::nFreeze + 1 .AND. ::nColPos > 1 )
      ::nColPos--
   ELSEIF ::nColPos <= Max( ::nLeftVis, ::nFreeze ) .AND. ::nColPos > 1
      nLeft := ::nLeftVis
      DO WHILE nLeft == ::nLeftVis .AND. ::nRightVis > 1
         ::nRightVis--
         ::nLeftVis := ::LeftFor( ::nRightVis )
      ENDDO
      ::nColPos--
      ::Invalidate()
   ELSE
      ::nColPos--
   ENDIF

   RETURN Self

METHOD Home() CLASS TBrowse

   ::MoveTo( MOVE_HORIZ )
   IF ::nColPos != ::nLeftVis
      ::nColPos := ::nLeftVis
      ::Invalidate()
   ENDIF

   RETURN Self

METHOD End() CLASS TBrowse

   ::MoveTo( MOVE_HORIZ )
   IF ::nColPos < ::nRightVis
      ::nColPos := ::nRightVis
      ::Invalidate()
   ELSE
      ::nColPos := ::nRightVis
   ENDIF

   RETURN Self

METHOD PanHome() CLASS TBrowse

   ::MoveTo( MOVE_HORIZ )
   IF ::nColPos > 1
      IF ::nLeftVis > ::nFreeze + 1
         ::nLeftVis := ::nFreeze + 1
         ::nColPos := 1
         ::Invalidate()
      ELSE
         ::nColPos := 1
         ::RefreshCurrent()
      ENDIF
   ELSE
      ::nColPos := 1
   ENDIF

   RETURN Self

METHOD PanEnd() CLASS TBrowse

   ::MoveTo( MOVE_HORIZ )
   IF ::nColPos < Len( ::aCols )
      IF ::nRightVis < Len( ::aCols )
         ::nRightVis := Len( ::aCols )
         ::nLeftVis := ::LeftFor( ::nRightVis )
         ::nColPos := ::nRightVis
         ::Invalidate()
      ELSE
         ::nColPos := ::nRightVis
         ::RefreshCurrent()
      ENDIF
   ELSE
      ::nColPos := Len( ::aCols )
   ENDIF

   RETURN Self

METHOD PanRight() CLASS TBrowse

   LOCAL nLeft

   ::MoveTo( MOVE_HORIZ )
   IF ::nRightVis < Len( ::aCols )
      nLeft := ::nLeftVis
      DO WHILE nLeft == ::nLeftVis .AND. ::nRightVis < Len( ::aCols )
         ::nRightVis++
         ::nLeftVis := ::LeftFor( ::nRightVis )
      ENDDO
      ::nColPos := Max( ::nColPos, ::nLeftVis )
      ::Invalidate()
   ENDIF

   RETURN Self

METHOD PanLeft() CLASS TBrowse

   LOCAL nLeft

   ::MoveTo( MOVE_HORIZ )
   IF ::nLeftVis > ::nFreeze + 1
      nLeft := ::nLeftVis
      DO WHILE nLeft == ::nLeftVis .AND. ::nRightVis > 1
         ::nRightVis--
         ::nLeftVis := ::LeftFor( ::nRightVis )
      ENDDO
      ::nColPos := Min( ::nColPos, ::nRightVis )
      ::Invalidate()
   ENDIF

   RETURN Self

/* ---------------------------------------------------------------------
   Refresh
   --------------------------------------------------------------------- */

METHOD Invalidate() CLASS TBrowse

   AFill( ::aRedraw, .T. )
   AFill( ::aRowValues, NIL )
   ::lFrame := .T.
   ::lStable := .F.

   RETURN Self

METHOD RefreshAll() CLASS TBrowse

   ::lHitTop := .F.
   ::lHitBottom := .F.
   AFill( ::aRedraw, .T. )
   AFill( ::aRowValues, NIL )
   ::lStable := .F.

   RETURN Self

METHOD RefreshCurrent() CLASS TBrowse

   LOCAL n

   IF ! Empty( ::aRedraw ) .AND. ::nRowPos > 0 .AND. ::nRowPos <= Len( ::aRedraw )
      ::aRedraw[ ::nRowPos ] := .T.
      ::aRowValues[ ::nRowPos ] := NIL
      FOR n := Len( ::aRects ) TO 1 STEP -1
         IF ::aRects[ n, 1 ] == ::nRowPos
            ADel( ::aRects, n )
            ASize( ::aRects, Len( ::aRects ) - 1 )
         ENDIF
      NEXT
   ENDIF
   ::lStable := .F.

   RETURN Self

/* ColorRect( { nTop, nLeft, nBottom, nRight }, { nStandard, nEnhanced } ):
   colours of a block of cells until they scroll away or the rows are read
   again. */
METHOD ColorRect( aRect, aColors ) CLASS TBrowse

   LOCAL nRow

   /* As in xHarbour, a stable browse ignores it while a key waits. */
   IF ::lStable .AND. NextKey() != 0
      RETURN Self
   ENDIF
   IF ValType( aRect ) != "A" .OR. ValType( aColors ) != "A" .OR. Len( aRect ) != 4 .OR. Len( aColors ) != 2
      RETURN Self
   ENDIF
   IF ValType( aRect[ 1 ] ) != "N" .OR. ValType( aRect[ 2 ] ) != "N" .OR. ValType( aRect[ 3 ] ) != "N" .OR. ;
         ValType( aRect[ 4 ] ) != "N" .OR. ValType( aColors[ 1 ] ) != "N" .OR. ValType( aColors[ 2 ] ) != "N"
      RETURN Self
   ENDIF
   IF aRect[ 1 ] < 1 .OR. aRect[ 2 ] < 1 .OR. aRect[ 3 ] < aRect[ 1 ] .OR. aRect[ 4 ] < aRect[ 2 ] .OR. ;
         aRect[ 3 ] > ::nRowCount .OR. aRect[ 4 ] > Len( ::aCols )
      ::aRects := {}
      RETURN Self
   ENDIF
   IF ::lConfigured
      FOR nRow := aRect[ 1 ] TO aRect[ 3 ]
         AAdd( ::aRects, { nRow, aRect[ 2 ], aRect[ 4 ], AClone( aColors ) } )
         IF nRow <= Len( ::aRedraw )
            ::aRedraw[ nRow ] := .T.
         ENDIF
      NEXT
      ::lRectPainted := .T.
      ::ForceStable()
   ELSE
      FOR nRow := aRect[ 1 ] TO aRect[ 3 ]
         AAdd( ::aPendingRects, { nRow, aRect[ 2 ], aRect[ 4 ], AClone( aColors ) } )
      NEXT
   ENDIF

   RETURN Self

/* Rows of ColorRect() move with the data when the rows scroll. */
METHOD ShiftRects( nShift ) CLASS TBrowse

   LOCAL aNew := {}, aRect

   FOR EACH aRect IN ::aRects
      aRect[ 1 ] -= nShift
      IF aRect[ 1 ] >= 1 .AND. aRect[ 1 ] <= ::nRowCount
         AAdd( aNew, aRect )
      ENDIF
   NEXT
   ::aRects := aNew

   RETURN Self

/* ---------------------------------------------------------------------
   Stabilization
   --------------------------------------------------------------------- */

METHOD ForceStable() CLASS TBrowse

   ::lStable := .F.
   ::Stabilize()

   RETURN Self

/* Draws what is out of date in one go and returns .T. */
METHOD Stabilize() CLASS TBrowse

   LOCAL nCursor, nRow, lFull, nMove

   IF Len( ::aCols ) == 0 .OR. ::lStable
      IF Len( ::aCols ) > 0
         ::PosCursor()
      ENDIF
      RETURN .T.
   ENDIF
   IF ::nPrevColPos > 0
      ::nColPos := Min( ::nPrevColPos, Len( ::aCols ) )
      ::nPrevColPos := 0
   ENDIF
   DispBegin()
   ::nColPos := Max( Min( ::nColPos, Len( ::aCols ) ), 1 )
   IF ! ::lConfigured .OR. ::lNeverShown
      IF ::lNeverShown
         ::Configure( 0 )
      ENDIF
      ::Configure( 2 )
   ENDIF
   IF ::lNeverShown
      ::lNeverShown := .F.
      IF ::nFreeze > 0
         ::SetFreeze( ::nFreeze )
      ENDIF
   ENDIF
   nCursor := SetCursor( SC_NONE )
   nMove := ::nMove
   IF ::lFrame
      ::DrawFrame()
      IF nMove == MOVE_NONE .AND. ValType( ::bSkip ) == "B"
         Eval( ::bSkip, 0 )
      ENDIF
   ENDIF
   IF nMove != MOVE_NONE
      ::DoVertical()
   ENDIF
   ::nMove := MOVE_NONE
   ::nToSkip := 0

   lFull := AScan( ::aRedraw, .F. ) == 0 .AND. AScan( ::aRowValues, {| x | x != NIL } ) == 0
   IF lFull
      ::FillAll()
   ENDIF
   FOR nRow := 1 TO ::nRowCount
      IF ::aRedraw[ nRow ]
         /* The data source follows the drawn rows (xHarbour syncs it to
            each row it draws). */
         IF ::aRowValues[ nRow ] == NIL
            ::LoadRow( nRow )
         ELSEIF ::aRowData[ nRow ]
            ::GoRow( nRow )
         ENDIF
         ::DrawRow( nRow )
      ENDIF
   NEXT
   /* Without a move the cursor row is at most the last row read (as in
      xHarbour, also when only some rows were drawn). */
   IF nMove == MOVE_NONE .AND. ::nRowPos > ::nDataRow
      ::nRowPos := ::nDataRow
   ENDIF
   ::GoRow( ::nRowPos )
   ::lStable := .T.

   IF ::lAutoLite .AND. ! ::lRectPainted
      ::SetHilite( .T., .T. )
   ELSE
      ::PosCursor()
   ENDIF
   SetCursor( nCursor )
   ::lRectPainted := .F.
   DispEnd()

   RETURN .T.

/* The pending vertical move: the data source is skipped and the cursor
   row, the row of the current record and the rows to draw follow. */
METHOD DoVertical() CLASS TBrowse

   LOCAL nMove := ::nMove, nWant := ::nToSkip, nOld := ::nRowPos
   LOCAL nSkipped, nNew, nRows := ::nRowCount, lAll := .F., nShift

   ::lRectPainted := .F.
   IF nMove == MOVE_TOP .OR. nMove == MOVE_BOTTOM
      IF ValType( ::bSkip ) == "B"
         Eval( ::bSkip, 0 )
      ENDIF
      ::nRowPos := ::nDataRow
      ::aRects := {}
      ::RefreshAll()
      RETURN Self
   ENDIF
   ::GoRow( nOld )
   /* The row that scrolls away is read again first. */
   IF ( nMove == MOVE_UP .AND. nOld == 1 ) .OR. ( nMove == MOVE_DOWN .AND. nOld == nRows )
      ::LoadRow( nOld )
      ::DrawRow( nOld )
   ENDIF
   nSkipped := iif( ValType( ::bSkip ) == "B", Eval( ::bSkip, nWant ), 0 )
   IF ValType( nSkipped ) != "N"
      nSkipped := 0
   ENDIF
   nNew := nOld + nSkipped
   DO CASE
   CASE nSkipped == 0
      IF nWant > 0
         ::lHitBottom := .T.
      ELSEIF nWant < 0
         ::lHitTop := .T.
      ENDIF
      ::nDataRow := nOld
   CASE nSkipped == nWant
      IF nNew >= 1 .AND. nNew <= nRows
         ::nRowPos := nNew
         ::nDataRow := nNew
         IF Abs( nSkipped ) > 1 .AND. ( nMove == MOVE_UP .OR. nMove == MOVE_DOWN )
            lAll := .T.
            ::aRects := {}
         ELSE
            ::aRedraw[ nNew ] := .T.
            ::aRowValues[ nNew ] := NIL
         ENDIF
      ELSEIF Abs( nSkipped ) >= nRows
         /* A page: the cursor keeps its row. */
         ::nDataRow := iif( nSkipped > 0, nRows, 1 )
         lAll := .T.
         nShift := iif( nMove == MOVE_PGUP, nOld - 1 + nSkipped, nOld + nSkipped - nRows )
         IF Abs( nShift ) > nRows
            ::aRects := {}
         ELSE
            ::ShiftRects( nShift )
         ENDIF
      ELSE
         /* Past the top or bottom row: the rows scroll. */
         ::nDataRow := nOld
         IF Abs( nSkipped ) > 1
            lAll := .T.
            ::aRects := {}
         ELSE
            TBR_ScrollRows( ::nRowData + 1, ::nWLeft, ::nRowData + nRows, ::nWRight, nSkipped, ;
               ::aRowValues, ::aRowColors, ::aRowData )
            ::ShiftRects( nSkipped )
            ::aRedraw[ nOld ] := .T.
            ::aRowValues[ nOld ] := NIL
         ENDIF
      ENDIF
   OTHERWISE
      IF nNew < 1 .OR. nNew > nRows
         ::nRowPos := Max( 1, Min( nNew, nRows ) )
         ::nDataRow := iif( nSkipped > 0, nRows, 1 )
         lAll := .T.
         ::aRects := {}
      ELSE
         ::nRowPos := nNew
         ::nDataRow := nNew
         ::aRedraw[ nNew ] := .T.
         ::aRowValues[ nNew ] := NIL
      ENDIF
   ENDCASE
   IF lAll
      AFill( ::aRedraw, .T. )
      AFill( ::aRowValues, NIL )
   ENDIF

   RETURN Self

STATIC PROCEDURE TBR_ScrollRows( nTop, nLeft, nBottom, nRight, nShift, aValues, aColors, aData )

   LOCAL n, nRows := Len( aValues )

   ScrollFixed( nTop, nLeft, nBottom, nRight, nShift )
   IF nShift > 0
      FOR n := 1 TO nRows - nShift
         aValues[ n ] := aValues[ n + nShift ]
         aColors[ n ] := aColors[ n + nShift ]
         aData[ n ] := aData[ n + nShift ]
      NEXT
      FOR n := Max( 1, nRows - nShift + 1 ) TO nRows
         aValues[ n ] := NIL
         aColors[ n ] := NIL
      NEXT
   ELSE
      FOR n := nRows TO 1 - nShift STEP -1
         aValues[ n ] := aValues[ n + nShift ]
         aColors[ n ] := aColors[ n + nShift ]
         aData[ n ] := aData[ n + nShift ]
      NEXT
      FOR n := 1 TO Min( nRows, -nShift )
         aValues[ n ] := NIL
         aColors[ n ] := NIL
      NEXT
   ENDIF

   RETURN

/* Moves the data source to the record of a row; .F. when there is no
   such record. */
METHOD GoRow( nRow ) CLASS TBrowse

   LOCAL nWant := nRow - ::nDataRow, nSkipped

   IF nWant == 0
      RETURN .T.
   ENDIF
   nSkipped := iif( ValType( ::bSkip ) == "B", Eval( ::bSkip, nWant ), 0 )
   IF ValType( nSkipped ) != "N"
      nSkipped := 0
   ENDIF
   ::nDataRow += nSkipped

   RETURN nSkipped == nWant

/* Reads the cells of a row (the frozen and the visible columns). */
METHOD LoadRow( nRow ) CLASS TBrowse

   LOCAL aValues, aColors, nCol, oCol, xValue, aColor, nCols := Len( ::aCols )

   IF ! ::GoRow( nRow )
      ::aRowValues[ nRow ] := {}
      ::aRowColors[ nRow ] := {}
      ::aRowData[ nRow ] := .F.
      RETURN .F.
   ENDIF
   aValues := Array( nCols )
   aColors := Array( nCols )
   FOR nCol := 1 TO nCols
      IF nCol <= ::nFreeze .OR. ( nCol >= ::nLeftVis .AND. nCol <= ::nRightVis )
         oCol := ::aCols[ nCol, CI_OBJ ]
         aValues[ nCol ] := Eval( oCol:Block )
         xValue := iif( aValues[ nCol ] == NIL, TBR_Blank( ::aCols[ nCol ] ), aValues[ nCol ] )
         aColor := NIL
         IF ValType( oCol:ColorBlock ) == "B"
            aColor := Eval( oCol:ColorBlock, xValue )
         ENDIF
         aColors[ nCol ] := TBR_DefColors( ::cColorSpec, iif( ValType( aColor ) == "A", aColor, oCol:DefColor ) )
      ENDIF
   NEXT
   ::aRowValues[ nRow ] := aValues
   ::aRowColors[ nRow ] := aColors
   ::aRowData[ nRow ] := .T.

   RETURN .T.

/* Reads all rows: the current record keeps its row when there are
   records enough above it; the rows after the last record are empty. */
METHOD FillAll() CLASS TBrowse

   LOCAL nBack, nSkipped, nRow

   nBack := ::nDataRow - 1
   IF nBack > 0
      nSkipped := iif( ValType( ::bSkip ) == "B", Eval( ::bSkip, -nBack ), 0 )
      IF ValType( nSkipped ) != "N"
         nSkipped := 0
      ENDIF
      ::nDataRow += nSkipped
      IF ::nDataRow > 1
         ::nRowPos := Max( ::nRowPos - ( ::nDataRow - 1 ), 1 )
         ::nDataRow := 1
      ENDIF
   ENDIF
   ::LoadRow( 1 )
   FOR nRow := 2 TO ::nRowCount
      IF ! ::LoadRow( nRow )
         FOR nRow := nRow + 1 TO ::nRowCount
            ::aRowValues[ nRow ] := {}
            ::aRowColors[ nRow ] := {}
            ::aRowData[ nRow ] := .F.
         NEXT
         EXIT
      ENDIF
   NEXT

   RETURN Self

/* ---------------------------------------------------------------------
   Drawing
   --------------------------------------------------------------------- */

/* The border, the empty window, the headings, the footings and their
   separator lines. */
METHOD DrawFrame() CLASS TBrowse

   LOCAL cOldColor, n, nCol, nCols := Len( ::aCols )
   LOCAL nFirst, nRowH, nRowF

   IF Len( ::cBorder ) == 8
      DispBox( ::nTop, ::nLeft, ::nBottom, ::nRight, ::cBorder, ::cColorSpec )
   ENDIF
   cOldColor := SetColor( ::aColors[ 1 ] )
   Scroll( ::nWTop, ::nWLeft, ::nWBottom, ::nWRight, 0 )
   SetPos( 0, 0 )
   SetColor( cOldColor )
   ::Layout()

   /* Screen columns of the visible columns. */
   nCol := ::nWLeft + iif( ::nFreeze > 0, 0, ::nSpacePre )
   nFirst := iif( ::nFreeze > 0, 1, ::nLeftVis )
   /* Middle columns of the separators, for HitTest(). */
   ::aSepCols := {}
   n := nFirst
   DO WHILE n <= ::nRightVis .AND. n <= nCols
      ::aCols[ n, CI_SCRCOL ] := nCol
      nCol += ::aCols[ n, CI_WIDTH ]
      IF n < ::nRightVis .AND. ::aCols[ n, CI_WIDTH ] > 0
         AAdd( ::aSepCols, nCol + Int( Len( ::aCols[ n + 1, CI_SEP ] ) / 2 ) )
         nCol += Len( ::aCols[ n + 1, CI_SEP ] )
      ENDIF
      IF ::nFreeze > 0 .AND. n == ::nFreeze
         n := ::nLeftVis - 1
         nCol += ::nSpacePre
      ENDIF
      n++
   ENDDO

   IF ::lHeadings
      nRowH := ::nWTop
      DispBox( nRowH, ::nWLeft, nRowH + ::nHeadHeight - 1, ::nWRight, Space( 9 ), ::cColorSpec )
      FOR EACH n IN TBR_Visible( nFirst, ::nFreeze, ::nLeftVis, ::nRightVis )
         ::WriteLines( nRowH, ::aCols[ n, CI_SCRCOL ], ::aCols[ n, CI_HEAD ], ::aCols[ n, CI_WIDTH ], .T., ;
            hb_ColorIndex( ::cColorSpec, TBR_DefColors( ::cColorSpec, ::aCols[ n, CI_OBJ ]:DefColor )[ CLR_HEADING ] - 1 ) )
      NEXT
   ENDIF
   ::DrawHeadLines()
   IF ::lFootings
      nRowF := ::nWBottom - ::nFootHeight + 1
      DispBox( nRowF, ::nWLeft, ::nWBottom, ::nWRight, Space( 9 ), ::cColorSpec )
      FOR EACH n IN TBR_Visible( nFirst, ::nFreeze, ::nLeftVis, ::nRightVis )
         ::WriteLines( nRowF, ::aCols[ n, CI_SCRCOL ], ::aCols[ n, CI_FOOT ], ::aCols[ n, CI_WIDTH ], .F., ;
            hb_ColorIndex( ::cColorSpec, TBR_DefColors( ::cColorSpec, ::aCols[ n, CI_OBJ ]:DefColor )[ CLR_FOOTING ] - 1 ) )
      NEXT
   ENDIF
   ::lFrame := .F.

   RETURN Self

/* Numbers of the visible columns in screen order. */
STATIC FUNCTION TBR_Visible( nFirst, nFreeze, nLeft, nRight )

   LOCAL aCols := {}, n := nFirst

   DO WHILE n <= nRight
      IF nFreeze > 0 .AND. n == nFreeze + 1
         n := nLeft
         IF n > nRight
            EXIT
         ENDIF
      ENDIF
      AAdd( aCols, n )
      n++
   ENDDO

   RETURN aCols

/* A heading (lines at the bottom of the heading rows) or a footing
   (lines from the top of the footing rows); ";" breaks the lines. */
METHOD WriteLines( nRow, nCol, cText, nWidth, lHeading, cColor ) CLASS TBrowse

   LOCAL aLines := TBR_Split( cText ), nHeight, n

   nHeight := iif( lHeading, ::nHeadHeight, ::nFootHeight )
   IF lHeading
      DO WHILE Len( aLines ) < nHeight
         AIns( ASize( aLines, Len( aLines ) + 1 ), 1 )
         aLines[ 1 ] := ""
      ENDDO
      FOR n := 1 TO nHeight
         DispOutAt( nRow + n - 1, nCol, PadR( aLines[ Len( aLines ) - nHeight + n ], nWidth ), cColor )
      NEXT
   ELSE
      FOR n := 1 TO nHeight
         DispOutAt( nRow + n - 1, nCol, PadR( iif( n <= Len( aLines ), aLines[ n ], "" ), nWidth ), cColor )
      NEXT
   ENDIF

   RETURN Self

/* The separator lines under the headings and above the footings. The
   separator of a column (HeadSep of the column or of the browse) goes over
   the column separator on its left; its last character fills the line. */
METHOD DrawHeadLines() CLASS TBrowse

   LOCAL lHead := ::lHeadLine .OR. ::lColHeadLine, lFoot := ::lFootLine .OR. ::lColFootLine
   LOCAL nRowT, nRowB, nPosT, nPosB, cHSep, cFSep, cCSep, nCSep, nLeftCol, nSepW, n, oCol
   LOCAL nCols := Len( ::aCols ), cColor := ::cColorSpec

   IF ! lHead .AND. ! lFoot
      RETURN Self
   ENDIF
   nRowT := ::nRowData
   nRowB := ::nWBottom - iif( ::lFootings, ::nFootHeight, 0 )
   nPosT := nPosB := ::nWLeft
   cHSep := ::cHeadSep
   cFSep := ::cFootSep
   n := iif( ::nFreeze > 0, 1, ::nLeftVis )
   DO WHILE n <= ::nRightVis .AND. n <= nCols
      oCol := ::aCols[ n, CI_OBJ ]
      cCSep := iif( oCol:ColSep == NIL, ::cColSep, oCol:ColSep )
      nCSep := Len( cCSep )
      nLeftCol := iif( ::nFreeze > 0 .AND. n == ::nLeftVis, ::nFreeze, n - 1 )
      IF ( ::nFreeze > 0 .AND. n == ::nFreeze + 1 ) .OR. ( ::nFreeze == 0 .AND. n == ::nLeftVis )
         n := ::nLeftVis
         oCol := ::aCols[ n, CI_OBJ ]
         IF lHead
            cHSep := iif( oCol:HeadSep == NIL, ::cHeadSep, oCol:HeadSep )
            IF ! Empty( cHSep )
               IF nLeftCol > 0 .AND. ::aCols[ nLeftCol, CI_WIDTH ] > 0 .AND. ::nFreeze > 0
                  DispOutAt( nRowT, nPosT - Min( Len( cHSep ), nCSep ), cHSep, cColor )
               ENDIF
               DispOutAt( nRowT, nPosT, Replicate( Right( cHSep, 1 ), ::nSpacePre ), cColor )
            ELSEIF ::lColHeadLine
               DispOutAt( nRowT, nPosT, Space( ::nSpacePre ), cColor )
            ENDIF
            nPosT += ::nSpacePre
         ENDIF
         IF lFoot
            cFSep := iif( oCol:FootSep == NIL, ::cFootSep, oCol:FootSep )
            IF ! Empty( cFSep )
               IF nLeftCol > 0 .AND. ::aCols[ nLeftCol, CI_WIDTH ] > 0 .AND. ::nFreeze > 0
                  DispOutAt( nRowB, nPosB - Min( Len( cFSep ), nCSep ), cFSep, cColor )
               ENDIF
               DispOutAt( nRowB, nPosB, Replicate( Right( cFSep, 1 ), ::nSpacePre ), cColor )
            ELSEIF ::lColFootLine
               DispOutAt( nRowB, nPosB, Space( ::nSpacePre ), cColor )
            ENDIF
            nPosB += ::nSpacePre
         ENDIF
      ENDIF
      nSepW := iif( ::aCols[ n, CI_WIDTH ] > 0 .AND. n < ::nRightVis, Len( ::aCols[ n + 1, CI_SEP ] ), 0 )
      IF lHead
         cHSep := iif( oCol:HeadSep == NIL, ::cHeadSep, oCol:HeadSep )
         IF ! Empty( cHSep )
            IF nLeftCol > 0 .AND. n != ::nLeftVis .AND. ::aCols[ nLeftCol, CI_WIDTH ] > 0
               DispOutAt( nRowT, nPosT - Min( Len( cHSep ), nCSep ), cHSep, cColor )
            ENDIF
            DispOutAt( nRowT, nPosT, Replicate( Right( cHSep, 1 ), ::aCols[ n, CI_WIDTH ] ), cColor )
            nPosT += ::aCols[ n, CI_WIDTH ] + nSepW
         ELSEIF ::lColHeadLine
            DispOutAt( nRowT, nPosT, Space( ::aCols[ n, CI_WIDTH ] + nSepW ), cColor )
            nPosT += ::aCols[ n, CI_WIDTH ] + nSepW
         ENDIF
      ENDIF
      IF lFoot
         cFSep := iif( oCol:FootSep == NIL, ::cFootSep, oCol:FootSep )
         IF ! Empty( cFSep )
            IF ValType( cHSep ) == "C" .AND. Len( cHSep ) > Len( cFSep )
               cFSep += Replicate( Right( cFSep, 1 ), Len( cHSep ) - Len( cFSep ) )
            ENDIF
            IF nLeftCol > 0 .AND. n != ::nLeftVis .AND. ::aCols[ nLeftCol, CI_WIDTH ] > 0
               DispOutAt( nRowB, nPosB - Min( Len( cFSep ), nCSep ), cFSep, cColor )
            ENDIF
            DispOutAt( nRowB, nPosB, Replicate( Right( cFSep, 1 ), ::aCols[ n, CI_WIDTH ] ), cColor )
            nPosB += ::aCols[ n, CI_WIDTH ] + nSepW
         ELSEIF ::lColFootLine
            DispOutAt( nRowB, nPosB, Space( ::aCols[ n, CI_WIDTH ] + nSepW ), cColor )
            nPosB += ::aCols[ n, CI_WIDTH ] + nSepW
         ENDIF
      ENDIF
      n++
   ENDDO
   IF ::nSpaceLast > 0
      IF lHead
         IF ! Empty( cHSep )
            DispOutAt( nRowT, nPosT, Replicate( Right( cHSep, 1 ), ::nSpaceLast ), cColor )
         ELSEIF ::lColHeadLine
            DispOutAt( nRowT, nPosT, Space( ::nSpaceLast ), cColor )
         ENDIF
      ENDIF
      IF lFoot
         IF ! Empty( cFSep )
            DispOutAt( nRowB, nPosB, Replicate( Right( cFSep, 1 ), ::nSpaceLast ), cColor )
         ELSEIF ::lColFootLine
            DispOutAt( nRowB, nPosB, Space( ::nSpaceLast ), cColor )
         ENDIF
      ENDIF
   ENDIF

   RETURN Self

/* One data row; a row without a record is drawn empty. */
METHOD DrawRow( nRow ) CLASS TBrowse

   LOCAL nScrRow := ::nRowData + nRow, cStd := ::aColors[ 1 ], n, aVisible, nGap := 0, nEnd

   ::aRedraw[ nRow ] := .F.
   IF ! ::aRowData[ nRow ]
      ::DrawBlankRow( nRow )
      RETURN Self
   ENDIF
   aVisible := TBR_Visible( iif( ::nFreeze > 0, 1, ::nLeftVis ), ::nFreeze, ::nLeftVis, ::nRightVis )
   DispOutAt( nScrRow, ::nWLeft, Space( ::nSpacePre ), cStd )
   FOR EACH n IN aVisible
      IF ::nFreeze > 0 .AND. n == ::nLeftVis
         DispOut( Space( ::nSpacePre ), cStd )
      ENDIF
      ::DispCell( nRow, n, CLR_STANDARD )
      IF n < ::nRightVis .AND. ::aCols[ n, CI_WIDTH ] > 0
         DispOut( ::aCols[ n + 1, CI_SEP ], cStd )
      ENDIF
   NEXT
   nEnd := Col()
   IF ::nColsVisible == 1 .AND. ::aCols[ 1, CI_SCRCOL ] == ::nWLeft
      nGap := Max( 0, ::nVisWidth - ::nColsWidth - ::nSpaceLast )
   ENDIF
   DispOutAt( nScrRow, nEnd, Space( ::nSpaceLast + nGap ), cStd )

   RETURN Self

/* A row after the last record: blank cells in the standard colour of
   each column. */
METHOD DrawBlankRow( nRow ) CLASS TBrowse

   LOCAL nScrRow := ::nRowData + nRow, cStd := ::aColors[ 1 ], n, nCol := ::nWLeft, cColor, nFirst

   nFirst := ::nLeftVis
   FOR EACH n IN TBR_Visible( iif( ::nFreeze > 0, 1, ::nLeftVis ), ::nFreeze, ::nLeftVis, ::nRightVis )
      cColor := hb_ColorIndex( ::cColorSpec, TBR_DefColors( ::cColorSpec, ::aCols[ n, CI_OBJ ]:DefColor )[ CLR_STANDARD ] - 1 )
      IF n == nFirst
         DispOutAt( nScrRow, nCol, Space( ::nSpacePre ), cStd )
      ELSE
         SetPos( nScrRow, nCol )
      ENDIF
      DispOut( Space( ::aCols[ n, CI_WIDTH ] ), cColor )
      IF n < ::nRightVis .AND. ::aCols[ n, CI_WIDTH ] > 0
         DispOut( ::aCols[ n + 1, CI_SEP ], cStd )
      ENDIF
      IF n == ::nRightVis
         DispOut( Space( ::nSpaceLast ), cStd )
      ENDIF
      nCol := Col()
   NEXT

   RETURN Self

/* Colour indexes of a cell: a ColorRect() over it, otherwise the
   ColorBlock or DefColor of its column. */
METHOD CellColors( nRow, nCol ) CLASS TBrowse

   LOCAL aRect, aColors

   FOR EACH aRect IN ::aRects
      IF aRect[ 1 ] == nRow .AND. nCol >= aRect[ 2 ] .AND. nCol <= aRect[ 3 ]
         aColors := aRect[ 4 ]
      ENDIF
   NEXT
   IF aColors == NIL .AND. ValType( ::aRowColors[ nRow ] ) == "A" .AND. nCol <= Len( ::aRowColors[ nRow ] )
      aColors := ::aRowColors[ nRow ][ nCol ]
   ENDIF
   IF aColors == NIL
      aColors := TBR_DefColors( ::cColorSpec, ::aCols[ nCol, CI_OBJ ]:DefColor )
   ENDIF

   RETURN aColors

/* One cell: characters and dates on the left, numbers on the right,
   logical values in the middle. */
METHOD DispCell( nRow, nCol, nColor ) CLASS TBrowse

   LOCAL aCol := ::aCols[ nCol ], oCol, nWidth, nLen, xValue, cColor, cBack, nScrRow, nCursor

   IF Empty( aCol[ CI_TYPE ] )
      RETURN NIL
   ENDIF
   oCol := aCol[ CI_OBJ ]
   nWidth := aCol[ CI_WIDTH ]
   nLen := aCol[ CI_CELL ]
   nScrRow := ::nRowData + nRow
   nCursor := SetCursor( SC_NONE )
   SetPos( nScrRow, Max( ::nWLeft, aCol[ CI_SCRCOL ] ) )
   xValue := NIL
   IF ValType( ::aRowValues[ nRow ] ) == "A" .AND. nCol <= Len( ::aRowValues[ nRow ] )
      xValue := ::aRowValues[ nRow ][ nCol ]
   ENDIF
   IF xValue == NIL
      xValue := TBR_Blank( aCol )
   ENDIF
   cBack := hb_ColorIndex( ::cColorSpec, TBR_DefColors( ::cColorSpec, oCol:DefColor )[ CLR_STANDARD ] - 1 )
   cColor := hb_ColorIndex( ::cColorSpec, ::CellColors( nRow, nCol )[ nColor ] - 1 )
   DO CASE
   CASE aCol[ CI_TYPE ] == "C" .OR. aCol[ CI_TYPE ] == "M"
      IF oCol:Width == NIL
         DispOut( PadR( Transform( xValue, aCol[ CI_PICT ] ), nLen ), cColor )
         DispOut( Space( nWidth - nLen ), cBack )
      ELSE
         DispOut( PadR( Transform( xValue, aCol[ CI_PICT ] ), nWidth ), cColor )
      ENDIF
   CASE aCol[ CI_TYPE ] == "N"
      IF oCol:Width == NIL
         DispOut( Space( nWidth - nLen ), cBack )
         DispOut( PadL( Transform( xValue, aCol[ CI_PICT ] ), nLen ), cColor )
      ELSE
         DispOut( PadL( Transform( xValue, aCol[ CI_PICT ] ), nWidth ), cColor )
      ENDIF
   CASE aCol[ CI_TYPE ] == "D"
      DispOut( PadR( Transform( xValue, aCol[ CI_PICT ] ), nLen ), cColor )
      DispOut( Space( nWidth - nLen ), cBack )
   CASE aCol[ CI_TYPE ] == "L"
      DispOut( Space( Round( ( nWidth - nLen ) / 2, 0 ) ), cBack )
      DispOut( iif( ValType( xValue ) == "L" .AND. xValue, "T", "F" ), cColor )
      DispOut( Space( Int( ( nWidth - nLen ) / 2 ) ), cBack )
   OTHERWISE
      DispOut( Space( nWidth ), cColor )
   ENDCASE
   SetCursor( nCursor )

   RETURN NIL

/* Screen column of the cursor in the current cell. */
METHOD CursorCol() CLASS TBrowse

   LOCAL aCol := ::aCols[ ::nColPos ], nCol := aCol[ CI_SCRCOL ]

   DO CASE
   CASE aCol[ CI_TYPE ] == "N"
      IF aCol[ CI_OBJ ]:Width == NIL
         nCol += aCol[ CI_WIDTH ] - aCol[ CI_CELL ]
      ENDIF
   CASE aCol[ CI_TYPE ] == "L"
      nCol += Round( ( aCol[ CI_WIDTH ] - aCol[ CI_CELL ] ) / 2, 0 )
   ENDCASE

   RETURN nCol

METHOD PosCursor() CLASS TBrowse

   LOCAL nRow, nCol

   IF ::lConfigured .AND. ::nColPos > 0 .AND. ::nColPos <= Len( ::aCols ) .AND. ::nRowPos > 0
      nRow := ::nRowPos + ::nRowData
      nCol := ::CursorCol()
      SetPos( nRow, nCol )
      ::nRow := nRow
      ::nCol := nCol
   ENDIF

   RETURN Self

/* Draws the current cell in the enhanced (lOn) or standard colour.
   Hilite()/DeHilite() of the program are remembered: a cell the program
   highlighted stays so when the cursor moves. */
METHOD SetHilite( lOn, lAuto ) CLASS TBrowse

   IF ::nColPos > 0 .AND. ::nColPos <= Len( ::aCols ) .AND. ::nRowPos > 0 .AND. ::nRowPos <= Len( ::aRedraw )
      IF ! lAuto
         ::lManualLite := lOn
      ENDIF
      IF ::aRowValues[ ::nRowPos ] == NIL
         ::LoadRow( ::nRowPos )
         ::GoRow( ::nRowPos )
      ENDIF
      IF ValType( ::aRowValues[ ::nRowPos ] ) == "A" .AND. Len( ::aRowValues[ ::nRowPos ] ) > 0
         ::DispCell( ::nRowPos, ::nColPos, iif( lOn, CLR_ENHANCED, CLR_STANDARD ) )
      ENDIF
      ::PosCursor()
   ENDIF

   RETURN Self

/* ---------------------------------------------------------------------
   Keys (Clipper 5.3)
   --------------------------------------------------------------------- */

METHOD InitKeys() CLASS TBrowse

   IF ::aKeys == NIL
      ::aKeys := { ;
         { K_DOWN, {| o | o:Down(), 0 } }, ;
         { K_END, {| o | o:End(), 0 } }, ;
         { K_CTRL_PGDN, {| o | o:GoBottom(), 0 } }, ;
         { K_CTRL_PGUP, {| o | o:GoTop(), 0 } }, ;
         { K_HOME, {| o | o:Home(), 0 } }, ;
         { K_LEFT, {| o | o:Left(), 0 } }, ;
         { K_PGDN, {| o | o:PageDown(), 0 } }, ;
         { K_PGUP, {| o | o:PageUp(), 0 } }, ;
         { K_CTRL_END, {| o | o:PanEnd(), 0 } }, ;
         { K_CTRL_HOME, {| o | o:PanHome(), 0 } }, ;
         { K_CTRL_LEFT, {| o | o:PanLeft(), 0 } }, ;
         { K_CTRL_RIGHT, {| o | o:PanRight(), 0 } }, ;
         { K_RIGHT, {| o | o:Right(), 0 } }, ;
         { K_UP, {| o | o:Up(), 0 } }, ;
         { K_ESC, {|| -1 } }, ;
         { K_MWFORWARD, {| o | iif( o:HitTest( MRow(), MCol() ) != HTNOWHERE, o:Up(), NIL ), 0 } }, ;
         { K_MWBACKWARD, {| o | iif( o:HitTest( MRow(), MCol() ) != HTNOWHERE, o:Down(), NIL ), 0 } }, ;
         { K_LBUTTONDOWN, {| o | TBMouse( o, MRow(), MCol() ) } } }
   ENDIF

   RETURN Self

/* SetKey( nKey [, bBlock] ): the block of a key (0 = any other key);
   NIL as the second argument removes it. */
METHOD SetKey( nKey, bBlock ) CLASS TBrowse

   LOCAL nPos, bOld

   ::InitKeys()
   nPos := AScan( ::aKeys, {| a | a[ 1 ] == nKey } )
   IF nPos == 0
      IF ValType( bBlock ) == "B"
         AAdd( ::aKeys, { nKey, bBlock } )
      ENDIF
      bOld := bBlock
   ELSEIF ValType( bBlock ) == "B"
      ::aKeys[ nPos, 2 ] := bBlock
      bOld := bBlock
   ELSEIF PCount() == 1
      bOld := ::aKeys[ nPos, 2 ]
   ELSE
      bOld := ::aKeys[ nPos, 2 ]
      IF bBlock == NIL .AND. nKey != 0
         ADel( ::aKeys, nPos )
         ASize( ::aKeys, Len( ::aKeys ) - 1 )
      ENDIF
   ENDIF

   RETURN bOld

/* ApplyKey( nKey ): TBR_CONTINUE, TBR_EXIT or TBR_EXCEPTION (no block). */
METHOD ApplyKey( nKey ) CLASS TBrowse

   LOCAL bBlock := ::SetKey( nKey )

   IF bBlock == NIL
      bBlock := ::SetKey( 0 )
   ENDIF
   IF bBlock == NIL
      RETURN TBR_EXCEPTION
   ENDIF

   RETURN Eval( bBlock, Self, nKey )

FUNCTION TBrowseNew( nTop, nLeft, nBottom, nRight )
   RETURN TBrowse():New( nTop, nLeft, nBottom, nRight )

/* TBrowseDB(): a browse of the current work area. */
FUNCTION TBrowseDB( nTop, nLeft, nBottom, nRight )

   LOCAL oBrowse := TBrowseNew( nTop, nLeft, nBottom, nRight )

   oBrowse:SkipBlock := {| n | TBR_DbSkip( n ) }
   oBrowse:GoTopBlock := {|| dbGoTop() }
   oBrowse:GoBottomBlock := {|| dbGoBottom() }

   RETURN oBrowse

STATIC FUNCTION TBR_DbSkip( nWant )

   LOCAL nDone := 0

   IF LastRec() != 0
      DO CASE
      CASE nWant == 0
         dbSkip( 0 )
      CASE nWant > 0 .AND. RecNo() != LastRec() + 1
         DO WHILE nDone < nWant
            dbSkip( 1 )
            IF Eof()
               dbSkip( -1 )
               EXIT
            ENDIF
            nDone++
         ENDDO
      CASE nWant < 0
         DO WHILE nDone > nWant
            dbSkip( -1 )
            IF Bof()
               EXIT
            ENDIF
            nDone--
         ENDDO
      ENDCASE
   ENDIF

   RETURN nDone

/* ---------------------------------------------------------------------
   Helpers
   --------------------------------------------------------------------- */

/* Display width of a value as TBrowse sizes a column. */
STATIC FUNCTION TBR_ValLen( xValue, cType, cPict )

   IF ValType( cType ) != "C" .OR. Empty( cType )
      cType := ValType( xValue )
   ENDIF
   DO CASE
   CASE cType == "L"
      RETURN 1
   CASE cType == "N" .OR. cType == "C" .OR. cType == "D"
      RETURN Len( Transform( xValue, iif( cPict == NIL, "", cPict ) ) )
   ENDCASE

   RETURN 0

/* The value shown for a NIL value. */
STATIC FUNCTION TBR_Blank( aCol )

   DO CASE
   CASE aCol[ CI_TYPE ] == "N"
      RETURN 0
   CASE aCol[ CI_TYPE ] == "D"
      RETURN SToD( "" )
   CASE aCol[ CI_TYPE ] == "L"
      RETURN .F.
   ENDCASE

   RETURN Space( aCol[ CI_CELL ] )

/* Colours of a colour string as an array. */
STATIC FUNCTION TBR_ColorList( cColorSpec )

   LOCAL aList := {}, n

   IF ValType( cColorSpec ) != "C" .OR. Empty( cColorSpec )
      cColorSpec := SetColor()
   ENDIF
   DO WHILE ( n := At( ",", cColorSpec ) ) > 0
      AAdd( aList, Left( cColorSpec, n - 1 ) )
      cColorSpec := SubStr( cColorSpec, n + 1 )
   ENDDO
   AAdd( aList, Trim( cColorSpec ) )

   RETURN aList

/* Colour indexes of a column; any index outside the colour string means
   the default ones. */
STATIC FUNCTION TBR_DefColors( cColorSpec, aDef )

   LOCAL nCount, n

   IF Empty( aDef )
      RETURN { 1, 2, 1, 1 }
   ENDIF
   nCount := Len( TBR_ColorList( cColorSpec ) )
   FOR EACH n IN aDef
      IF ValType( n ) != "N" .OR. n < 1 .OR. n > nCount
         RETURN { 1, 2, 1, 1 }
      ENDIF
   NEXT
   IF Len( aDef ) < 4
      aDef := AClone( aDef )
      ASize( aDef, 4 )
      IF aDef[ 2 ] == NIL
         aDef[ 2 ] := 2
      ENDIF
      IF aDef[ 3 ] == NIL
         aDef[ 3 ] := 1
      ENDIF
      IF aDef[ 4 ] == NIL
         aDef[ 4 ] := 1
      ENDIF
   ENDIF

   RETURN aDef

STATIC FUNCTION TBR_Str( x )
   RETURN iif( ValType( x ) == "C", x, "" )

/* Lines of a heading or footing. */
STATIC FUNCTION TBR_Split( cText )

   LOCAL aLines := {}, n

   DO WHILE ( n := At( ";", cText ) ) > 0
      AAdd( aLines, Left( cText, n - 1 ) )
      cText := SubStr( cText, n + 1 )
   ENDDO
   AAdd( aLines, cText )

   RETURN aLines

STATIC FUNCTION TBR_LineCount( cText )
   RETURN Len( cText ) - Len( StrTran( cText, ";" ) ) + 1

/* The widest line of a heading or footing; the lines after an empty one
   do not count. */
STATIC FUNCTION TBR_LinesWidth( cText )

   LOCAL nWidth := 0, cLine

   FOR EACH cLine IN TBR_Split( cText )
      IF Len( cLine ) == 0
         EXIT
      ENDIF
      nWidth := Max( nWidth, Len( cLine ) )
   NEXT

   RETURN nWidth

/* HitTest( nRow, nCol ): the part of the browse at a screen position
   (HT* of button.ch); a position inside also sets mRowPos and mColPos.
   As in xHarbour, the heading rows are counted from the outer top row. */
METHOD HitTest( nMRow, nMCol ) CLASS TBrowse

   LOCAL nRet := HTNOWHERE, nSeps, n

   IF nMRow < ::nWTop .OR. nMRow > ::nWBottom .OR. ;
      nMCol < ::nWLeft .OR. nMCol > ::nWRight
      RETURN HTNOWHERE
   ENDIF

   IF ! ::cBorder == ""
      DO CASE
      CASE nMRow == ::nTop .AND. nMCol == ::nLeft
         nRet := HTTOPLEFT
      CASE nMRow == ::nTop .AND. nMCol == ::nRight
         nRet := HTTOPRIGHT
      CASE nMRow == ::nBottom .AND. nMCol == ::nLeft
         nRet := HTBOTTOMLEFT
      CASE nMRow == ::nBottom .AND. nMCol == ::nRight
         nRet := HTBOTTOMRIGHT
      CASE nMRow == ::nTop
         nRet := HTTOP
      CASE nMRow == ::nBottom
         nRet := HTBOTTOM
      CASE nMCol == ::nWLeft
         nRet := HTLEFT
      CASE nMCol == ::nWRight
         nRet := HTRIGHT
      ENDCASE
   ENDIF

   IF nRet == HTNOWHERE
      DO CASE
      CASE nMCol >= ::nLeft + ::nFrozenWidth .AND. ;
           nMCol <= ::nLeft + ::nFrozenWidth + ::nSpacePre - 1
         nRet := HTLEFT
      CASE nMCol >= ::nRight - ::nSpaceLast + 1 .AND. nMCol <= ::nWRight
         nRet := HTRIGHT
      CASE ::lHeadLine .AND. nMRow == ::nTop + ::nHeadHeight
         nRet := HTHEADSEP
      CASE nMRow >= ::nTop .AND. nMRow < ::nTop + ::nHeadHeight
         nRet := HTHEADING
      CASE ::lFootLine .AND. nMRow == ::nBottom - ::nFootHeight
         nRet := HTFOOTSEP
      CASE ::lFootings .AND. nMRow >= ::nBottom - ::nFootHeight .AND. nMRow <= ::nBottom
         nRet := HTFOOTING
      CASE AScan( ::aSepCols, nMCol ) > 0
         nRet := HTCOLSEP
      OTHERWISE
         nRet := HTCELL
      ENDCASE
   ENDIF

   ::nMRowPos := ::nRowPos
   ::nMColPos := ::nColPos

   IF nRet != HTNOWHERE
      ::nMRowPos := nMRow - ::nRowData
      nSeps := Len( ::aSepCols )
      IF nSeps == 0
         ::nMColPos := 1
      ELSEIF nMCol >= ::aSepCols[ nSeps ]
         ::nMColPos := nSeps + ::nLeftVis - ::nFreeze
      ELSE
         FOR n := 1 TO nSeps
            IF nMCol < ::aSepCols[ n ]
               ::nMColPos := n + ::nLeftVis - ::nFreeze - 1
               EXIT
            ENDIF
         NEXT
      ENDIF
      // A click on the current cell at the edge pans to the hidden column.
      IF ::nMRowPos == ::nRowPos .AND. ::nMColPos == ::nColPos
         IF ::nMColPos == ::nLeftVis .AND. ::nLeftVis - ::nFreeze > 1
            ::nMColPos--
         ELSEIF ::nMColPos == ::nRightVis .AND. ::nRightVis < Len( ::aCols )
            ::nMColPos++
         ENDIF
      ENDIF
   ENDIF

   RETURN nRet

/* TBMouse( oBrowse, nRow, nCol ): moves the cursor to the clicked cell;
   0 when it was a cell, 1 otherwise. */
FUNCTION TBMouse( oBrw, nMRow, nMCol )

   LOCAL n

   IF oBrw:HitTest( nMRow, nMCol ) != HTCELL
      RETURN 1
   ENDIF

   n := oBrw:mRowPos - oBrw:RowPos
   DO WHILE n < 0
      n++
      oBrw:RefreshCurrent():Up()
   ENDDO
   DO WHILE n > 0
      n--
      oBrw:RefreshCurrent():Down()
   ENDDO

   n := oBrw:mColPos - oBrw:ColPos
   IF n < oBrw:LeftVisible - oBrw:ColPos .AND. oBrw:Freeze + 1 < oBrw:LeftVisible
      n += oBrw:Freeze + 1 - oBrw:LeftVisible           // hidden columns
   ENDIF
   DO WHILE n < 0
      n++
      oBrw:Left()
   ENDDO
   DO WHILE n > 0
      n--
      oBrw:Right()
   ENDDO
   oBrw:RefreshAll()

   RETURN 0
