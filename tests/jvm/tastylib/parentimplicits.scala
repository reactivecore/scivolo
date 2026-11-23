class Base(val x: Int)(implicit val o: Ordering[Int])

class Derived(n: Int)(implicit ord: Ordering[Int]) extends Base(n) {
  def max(a: Int): Int = ord.max(a, n)
}

class Plain(implicit ord: Ordering[Int]) extends Base(0)
