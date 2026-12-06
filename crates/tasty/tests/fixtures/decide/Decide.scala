package luboracle

import scala.quoted.{Expr, Quotes}

import dotty.tools.dotc.core.Constants.{IntTag, StringTag}
import dotty.tools.dotc.core.Contexts.Context
import dotty.tools.dotc.core.Flags.{ModuleClass, Package}
import dotty.tools.dotc.core.Symbols.*
import dotty.tools.dotc.core.{TypeComparer, TypeOps}
import dotty.tools.dotc.core.Types.*
import scala.quoted.runtime.impl.QuotesImpl

/** Calls dotc's `TypeComparer.lub`, `TypeOps.orDominator` and `TypeComparer.glb` at compile time. */
object Decide:
  /** Shows `lub(A, B)`, its join (`orDominator` of a union, else itself) and `glb(A, B)`,
    * separated by tabs.
    */
  inline def apply[A, B]: String = ${ decide[A, B] }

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

  /** Shows `t` in the syntax of crates/tasty's test parser: full paths, `p.type` for singletons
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
    case p: TermRef => s"${path(p)}."
    case NoPrefix => ""
    case _ => s"<unsupported ${p.show}>."
