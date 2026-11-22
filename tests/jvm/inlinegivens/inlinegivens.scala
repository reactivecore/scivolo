class Context(val depth: Int)

class Comparer(initctx: Context):
  protected given [DummySoItsADef]: Context = initctx
  def bounds(sym: String)(using c: Context): Int = sym.length + c.depth

  extension (sym: String)
    private inline def onBounds(inline op: Int => Boolean): Boolean =
      val b = bounds(sym)
      op(b)

  def test(sym: String): Boolean = sym.onBounds(_ > 3)

class Checker:
  private given Context = Context(5)
  inline def depth(using c: Context): Int = c.depth
  inline def check(x: Int): Boolean = x < depth

@main def inlinegivens =
  println(Comparer(Context(2)).test("ab"))
  println(Comparer(Context(0)).test("ab"))
  println(Checker().check(3))
  println(Checker().check(7))
