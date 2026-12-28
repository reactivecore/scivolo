package lib

class Layer[-In, +Out](val name: String)

trait App:
  type Env
  def boot: Layer[Int, Env]

abstract class Spec extends App:
  def boot: Layer[Any, Env]
