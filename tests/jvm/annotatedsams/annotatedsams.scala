// Functional interfaces whose members have annotations: their closures are lambdas, not classes.
import scala.annotation.nowarn

@SerialVersionUID(1L)
trait Throwing[-T, +R] extends java.io.Serializable:
  @throws(classOf[Exception])
  def apply(param: T): R
  def andThen[V](g: Throwing[R, V]): Throwing[T, V] = (t: T) => g.apply(this.apply(t))

trait ThrowingNew[T]:
  @throws[Exception]("never")
  def apply(param: T): T

trait Silent[T]:
  @nowarn("msg=x")
  def apply(param: T): T

trait Old[T]:
  def apply(param: T): T
  @deprecated("use apply", since = "1.0")
  def old(param: T): T = apply(param)

trait Initialized[T]:
  println("init")
  def apply(param: T): T

object Main:
  def main(args: Array[String]): Unit =
    val f: Throwing[Int, Int] = (x: Int) => x + 1
    val n: ThrowingNew[Int] = (x: Int) => x + 2
    val s: Silent[Int] = (x: Int) => x + 3
    val o: Old[Int] = (x: Int) => x + 4
    val i: Initialized[Int] = (x: Int) => x + 5
    println(f.andThen((x: Int) => x * 2)(1))
    println(List(n(0), s(0), o(0), i(0)))
    println(List[Any](f, f.andThen(f), n, s, o, i).map(_.getClass.isSynthetic))
