import scala.scalanative.unsafe.*

object State {
  @exportAccessors("scivolo_get_counter", "scivolo_set_counter")
  var counter: CInt = 2
  @exportAccessors val limit: CInt = 100
  @exportAccessors var step: CInt = 1
  @exportAccessors("scivolo_base") val base: CLongLong = 1000L
  @exportAccessors(setterName = "scivolo_set_total", getterName = "scivolo_get_total")
  var total: CInt = 5
  @exported("scivolo_tenfold") lazy val tenfold: CInt = step * 10
  @exported("scivolo_seven") final val seven = 7
}

object exportaccessors {
  @extern object c {
    def scivolo_accessors(): CInt = extern
  }

  def main(args: Array[String]): Unit = {
    println(State.counter)
    println(c.scivolo_accessors())
    println(State.counter)
    println(State.step)
    println(State.total)
  }
}
