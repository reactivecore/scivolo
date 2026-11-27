import scala.scalajs.js

trait Opts extends js.Object {
  val t: js.UndefOr[Int] = js.undefined
  val u: js.UndefOr[String] = js.undefined
}

class MyOpts extends Opts {
  override val t: js.UndefOr[Int] = 3
}

class OtherOpts extends MyOpts {
  override val u: js.UndefOr[String] = "other"
}

class ParamOpts(override val t: js.UndefOr[Int]) extends Opts

class OwnOpts extends js.Object {
  val v: Int = 1
}

class MixedOpts extends OwnOpts with Opts {
  override val t: js.UndefOr[Int] = 5
}

object JsOverriddenTraitVals {
  def main(args: Array[String]): Unit = {
    println(new MyOpts().t)
    println(new MyOpts().u)
    println(new OtherOpts().u)
    println(new ParamOpts(4).t)
    println(new MixedOpts().t)
    println(new MixedOpts().v)
  }
}
