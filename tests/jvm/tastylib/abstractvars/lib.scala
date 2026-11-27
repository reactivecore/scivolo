trait Input {
  var value: String
}

trait Field {
  val label: String = "L"
  var text: String
}

abstract class Counter {
  var count: Int
}
