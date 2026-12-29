/*
 * builtin.prg - declarations of the classes that have no CLASS statement
 * in the library, for completion and hover only. Never compiled.
 */

#include "hbclass.ch"

/* An error: what ErrorNew() makes and CATCH or RECOVER USING receives. */
CREATE CLASS Error
   VAR Args            // Arguments of the failed operation.
   VAR CanDefault
   VAR CanRetry
   VAR CanSubstitute
   VAR Cargo
   VAR Description
   VAR FileName
   VAR GenCode
   VAR ModuleName
   VAR Operation
   VAR OsCode
   VAR ProcLine
   VAR ProcName
   VAR Severity
   VAR SubCode
   VAR SubSystem
   VAR Tries
   VAR CallStack
ENDCLASS

/* The superclass of classes without one. */
CREATE CLASS HBObject
   METHOD New()
   METHOD Init()
   METHOD Copy()
   METHOD DeepCopy()
   METHOD IsKindOf( xClass )
   METHOD IsDerivedFrom( xClass )
   METHOD ClassName()
   METHOD ClassH()
   METHOD AsString()
   METHOD AsExpStr()
   METHOD IsEqual( oObject )
   METHOD IsScalar()
   METHOD MsgNotFound( cMessage )
ENDCLASS

FUNCTION ErrorNew()
RETURN Error()
