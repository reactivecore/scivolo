// Lambdas for local traits and abstract classes of inline methods of a library, inlined: the copies keep their
// abstract method (#1264), not a super accessor (#1271).
object inlinedlambdas {
  def main(args: Array[String]): Unit = {
    val x = 3
    println(s"${Lib.traitLambda(x)} ${Lib.classLambda(x)} ${Lib.withDefault(x)} ${Lib.superCall(x)}")
  }
}
