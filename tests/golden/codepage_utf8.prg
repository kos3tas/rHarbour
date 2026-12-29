// The default code page EN: strings stay in UTF-8, comparison is by bytes
// and Upper() changes only ASCII letters (like xHarbour with EN).

PROCEDURE Main()

   LOCAL cKam

   ? HB_SetCodepage(), Len("čáp"), Upper("čáp"), "čáp" < "dům"
   cKam := HB_UTF8ToStr("Příliš žluťoučký kůň", "CSKAM")
   ? Len(cKam), HB_StrToUTF8(cKam, "CSKAM")
   ? HB_StrToUTF8(HB_Translate(cKam, "CSKAM", "CS852"), "CS852")
   ? Len(HB_CdpList()), HB_CdpList()[1]

   RETURN
