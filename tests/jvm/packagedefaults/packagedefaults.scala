package lib:
  class Factory(val name: String)
  trait Producer:
    def name: String
  trait Consumer:
    def name: String

  trait Inherited:
    implicit def consumer(implicit f: Factory = new Factory("inherited")): Consumer =
      new Consumer { def name = f.name }

  package object jackson extends Inherited:
    lazy val defaultFactory: Factory = new Factory("default")
    implicit def producer(implicit f: Factory = defaultFactory): Producer =
      new Producer { def name = f.name }
    def named(prefix: String, n: Int = 3): String = prefix * n

  class Module(id: String):
    object defaults:
      implicit def producer(implicit f: Factory = new Factory(id)): Producer =
        new Producer { def name = f.name }

  extension (s: String)
    def jsonAs(implicit p: Producer): String = s + " by " + p.name
    def readAs(implicit c: Consumer): String = s + " for " + c.name

object packagedefaults:
  import lib.*

  def packaged(): Unit =
    import lib.jackson.*
    println("{}".jsonAs)
    println("{}".readAs)
    println(named("a"))

  def pathed(m: Module): Unit =
    import m.defaults.*
    println("{}".jsonAs)

  def main(args: Array[String]): Unit =
    packaged()
    pathed(new Module("module"))
