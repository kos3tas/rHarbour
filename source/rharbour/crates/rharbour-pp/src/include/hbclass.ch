/*
 * hbclass.ch – class declarations: CLASS … ENDCLASS, DATA, METHOD and
 * method implementations. Built into rHarbour and written for it; the
 * commands follow the xHarbour language, and the classes are built by
 * the HBClass class of the rHarbour library.
 *
 * A class declaration becomes the class function: the first call builds
 * the class, every call returns a new instance. A method is a STATIC
 * function <Class>_<Method> that starts with `LOCAL Self := QSelf()`.
 */
/*
 * SPDX-License-Identifier: GPL-2.0-or-later
 *
 * Parts of this file come from xHarbour (include/hbclass.ch) and were
 * changed for rHarbour in 2026:
 *
 * Copyright 1999 Antonio Linares <alinares@fivetech.com>
 * Copyright 2000-2001 JF. Lefebvre <jfl@mafact.com> & RA. Cuylen <rac@mafact.com>
 *
 * They keep the license of xHarbour: the GNU GPL version 2 or any later
 * version, with the special exception of the Harbour Project. See the
 * files LICENSE, LICENSE-EXCEPTION and NOTICE.md.
 */

#ifndef HB_CLASS_CH_
#define HB_CLASS_CH_

#include "hboo.ch"

/* ----- helpers ---------------------------------------------------------- */

/* Name of a message as a string and as a name: Sum() and Sum( a, b ) give
   "Sum" and Sum. */
#xtranslate __CLS_STR__( <n> )                     => <(n)>
#xtranslate __CLS_STR__( <n>( [<p,...>] ) )        => #<n>
#xtranslate __CLS_ID__( <n> )                      => <n>
#xtranslate __CLS_ID__( <n>( [<p,...>] ) )         => <n>
#xtranslate __CLS_STRS__( <n1> [, <nN>] )          => __CLS_STR__( <n1> ) [, __CLS_STR__( <nN> )]

/* The method function of a class: @<Class>_<Method>(), and of an ASSIGN
   method: @<Class>__<Name>(). */
#xtranslate __CLS_FUNC__ <c> <n>                   => @<c>_<n>()
#xtranslate __CLS_ASSIGN__ <c> <n>                 => @<c>__<n>()

/* The scope given by the keywords, the current section scope without one. */
#xtranslate __CLS_SCOPE__( .F., .F., .F., .F. )    => nScope
#xtranslate __CLS_SCOPE__( .T., .F., .F., .F. )    => HB_OO_CLSTP_PUBLISHED
#xtranslate __CLS_SCOPE__( .F., .T., .F., .F. )    => HB_OO_CLSTP_EXPORTED
#xtranslate __CLS_SCOPE__( .F., .F., .T., .F. )    => HB_OO_CLSTP_PROTECTED
#xtranslate __CLS_SCOPE__( .F., .F., .F., .T. )    => HB_OO_CLSTP_HIDDEN

/* ----- class ------------------------------------------------------------ */

/* MODULE FRIENDLY (Harbour) is what every class is: the functions of its
   source file may use all its messages. */
#xcommand CLASS <cls> [<st: STATIC>] [<mf: MODULE FRIENDLY>] => CLASS <cls> INHERIT HBObject [<st>]

/* FUNCTION gives the class function another name than the class has. */
#xcommand CLASS <cls> [<st: STATIC>] [<mf: MODULE FRIENDLY>] FUNCTION <f> => ;
   CLASS <cls> INHERIT HBObject [<st>] FUNCTION <f>

#xcommand CLASS <cls> <frm: FROM, INHERIT> <s1> [, <sN>] [<st: STATIC>] [<mf: MODULE FRIENDLY>] => ;
   CLASS <cls> INHERIT <s1> [, <sN>] [<st>] FUNCTION <cls>

#xcommand CLASS <cls> <frm: FROM, INHERIT> <s1> [, <sN>] [<st: STATIC>] [<mf: MODULE FRIENDLY>] ;
      FUNCTION <f> => ;
   [<st>] FUNCTION <f>() ;;
      STATIC s_oClass ;;
      LOCAL oClassInstance ;;
      LOCAL nScope := HB_OO_CLSTP_EXPORTED ;;
      IF s_oClass == NIL ;;
         s_oClass := HBClass():New( <"cls">, { <s1>():ClassH [, <sN>():ClassH] } ) ;;
   #undef _CLASS_NAME_ ;;
   #define _CLASS_NAME_ <cls> ;;
   #undef _CLASS_MODE_ ;;
   #define _CLASS_MODE_ _CLASS_DECLARATION_ ;;
   #xtranslate : Super : => : <s1> : ;;
   #xtranslate Super : => :: <s1> : ;;
   #xtranslate Super() : => :: <s1> :

