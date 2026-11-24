object Handling:
  def lower(p: Types.TypeParamRef): String = p.name
  def all(tl: Types.TypeLambda): Boolean =
    tl.paramRefs.forall { param =>
      val l = lower(param)
      l.nonEmpty
    }

object Types:
  abstract class ParamRef:
    def name: String
  class TypeParamRef(val name: String) extends ParamRef

  trait LambdaType:
    type ParamRefType <: ParamRef
    def paramRefs: List[ParamRefType]

  trait TypeLambda extends LambdaType:
    type ParamRefType = TypeParamRef
