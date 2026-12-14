import scala.scalanative.unsafe.*

@link("scivolobase") @link("scivolofunction") @extern object functions:
  def scivolo_function(x: CInt): CInt = extern

@link("scivolovariable") @extern object variables:
  var scivolo_variable: CInt = extern

@link("scivolovariadic") @extern object variadics:
  def scivolo_variadic(n: CInt, xs: Any*): CInt = extern

@extern object unnamed:
  def scivolo_method(): CInt = extern
  def scivolo_ancestor(): CInt = extern

@link("scivoloancestor") trait Linking

object Ancestor extends Linking:
  def value: CInt = unnamed.scivolo_ancestor()

object Method:
  @link("scivolomethod") def value: CInt = unnamed.scivolo_method()

@link("scivolounreached") @extern object unreached:
  def scivolo_unreached(): CInt = extern

@main def linked(): Unit =
  println(s"ancestor ${Ancestor.value}")
  println(s"function ${functions.scivolo_function(1)}")
  println(s"method ${Method.value}")
  println(s"variable ${variables.scivolo_variable}")
  println(s"variadic ${variadics.scivolo_variadic(2, 2, 3)}")