#xcommand END CLASS => ENDCLASS
#xcommand CREATE CLASS <*rest*> => CLASS <rest>

#xcommand ENDCLASS => ;
         s_oClass:Create() ;;
         oClassInstance := __ClsInst( s_oClass:hClass ) ;;
         IF __ObjHasMsg( oClassInstance, "InitClass" ) ;;
            oClassInstance:InitClass() ;;
         ENDIF ;;
      ELSE ;;
         oClassInstance := __ClsInst( s_oClass:hClass ) ;;
      ENDIF ;;
      IF PCount() > 0 ;;
         RETURN __ClsConstruct( oClassInstance ) ;;
      ENDIF ;;
      RETURN oClassInstance ;;
   #undef _CLASS_MODE_ ;;
   #define _CLASS_MODE_ _CLASS_IMPLEMENTATION_

/* ----- instance and class variables ------------------------------------- */

#xcommand DATA <names,...> [ AS <type> ] [ INIT <init> ] ;
      [<pub: PUBLISHED>] [<exp: EXPORTED, VISIBLE, PUBLIC>] [<pro: PROTECTED>] ;
      [<hid: HIDDEN, PRIVATE>] [<ro: READONLY, RO>] [<per: PERSISTENT, PROPERTY>] => ;
   s_oClass:AddMultiData( <(type)>, <init>, ;
      __CLS_SCOPE__( <.pub.>, <.exp.>, <.pro.>, <.hid.> ) + IIF( <.ro.>, HB_OO_CLSTP_READONLY, 0 ), ;
      { __CLS_STRS__( <names> ) }, .F., <.per.> )

#xcommand VAR <names,...> [ AS <type> ] [ INIT <init> ] [<*opts*>] => ;
   DATA <names> [ AS <type> ] [ INIT <init> ] [<opts>]
#xcommand VAR <names,...> [ TYPE <type> ] [ ASSIGN <init> ] [<*opts*>] => ;
   DATA <names> [ AS <type> ] [ INIT <init> ] [<opts>]
#xcommand EXPORT <names,...> [<*opts*>] => DATA <names> EXPORTED [<opts>]
#xcommand PROTECT <names,...> [<*opts*>] => DATA <names> PROTECTED [<opts>]
#xcommand HIDDEN <names,...> [<*opts*>] => DATA <names> HIDDEN [<opts>]

#xcommand CLASSVAR <names,...> [ AS <type> ] [ INIT <init> ] ;
      [<pub: PUBLISHED>] [<exp: EXPORTED, VISIBLE, PUBLIC>] [<pro: PROTECTED>] ;
      [<hid: HIDDEN, PRIVATE>] [<ro: READONLY, RO>] [<sh: SHARED>] => ;
   s_oClass:AddMultiClsData( <(type)>, <init>, ;
      __CLS_SCOPE__( <.pub.>, <.exp.>, <.pro.>, <.hid.> ) + IIF( <.ro.>, HB_OO_CLSTP_READONLY, 0 ) + ;
      IIF( <.sh.>, HB_OO_CLSTP_SHARED, 0 ), { __CLS_STRS__( <names> ) }, .F. )

/* CLASSDATA is shared with the subclasses. */
#xcommand CLASSDATA <names,...> [<*opts*>] => CLASSVAR <names> [<opts>] SHARED
#xcommand CLASS VAR <*rest*> => CLASSVAR <rest>

/* ----- method declarations ---------------------------------------------- */

#xcommand METHOD <m> [ AS <type> ] INLINE [Local <v>,] <code,...> [<ctor: CONSTRUCTOR>] ;
      [<exp: EXPORTED, VISIBLE, PUBLIC>] [<pro: PROTECTED>] [<hid: HIDDEN, PRIVATE>] ;
      [<sync: SYNC>] [<per: PERSISTENT, PROPERTY>] => ;
   s_oClass:AddInline( __CLS_STR__( <m> ), {|Self [, <v>]| Self, <code> }, ;
      __CLS_SCOPE__( .F., <.exp.>, <.pro.>, <.hid.> ) + IIF( <.ctor.>, HB_OO_CLSTP_CTOR, 0 ) + ;
      IIF( <.sync.>, HB_OO_CLSTP_SYNC, 0 ), <.per.> )

