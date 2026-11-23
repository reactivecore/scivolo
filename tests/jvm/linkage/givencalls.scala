package givencalls

trait Show[T]:
  def show(x: T): String

object Show:
  given Show[Int] with
    def show(x: Int) = s"int $x"
  inline def show[T](x: T): String = compiletime.summonInline[Show[T]].show(x)

object Main:
  def summoned(): String = Show.show(3)
  def local(): String =
    given loc: Show[Long] = new Show[Long] { def show(x: Long) = s"long $x" }
    summon[Show[Long]].show(1L)
  def main(args: Array[String]): Unit = println(summoned() + " " + local())
