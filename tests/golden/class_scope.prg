// rharbour-test: args modules/scope_base.prg modules/scope_sub.prg
// Classes: visibility scopes (PROTECTED, HIDDEN, READONLY) between modules; the functions of the class module are friends.

PROCEDURE Main()
   LOCAL o := Base():New(), c := Sub():New(), x, e
   ErrorBlock( {| e | Break( e ) } )
   ? "1", o:pub, o:ro
   T( {|| o:prot } , "2" )
   T( {|| o:hid } , "3" )
   T( {|| o:ro := 5 } , "4" )
   ? "5", o:ro, o:GetAll()
   ? "6", c:SubTest()
   T( {|| c:prot }, "7a" )
   T( {|| c:hid }, "7b" )
   T( {|| o:HidMeth() }, "8a" )
   T( {|| o:ProtMeth() }, "8b" )
   ? "9", o:CallHid()
   T( {|| Eval( o:Blk() ) }, "10" )
   T( {|| c:SubSet() }, "12" )
   T( {|| c:SetProtRo() }, "13" )
   T( {|| c:CallInl() }, "14" )
   T( {|| __objSendMsg( o, "HID" ) }, "16" )
   T( {|| o:Other( c ) }, "17" )
   T( {|| o:Other( o ) }, "18" )
   T( {|| c:SubOther( o ) }, "19" )
   T( {|| c:SubHid() }, "20" )
   T( {|| c:Base:prot }, "21" )
   T( {|| c:AEvalTest() }, "22" )
   T( {|| c:protsub }, "23" )
   T( {|| c:roprot := 1 }, "24" )
   T( {|| c:roprot }, "25" )
   RETURN

PROCEDURE T( b, c )
   LOCAL e, x
   BEGIN SEQUENCE
      x := Eval( b )
      ? c, "OK", x
   RECOVER USING e
      ? c, "ERR", e:SubCode, e:GenCode, e:Description, e:Operation, ValType( e:Args ), e:CanDefault, e:CanRetry, e:CanSubstitute, e:Severity
   END SEQUENCE
RETURN
