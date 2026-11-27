trait Backend

abstract class Stub(val names: List[String]) {
  type Self
  protected def withNames(names: List[String]): Self

  def whenRequestMatches(p: String => Boolean): WhenRequest = new WhenRequest(p)

  class WhenRequest(p: String => Boolean) {
    def thenRespondAdjust(body: Any): Self = withNames(body.toString :: names)
  }
}

class SyncStub(names: List[String]) extends Stub(names) with Backend {
  type Self = SyncStub
  override protected def withNames(names: List[String]) = new SyncStub(names)
}

object SyncStub extends SyncStub(Nil)

class Client(val backend: Backend)

def client = {
  val backend = SyncStub
    .whenRequestMatches(_ => true).thenRespondAdjust("first")
    .whenRequestMatches(_ => true).thenRespondAdjust("second")
  new Client(backend)
}

def self: SyncStub.Self = SyncStub

def respond = self.whenRequestMatches(_ => true).thenRespondAdjust("third")
