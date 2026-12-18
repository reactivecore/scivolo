package app

import core.{CLength, Greeting}

class GreetingSuite extends munit.FunSuite:
  test("greets"):
    assertEquals(Greeting.of("you"), "Hello, you!")
  test("measures in C"):
    assertEquals(CLength.of("four"), 4)
