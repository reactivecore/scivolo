// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); changed:
//   compiler/src/dotty/tools/dotc/core/Types.scala
package scala.quoted.runtime.impl

/** The `izumi-reflect` quirk (ADR 0152): the dotty compiler members that izumi-reflect's
 *  `UncheckedNonOverloadedSelectable.applyDynamic` calls by Java reflection, answered from this
 *  quotes implementation: `QuotesImpl.ctx`, `Symbol.denot(ctx)`, `SymDenotation.info(ctx)`,
 *  `underlying(ctx)` of a `TypeRef` or `ParamRef`, `typeParams` of a `TypeLambda` or `PolyType`
 *  and `LambdaParam.paramVariance(ctx)`; any other member is refused.
 */
@scala.annotation.experimental
object IzumiReflectQuirk {

  /** The denotation of `symbol`. */
  final class Denot(val symbol: Any)

  /** Type parameter `index` of type lambda or polymorphic type `lambda`. */
  final class LambdaParam(val lambda: Any, val index: Int)

  private final val TypeRefKind = 1
  private final val PolyTypeKind = 9
  private final val TypeLambdaKind = 11
  private final val ParamRefKind = 15

  /** Answers the call of member `name` of `receiver` with `args` as dotty's member does. */
  def applyDynamic(receiver: Any, name: String, args: Seq[Any]): Any = {
    val q = new QuotesImpl
    import q.reflect.*
    (receiver, name, args) match {
      case (_: QuotesImpl, "ctx", Seq()) => receiver
      case (_: SymbolImpl, "denot", Seq(_: QuotesImpl)) => new Denot(receiver)
      case (d: Denot, "info", Seq(_: QuotesImpl)) => d.symbol.asInstanceOf[Symbol].info
      case (t: TypeImpl, "underlying", Seq(_: QuotesImpl)) if t.repr => underlying(q)(t)
      case (t: TypeImpl, "typeParams", Seq()) if t.repr => typeParams(q)(t)
      case (p: LambdaParam, "paramVariance", Seq(_: QuotesImpl)) => paramVariance(q)(p)
      case _ => throw new Unsupported(s"Java reflection: member $name of ${receiver.getClass.getName}")
    }
  }

  /** `TypeRef.underlying`: the info of its symbol as seen from its prefix, which for a term
   *  (`Symbol.typeRef` of it) is its owner's `this`; `ParamRef.underlying`:
   *  the bounds or type of its parameter.
   */
  private def underlying(q: QuotesImpl)(t: Any): Any = {
    import q.reflect.*
    TypeShapes.kind(t) match {
      case TypeRefKind =>
        val ref = t.asInstanceOf[TypeRef]
        val symbol = ref.typeSymbol
        if (symbol.isTerm) symbol.info
        else ref.qualifier match {
          case NoPrefix() => symbol.info
          case prefix     => prefix.memberType(symbol)
        }
      case ParamRefKind =>
        val ref = t.asInstanceOf[ParamRef]
        ref.binder match {
          case b: TypeLambda => b.paramBounds(ref.paramNum)
          case b: PolyType   => b.paramBounds(ref.paramNum)
          case b: MethodType => b.paramTypes(ref.paramNum)
          case _             => throw new Unsupported("Java reflection: underlying of a parameter of another type")
        }
      case _ => throw new Unsupported("Java reflection: underlying of a type other than a TypeRef or ParamRef")
    }
  }

  /** `TypeLambda.typeParams`, which only type lambdas and polymorphic types have without parameters. */
  private def typeParams(q: QuotesImpl)(t: Any): List[LambdaParam] = {
    import q.reflect.*
    val names = TypeShapes.kind(t) match {
      case TypeLambdaKind => t.asInstanceOf[TypeLambda].paramNames
      case PolyTypeKind   => t.asInstanceOf[PolyType].paramNames
      case _              => throw new NoSuchMethodException(s"${t.getClass.getName}.typeParams()")
    }
    names.indices.toList.map(new LambdaParam(t, _))
  }

  /** `LambdaParam.paramVariance`: the declared or structural variance of a type lambda's
   *  parameter, invariant for a polymorphic type's.
   */
  private def paramVariance(q: QuotesImpl)(p: LambdaParam): Any = {
    import q.reflect.*
    TypeShapes.kind(p.lambda) match {
      case TypeLambdaKind => p.lambda.asInstanceOf[TypeLambda].paramVariances(p.index)
      case _              => Flags.EmptyFlags
    }
  }
}
