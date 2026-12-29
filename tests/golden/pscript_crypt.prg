// PageScript-compatible printing (lib/pscript.prg): a PDF document
// encrypted with an owner password, and the print dialog.
#include "pscript.ch"

PROCEDURE Main()
   LOCAL cPdf

   PSInit()
   PSSetDevice( DEV_PDFFILE )
   PSSetFileName( "ps_crypt.pdf" )
   PSSetPDFOwnerPassword( "secret" )
#ifndef __PLATFORM__WINDOWS
   ? "dialog", PSPrintDialog()
#else
   ? "dialog", .T.
#endif
   PSBeginDoc( , "Encrypted" )
   PSTextOut( 10, 10, "Hidden text" )
   PSEndDoc()

   cPdf := MemoRead( "ps_crypt.pdf" )
   ? "encrypt", "/Encrypt" $ cPdf, "/Filter /Standard /V 2 /R 3 /Length 128 /P -1324" $ cPdf, "/ID [<" $ cPdf
   ? "hidden", "Hidden" $ cPdf, "Encrypted" $ cPdf
   // rHarbour: a password to open the document.
   PSSetPDFUserPassword( "open" )
   PSBeginDoc( , "Encrypted" )
   PSTextOut( 10, 10, "Hidden text" )
   PSEndDoc()
   cPdf := MemoRead( "ps_crypt.pdf" )
   ? "user", "/Encrypt" $ cPdf, "Hidden" $ cPdf
   FErase( "ps_crypt.pdf" )
   PSSetPDFUserPassword( "" )
   RETURN
