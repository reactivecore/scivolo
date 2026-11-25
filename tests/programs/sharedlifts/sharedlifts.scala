// A local class lifted from a unit with a tree of two parents (a list pattern's shared tree).
object sharedlifts {
  def first(xs: List[Int]): Int = xs match {
    case h :: _ => h
    case Nil    => 0
  }

  def label(xs: List[Int]): String = {
    class Label(val n: Int) { def text = s"first $n of ${xs.size}" }
    new Label(first(xs)).text
  }

  def main(args: Array[String]): Unit = {
    println(label(List(3, 4)))
    println(label(Nil))
    val f = (k: Int) => xs(k) match {
      case h :: _ =>
        class Head { def show = s"head $h" }
        new Head().show
      case Nil => "none"
    }
    println(f(0))
    println(f(1))
  }

  def xs(k: Int): List[Int] = if (k == 0) List(7, 8) else Nil
}
