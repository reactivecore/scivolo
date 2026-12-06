package decide

import scala.quoted.{Expr, Quotes}

import dotty.tools.dotc.core.Constants.{BooleanTag, IntTag, StringTag}
import dotty.tools.dotc.core.Contexts.Context
import dotty.tools.dotc.core.Flags.{ModuleClass, Package}
import dotty.tools.dotc.core.Names.{termName, typeName}
import dotty.tools.dotc.core.Symbols.*
import dotty.tools.dotc.core.{SourceLanguage, TypeComparer, TypeErasure, TypeOps}
import dotty.tools.dotc.core.Types.*
import scala.quoted.runtime.impl.QuotesImpl

/** Calls dotc's type operations at compile time: `TypeComparer.lub`, `TypeOps.orDominator`,
  * `TypeComparer.glb`, `Type.baseType`, `Type.member`, `Type.memberInfo`, `TypeErasure.erasure`,
  * `TypeErasure.sigName`, `Type.tryNormalize` and `Symbol.signature`.
  */
object Decide:
  /** Shows `lub(A, B)`, its join (`orDominator` of a union, else itself) and `glb(A, B)`,
    * separated by tabs.
    */
  inline def apply[A, B]: String = ${ decide[A, B] }

  /** Shows the base type of `A` with class `C`, `<none>` if `A` does not derive from `C`. */
  inline def base[A, C <: AnyKind]: String = ${ baseOf[A, C] }

  /** Shows the type of member `name` of `A` (`type N` for a type member) as `memberInfo` of its
    * symbol and as the info of `A.member(name)`, separated by a tab; `<none>` for a missing member,
    * `<overloaded>` for an overloaded one, `<unsupported …>` for `memberInfo` of a member that
    * only a refinement declares.
    */
  inline def member[A](inline name: String): String = ${ memberOf[A]('name) }

  /** Shows `TypeErasure.erasure` of `A` and its `sigName` (value classes semi-erased),
    * separated by a tab.
    */
  inline def erasure[A]: String = ${ erasureOf[A] }

  /** Shows `A` normalized (`tryNormalize`: a match type reduced), `<irreducible>` for a match
    * type that does not reduce. The typer already normalizes a type argument it can reduce, so
    * `A` itself is shown when it is no longer a match type.
    */
  inline def reduce[A]: String = ${ reduceOf[A] }

  /** Shows the signature of the symbol of method `name` of `A` (as declared, not as seen from `A`)
    * as `(P1, P2)R` of its `sigName`s, a number for a type parameter clause.
    */
  inline def signature[A](inline name: String): String = ${ signatureOf[A]('name) }

  def erasureOf[A: scala.quoted.Type](using q: Quotes): Expr[String] =
    import q.reflect.TypeRepr
    given Context = q.asInstanceOf[QuotesImpl].ctx
    val a = TypeRepr.of[A].asInstanceOf[Type]
    Expr(s"${showErased(TypeErasure.erasure(a))}\t${TypeErasure.sigName(a, SourceLanguage.Scala3)}")

  def reduceOf[A: scala.quoted.Type](using q: Quotes): Expr[String] =
    import q.reflect.TypeRepr
    given Context = q.asInstanceOf[QuotesImpl].ctx
    val a = TypeRepr.of[A].asInstanceOf[Type]
    val reduced = a.tryNormalize
    Expr(
      if reduced.exists then show(reduced)
      else if a.isMatchAlias || a.isMatch then "<irreducible>"
      else show(a)
    )

  def signatureOf[A: scala.quoted.Type](name: Expr[String])(using q: Quotes): Expr[String] =
    import q.reflect.TypeRepr
    given Context = q.asInstanceOf[QuotesImpl].ctx
    val sig = TypeRepr.of[A].asInstanceOf[Type].member(termName(name.valueOrAbort)).symbol.signature
    Expr(s"(${sig.paramsSig.mkString(", ")})${sig.resSig}")

  /** Shows an erased type: a class by its binary name, an array as its element and `[]`. */
  def showErased(t: Type)(using Context): String = t match
    case JavaArrayType(elem) => s"${showErased(elem)}[]"
    case t: TypeRef if t.symbol.isClass => t.symbol.binaryClassName
    case t => s"<unsupported ${t.show}>"

  def decide[A: scala.quoted.Type, B: scala.quoted.Type](using q: Quotes): Expr[String] =
    import q.reflect.TypeRepr
    given Context = q.asInstanceOf[QuotesImpl].ctx
    val a = TypeRepr.of[A].asInstanceOf[Type]
    val b = TypeRepr.of[B].asInstanceOf[Type]
    val lub = TypeComparer.lub(a, b)
    val glb = TypeComparer.glb(a, b)
    val join = lub match
      case lub: OrType => TypeOps.orDominator(lub)
      case lub => lub
    Expr(s"${show(lub)}\t${show(join)}\t${show(glb)}")

  def baseOf[A: scala.quoted.Type, C <: AnyKind: scala.quoted.Type](using q: Quotes): Expr[String] =
    import q.reflect.TypeRepr
    given Context = q.asInstanceOf[QuotesImpl].ctx
    val cls = TypeRepr.of[C].asInstanceOf[Type].classSymbol
    val base = TypeRepr.of[A].asInstanceOf[Type].baseType(cls)
    Expr(if base.exists then show(base) else "<none>")

  def memberOf[A: scala.quoted.Type](name: Expr[String])(using q: Quotes): Expr[String] =
    import q.reflect.TypeRepr
    given Context = q.asInstanceOf[QuotesImpl].ctx
    val a = TypeRepr.of[A].asInstanceOf[Type]
    val text = name.valueOrAbort
    val n = text.stripPrefix("type ")
    val d = a.member(if n == text then termName(n) else typeName(n))
    if !d.exists then Expr("<none>\t<none>")
    else if d.isOverloaded then Expr("<overloaded>\t<overloaded>")
    else
      val info = if d.symbol.exists then showInfo(a.memberInfo(d.symbol)) else "<unsupported no symbol>"
      Expr(s"$info\t${showInfo(d.info)}")

  /** Shows a member's info: `= T` for an alias, `>: L <: H` for bounds, `=> T` for a by-name
    * result, `(P1, P2)R` for a method; else as `show`.
    */
  def showInfo(t: Type)(using Context): String = t match
    case TypeAlias(alias) => s"= ${show(alias)}"
    case TypeBounds(lo, hi) => s">: ${show(lo)} <: ${show(hi)}"
    case ExprType(res) => s"=> ${show(res)}"
    case t: MethodType => s"(${t.paramInfos.map(show(_)).mkString(", ")})${showInfo(t.resType)}"
    case t => show(t)

  /** Shows `t` in the syntax of crates/tasty's test parser: full paths without package objects,
    * `p.type` for singletons
    * and objects, a union inside an intersection in parentheses; `<unsupported …>` for the rest.
    */
  def show(t: Type, inAnd: Boolean = false)(using Context): String = t match
    case OrType(l, r) =>
      val s = s"${show(l)} | ${show(r)}"
      if inAnd then s"($s)" else s
    case AndType(l, r) => s"${show(l, true)} & ${show(r, true)}"
    case AppliedType(tycon, args) => s"${show(tycon)}[${args.map(show(_)).mkString(", ")}]"
    case TypeBounds(lo, hi) =>
      if !(hi =:= defn.AnyType) then s"? <: ${show(hi)}"
      else if !(lo =:= defn.NothingType) then s"? >: ${show(lo)}"
      else "?"
    case ConstantType(c) if c.tag == IntTag => c.intValue.toString
    case ConstantType(c) if c.tag == BooleanTag => c.booleanValue.toString
    case ConstantType(c) if c.tag == StringTag => s"\"${c.stringValue}\""
    case t: TermRef => s"${path(t)}.type"
    case t: TypeRef if t.symbol.is(ModuleClass) => s"${path(t.symbol.sourceModule.termRef)}.type"
    case t: TypeRef => s"${prefix(t.prefix)}${t.name}"
    case _ => s"<unsupported ${t.show}>"

  private def path(t: TermRef)(using Context): String = s"${prefix(t.prefix)}${t.name}"

  private def prefix(p: Type)(using Context): String = p match
    case p: ThisType if p.cls.is(Package) =>
      if p.cls.isEffectiveRoot then "" else s"${p.cls.fullName}."
    case p: ThisType if p.cls.is(ModuleClass) => s"${path(p.cls.sourceModule.termRef)}."
    case p: TermRef if p.symbol.isPackageObject => prefix(p.prefix)
    case p: TermRef => s"${path(p)}."
    case NoPrefix => ""
    case _ => s"<unsupported ${p.show}>."
