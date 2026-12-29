// rharbour-test: exit 1
// Hashes according to xHarbour (source/vm/hash.c, hvm.c: hb_vmArrayPush/Pop, hb_vmPlus,
// hb_vmMinus, hb_vmInstringOrArray, hb_vmSend). Ends with the error Hash( 1 ).
PROCEDURE Main()
   LOCAL h := { "b" => 2, "a" => 1, 10 => "ten", {^ 2026/1/1 } => "d" }
   LOCAL e := {=>}, h2, k, v, aa
   ? ValType( h ), Len( h ), Len( e ), Empty( e ), Empty( h )
   ? h[ "a" ], h[ 10 ], h[ {^ 2026/1/1 } ]
   h[ "c" ] := 3
   h[ "a" ] += 10
   ? Len( h ), h[ "a" ], h[ "c" ]
   ? HGetKeys( h )[ 1 ], HGetKeys( h )[ 2 ], HGetKeys( h )[ 3 ], HGetKeys( h )[ 4 ]
   ? HGetPos( h, "b" ), HHasKey( h, "x" ), HGet( h, "b" )
   ? "a" $ h, ( "zz" IN h ), ( { "a" => 11 } IN h ), ( { "a" => 1 } IN h )
   h2 := h + { "z" => 26 }
   ? Len( h2 ), Len( h ), h2 == h, h == h, h = h
   ? Len( h - "a" ), Len( h - { "a", "b" } ), ValType( h - "nokey" )
   HEval( h, {| k, v, n | QQOut( n, ValType( k ), "" ) } )
   ?
   ? HScan( h, 3 ), HScan( h, {| k, v | ValType( v ) == "N" .AND. v == 2 } )
   ? h:classname, Len( h:keys ), Len( h:values )
   h:newkey := "N"
   ? h[ "NEWKEY" ], HGetKeyAt( h, 1 ), HGetValueAt( h, 1 )
   HGetPairAt( h, 1, @k, @v )
   ? k, v, HGetPairAt( h, 2 )[ 2 ]
   HSetCaseMatch( h, .F. )
   ? h[ "newKEY" ], HGetCaseMatch( h )
   h2 := HSetCaseMatch( Hash(), .F. )
   h2[ "Name" ] := "x"
   ? h2:name, h2[ "NAME" ]
   aa := Hash()
   HSetAACompatibility( aa, .T. )
   aa[ "z" ] := 1
   aa[ "a" ] := 2
   aa[ "m" ] := 3
   ? aa[ 1 ], aa[ -1 ], HAAGetKeyAt( aa, 1 ), HGetKeyAt( aa, 1 ), HAAGetPos( aa, "m" )
   HDel( aa, "z" )
   ? Len( aa ), aa[ 1 ], HGetVAAPos( aa )[ 1 ]
   HSetAutoAdd( e, .F. )
   TRY
      e[ "x" ] := 1
   CATCH k
      ? k:subCode, k:description, k:operation
   END
   TRY
      ? h[ "nothere" ]
   CATCH k
      ? k:subCode, k:description, k:operation, Len( k:args )
   END
   h2 := { 1 => "a", 2 => "b", 3 => "c" }
   HMerge( h2, { 2 => "B", 9 => "I" }, 1 )
   ? Len( h2 ), HGetKeys( h2 )[ 1 ]
   ? Hash( 1 )
