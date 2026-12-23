def named(@deprecatedName("old", "1.1") neu: Int) = neu
def plain(@deprecatedName x: Int) = x
def two(a: Int, @deprecatedName("bb") b: Int, c: Int = 3) = a + b + c
def curried(@deprecatedName("p") q: Int)(q2: Int) = q * 10 + q2

@main def deprecatednames(): Unit =
  println(named(old = 1))
  println(plain(x = 3))
  println(two(bb = 5, a = 1))
  println(two(c = 0, bb = 7, a = 1))
  println(curried(p = 1)(q2 = 2))
  println(locally(x = 4))
  println(Array(1, 2).indexWhere(f = _ > 1))
  val arr = new Array[Int](3)
  println(List(7, 8).copyToArray(xs = arr, 1))
  println(arr.toList)
