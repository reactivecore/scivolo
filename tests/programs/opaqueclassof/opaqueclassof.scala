object Opq {
  opaque type O = String
  opaque type I = Int
  opaque type A = Array[Int]
  opaque type N = O
  type Al = O
  opaque type L = List[Int]
  opaque type U = Unit
  type V = Unit
  opaque type G[T] = List[T]
  opaque type P[T] = T

  def plain: Class[?] = classOf[O]
  inline def inl: Class[?] = classOf[O]
  def viaInl: Class[?] = inl
  def int: Class[?] = classOf[I]
  def arr: Class[?] = classOf[A]
  def arrOf: Class[?] = classOf[Array[O]]
  def nested: Class[?] = classOf[N]
  def alias: Class[?] = classOf[Al]
  def list: Class[?] = classOf[L]
  def unit: Class[?] = classOf[U]
  def unitAlias: Class[?] = classOf[V]
  def unitItself: Class[?] = classOf[Unit]
  def unitAnnotated: Class[?] = classOf[Unit @unchecked]
  def unitAliasAnnotated: Class[?] = classOf[V @unchecked]
  def generic: Class[?] = classOf[G[Int]]
  def param: Class[?] = classOf[P[Long]]
  def mk(s: String): O = s
  def isO(x: Any): Boolean = x.isInstanceOf[O]
  def matchI(x: Any): String = x match {
    case _: I => "I"
    case _ => "other"
  }
}

class Inner {
  opaque type M = Double
  def m: Class[?] = classOf[M]
}

object opaqueclassof {
  def main(args: Array[String]): Unit = {
    println(Opq.plain.getName)
    println(Opq.viaInl.getName)
    println(Opq.int.getName)
    println(Opq.arr.getName)
    println(Opq.arrOf.getName)
    println(Opq.nested.getName)
    println(Opq.alias.getName)
    println(Opq.list.getName)
    println(Opq.unit.getName)
    println(Opq.unitAlias.getName)
    println(Opq.unitItself.getName)
    println(Opq.unitAnnotated.getName)
    println(Opq.unitAliasAnnotated.getName)
    println(Opq.generic.getName)
    println(Opq.param.getName)
    println(new Inner().m.getName)
    println(classOf[Array[Opq.O]].getName)
    println(classOf[Array[Opq.I]].getName)
    println(Opq.isO("a"))
    println(Opq.isO(1))
    println(Opq.matchI(1))
    println(Opq.matchI("a"))
    println(Opq.plain.isInstance(Opq.mk("x")))
    println(Opq.plain.isInstance(1))
    println(Opq.plain == classOf[String])
    println(Opq.int == classOf[Int])
  }
}
