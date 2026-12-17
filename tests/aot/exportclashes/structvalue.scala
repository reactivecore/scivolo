import scala.scalanative.runtime.struct
import scala.scalanative.unsafe.*

/** A C function taking a `@struct` value whose fields do not pass as C passes the struct. */
@struct class Ints(val a: Int, val b: Int)

object structvalue {
  @extern object c {
    def sum_ints(p: Ints): CInt = extern
  }

  def main(args: Array[String]): Unit = println(c.sum_ints(new Ints(1, 2)))
}
