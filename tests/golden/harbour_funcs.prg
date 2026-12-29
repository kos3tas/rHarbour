PROCEDURE Main()
   LOCAL a, h
   a := hb_ATokens("a|b||c", "|"); ? Len(a), a[1], a[3], a[4]
   a := hb_ATokens("  a  b c  "); ? Len(a), a[1], a[2], a[3]
   a := hb_ATokens('x,"y,z",w', ",", .T.); ? Len(a), a[2]
   a := hb_ATokens("a<>b<><>c", "<>"); ? Len(a), a[2], a[3]
   ? Len(hb_ATokens("", ",")), hb_TokenCount("a b  c"), hb_TokenGet("a,b,c", 2, ","), "[" + hb_TokenGet("a,b", 5, ",") + "]"
   ? hb_BitOr(5, 2), hb_BitAnd(6, 3), hb_BitXor(5, 1), hb_BitNot(0), hb_BitSet(0, 3), hb_BitReset(15, 0), hb_BitShift(1, 4), hb_BitShift(-16, -2)
   ? NumToHex(255), NumToHex(255, 4), NumToHex(-1, 4), NumToHex(0), HexToNum("ff"), HexToNum(" 1A"), HexToNum("1G")
   ? Bin2I(I2Bin(-2)), Bin2W(I2Bin(-2)), Bin2L(L2Bin(-100000)), Bin2I("A"), Len(I2Bin(1)), Bin2L("AB"), Bin2W(""), Len(L2Bin(7))
   ? Asc(Descend("A")), Descend(Descend("abc")), Descend(5), Descend(.T.), Descend(SToD("20000101")), Len(Descend("")), Asc(Descend(Chr(0)))
   ? hb_ntos(12), hb_ntos(1.5), hb_ntos(-3)
   // Harbour 3.2 only (not in xHarbour); expected values from its documentation.
   h := hb_Hash("a", 1, "b", 2)
   ? hb_HHasKey(h, "a"), hb_HHasKey(h, "c"), Len(hb_HKeys(h)), hb_HKeyAt(h, 2), hb_HValueAt(h, 2), hb_HValueAt(h, 2, 7), h["b"]
   ? hb_BitTest(4, 2), hb_BitTest(4, 1), hb_LeftEq("text/plain", "text/"), hb_LeftEq("te", "text"), hb_IsEvalItem({|| 1}), hb_IsEvalItem(1)
   ? hb_FNameExt("c:\a.b\f.txt"), hb_FNameNameExt("/x/y/z.tar.gz"), hb_FNameName("z.tar.gz"), hb_FNameDir("a/b/c"), "[" + hb_FNameExt(".bashrc") + "]", hb_FNameExtSet("a/b.txt", "prg")
   ? hb_cdpExists("CS852"), hb_cdpExists("cp852"), hb_cdpExists("xx"), hb_cdpUniID("CS852C"), hb_NumToHex(10, 2)
RETURN
