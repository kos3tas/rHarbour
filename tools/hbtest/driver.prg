// Driver for the hbtest files of xHarbour (references/xharbour/utils/hbtest).
// The test files are included at run time, never copied. See run.py.
/*
 * SPDX-License-Identifier: GPL-2.0-or-later
 *
 * Parts of this file come from xHarbour (utils/hbtest/hbtest.prg) and were
 * changed for rHarbour in 2026:
 *
 * Copyright 1999-2001 Viktor Szakats <viktor.szakats@syenar.hu>
 *
 * They keep the license of xHarbour: the GNU GPL version 2 or any later
 * version, with the special exception of the Harbour Project. See the
 * files LICENSE, LICENSE-EXCEPTION and NOTICE.md.
 */

PROCEDURE Driver()
   RT_InitStatics()
   SET DATE ANSI
   SET CENTURY ON
   SET EXACT OFF
   PUBLIC mcLongerNameThen10Chars := "Long String Name!"
   PUBLIC mcString  := scString
   PUBLIC mcStringE := scStringE
   PUBLIC mcStringZ := scStringZ
   PUBLIC mcStringW := scStringW
   PUBLIC mnIntZ    := snIntZ
   PUBLIC mnDoubleZ := snDoubleZ
   PUBLIC mnIntP    := snIntP
   PUBLIC mnLongP   := snLongP
   PUBLIC mnDoubleP := snDoubleP
   PUBLIC mnIntN    := snIntN
   PUBLIC mnLongN   := snLongN
   PUBLIC mnDoubleN := snDoubleN
   PUBLIC mnDoubleI := snDoubleI
   PUBLIC mdDate    := sdDate
   PUBLIC mdDateE   := sdDateE
   PUBLIC mlFalse   := slFalse
   PUBLIC mlTrue    := slTrue
   PUBLIC moObject  := ErrorNew()
   PUBLIC muNIL     := suNIL
   PUBLIC mbBlock   := sbBlock
   PUBLIC mbBlockC  := sbBlockC
   PUBLIC maArray   := { 9898 }
   RT_MAIN()
   ? "pass", s_nPass, "fail", s_nFail
   RETURN

PROCEDURE TEST_CALL( cBlock, bBlock, xExpected )
   LOCAL xResult, oError, bOld, lFailed
   s_nCount++
   bOld := ErrorBlock( {|e| Break( e ) } )
   BEGIN SEQUENCE
      xResult := Eval( bBlock )
   RECOVER USING oError
      xResult := ErrMsg( oError )
   END SEQUENCE
   ErrorBlock( bOld )
   IF !( ValType( xResult ) == ValType( xExpected ) )
      IF ValType( xExpected ) == "C" .AND. ValType( xResult ) $ "ABMO"
         lFailed := !( XToStr( xResult ) == xExpected )
      ELSE
         lFailed := .T.
      ENDIF
   ELSE
      lFailed := !( xResult == xExpected )
   ENDIF
   IF lFailed
      s_nFail++
      ? "FAIL", ProcLine( 1 ), cBlock
      ? "   got:", XToStr( xResult )
      ? "  want:", XToStr( xExpected )
   ELSE
      s_nPass++
   ENDIF
   RETURN

FUNCTION ErrMsg( oError )
   LOCAL cMessage := "", tmp
   IF ValType( oError:severity ) == "N"
      IF oError:severity == 0
         cMessage += "M "
      ELSEIF oError:severity == 1
         cMessage += "W "
      ELSEIF oError:severity == 2
         cMessage += "E "
      ELSE
         cMessage += "C "
      ENDIF
   ENDIF
   IF ValType( oError:subsystem ) == "C"
      cMessage += oError:subsystem + " "
   ENDIF
   IF ValType( oError:subCode ) == "N"
      cMessage += LTrim( Str( oError:subCode ) ) + " "
   ENDIF
   IF ValType( oError:description ) == "C"
      cMessage += oError:description + " "
   ENDIF
   IF !Empty( oError:operation )
      cMessage += oError:operation + " "
   ENDIF
   IF !Empty( oError:filename )
      cMessage += oError:filename + " "
   ENDIF
   IF ValType( oError:Args ) == "A"
      cMessage += "A:" + LTrim( Str( Len( oError:Args ) ) ) + ":"
      FOR tmp := 1 TO Len( oError:Args )
         cMessage += ValType( oError:Args[ tmp ] ) + ":" + XToStrE( oError:Args[ tmp ] )
         IF tmp < Len( oError:Args )
            cMessage += ";"
         ENDIF
      NEXT
      cMessage += " "
   ENDIF
   IF oError:canDefault .OR. oError:canRetry .OR. oError:canSubstitute
      cMessage += "F:"
      IF oError:canDefault
         cMessage += "D"
      ENDIF
      IF oError:canRetry
         cMessage += "R"
      ENDIF
      IF oError:canSubstitute
         cMessage += "S"
      ENDIF
   ENDIF
   RETURN cMessage

FUNCTION XToStr( xValue )
   LOCAL cType := ValType( xValue )
   IF cType == "C"
      xValue := StrTran( xValue, Chr(0), '"+Chr(0)+"' )
      xValue := StrTran( xValue, Chr(9), '"+Chr(9)+"' )
      xValue := StrTran( xValue, Chr(10), '"+Chr(10)+"' )
      xValue := StrTran( xValue, Chr(13), '"+Chr(13)+"' )
      xValue := StrTran( xValue, Chr(26), '"+Chr(26)+"' )
      RETURN '"' + xValue + '"'
   ELSEIF cType == "N" ; RETURN LTrim( Str( xValue ) )
   ELSEIF cType == "D" ; RETURN 'HB_SToD("' + DToS( xValue ) + '")'
   ELSEIF cType == "L" ; RETURN iif( xValue, ".T.", ".F." )
   ELSEIF cType == "O" ; RETURN "ERROR Object"
   ELSEIF cType == "U" ; RETURN "NIL"
   ELSEIF cType == "B" ; RETURN '{||...}'
   ELSEIF cType == "A" ; RETURN '{.[' + LTrim( Str( Len( xValue ) ) ) + '].}'
   ENDIF
   RETURN ""

FUNCTION XToStrE( xValue )
   LOCAL cType := ValType( xValue )
   IF cType == "C"
      xValue := StrTran( xValue, Chr(0), '"+Chr(0)+"' )
      xValue := StrTran( xValue, Chr(9), '"+Chr(9)+"' )
      xValue := StrTran( xValue, Chr(10), '"+Chr(10)+"' )
      xValue := StrTran( xValue, Chr(13), '"+Chr(13)+"' )
      xValue := StrTran( xValue, Chr(26), '"+Chr(26)+"' )
      RETURN xValue
   ELSEIF cType == "N" ; RETURN LTrim( Str( xValue ) )
   ELSEIF cType == "D" ; RETURN DToS( xValue )
   ELSEIF cType == "L" ; RETURN iif( xValue, ".T.", ".F." )
   ELSEIF cType == "O" ; RETURN "ERROR Object"
   ELSEIF cType == "U" ; RETURN "NIL"
   ELSEIF cType == "B" ; RETURN '{||...}'
   ELSEIF cType == "A" ; RETURN '{.[' + LTrim( Str( Len( xValue ) ) ) + '].}'
   ENDIF
   RETURN ""

FUNCTION HB_SToD( cDate )
   RETURN SToD( cDate )

FUNCTION TEST_OPT_Z()
   RETURN .T.

FUNCTION HB_MULTITHREAD()
   RETURN .F.
