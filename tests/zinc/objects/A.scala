package p

object Implicits:
  class Plain(val i: Int):
    def twice: Int = i * 2
  class Other:
    def get: Int = 1
    def self: Other = this

class Top(val i: Int):
  def twice: Int = i * 2