#xcommand METHOD <m>( [<p,...>] ) [ AS <type> ] INLINE [Local <v>,] <code,...> [<ctor: CONSTRUCTOR>] ;
      [<exp: EXPORTED, VISIBLE, PUBLIC>] [<pro: PROTECTED>] [<hid: HIDDEN, PRIVATE>] ;
      [<sync: SYNC>] [<per: PERSISTENT, PROPERTY>] => ;
   s_oClass:AddInline( <"m">, {|Self [, <p>] [, <v>]| Self, <code> }, ;
      __CLS_SCOPE__( .F., <.exp.>, <.pro.>, <.hid.> ) + IIF( <.ctor.>, HB_OO_CLSTP_CTOR, 0 ) + ;
      IIF( <.sync.>, HB_OO_CLSTP_SYNC, 0 ), <.per.> )

#xcommand METHOD <m> [ AS <type> ] BLOCK <block> [<ctor: CONSTRUCTOR>] ;
      [<exp: EXPORTED, VISIBLE, PUBLIC>] [<pro: PROTECTED>] [<hid: HIDDEN, PRIVATE>] ;
      [<sync: SYNC>] [<per: PERSISTENT, PROPERTY>] => ;
   s_oClass:AddInline( __CLS_STR__( <m> ), <block>, ;
      __CLS_SCOPE__( .F., <.exp.>, <.pro.>, <.hid.> ) + IIF( <.ctor.>, HB_OO_CLSTP_CTOR, 0 ) + ;
      IIF( <.sync.>, HB_OO_CLSTP_SYNC, 0 ), <.per.> )

#xcommand METHOD <m> [ AS <type> ] EXTERN <f> [<ctor: CONSTRUCTOR>] ;
      [<exp: EXPORTED, VISIBLE, PUBLIC>] [<pro: PROTECTED>] [<hid: HIDDEN, PRIVATE>] ;
      [<sync: SYNC>] [<per: PERSISTENT, PROPERTY>] => ;
   s_oClass:AddMethod( __CLS_STR__( <m> ), @__CLS_ID__( <f> )(), ;
      __CLS_SCOPE__( .F., <.exp.>, <.pro.>, <.hid.> ) + IIF( <.ctor.>, HB_OO_CLSTP_CTOR, 0 ) + ;
      IIF( <.sync.>, HB_OO_CLSTP_SYNC, 0 ), <.per.> )

#xcommand METHOD <m> [ AS <type> ] [<ctor: CONSTRUCTOR>] <v: VIRTUAL, DEFERRED, DYNAMIC> => ;
   s_oClass:AddVirtual( __CLS_STR__( <m> ) )

#xcommand METHOD <m> [ AS <type> ] [<per: PERSISTENT, PROPERTY>] SETGET => ;
   s_oClass:AddMethod( __CLS_STR__( <m> ), __CLS_FUNC__ _CLASS_NAME_ __CLS_ID__( <m> ), ;
      HB_OO_CLSTP_EXPORTED + HB_OO_CLSTP_READONLY, <.per.> ) ;;
   s_oClass:AddMethod( "_" + __CLS_STR__( <m> ), __CLS_FUNC__ _CLASS_NAME_ __CLS_ID__( <m> ) )

#xcommand METHOD <m> [ AS <type> ] OPERATOR <op> ;
      [<exp: EXPORTED, VISIBLE, PUBLIC>] [<pro: PROTECTED>] [<hid: HIDDEN, PRIVATE>] => ;
   s_oClass:AddMethod( <(op)>, __CLS_FUNC__ _CLASS_NAME_ __CLS_ID__( <m> ), ;
      __CLS_SCOPE__( .F., <.exp.>, <.pro.>, <.hid.> ) )

/* The code or a function of the source file instead of a method. */
#xcommand OPERATOR <op> [<arg: ARG, ARGS> <args,...>] [LOCAL <v,...>] INLINE <code,...> ;
      [<exp: EXPORTED, VISIBLE, PUBLIC>] [<pro: PROTECTED>] [<hid: HIDDEN, PRIVATE>] => ;
   s_oClass:AddInline( <(op)>, {|Self [, <args>] [, <v>]| Self, <code> }, ;
      __CLS_SCOPE__( .F., <.exp.>, <.pro.>, <.hid.> ) )
