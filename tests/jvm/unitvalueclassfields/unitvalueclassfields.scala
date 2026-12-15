final case class UnitGen[T](v: T) extends AnyVal
final case class UnitGenField(f: UnitGen[Unit])

class UnitGenVar(var g: UnitGen[Unit])

object unitvalueclassfields:
  def main(args: Array[String]): Unit =
    println(UnitGenField(UnitGen(())) == UnitGenField(UnitGen(())))
    println(UnitGenField(UnitGen(())).f.v)
    println(UnitGenField(UnitGen(())).productElement(0))
    println(summon[scala.deriving.Mirror.ProductOf[UnitGenField]].fromProduct(Tuple1(UnitGen(()))))
    val w = new UnitGenVar(UnitGen(()))
    w.g = UnitGen(())
    println(w.g)
