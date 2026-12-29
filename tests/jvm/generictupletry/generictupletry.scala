def same[A](a: A): A = a
def fails(x: Int): Int = throw new Error("t" + x)

@main def generictupletry =
  println((same(3), try fails(2) catch { case t: Error => t.getMessage }))
  println((same(3L), same('c'), try fails(4) catch { case t: Error => 5 }))
  println((try fails(6) catch { case t: Error => 7.5 }, same(true)))
