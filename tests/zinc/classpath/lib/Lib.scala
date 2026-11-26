package lib

class Lib:
  def v: Int = 1

object Lib:
  class Inner
  def make: Lib = Lib()
