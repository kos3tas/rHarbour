// rharbour-test: args --codepage CSWIN
// Code page of the program: literals are converted from UTF-8 to CP1250,
// Upper()/Lower() and string comparison follow the Czech alphabet.

PROCEDURE Main()

   ? HB_SetCodepage(), Len("čáp")
   ? Upper("příliš žluťoučký kůň"), Lower("ŘEKA A ŠUM")
   ? "čáp" < "dům", "chata" > "hrad", "cesta" < "čáp", "řeka" > "ruka"
   ? "Žena" > "zima", "abc" < "ábc", "ábc" = "ab"
   ? HB_SetCodepage("EN"), HB_SetCodepage()
   ? "čáp" < "dům", Upper("čáp")

   RETURN
