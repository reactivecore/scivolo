package samerun

/** Calls the macros of both files: the third run compiles it. */
object Main:
  def main(args: Array[String]): Unit =
    val name = args.headOption.getOrElse("reader")
    println(Chained.greeting)
    println(Chained.greet(name))
    println(Base.shout(name))
    println(Base.boxed(List(1, 2)))
    println(Kept().next)
