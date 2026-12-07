final case class Name(s: String) extends AnyVal

def written(x: Any): String =
  var n: Name = Name("a")
  val f = () => { n = (x.asInstanceOf[Name]: Name) }
  f()
  n.s

def initialized(x: Any): Name =
  var n: Name = (x.asInstanceOf[Name]: Name)
  val f = () => { n = Name(n.s + "b") }
  f()
  n

def read(): Name =
  var n: Name = Name("a")
  val f = () => { n = Name(n.s + "b") }
  f()
  n

def attempt(label: String)(body: => Any): Unit =
  try println(s"$label: ${body}") catch case e: NullPointerException => println(s"$label: NPE")

@main def vccaptured(): Unit =
  attempt("written")(written(Name("c")))
  attempt("written null")(written(null))
  attempt("initialized")(initialized(Name("d")))
  attempt("initialized null")(initialized(null))
  attempt("read")(read())
