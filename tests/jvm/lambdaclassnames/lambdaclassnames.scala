// Full names of enums local to closures, context function arguments and methods, as the messages
// of `valueOf` and `fromOrdinal` show them.
object ClosureEnums:
  def poly[T](f: Int ?=> T): T = f(using 1)
  def plain[T](f: Int => T): T = f(1)
  def byName[T](f: => T): T = f

  def lookup(run: String => String): String =
    try run("Z")
    catch case e: IllegalArgumentException => e.getMessage

  def ordinal(run: Int => String): String =
    try run(7)
    catch case e: NoSuchElementException => e.getMessage

  @main def lambdaclassnames(): Unit =
    val r = poly {
      enum F { case X, Y }
      lookup(F.valueOf(_).toString) + "; " + ordinal(F.fromOrdinal(_).toString)
    }
    println(r)
    println(plain { i =>
      enum G { case X }
      lookup(G.valueOf(_).toString)
    })
    println(byName {
      enum H { case X }
      lookup(H.valueOf(_).toString)
    })
    val f = (i: Int) => {
      enum K { case X }
      lookup(K.valueOf(_).toString)
    }
    println(f(1))
    def m(): String =
      enum M { case X }
      lookup(M.valueOf(_).toString)
    println(m())
    println(plain { i =>
      enum P { case Q(x: Int) }
      object P:
        def valueOf(s: String): String = "enum ClosureEnums$._$P has no case with name: " + s
      P.valueOf("Z") + "; " + ordinal(P.fromOrdinal(_).toString)
    })
    val c = poly {
      class C
      new C().getClass.getName
    }
    println(c)
