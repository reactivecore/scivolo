package p

object Test:
  def main(args: Array[String]): Unit =
    println(scala.compiletime.testing.typeCheckErrors("missing"))
    println(scala.compiletime.testing.typeCheckErrors("Tesst"))
    q.Imported.run()
    scala.collection.Hints.run()
    r.Renamed.run()
