package hello

import java.nio.file.{Files, Paths}

class MainSuite extends munit.FunSuite:
  test("greets"):
    assertEquals(Main.greeting, "Hello, Scivolo")
    Files.writeString(Paths.get("target/tested.txt"), Main.greeting)
