def n(s: String): Name = { print(s"<$s>"); Name(s) }
@main def run(): Unit = {
  println(Mac.viaVals { given Name = n("a"); Mac.named })
  println(Mac.viaVals { given Name = n("b"); Mac.macroNamed })
  println(Mac.viaWrap(Mac.named))
  println(Mac.viaResult { val z = 2; Mac.named })
  println(Mac.plainVia { given Name = n("c"); Mac.named })
  println(Mac.vals { given Name = n("d"); Mac.id(Mac.named) })
  println(Mac.vals { given Name = n("e"); Mac.id { given i: Name = n("f"); Mac.named } })
  println(Mac.vals { given Name = n("g"); Mac.pair(Mac.named) })
  println(Mac.vals { given Name = n("h"); Mac.pair { val q = 1; Mac.from + q } })
  println(Mac.id(Mac.vals { given Name = n("i"); Mac.named }))
  println(Mac.id { given Name = n("j"); Mac.vals { val x = 1; Mac.named + x } })
  println(Mac.id { given Name = n("k"); Mac.viaVals { val x = 1; Mac.id(Mac.named) } })
  println(Mac.pair { given Name = n("l"); List(1).map(i => Mac.named + i) })
  println(Mac.vals { given Name = n("m"); def f = Mac.id { val g = () => Mac.named; g() }; f })
  println(Mac.vals { val x = 1; Mac.id { import Givens.given; Mac.named } })
}
