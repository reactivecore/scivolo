case class Endpoint[I, O](name: String, input: List[I], output: O):
  def outputs: List[O] = List(output)

type AnyEndpoint = Endpoint[?, ?]

case class Dup(e: AnyEndpoint, methods: List[String])

object capturedbinds:
  private def dups(endpoints: List[AnyEndpoint]): List[Dup] =
    endpoints.map { e => e -> e.input.map(_.toString) }.filter(_._2.length > 1)
      .map { case (endpoint, methods) => Dup(endpoint, methods) }

  private def members(endpoints: List[AnyEndpoint]): List[(Any, Any)] =
    endpoints.map(e => (e, e.name)).collect { case (e @ Endpoint(_, i :: _, o), n) =>
      val all = e.outputs
      val first = e.input.head
      (all.contains(o), (first, i, n))
    }

  private def nested(endpoints: List[AnyEndpoint]): List[String] =
    endpoints.map(e => Some(e -> 1)).map:
      case Some((e, n)) =>
        def copied = e.copy(name = e.name + n)
        copied.name

  def main(args: Array[String]): Unit =
    val endpoints = List(Endpoint("a", List("GET", "POST"), 1), Endpoint("b", List(2), "out"))
    println(dups(endpoints))
    println(members(endpoints))
    println(nested(endpoints))
