class Endpoint[A, -R](val input: A)

object liftedcaptures:
  type AnyEndpoint = Endpoint[?, ?]
  implicit class RichEndpoint[A, R](endpoint: Endpoint[A, R]):
    def inputs(all: Boolean = true): Vector[Any] = if all then Vector(endpoint.input) else Vector()
    def first(all: Boolean = true): A = endpoint.input

  def main(args: Array[String]): Unit =
    val all = List[AnyEndpoint](Endpoint(1), Endpoint("a"))
    println(all.map { endpoint =>
      val in = endpoint.inputs()
      in
    })
    println(all.map(_.first()))
    val f = all.head.first()
    println(f)
