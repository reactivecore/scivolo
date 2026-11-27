package macrolib

trait Greeting[T]:
  def greet(name: String): T

class Retained extends Greeting[String]:
  override inline def greet(name: String): String = ${ Macros.greetImpl('name) }
