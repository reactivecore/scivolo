trait Template[+T <: Template[T]]:
  type Clone <: T { type Clone = Template.this.Clone }
  val self: Clone

class T1 extends Template[T1]:
  type Clone = T1
  val self: T1 = this

object Test:
  def eat[F <: Template[F]](food: F): String = "template"
  def eat(food: Any): String = "any"
  val food: Template[?] = T1()
  def run = eat(food.self)
