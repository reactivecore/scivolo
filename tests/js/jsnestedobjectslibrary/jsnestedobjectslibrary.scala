class Mixed extends objlib.WithObj

object Main {
  def main(args: Array[String]): Unit = {
    val j = new objlib.JsOuter(1)
    println(j.Obj.o)
    println(j.Obj.plus(2))
    println(j.Obj eq j.Obj)
    val s = new objlib.ScalaOuter(3)
    println(s.Obj.o)
    println(s.Obj.times(4))
    println(s.Obj eq s.Obj)
    val m = new Mixed
    println(m.TraitObj.t)
    println(m.TraitObj eq m.TraitObj)
  }
}
