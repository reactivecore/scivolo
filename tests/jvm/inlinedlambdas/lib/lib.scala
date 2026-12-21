object Lib {
  inline def traitLambda(inline b: Int): Int = {
    trait F { def apply(x: Int): Int }
    val f: F = x => x + b
    f(1)
  }
  inline def classLambda(inline b: Int): Int = {
    abstract class F { def apply(x: Int): Int }
    val f: F = x => x * b
    f(2)
  }
  inline def withDefault(inline b: Int): Int = {
    trait F { def apply(x: Int): Int; def twice(x: Int): Int = apply(apply(x)) }
    val f: F = x => x + b
    f.twice(1)
  }
}
