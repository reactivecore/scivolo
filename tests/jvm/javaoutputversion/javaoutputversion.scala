//> using options -java-output-version 21

object javaoutputversion:
  def main(args: Array[String]): Unit =
    println(new java.lang.StringBuilder().repeat("ab", 2))
