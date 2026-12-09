case class RepeatConfig[E, T](
    name: String,
    shouldContinueOnResult: T => Boolean = (_: T) => true
):
  def shouldContinueOnResult(newShouldContinueOnResult: T => Boolean): RepeatConfig[E, T] =
    copy(shouldContinueOnResult = newShouldContinueOnResult)

  def toStop: Either[E, T] => Boolean = attempt =>
    attempt match
      case Left(_)      => true
      case Right(value) => !shouldContinueOnResult(value)

object Main:
  def main(args: Array[String]): Unit =
    println(RepeatConfig[String, Int]("x").toStop(Right(1)))
