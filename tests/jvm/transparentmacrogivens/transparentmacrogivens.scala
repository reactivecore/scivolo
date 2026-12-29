import transparentmacrogivens.*

import scala.compiletime.*
import scala.deriving.Mirror

inline def rec[T]: String = summonFrom { case r: Rec[T] => r.show; case _ => "none" }
inline def fields[T](using m: Mirror.ProductOf[T]): List[String] =
  summonAll[Tuple.Map[m.MirroredElemTypes, Show]].toList.asInstanceOf[List[Show[Any]]].map(_.show)

case class Point(name: String, x: Int, y: Long)

@main def transparentmacrogivensMain(): Unit = {
  println(Lib.show[String])
  println(Lib.show[Int])
  println(rec[List[List[Int]]])
  println(rec[List[String]])
  println(fields[Point])
}
