sealed trait TcRes[+A]
case class TcOk[A](v: A, p: String = "") extends TcRes[A]
case class TcErr(es: Seq[String]) extends TcRes[Nothing]

object tuplecasts {
  def merge(a: TcRes[Int], b: TcRes[Int]): TcRes[Int] = (a, b) match {
    case (TcOk(x, _), TcOk(y, _)) => TcOk(x + y)
    case (_: TcOk[_], e: TcErr)   => e
    case (TcErr(e0), TcErr(e1))   => TcErr(e0 ++ e1)
    case (e: TcErr, _: TcOk[_])   => e
  }

  def inter(p: (Any, Any)): String = p match {
    case (a: (Serializable & Product), b: String) => s"ps $a $b"
    case (a: (Product & Serializable), b)         => s"sp $a $b"
    case _                                        => "other"
  }

  def main(args: Array[String]): Unit = {
    println(inter((None, "s")))
    println(inter((Some(1), 0)))
    println(merge(TcOk(1), TcOk(2)))
    println(merge(TcErr(Seq("a")), TcErr(Seq("b"))))
    println(merge(TcErr(Seq("a")), TcOk(2)))
  }
}
