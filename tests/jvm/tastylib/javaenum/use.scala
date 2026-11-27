import javaenum.Col

object Use:
  def main(args: Array[String]): Unit =
    println(Col.values.toList)
    println(Col.valueOf("Blue").ordinal)
    println(Col.Red.compareTo(Col.Blue))