#xcommand OPERATOR <op> FUNCTION <f> ;
      [<exp: EXPORTED, VISIBLE, PUBLIC>] [<pro: PROTECTED>] [<hid: HIDDEN, PRIVATE>] => ;
   s_oClass:AddMethod( <(op)>, @__CLS_ID__( <f> )(), __CLS_SCOPE__( .F., <.exp.>, <.pro.>, <.hid.> ) )

/* A plain declaration in the class body. */
#xcommand METHOD <m> [ AS <type> ] [<ctor: CONSTRUCTOR>] ;
      [<exp: EXPORTED, VISIBLE, PUBLIC>] [<pro: PROTECTED>] [<hid: HIDDEN, PRIVATE>] ;
      [<sync: SYNC>] [<per: PERSISTENT, PROPERTY>] _CLASS_DECLARATION_ => ;
   s_oClass:AddMethod( __CLS_STR__( <m> ), __CLS_FUNC__ _CLASS_NAME_ __CLS_ID__( <m> ), ;
      __CLS_SCOPE__( .F., <.exp.>, <.pro.>, <.hid.> ) + IIF( <.ctor.>, HB_OO_CLSTP_CTOR, 0 ) + ;
      IIF( <.sync.>, HB_OO_CLSTP_SYNC, 0 ), <.per.> )

/* After ENDCLASS a method without CLASS belongs to the last class. */
#xcommand METHOD <m> _CLASS_IMPLEMENTATION_ => METHOD <m> CLASS _CLASS_NAME_

/* METHOD without a clause: a declaration in the class body, an
   implementation after it. */
#xcommand METHOD <m> [ AS <type> ] [<ctor: CONSTRUCTOR>] ;
      [<exp: EXPORTED, VISIBLE, PUBLIC>] [<pro: PROTECTED>] [<hid: HIDDEN, PRIVATE>] ;
      [<sync: SYNC>] [<per: PERSISTENT, PROPERTY>] => ;
   METHOD <m> [ AS <type> ] [<ctor>] [<exp>] [<pro>] [<hid>] [<sync>] [<per>] _CLASS_MODE_

#xcommand CONSTRUCTOR <m> [<*x*>] => METHOD <m> CONSTRUCTOR [<x>]

#xcommand MESSAGE <msg> [ AS <type> ] METHOD <m> [<ctor: CONSTRUCTOR>] ;
      [<exp: EXPORTED, VISIBLE, PUBLIC>] [<pro: PROTECTED>] [<hid: HIDDEN, PRIVATE>] [<sync: SYNC>] => ;
   s_oClass:AddMethod( __CLS_STR__( <msg> ), __CLS_FUNC__ _CLASS_NAME_ __CLS_ID__( <m> ), ;
      __CLS_SCOPE__( .F., <.exp.>, <.pro.>, <.hid.> ) + IIF( <.ctor.>, HB_OO_CLSTP_CTOR, 0 ) + ;
      IIF( <.sync.>, HB_OO_CLSTP_SYNC, 0 ) )

#xcommand MESSAGE <msg> [ AS <type> ] <k: EXTERN, BLOCK> <*x*> => METHOD <msg> <k> <x>

#xcommand MESSAGE <msg> [ AS <type> ] IS <name> [<ctor: CONSTRUCTOR>] ;
      [<exp: EXPORTED, VISIBLE, PUBLIC>] [<pro: PROTECTED>] [<hid: HIDDEN, PRIVATE>] => ;
   s_oClass:AddDelegate( __CLS_STR__( <msg> ), __CLS_STR__( <name> ),, ;
      __CLS_SCOPE__( .F., <.exp.>, <.pro.>, <.hid.> ) + IIF( <.ctor.>, HB_OO_CLSTP_CTOR, 0 ) )

#xcommand MESSAGE <msg> [ AS <type> ] <to: TO, IN> <obj> [<ctor: CONSTRUCTOR>] ;
      [<exp: EXPORTED, VISIBLE, PUBLIC>] [<pro: PROTECTED>] [<hid: HIDDEN, PRIVATE>] => ;
   s_oClass:AddDelegate( __CLS_STR__( <msg> ),, <(obj)>, ;
      __CLS_SCOPE__( .F., <.exp.>, <.pro.>, <.hid.> ) + IIF( <.ctor.>, HB_OO_CLSTP_CTOR, 0 ) )

