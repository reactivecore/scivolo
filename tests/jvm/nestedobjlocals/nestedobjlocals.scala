abstract class Acc(val ctx: String)

class Checker(name: String):
  private object Validator extends Acc(name):
    var base = 0
    def validate(b: Int): String =
      base = b
      def isLocal = b > 0 && ctx.nonEmpty
      if isLocal then s"$ctx local $base" else s"$ctx other"

  def check(b: Int): String = Validator.validate(b)

@main def nestedobjlocals(): Unit =
  println(Checker("c").check(1))
  println(Checker("d").check(0))
