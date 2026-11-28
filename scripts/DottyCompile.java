import java.io.BufferedReader;
import java.io.InputStreamReader;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.nio.charset.StandardCharsets;

/**
 * Compiles the argument lists read from stdin, one line each with tabs between the arguments, by
 * `dotty.tools.dotc.Main.process` on a thread named `main` with an 8 MB stack, as `java
 * -Xss8m dotty.tools.dotc.Main` would one by one. After each it prints a line of `END` and the
 * exit code `Main.main` would have; after a throwable escaping the compiler, printed as the JVM
 * prints an uncaught one, the line ends with `exit` and the JVM exits.
 */
public class DottyCompile {
  static final String END = "\u0001END ";
  static final long STACK = 8L << 20;

  public static void main(String[] a) throws Exception {
    Method process = Class.forName("dotty.tools.dotc.Main").getMethod("process", String[].class);
    Method hasErrors = Class.forName("dotty.tools.dotc.reporting.Reporter").getMethod("hasErrors");
    BufferedReader in = new BufferedReader(new InputStreamReader(System.in, StandardCharsets.UTF_8));
    for (String line; (line = in.readLine()) != null; ) {
      String[] args = line.split("\t");
      boolean[] errors = {false};
      Throwable[] crash = {null};
      Thread compile = new Thread(null, () -> {
        try {
          errors[0] = (boolean) hasErrors.invoke(process.invoke(null, (Object) args));
        } catch (InvocationTargetException e) {
          crash[0] = e.getCause();
        } catch (Throwable e) {
          crash[0] = e;
        }
      }, "main", STACK);
      compile.start();
      compile.join();
      if (crash[0] != null) {
        System.err.print("Exception in thread \"main\" ");
        crash[0].printStackTrace();
      }
      System.err.flush();
      System.out.println(END + (crash[0] != null ? "1 exit" : errors[0] ? "1" : "0"));
      System.out.flush();
      if (crash[0] != null) System.exit(1);
    }
  }
}
