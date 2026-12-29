#include "inkey.ch"

MEMVAR mPriv

PROCEDURE Main()
   LOCAL GetList := {}
   LOCAL cName := "Jan       ", nAge := 30, dBorn := SToD( "19900115" ), lVip := .F., aArr := { "aa", 5 }
   LOCAL lRet
   PRIVATE mPriv := "pv  "
   SET DATE TO BRITISH
   SET SCOREBOARD OFF

   CLS
   KEYBOARD "Petr" + Chr( K_ENTER ) + "42" + Chr( K_ENTER ) + Chr( K_ENTER ) + "Y" + Chr( K_ENTER ) + "bb" + Chr( K_ENTER ) + "x" + Chr( K_PGDN )
   @ 1, 1 SAY "Name:" GET cName PICTURE "@!"
   @ 2, 1 SAY "Age: " GET nAge PICTURE "999" VALID nAge > 18
   @ 3, 1 SAY "Born:" GET dBorn
   @ 4, 1 SAY "VIP: " GET lVip PICTURE "Y"
   @ 5, 1 GET aArr[ 1 ]
   @ 6, 1 GET mPriv
   ? Len( GetList ), GetList[ 5 ]:Name, ValType( GetList[ 5 ]:SubScript ), GetList[ 1 ]:Name
   lRet := ReadModal( GetList )
   ? lRet, Updated(), ReadKey(), LastKey()
   ? cName, nAge, dBorn, lVip, aArr[ 1 ], mPriv
   GetList := {}

   KEYBOARD Chr( K_DOWN ) + Chr( K_UP ) + "Z" + Chr( K_ESC )
   @ 8, 1 GET cName
   @ 9, 1 GET nAge WHEN .F.
   @ 10, 1 GET nAge RANGE 1, 99
   READ
   ? cName, nAge, Updated(), ReadKey(), Len( GetList )

   KEYBOARD "5" + Chr( K_ENTER ) + "77" + Chr( K_ENTER )
   @ 12, 1 GET nAge PICTURE "99" VALID {| o | QOut( "valid", ReadVar(), o:VarGet() ), .T. } WHEN {|| QOut( "when", ReadVar() ), .T. }
   @ 13, 1 GET aArr[ 2 ] PICTURE "99" WHEN {|| QOut( "when2", ReadVar() ), .T. }
   READ
   ? nAge, aArr[ 2 ], Updated()
   ? ReadVar(), ReadExit(), ReadInsert()
   RETURN
