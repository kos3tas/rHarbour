PROCEDURE Main()
   LOCAL oExcel := CreateObject( "Excel.Application" )
   oExcel:Visible := .T.
   oExcel:Workbooks:Add()
   oExcel:ActiveSheet:Cells( 1, 1 ):Value := "Hello from rHarbour"
RETURN
