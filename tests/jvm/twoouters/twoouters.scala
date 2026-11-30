//> using scala 3.9.0
trait Pub:
  def length(): Long
  def subscribe(s: Sub): Unit

trait Sub:
  def onSubscribe(n: Int): Unit
  def onNext(n: Int): Unit

trait Callback:
  def onInit(cl: Option[Long]): Unit
  def onNext(n: Int): Unit

trait Wrap:
  def withCallback(delegate: Pub, callback: Callback): Pub =
    new Pub:
      def length(): Long = delegate.length()
      def subscribe(subscriber: Sub): Unit =
        delegate.subscribe(new Sub:
          def onSubscribe(n: Int): Unit =
            safe {
              val cl = length()
              callback.onInit(if cl < 0 then None else Some(cl))
            }
            subscriber.onSubscribe(n)
          def onNext(n: Int): Unit =
            safe(callback.onNext(n))
            subscriber.onNext(n)
          private def safe(f: => Unit): Unit =
            try f
            catch case e: Exception => println("error " + e.getMessage)
        )

object twoouters:
  def main(args: Array[String]): Unit =
    val base = new Pub:
      def length(): Long = 42
      def subscribe(s: Sub): Unit =
        s.onSubscribe(1)
        s.onNext(7)
    val cb = new Callback:
      def onInit(cl: Option[Long]): Unit = println("init " + cl)
      def onNext(n: Int): Unit = if n > 5 then throw new Exception("big " + n) else println("next " + n)
    val w = new Wrap {}
    w.withCallback(base, cb).subscribe(new Sub:
      def onSubscribe(n: Int): Unit = println("sub " + n)
      def onNext(n: Int): Unit = println("item " + n)
    )
