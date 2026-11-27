import caps.Capability

class Service(using lc: LoginCheck) {
  def length(using login: Capability[Login]): Int = {
    val (_, n) = login.check
    n
  }
}

object latertypemembers:
  def main(args: Array[String]): Unit =
    given lc: LoginCheck = LoginCheck()
    given Capability[Login] = lc.checked(Login("token"))
    println(Service().length)
