class Meter(val v: Double) extends AnyVal

trait T { type V }

object prefixvalueclass {
  object tm extends T { type V = Meter }

  def v1(t: T { type V <: Meter })(v: t.V): Double = v.v

  def main(args: Array[String]): Unit = println(v1(tm)(new Meter(2.5)))
}
