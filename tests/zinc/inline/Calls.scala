package inl

class Payload

class Calls:
  def run: Int = Macros.twice(3)
  def show: String = Macros.named[Payload](Payload())