#xcommand MESSAGE <msg> [ AS <type> ] IS <name> <to: TO, IN> <obj> [<ctor: CONSTRUCTOR>] ;
      [<exp: EXPORTED, VISIBLE, PUBLIC>] [<pro: PROTECTED>] [<hid: HIDDEN, PRIVATE>] => ;
   s_oClass:AddDelegate( __CLS_STR__( <msg> ), __CLS_STR__( <name> ), <(obj)>, ;
      __CLS_SCOPE__( .F., <.exp.>, <.pro.>, <.hid.> ) + IIF( <.ctor.>, HB_OO_CLSTP_CTOR, 0 ) )

#xcommand MESSAGE <msg> [ AS <type> ] [LOCAL <v,...>] INLINE <*x*> => METHOD <msg> INLINE [LOCAL <v>,] <x>

#xcommand DELEGATE <*x*> => MESSAGE <x>

#xcommand ACCESS <n> [ AS <type> ] [<per: PERSISTENT, PROPERTY>] => ;
   s_oClass:AddMethod( __CLS_STR__( <n> ), __CLS_FUNC__ _CLASS_NAME_ __CLS_ID__( <n> ), ;
      HB_OO_CLSTP_EXPORTED + HB_OO_CLSTP_READONLY, <.per.> )

#xcommand ACCESS <n> [ AS <type> ] INLINE [Local <v>,] <code,...> [<per: PERSISTENT, PROPERTY>] => ;
   s_oClass:AddInline( __CLS_STR__( <n> ), {|Self [, <v>]| Self, <code> }, HB_OO_CLSTP_EXPORTED, <.per.> )

#xcommand ACCESS <n> [ AS <type> ] <mth: METHOD, IS> <m> [<*x*>] => MESSAGE <n> <mth> <m> [<x>]

#xcommand ASSIGN <n> [ AS <type> ] => ;
   s_oClass:AddMethod( "_" + __CLS_STR__( <n> ), __CLS_ASSIGN__ _CLASS_NAME_ __CLS_ID__( <n> ), ;
      HB_OO_CLSTP_EXPORTED )

#xcommand ASSIGN <n>( [<p,...>] ) [ AS <type> ] INLINE [Local <v>,] <code,...> => ;
   s_oClass:AddInline( "_" + <"n">, {|Self [, <p>] [, <v>]| Self, <code> }, HB_OO_CLSTP_EXPORTED )

#xcommand ASSIGN <n> [ AS <type> ] <mth: METHOD, IS> <m> [<*x*>] => MESSAGE _<n> <mth> <m> [<x>]

#xcommand ON ERROR <m> => ERROR HANDLER <m>
#xcommand ERROR HANDLER <m> => ;
   s_oClass:SetOnError( __CLS_FUNC__ _CLASS_NAME_ __CLS_ID__( <m> ) )

#xcommand DESTRUCTOR <m> => ;
   s_oClass:SetDestructor( __CLS_FUNC__ _CLASS_NAME_ __CLS_ID__( <m> ) )

/* Functions and classes of other source files that may use the PROTECTED and
   HIDDEN messages. */
#xcommand FRIEND FUNCTION <f1> [, <fN>] => ;
   s_oClass:AddFriend( @<f1>() ) [; s_oClass:AddFriend( @<fN>() )]
#xcommand FRIEND CLASS <c1> [, <cN>] => FRIEND FUNCTION <c1> [, <cN>]

/* ----- method implementations ------------------------------------------- */

#xcommand METHOD <m> CLASS <c> => ;
   STATIC FUNCTION <c>_<m> ;;
   LOCAL Self := QSelf()
#xcommand METHOD <m>( [<p,...>] ) CLASS <c> => ;
   STATIC FUNCTION <c>_<m>( [<p>] ) ;;
   LOCAL Self := QSelf()
#xcommand METHOD FUNCTION <*x*> => METHOD <x>
#xcommand METHOD PROCEDURE <m> CLASS <c> => ;
   STATIC PROCEDURE <c>_<m> ;;
   LOCAL Self := QSelf()
#xcommand METHOD PROCEDURE <m>( [<p,...>] ) CLASS <c> => ;
   STATIC PROCEDURE <c>_<m>( [<p>] ) ;;
   LOCAL Self := QSelf()
#xcommand PROCEDURE <m> CLASS <c> => METHOD PROCEDURE <m> CLASS <c>
#xcommand PROCEDURE <m>( [<p,...>] ) CLASS <c> => METHOD PROCEDURE <m>( [<p>] ) CLASS <c>
#xcommand METHOD <!c!>:<m> => METHOD <m> CLASS <c>

#xcommand ACCESS <n> CLASS <c> => ;
   STATIC FUNCTION <c>_<n> ;;
   LOCAL Self := QSelf()
