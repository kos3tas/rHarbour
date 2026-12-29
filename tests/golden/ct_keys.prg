// rharbour-test: args --gt dump
// Key translation (SetKXLat(), SetKXTab()), the same as in Harbour.
#include "inkey.ch"
PROCEDURE Main()
   LOCAL k, i, a := hb_ntos_K(K_F2), b := __HBCT_KEY_N_TO_C(K_F3)
   OutStd(Len(a),Asc(a),Asc(SubStr(a,2)),__HBCT_KEY_C_TO_N(a),__HBCT_KEY_C_TO_N("A"),__HBCT_KEY_C_TO_N(Chr(0)))
   OutStd(SetKXLat("A","B"),SetKXLat(a,b),SetKXLat("C",""))
   OutStd(GetKXLat("A"),GetKXLat("B"),GetKXLat(a),GetKXLat("C"),Len(GetKXTab()))
   KEYBOARD "ABCD"+Chr(27)
   FOR i := 1 TO 5 ; OutStd(NextKey(),Inkey(),LastKey()); NEXT
   hb_KeyPut(K_F2); OutStd(Inkey())
   k := GetKXTab(); OutStd(SetKXTab(),Len(GetKXTab()),GetKXLat("A")); OutStd(SetKXTab(k),GetKXLat("A"),GetKXLat(a))
   SetKXLat(); KEYBOARD "A"; OutStd(Inkey(),Len(GetKXTab()))
   HBCT_SetKXLat(65,66); OutStd(HBCT_GetKXLat(65),GetKXLat("A"))
RETURN
FUNCTION hb_ntos_K(n); RETURN __HBCT_KEY_N_TO_C(n)
