trait U[X <: AnyKind] { type Y <: X }

object anykindprefix {
  val ul: U[List] = new U[List] { type Y = List }

  def pm(u: U[List])(y: u.Y[Int]): Int = y match { case h :: _ => h; case _ => -1 }

  def main(args: Array[String]): Unit = {
    println(pm(new U[List] { type Y = List })(List(8, 9)))
    println(List(1).asInstanceOf[ul.Y[Int]].length)
  }
}
