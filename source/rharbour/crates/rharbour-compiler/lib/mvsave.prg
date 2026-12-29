/* hb_mvSave() and hb_mvRestore() of Harbour: variables in a file with full
 * names, unlike the .mem files of SAVE TO.
 * Also the functions of ERRORINHANDLER. */

#include "fileio.ch"
#include "error.ch"
#include "set.ch"

#define FILE_MARK  ( Chr( 192 ) + "HBV" + Chr( 1 ) + Chr( 0 ) )
#define MV_PUBLIC  1
#define MV_PRIVATE 6

/* The file name with the extension .hbv when it has none. */
STATIC FUNCTION FileName( cFile )
   RETURN iif( Set( _SET_DEFEXTENSIONS ), hb_FNameExtSetDef( cFile, ".hbv" ), cFile )

/* The mask of a call: all variables without one. */
STATIC FUNCTION MaskOf( cMask )
   RETURN iif( HB_ISSTRING( cMask ) .AND. ! Empty( cMask ), cMask, "*" )

STATIC FUNCTION IsChosen( cName, cMask, lInclude )
   RETURN hb_WildMatchI( cMask, cName ) == ( ! HB_ISLOGICAL( lInclude ) .OR. lInclude )

/* Calls the error block for a file that cannot be opened; .T. to try again. */
STATIC FUNCTION OpenFailed( nSubCode, cFile, nTries )
   LOCAL oError := ErrorNew()
   LOCAL xAnswer

   oError:severity   := ES_ERROR
   oError:genCode    := EG_OPEN
   oError:subSystem  := "BASE"
   oError:subCode    := nSubCode
   oError:description := hb_langErrMsg( EG_OPEN )
   oError:canRetry   := .T.
   oError:canDefault := .T.
   oError:fileName   := cFile
   oError:osCode     := FError()
   oError:tries      := nTries
   xAnswer := Eval( ErrorBlock(), oError )
   RETURN HB_ISLOGICAL( xAnswer ) .AND. xAnswer

STATIC PROCEDURE WrongArgument( nSubCode, cOperation, aArgs )
   LOCAL oError := ErrorNew()

   oError:severity   := ES_ERROR
   oError:genCode    := EG_ARG
   oError:subSystem  := "BASE"
   oError:subCode    := nSubCode
   oError:description := hb_langErrMsg( EG_ARG )
   oError:args       := aArgs
   oError:operation  := cOperation
   Eval( ErrorBlock(), oError )
   RETURN

PROCEDURE hb_mvSave( cFile, cMask, lInclude )
   LOCAL aVars := {}
   LOCAL nScope, nVar, xValue, cName, nHandle
   LOCAL nTries := 0

   IF ! HB_ISSTRING( cFile )
      WrongArgument( 2008, "HB_MVSAVE", hb_AParams() )
      RETURN
   ENDIF
   cFile := FileName( cFile )
   cMask := MaskOf( cMask )

   FOR EACH nScope IN { MV_PUBLIC, MV_PRIVATE }
      FOR nVar := 1 TO __mvDbgInfo( nScope )
         xValue := __mvDbgInfo( nScope, nVar, @cName )
         IF ValType( xValue ) $ "CNDTL" .AND. IsChosen( cName, cMask, lInclude )
            AAdd( aVars, { cName, xValue } )
         ENDIF
      NEXT
   NEXT

   DO WHILE ( nHandle := hb_FCreate( cFile, FC_NORMAL, FO_READWRITE + FO_EXCLUSIVE ) ) == F_ERROR
      IF ! OpenFailed( 2006, cFile, ++nTries )
         RETURN
      ENDIF
   ENDDO
   FWrite( nHandle, FILE_MARK + hb_Serialize( aVars ) )
   FClose( nHandle )
   RETURN

/* The value of the first variable read, NIL when none was, .F. when the file
 * cannot be opened. */
FUNCTION hb_mvRestore( cFile, lAdditive, cMask, lInclude )
   LOCAL xFirst := NIL
   LOCAL lFound := .F.
   LOCAL nTries := 0
   LOCAL nHandle, nSize, cData, aVars, aVar

   IF ! HB_ISSTRING( cFile )
      WrongArgument( 2007, "HB_MVRESTORE", hb_AParams() )
      RETURN .F.
   ENDIF
   IF HB_ISLOGICAL( lAdditive ) .AND. ! lAdditive
      __mvClear()
   ENDIF
   cFile := FileName( cFile )
   cMask := MaskOf( cMask )

   DO WHILE ( nHandle := FOpen( cFile ) ) == F_ERROR
      IF ! OpenFailed( 2005, cFile, ++nTries )
         RETURN .F.
      ENDIF
   ENDDO
   nSize := FSeek( nHandle, 0, FS_END )
   FSeek( nHandle, 0, FS_SET )
   cData := hb_FReadLen( nHandle, nSize )
   FClose( nHandle )

   IF Left( cData, 6 ) == FILE_MARK
      aVars := hb_Deserialize( SubStr( cData, 7 ) )
      IF HB_ISARRAY( aVars )
         FOR EACH aVar IN aVars
            IF HB_ISARRAY( aVar ) .AND. Len( aVar ) == 2 .AND. HB_ISSTRING( aVar[ 1 ] ) .AND. ;
               ! Empty( aVar[ 1 ] ) .AND. IsChosen( aVar[ 1 ], cMask, lInclude )
               IF ! lFound
                  xFirst := aVar[ 2 ]
                  lFound := .T.
               ENDIF
               __mvPut( aVar[ 1 ], aVar[ 2 ] )
            ENDIF
         NEXT
      ENDIF
   ENDIF
   // The new variables stay with the caller.
   __mvSetBase()
   RETURN xFirst

/* Ends the program after an error inside of the error handling. */
PROCEDURE __errInHandler()
   OutErr( hb_eol() + "Unrecoverable error 9001: Error recovery failure" + hb_eol() )
   ErrorLevel( 1 )
   QUIT
   RETURN

PROCEDURE ErrorInHandler()
   __errInHandler()
   RETURN

PROCEDURE ErrorInHan()
   __errInHandler()
   RETURN
