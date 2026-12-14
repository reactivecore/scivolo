import java.io.{ByteArrayInputStream, ByteArrayOutputStream, InputStream, PrintStream}

/// What `body` prints to `System.out` and `System.err`, set meanwhile.
def captured(body: => Unit): String =
  val (bytes, out, err) = (new ByteArrayOutputStream, System.out, System.err)
  val stream = new PrintStream(bytes, true)
  System.setOut(stream)
  System.setErr(stream)
  try body
  finally
    System.setOut(out)
    System.setErr(err)
  bytes.toString

def imported(): Unit =
  import System.out.println as say
  say("a")
  import System.{err, out}
  out.println("b")
  err.print("")

/// Reads after a `setOut` see the new stream, also through an import and a singleton type.
def replaced(): Unit =
  import System.out.print
  val first: System.out.type = System.out
  print("d")
  val bytes = new ByteArrayOutputStream
  System.setOut(new PrintStream(bytes, true))
  print("e")
  System.out.print("f")
  first.print("g")
  System.setOut(first)
  print(s"[$bytes]")
  System.out.println(System.out eq first)

def firstByte(): Int =
  val in: InputStream = System.in
  System.setIn(new ByteArrayInputStream(Array[Byte](7, 8)))
  try
    import System.in.read
    read() * 10 + System.in.read()
  finally System.setIn(in)

class Log(val to: PrintStream = System.out):
  export to.println

@main def systemstreams(): Unit =
  imported()
  replaced()
  val inner = captured {
    imported()
    replaced()
    System.err.println("c")
    Log().println("h")
  }
  println(inner.linesIterator.mkString("|"))
  println(firstByte())
  val stable = System.out match
    case System.err => "err"
    case System.out => "out"
  println(stable)
  Console.withOut(System.out)(println("i"))
  Log().println("j")
