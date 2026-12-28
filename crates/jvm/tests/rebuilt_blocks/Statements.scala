def t(i: Int): Int = { print(s"$i "); i }
@main def run(): Unit = {
  var y = 0
  println(Mac.ofClass { val a = { val p = t(1); p + 1 }; a })
  println(Mac.ofClass { val a = { lazy val p = t(1); p + p }; a })
  println(Mac.ofClass { val a = { val f = (i: Int) => { val u = t(i); u + y }; y += 1; f(1) }; a })
  println(Mac.ofClass { val a = { class I { val z = t(3) }; val i = new I; i.z }; a })
  println(Mac.ofClass { val a = { var c = t(1); val inc = () => { c += 1; c }; inc() + inc() }; a })
  println(Mac.ofClass(t(5)))
  println(Mac.ofObject { val a = { val p = t(1); p + 1 }; a })
  println(Mac.ofObject { val a = { lazy val p = t(1); p + p }; a })
  println(Mac.ofAnonymous { val a = { val p = t(1); p + 1 }; a })
  println(Mac.ofAnonymous { val a = { def r(i: Int): Int = if (i == 0) t(4) else r(i - 1); r(2) }; a })
  println(Mac.ofParent { val a = { val p = t(1); p + 1 }; a })
  println(Mac.ofParent { val a = { lazy val p = t(1); p + p }; a })
  println(y)
}
