package izumi.reflect.dottyreflection

import scala.annotation.targetName
import scala.quoted.*

object ReflectionUtil:
  implicit def selectable(x: Any): UncheckedNonOverloadedSelectable = new UncheckedNonOverloadedSelectable(x)

  final class UncheckedNonOverloadedSelectable(private val selectable: Any) extends AnyVal with Selectable:
    inline def selectDynamic(name: String): Any = applyDynamic(name)()

    def applyDynamic(name: String, paramTypes: Class[?]*)(args: Any*): Any =
      val cls = selectable.getClass
      val method =
        if args.isEmpty then cls.getMethod(name)
        else cls.getMethods.find(_.getName == name).get
      method.invoke(selectable, args*)

object InternalContext:
  opaque type InternalContext = Any

class Inspector(using val qctx: Quotes):
  import InternalContext.InternalContext
  import ReflectionUtil.selectable
  import qctx.reflect.*

  type Denot = { def info(ctx: InternalContext): TypeRepr }

  def ctx: InternalContext = qctx.asInstanceOf[{ def ctx: InternalContext }].ctx

  def info(s: Symbol): TypeRepr =
    s.asInstanceOf[{ def denot(ctx: InternalContext): Denot }].denot(ctx).info(ctx)

  def underlying(t: TypeRef): TypeRepr =
    t.asInstanceOf[{ def underlying(ctx: InternalContext): TypeRepr }].underlying(ctx)

  def variance(s: Symbol): String = variance(s.flags)

  @targetName("varianceFlags")
  def variance(flags: Flags): String =
    if flags.is(Flags.Covariant) then "+" else if flags.is(Flags.Contravariant) then "-" else "="

object Probe:
  inline def describe[T <: AnyKind]: String = ${ impl[T] }

  def impl[T <: AnyKind: Type](using q: Quotes): Expr[String] =
    val inspector = new Inspector
    import inspector.*
    import inspector.qctx.reflect.*
    val t = TypeRepr.of[T](using summon[Type[T]]).asInstanceOf[TypeRepr]
    val lines = t match
      case t: TermRef =>
        List(s"term ${underlying(t.termSymbol.typeRef).show}", t.termSymbol.typeRef.typeSymbol.name)
      case t: TypeRef =>
        val params = t.typeSymbol.declaredTypes.filter(_.isTypeParam).map(p => variance(p) + p.name)
        List(s"type ${t.isOpaqueAlias} ${t.typeSymbol.termRef.name} ${params.mkString(" ")}")
      case AppliedType(c: TypeRef, _) => List(s"applied ${c.isOpaqueAlias} ${info(c.typeSymbol).show}")
      case _ => List("other")
    Expr(lines.mkString("; "))
