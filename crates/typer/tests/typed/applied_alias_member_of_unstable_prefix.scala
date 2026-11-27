trait InfoOps[-R]:
  type ThisType[-_R]
  def attribute[T](v: T): ThisType[R]
  def tagged[T]: ThisType[R]
trait OutputsOps[I, O, -R]:
  type EndpointType[_I, _O, -_R]
  def out[P](p: P): EndpointType[I, P, R]
case class Endpoint[I, O, -R](i: I, o: O) extends OutputsOps[I, O, R] with InfoOps[R]:
  override type EndpointType[_I, _O, -_R] = Endpoint[_I, _O, _R]
  override type ThisType[-_R] = Endpoint[I, O, _R]
  def attribute[T](v: T): ThisType[R] = this
  def tagged[T]: ThisType[R] = this
  def out[P](p: P): EndpointType[I, P, R] = Endpoint(i, p)
abstract class Z[R, O] extends Ops[O]:
  override type EndpointType[_O] = Z[R, _O]
trait Ops[O]:
  type EndpointType[_O]
  def out[T]: EndpointType[T]
object Test:
  def basic: Z[Int, Unit] = ???
  val case1 = basic.out[Any].out[String]
  def endpoint: Endpoint[Unit, Unit, Any] = Endpoint((), ())
  val e = endpoint
  val report = endpoint.attribute(1L).out("ok")
  val twice = endpoint.attribute(1L).attribute(2).out(3).o
  val tagged = endpoint.tagged[Int].out(4)
  val stable = e.attribute(1L).out(5)
