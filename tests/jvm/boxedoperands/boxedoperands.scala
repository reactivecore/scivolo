/** Boxed value classes on the stack while a `try` is evaluated. */
class Num(val n: Int) extends AnyVal { override def toString: String = s"Num:$n" }
class Big(val n: Long) extends AnyVal { override def toString: String = s"Big:$n" }

object boxedoperands {
  val lock = new Object
  def two(a: Any, b: Int): String = s"$a/$b"
  def num(a: Num, b: Int): Int = a.n + b
  inline def made(n: Int): Num = { val m = n + 1; new Num(m) }
  def parsed(s: String): Int = try s.toInt catch { case _: NumberFormatException => -1 }

  def main(args: Array[String]): Unit = {
    val n = args.length
    println(two((new Num(1): Num), try parsed("2") catch { case _: Throwable => 3 }))
    println(two({ val z = n + 2; new Num(z) }, try parsed("x") catch { case _: Throwable => 3 }))
    println(two({ val z = n + 2L; (new Big(z): Big) }, try parsed("4") catch { case _: Throwable => 3 }))
    println(two(({ val z = 5; new Num(z) }: Any), try parsed("5") catch { case _: Throwable => 3 }))
    println(two(made(5), try parsed("6") catch { case _: Throwable => 3 }))
    println(two({ val z = 7; lock.synchronized(new Num(z)) }, try parsed("7") catch { case _: Throwable => 3 }))
    println(two((lock.synchronized(new Num(8)): Num), try parsed("8") catch { case _: Throwable => 3 }))
    println(two(if (n == 0) new Num(9) else new Num(0), try parsed("9") catch { case _: Throwable => 3 }))
    println(two({ val z = n; if (z == 0) new Num(10) else new Num(z) }, try parsed("10") catch { case _: Throwable => 3 }))
    println(two(n match { case 0 => new Num(11); case _ => new Num(0) }, try parsed("11") catch { case _: Throwable => 3 }))
    println(two({ val z = n; z match { case 0 => new Num(12); case _ => new Num(0) } }, try parsed("12") catch { case _: Throwable => 3 }))
    println(two(try new Num(13) catch { case _: Throwable => new Num(0) }, try parsed("13") catch { case _: Throwable => 3 }))
    println(num({ val z = n + 14; new Num(z) }, try parsed("14") catch { case _: Throwable => 3 }))
    println(num((new Num(15): Num), try parsed("15") catch { case _: Throwable => 3 }))
    println(num({ val z = 16; lock.synchronized(new Num(z)) }, try parsed("16") catch { case _: Throwable => 3 }))
  }
}
