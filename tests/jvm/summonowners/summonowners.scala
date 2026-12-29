import summonowners.*

class Member { val member = Macros.inVals }

@main def summonownersMain(): Unit = {
  val local = Macros.inVals
  println(local)
  println(Macros.inDefs)
  println(Macros.inLambda)
  println(Macros.inSameNamed)
  println(Macros.inClass)
  println(Macros.beforeQuote)
  println(Macros.direct.path)
  println(Macros.throughQuoted)
  println(Macros.inMade)
  println(new Member().member)
}
