sealed trait LateConfig { type Opts <: LateJson.MacroOptions }

object LateConfig {
  type Aux[O <: LateJson.MacroOptions] = LateConfig { type Opts = O }

  private final class Impl[O <: LateJson.MacroOptions] extends LateConfig { type Opts = O }

  protected def default: LateConfig.Aux[LateJson.MacroOptions] = new Impl

  implicit def default[Opts <: LateJson.MacroOptions: LateJson.MacroOptions.Default]: LateConfig.Aux[Opts] =
    new Impl
}

object LateJson {
  final class WithOptions[Opts <: MacroOptions](val config: LateConfig.Aux[Opts]) {
    def this() = this(LateConfig.default)
    def summoned: String = summon[MacroOptions.Default[Opts]].name
  }

  sealed trait MacroOptions

  object MacroOptions {
    trait Default[O <: LateJson.MacroOptions] { def name: String }

    trait LowPriorityDefaultImplicits {
      implicit def lowPriorityDefault[O <: LateJson.MacroOptions]: Default[O] = new Default[O] {
        def name = "low"
      }
    }

    object Default extends LowPriorityDefaultImplicits {
      implicit object macroOptionsDefault extends Default[LateJson.MacroOptions] { def name = "default" }
    }
  }
}

object latecompanionimplicits {
  def main(args: Array[String]): Unit = {
    val w = LateJson.WithOptions[LateJson.MacroOptions]()
    println(s"${w.config != null} ${w.summoned}")
  }
}
