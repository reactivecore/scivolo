package hello

class MainSuite extends munit.FunSuite:
  test("greets"):
    assertEquals(Main.greeting, "Hello, Scivolo")
