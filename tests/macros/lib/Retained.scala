package macrolib

trait Greeter[T]:
  def greet(name: String): T

class Retained extends Greeter[String]:
  override inline def greet(name: String): String = ${ Macros.greetImpl('name) }
