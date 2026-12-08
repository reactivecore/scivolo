import scala.reflect.Selectable.reflectiveSelectable

class SvcMeters(val v: Int) extends AnyVal
class SvcName(val s: String) extends AnyVal
class SvcWrap[A](val a: A) extends AnyVal
class SvcBox[A](val width: A)

class SvcRoad {
  def length: SvcMeters = SvcMeters(42)
  val width: SvcMeters = SvcMeters(7)
  def lanes(): SvcMeters = SvcMeters(2)
  val signs: Option[SvcMeters] = Some(SvcMeters(9))
}

class SvcTrack extends scala.reflect.Selectable { def length: SvcMeters = SvcMeters(5) }

object structuralvalueclass {
  def byName(r: AnyRef { def length: SvcMeters }): Int = r.length.v
  def value(r: AnyRef { val width: SvcMeters }): Int = r.width.v
  def method(r: AnyRef { def lanes(): SvcMeters }): Int = r.lanes().v
  def bound[T <: AnyRef { def length: SvcMeters }](t: T): Int = t.length.v
  def selectable(t: scala.reflect.Selectable { def length: SvcMeters }): Int = t.length.v
  def option(r: AnyRef { val signs: Option[SvcMeters] }): Int = r.signs.get.v
  def name(r: AnyRef { val width: SvcName }): String = r.width.s
  def wrap(r: AnyRef { val width: SvcWrap[String] }): String = r.width.a

  def run(body: => Any): String = try body.toString catch { case _: ClassCastException => "CCE" }

  def main(args: Array[String]): Unit = {
    println(run(byName(SvcRoad())))
    println(run(value(SvcRoad())))
    println(run(method(SvcRoad())))
    println(run(bound(SvcRoad())))
    println(run(selectable(new SvcTrack)))
    println(run(option(SvcRoad())))
    println(run(value(SvcBox(SvcMeters(41)))))
    println(run(name(SvcBox(SvcName("n")))))
    println(run(wrap(SvcBox(SvcWrap("w")))))
  }
}
