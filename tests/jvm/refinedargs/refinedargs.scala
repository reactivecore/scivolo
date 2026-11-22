object Checks:
  import TypeApplications.TypeParamInfo
  import Types.*

  def conform(ps1: List[TypeParamInfo], ps2: List[TypeParamInfo]): Boolean = ps1.length == ps2.length

  def check(tp1: Type, tp2: Type): Boolean = tp2 match
    case tp2: HKTypeLambda =>
      tp1 match
        case tp1: HKTypeLambda => conform(tp1.typeParams, tp2.typeParams)
        case _ => false
    case _ => false

object Names:
  abstract class Name:
    type ThisName <: Name
  abstract class TypeName extends Name:
    type ThisName = TypeName
  class SimpleTypeName(val s: String) extends TypeName

import Names.*

trait ParamInfo:
  type ThisName <: Name
  def paramName: ThisName

object ParamInfo:
  type Of[N] = ParamInfo { type ThisName = N }

object TypeApplications:
  type TypeParamInfo = ParamInfo.Of[TypeName]

object Types:
  abstract class Type
  trait LambdaType extends Type:
    type ThisName <: Name
  trait TypeLambda extends LambdaType:
    type ThisName = TypeName
    lazy val typeParams: List[LambdaParam] = List(LambdaParam(this, 0), LambdaParam(this, 1))
  class HKTypeLambda extends TypeLambda

  case class LambdaParam(tl: TypeLambda, n: Int) extends ParamInfo:
    type ThisName = TypeName
    def paramName: TypeName = SimpleTypeName(s"X$n")

@main def refinedargs =
  println(Checks.check(Types.HKTypeLambda(), Types.HKTypeLambda()))
  println(Checks.check(Types.HKTypeLambda(), new Types.Type {}))
