abstract class Application[Arg](args: List[Arg]):
  type TypedArg
  protected def typedArg(arg: Arg): TypedArg
  protected def typeOfArg(arg: TypedArg): String

abstract class TestApplication[Arg](args: List[Arg]) extends Application[Arg](args):
  type TypedArg = Arg
  def typedArg(arg: Arg): Arg = arg
  def run: String = args.map(a => typeOfArg(typedArg(a))).mkString(",")

class ApplicableToInts(args: List[Int]) extends TestApplication(args):
  def typeOfArg(arg: Int): String = "#" + (arg + 1)

object aliasimplements:
  def main(args: Array[String]): Unit =
    val app: Application[Int] = ApplicableToInts(List(1, 2))
    println(ApplicableToInts(List(1, 2)).run)
    println(app.getClass.getSimpleName)
