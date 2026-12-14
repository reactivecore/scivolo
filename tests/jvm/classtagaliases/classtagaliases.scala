// Class tags of aliases of the classes with a class tag of their own: `Any`, `AnyVal` and `Unit`.
import scala.annotation.unchecked.uncheckedVariance
import scala.reflect.ClassTag

object Aggregator:
  type Reply = Any
  type Value = AnyVal
  type Done = Unit
  type Again = Reply
  type Id[X] = X
  type Number = Int
  type Reference = AnyRef
  opaque type Hidden = Any
  def apply[R: ClassTag](n: Int): String = s"$n ${summon[ClassTag[R]]} ${summon[ClassTag[R]].runtimeClass}"
  def arrayOf[R: ClassTag](r: R): String = Array(r).getClass.getSimpleName

class Member:
  type Out = Any
  def tag: String = Aggregator[Out](8)

object Main:
  import Aggregator.*
  def main(args: Array[String]): Unit =
    println(Aggregator[Any](0))
    println(Aggregator[Reply](1))
    println(Aggregator[Value](2))
    println(Aggregator[Done](3))
    println(Aggregator[Again](4))
    println(Aggregator[Id[Any]](5))
    println(Aggregator[Number](6))
    println(Aggregator[Reference](7))
    println(Member().tag)
    println(Aggregator[Hidden](9))
    println(Aggregator[Any @uncheckedVariance](10))
    println(Aggregator[Unit @uncheckedVariance](11))
    println(Aggregator[AnyVal](12))
    println(Aggregator[Id[Unit]](13))
    println(arrayOf[Reply](1))
    println(arrayOf[Done](()))
    println(arrayOf[Value](1))
    println(implicitly[ClassTag[Array[Done]]])
    println(implicitly[ClassTag[Array[Reply]]])
