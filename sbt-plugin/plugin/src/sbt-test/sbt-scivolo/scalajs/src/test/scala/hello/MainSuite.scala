package hello

class MainSuite extends munit.FunSuite {
  given munit.Location = munit.Location("MainSuite.scala", 4)

  test("greeting") {
    assertEquals(Main.greeting("x"), "Hello, x")
  }
}
