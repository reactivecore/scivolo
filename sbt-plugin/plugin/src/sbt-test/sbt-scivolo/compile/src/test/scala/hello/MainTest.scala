package hello

import java.nio.file.{Files, Paths}
import org.junit.Assert.assertEquals
import org.junit.Test

class MainTest:
  @Test def greets(): Unit =
    assertEquals("Hello, Scivolo", Main.greeting)
    Files.writeString(Paths.get("target/junit.txt"), Main.greeting)