#xcommand ASSIGN <n> CLASS <c> => ;
   STATIC FUNCTION <c>__<n> ;;
   LOCAL Self := QSelf()
#xcommand ASSIGN <n>( [<p,...>] ) CLASS <c> => ;
   STATIC FUNCTION <c>__<n>( [<p>] ) ;;
   LOCAL Self := QSelf()

/* ----- messages --------------------------------------------------------- */

#xtranslate :Super( <s> ) : => :<s>:
#xtranslate :Super() : => :Super:
#xtranslate :Super() => :Super

/* Section scopes. They follow EXPORT, HIDDEN … <names>, which would
   otherwise take `:` as a name. */
#xcommand EXPORTED:  => nScope := HB_OO_CLSTP_EXPORTED
#xcommand EXPORT:    => nScope := HB_OO_CLSTP_EXPORTED
#xcommand VISIBLE:   => nScope := HB_OO_CLSTP_EXPORTED
#xcommand PUBLIC:    => nScope := HB_OO_CLSTP_EXPORTED
#xcommand HIDDEN:    => nScope := HB_OO_CLSTP_HIDDEN
#xcommand PRIVATE:   => nScope := HB_OO_CLSTP_HIDDEN
#xcommand PROTECTED: => nScope := HB_OO_CLSTP_PROTECTED
#xcommand PUBLISHED: => nScope := HB_OO_CLSTP_PUBLISHED

/* ----- changes of a finished class ---------------------------------------- */

#xtranslate __CLS_EXTEND__( ) => HB_OO_CLSTP_EXPORTED
#xtranslate __CLS_EXTEND__( <scope> ) => <scope>

#xcommand OVERRIDE METHOD <!Message!> [IN] CLASS <!Class!> WITH [METHOD] <!Method!> ;
      [SCOPE <scope>] => ;
   <Class>() ; __clsModMsg( __ClsGetHandleFromName( #<Class> ), #<Message>, @<Method>(), ;
      __CLS_EXTEND__( <scope> ) )
#xcommand EXTEND CLASS <!Class!> WITH MESSAGE <Message> INLINE <code,...> ;
      [SCOPE <scope>] [<per: PERSISTENT>] [<case: NOUPPER>] => ;
   <Class>() ; __clsAddMsg( __ClsGetHandleFromName( #<Class> ), <(Message)>, {| Self | Self, <code> }, ;
      HB_OO_MSG_INLINE, NIL, __CLS_EXTEND__( <scope> ), <.per.>, <.case.> )
#xcommand EXTEND CLASS <!Class!> WITH MESSAGE <Message> METHOD <!Method!> ;
      [SCOPE <scope>] [<per: PERSISTENT>] [<case: NOUPPER>] => ;
   <Class>() ; __clsAddMsg( __ClsGetHandleFromName( #<Class> ), <(Message)>, @<Method>(), ;
      HB_OO_MSG_METHOD, NIL, __CLS_EXTEND__( <scope> ), <.per.>, <.case.> )
#xcommand EXTEND CLASS <!Class!> WITH METHOD <!Method!> ;
      [SCOPE <scope>] [<per: PERSISTENT>] [<case: NOUPPER>] => ;
   <Class>() ; __clsAddMsg( __ClsGetHandleFromName( #<Class> ), #<Method>, @<Method>(), ;
      HB_OO_MSG_METHOD, NIL, __CLS_EXTEND__( <scope> ), <.per.>, <.case.> )
#xcommand EXTEND CLASS <!Class!> WITH <data: DATA, VAR> <Data> ;
      [SCOPE <scope>] [<per: PERSISTENT>] [<case: NOUPPER>] => ;
   <Class>() ; __clsAddMsg( __ClsGetHandleFromName( #<Class> ), <(Data)>, __cls_IncData( __ClsGetHandleFromName( #<Class> ) ), ;
      HB_OO_MSG_PROPERTY, NIL, __CLS_EXTEND__( <scope> ), <.per.>, <.case.> )
#xcommand EXTEND CLASS <!Class!> WITH MESSAGE <Message>( <params,...> ) INLINE <code,...> ;
      [SCOPE <scope>] [<per: PERSISTENT>] [<case: NOUPPER>] => ;
   <Class>() ; __clsAddMsg( __ClsGetHandleFromName( #<Class> ), <(Message)>, {| Self, <params> | Self, <code> }, ;
      HB_OO_MSG_INLINE, NIL, __CLS_EXTEND__( <scope> ), <.per.>, <.case.> )

#endif
