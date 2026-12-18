import scala.compiletime.erasedValue

final class Eq[V]

inline def strictValues[N, T <: Tuple]: List[N] =
  inline erasedValue[T] match
    case _: EmptyTuple => Nil
    case _: (Eq[v] *: ts) =>
      inline erasedValue[v] match
        case e: N => e :: strictValues[N, ts]
        case _    => Nil
    case _ => Nil

object Erasedconstantscrutinees:
  def main(args: Array[String]): Unit =
    println(strictValues[Int, (Eq[3], Eq[4])])
    println(strictValues[String, (Eq["a"], Eq[5])])
