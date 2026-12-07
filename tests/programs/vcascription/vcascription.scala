final case class Meter(v: Double) extends AnyVal
final case class Name(s: String) extends AnyVal

inline def inl(x: Any): Meter = x.asInstanceOf[Meter]
inline def inlArg(inline x: Any): Meter = x.asInstanceOf[Meter]

def ascribed(x: Any): Meter = (x.asInstanceOf[Meter]: Meter)
def ascribedName(x: Any): Name = (x.asInstanceOf[Name]: Name)
def blockLocal(x: Any): Meter = { val y = x; y.asInstanceOf[y.type & Meter] }.asInstanceOf[Meter]
def viaInline(x: Any): Meter = inl(x).asInstanceOf[Meter]
def viaInlineArg(x: Any): Meter = inlArg(x)
def ascribedValue(m: Meter): Meter = (m: Meter)

def lazyCast(x: Any): Meter =
  lazy val l: Meter = x.asInstanceOf[Meter]
  l

def lazyName(x: Any): Name =
  lazy val l: Name = x.asInstanceOf[Name]
  l

def lazyBranches(x: Any, b: Boolean): Meter =
  lazy val l: Meter = if b then x.asInstanceOf[Meter] else { println("else"); Meter(1.0) }
  l

def attempt(label: String)(body: => Any): Unit =
  try println(s"$label: ${body}") catch case e: NullPointerException => println(s"$label: NPE")

@main def vcascription(): Unit =
  attempt("ascribed")(ascribed(Meter(2.0)))
  attempt("ascribed null")(ascribed(null))
  attempt("ascribedName null")(ascribedName(null))
  attempt("blockLocal null")(blockLocal(null))
  attempt("viaInline null")(viaInline(null))
  attempt("viaInlineArg null")(viaInlineArg(null))
  attempt("ascribedValue")(ascribedValue(Meter(3.0)))
  attempt("lazyCast")(lazyCast(Meter(4.0)))
  attempt("lazyCast null")(lazyCast(null))
  attempt("lazyName null")(lazyName(null))
  attempt("lazyBranches null")(lazyBranches(null, true))
  attempt("lazyBranches else")(lazyBranches(null, false))
