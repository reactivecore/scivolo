def bound(sig: String, i: Int): String =
  sig(i) match
    case variance @ ('+' | '-' | '*') =>
      variance match
        case '+' => "upper"
        case '-' => "lower"
        case '*' => "any"
    case c => s"plain $c"

@main def charalternatives =
  println("+-*x".indices.map(bound("+-*x", _)).mkString(" "))
