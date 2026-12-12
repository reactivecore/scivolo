package defaultaccessorlib

trait Base:
  protected inline def step(i: Int = 41): Int = i + 1
  inline def run: Int = step()
