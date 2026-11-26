package viewscope

import scala.language.implicitConversions

trait Path[R, T] { def name: String }

object Path {
  case class Leaf[R, T](name: String) extends Path[R, T]

  def leaf[R, T](name: String): Path[R, T] = Leaf(name)

  implicit def fromPair[R, A, B](in: (Path[R, A], Path[R, B])): Path[R, (A, B)] =
    Leaf(in._1.name + " " + in._2.name)
}
