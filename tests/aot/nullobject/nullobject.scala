object Obj {
  var n = 0
  def me(k: Int): Boolean = if (k > 3) { n += 1; !me(k - 1) } else this.isInstanceOf[Runnable]
  def count(): Int = { n += 1; n }
  def one(): Int = 1
}

@main def nullobject(): Unit = {
  def of[A](f: => A): String = try s"$f" catch { case e: NullPointerException => "null" }
  val o: Obj.type = if (Obj.n == 0) null.asInstanceOf[Obj.type] else Obj
  println((of(o.me(9)), of(o.count()), of(o.one()), Obj.count()))
}
