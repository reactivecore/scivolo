import java.time.{Duration, Instant}
import lib.Macros

object Main:
  def main(args: Array[String]): Unit =
    println(Macros.isDuration[String])
    println(Macros.isDuration[Duration])
    println(Macros.kind[Instant])
    println(Macros.kind[Option[Duration]])
    println(Macros.kind[java.time.LocalDate])
    println(Macros.seconds(90))
    println(Macros.lengths)
    val xs = Macros.array[String](3)
    xs(0) = "a"
    println(xs.toList)
    println(Macros.array[Double](2).toList)
    println(Macros.made(1))
    println(Macros.constructed[Either[Int, String]])
    println(Macros.signature[lib.Two[Option[Int]]])
    println(Macros.signature[java.time.DateTimeException])
