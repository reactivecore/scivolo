object InlinedShares {
  def check(n: Int, s: String): Int = {
    assert(n > 0)
    assert(s.nonEmpty, "empty")
    assert(n < 100)
    require(n != 7, s)
    n
  }
}
