//> using scala 3.9.0

trait Suite {
  trait NoArg { def name: String }
  def withFixture(test: NoArg): String = "ran " + test.name
}

trait SuiteMixin { this: Suite =>
  def withFixture(test: NoArg): String
}

trait Severed extends SuiteMixin { this: Suite =>
  abstract override def withFixture(test: NoArg): String = super.withFixture(test) + "!"
}

class MySuite extends Suite with Severed

object selfsuper {
  def main(args: Array[String]): Unit = {
    val s = new MySuite
    println(s.withFixture(new s.NoArg { def name = "t" }))
  }
}
