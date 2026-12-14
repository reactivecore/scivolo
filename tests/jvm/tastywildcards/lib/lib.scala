package lib

class Output[O](val name: String)

abstract class Server:
  type OUTPUT
  def output: Output[OUTPUT]
  def value: OUTPUT

object Server:
  type Full[O] = Server { type OUTPUT = O }
  def of[O](name: String, o: O): Full[O] = new Server:
    type OUTPUT = O
    def output = Output(name)
    def value = o
