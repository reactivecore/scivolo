object Wrappers {
  implicit class Twice(val n: Int) extends AnyVal {
    def twice: Int = n * 2
  }

  implicit class Firsts(val xs: List[Option[Int]]) {
    def firsts: List[Int] = xs.flatten
  }
}
