// `@volatile` fields of each type, of a class, a trait and an object, written by one thread and
// read by another, in an executable built with `--multithreading`.

trait Ready:
  @volatile var ready = false

class Fields extends Ready:
  @volatile var b: Byte = 0
  @volatile var c: Char = 'a'
  @volatile var s: Short = 0
  @volatile var i: Int = 0
  @volatile var l: Long = 0L
  @volatile var f: Float = 0f
  @volatile var d: Double = 0.0
  @volatile var o: AnyRef = null
  @volatile var z: Boolean = false

object Shared:
  @volatile var d: Double = 0.0
  @volatile var l: Long = 0L

@main def volatiletypes(): Unit =
  val fields = Fields()
  val writer = Thread { () =>
    fields.b = -7
    fields.c = 'Z'
    fields.s = -30000
    fields.i = Int.MinValue
    fields.l = Long.MaxValue
    fields.f = 1.5f
    fields.d = -2.25e300
    fields.o = "an object"
    fields.z = true
    Shared.d = Math.PI
    Shared.l = -1L
    fields.ready = true
  }
  writer.start()
  while !fields.ready do ()
  println(s"${fields.b} ${fields.c} ${fields.s} ${fields.i} ${fields.l}")
  println(s"${fields.f} ${fields.d} ${fields.o} ${fields.z}")
  println(s"${Shared.d} ${Shared.l}")
  writer.join()

  var torn = 0
  val flipper = Thread { () =>
    for k <- 0 until 200000 do
      Shared.l = if k % 2 == 0 then -1L else 0L
      Shared.d = if k % 2 == 0 then -1.0 else 1.0
  }
  flipper.start()
  while flipper.isAlive do
    val l = Shared.l
    val d = Shared.d
    if (l != -1L && l != 0L) || (d != -1.0 && d != 1.0 && d != Math.PI) then torn += 1
  flipper.join()
  println(s"torn: $torn")
