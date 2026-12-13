trait Env:
  type Q
  given num: Int = 5
type Ali = Env { type Q = String }

trait Refining:
  this: Env { type Q = String } =>
  def r: Int = summon[Int]

trait Aliased:
  this: Ali =>
  def r: Int = summon[Int]

object B extends Env, Aliased:
  type Q = String
