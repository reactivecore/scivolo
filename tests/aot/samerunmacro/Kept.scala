package samerun

/** Calls no macro: the first run compiles it against the suspended Chained.scala. */
class Kept extends Greeting:
  def next: String =
    count += 1
    start + count + Nested.twice
