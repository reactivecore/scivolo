object Test:
  def env[P <: Tuple, T](op: P ?=> T): P ?=> T = op
  def show[P <: Tuple](using p: P): String = p.toString
  def run(): String =
    given (Int, Int) = (1, 2)
    val f = env { show }
    f
