package imp

import Defs.{Id, zero as nothing, twice}
import scala.collection.mutable

object Exporter:
  export Forwarded.*

class Uses:
  def id(x: Id): Id = x + nothing
  def pair: Defs.Pair[Int] = (twice(1), 2)
  def inner: Defs.Inner = Defs.Inner()
  val buffer: mutable.ArrayBuffer[Int] = mutable.ArrayBuffer(1)
  def greet: String = Exporter.hello
