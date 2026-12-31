import lib.Opaques

object opaquevaluejoins {
  def shown(x: Opaques.T | Opaques.U | Opaques.S) = x.toString

  def main(args: Array[String]): Unit = {
    println(List(Opaques.t(1), Opaques.u(2), Opaques.s("4")).map(_.toString))
    println(shown(Opaques.s("5")))
  }
}
