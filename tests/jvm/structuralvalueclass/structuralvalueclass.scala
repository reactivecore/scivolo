import scala.reflect.Selectable.reflectiveSelectable

class SvcMeters(val v: Int) extends AnyVal

class SvcRoad {
  def length: SvcMeters = SvcMeters(42)
  val width: SvcMeters = SvcMeters(7)
  def lanes(): SvcMeters = SvcMeters(2)
}

class SvcTrack extends scala.reflect.Selectable { def length: SvcMeters = SvcMeters(5) }

object structuralvalueclass {
  def byName(r: AnyRef { def length: SvcMeters }): Int = r.length.v
  def value(r: AnyRef { val width: SvcMeters }): Int = r.width.v
  def method(r: AnyRef { def lanes(): SvcMeters }): Int = r.lanes().v
  def bound[T <: AnyRef { def length: SvcMeters }](t: T): Int = t.length.v
  def selectable(t: scala.reflect.Selectable { def length: SvcMeters }): Int = t.length.v

  def main(args: Array[String]): Unit = {
    println(byName(SvcRoad()))
    println(value(SvcRoad()))
    println(method(SvcRoad()))
    println(bound(SvcRoad()))
    println(selectable(new SvcTrack))
  }
}
