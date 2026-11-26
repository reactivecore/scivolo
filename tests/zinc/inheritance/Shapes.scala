package inh

trait Named:
  def name: String

abstract class Shape extends Named:
  def area: Double

class Square(side: Double) extends Shape:
  def name = "square"
  def area = side * side

object Unit extends Square(1.0)
