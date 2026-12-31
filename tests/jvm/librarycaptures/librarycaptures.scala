import language.experimental.captureChecking

@main def librarycaptures(): Unit =
  println(Labels(new Source, new Label[Int], new Label[Int]).labels.length)
