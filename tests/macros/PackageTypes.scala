package pt
import scala.quoted.*

object Own { val x = 5 }
def topLevel(n: Int): Int = n + 1

object M:
  inline def refs(inline i: Int): String = ${ impl('i) }

  def impl(i: Expr[Int])(using Quotes): Expr[String] =
    import quotes.reflect.*
    val p = Symbol.requiredPackage("scala.collection")
    val c = p.moduleClass
    val out = i.valueOrAbort match
      case 0 =>
        val kind = c.typeRef match
          case TypeRef(_, n) => s"TypeRef $n"
          case _ => "other"
        s"$kind ${c.typeRef.show} ${defn.RootClass.typeRef.show}"
      case 1 => s"${Ref(p).show} ${Ref(p).tpe.show}"
      case 2 => This(c).show
      case 3 => p.typeRef.show
    Expr(out)

  inline def types(): String = ${ typesImpl }

  def typesImpl(using Quotes): Expr[String] =
    import quotes.reflect.*
    val p = Symbol.requiredPackage("scala.collection")
    val c = p.moduleClass
    val all = List(c.typeRef, p.typeRef, p.termRef, c.termRef, This(c).tpe, Ref(p).tpe, defn.RootClass.typeRef,
      Ref(Symbol.requiredPackage("scala")).tpe)
    def line(t: TypeRepr) =
      s"$t ${t.show} ${t.typeSymbol} ${t.termSymbol} ${t.classSymbol.get} ${t.isSingleton} ${t.baseClasses}"
    val same = s"${c.typeRef == c.termRef} ${c.typeRef == p.typeRef} ${p.typeRef == p.termRef} ${Ref(p).tpe == p.termRef}"
    val compared = s"${c.typeRef =:= p.termRef} ${This(c).tpe <:< Ref(p).tpe} ${c.typeRef <:< TypeRepr.of[Int]}"
    val trees = s"${Select.unique(Ref(p), "Seq").show} ${Ref(p).show(using Printer.TreeStructure)} ${Ref(p).symbol} ${This(c).symbol} ${Ref(p).tpe.widen}"
    Expr((all.map(line) ++ List(same, compared, trees)).mkString("\n"))

  inline def ownX(): Any = ${ ownXImpl }

  def ownXImpl(using Quotes): Expr[Any] =
    import quotes.reflect.*
    val own = Symbol.requiredPackage("pt")
    val x = Symbol.requiredModule("pt.Own").fieldMember("x")
    val ofThis = Select.unique(Select.unique(This(own.moduleClass), "Own"), "x")
    val ofRef = Select.unique(Ref(own), "Own").select(x)
    '{ (${ ofThis.asExprOf[Int] }, ${ ofRef.asExprOf[Int] }) }

  inline def topLevelOf2(): Any = ${ topLevelImpl }

  def topLevelImpl(using Quotes): Expr[Any] =
    import quotes.reflect.*
    Select.unique(Ref(Symbol.requiredPackage("pt")), "topLevel").appliedTo(Literal(IntConstant(2))).asExprOf[Any]
