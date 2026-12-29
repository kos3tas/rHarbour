/* Tables as objects: HBTable, HBOrder, HBRecord and the functions Net*(). */
#include "ttable.ch"
#include "ord.ch"
REQUEST DBFCDX
PROCEDURE Main()
LOCAL o, oOrd, oKid, r
FErase("cust.dbf"); FErase("cust.cdx"); FErase("obj.dbf")
dbCreate( "cust", { {"ID","N",5,0},{"TITLE","C",10,0},{"DAY","D",8,0},{"OK","L",1,0} }, "DBFCDX" )
DEFINE TABLE o FILE cust ALIAS CUST VIA "DBFCDX" SHARED NEW
? ValType( o ), o:Used(), o:LastRec(), o:Eof(), Alias()
DEFINE ORDER ON KEY ID TAG byid LABEL "By id" IN o
DEFINE ORDER oOrd ON KEY Upper(TITLE) TAG bytitle FOR ID > 1 IN o
? o:Reindex(), File( "cust.cdx" )
o:Append() ; o:ID := 3 ; o:TITLE := "Cyril" ; o:DAY := SToD("20260102") ; o:OK := .T. ; ? o:Write()
o:Append() ; o:ID := 1 ; o:TITLE := "Adam" ; ? o:Write()
o:Append() ; o:ID := 2 ; o:TITLE := "Bob" ; ? o:Write()
? o:LastRec(), o:OrderCount()
o:SetOrder( "byid" ) ; o:GoTop() ; o:Read()
DO WHILE ! o:Eof() ; ?? o:ID, o:TITLE ; o:dbSkip( 1 ) ; o:Read() ; ENDDO
o:SetOrder( 2 ) ; o:GoTop() ; o:Read() ; ? o:ID, o:TITLE, oOrd:ordFor(), oOrd:ordKey(), oOrd:ordKeyCount()
aeval( o:GetOrderLabels(), {|c| QQOut( c, "" ) } )
? o:dbSeek( "CYR" ), o:Found() ; o:Read() ; ? o:TITLE
o:TITLE := "Cecil" ; o:Write( .T. ) ; ? cust->TITLE
o:TITLE := "Colin" ; o:Write( .T. ) ; ? cust->TITLE, Len( o:WriteBuffers )
? o:Undo( _WRITE_BUFFER, 1 ), cust->TITLE, Len( o:WriteBuffers )
? o:Undo( _WRITE_BUFFER ), cust->TITLE, Len( o:WriteBuffers )
? o:Delete( .T. ), cust->( Deleted() ) ; ? o:Undo( _DELETE_BUFFER ), cust->( Deleted() )
o:ReadBlank() ; ? "[" + o:TITLE + "]", o:ID
? o:dbMove( _DB_BOTTOM ), o:RecNo(), o:dbIsShared()
o:SetFilter( "ID == 3" ) ; o:GoTop() ; ? cust->ID ; o:SetFilter()
? GetTable( "cust" ) == NIL, NetError(), SetNetDelay( 1 ), SetNetDelay(), SetNetMsgColor()
? IsLocked(), NetRecLock(), IsLocked(), NetFileLock(), NetAppend(), NetDelete(), Deleted(), NetRecall(), Deleted()
NetFlush() ; ? NetCommitAll()
o:Kill() ; ? o:Used()
? NetOpenFiles( { { "none.dbf", "x", {} } } ), NetOpenFiles( { { "cust.dbf", "x", { "none.cdx" } } } ), Alias()
dbCloseAll()
CREATE DATABASE r FILE "obj"
r:AddField( "A", "C", 3, 0 ) ; r:AddField( "B", "N", 4, 1 ) ; r:Gentable()
USE obj ; ? FCount(), FieldName( 2 ) ; dbAppend() ; field->a := "xy" ; field->b := 1.5
r := HBRecord():New() ; r:Buffer := Array( 2 ); r:Get() ; ? r:Buffer[1], r:Buffer[2] ; r:Buffer[1] := "ab" ; r:Put() ; ? obj->a
CLOSE ALL
FErase("cust.dbf"); FErase("cust.cdx"); FErase("obj.dbf")
RETURN
