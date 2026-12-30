import java.lang.reflect.InvocationTargetException;

/** Prints for each package of the arguments a line `package=` and what its `Run.run` gives or throws. */
public class ImplicitRun {
  public static void main(String[] packages) {
    for (String p : packages) {
      Object result;
      try {
        result = Class.forName(p + ".Run").getMethod("run").invoke(null);
      } catch (InvocationTargetException e) {
        result = "throws " + e.getCause().getClass().getName();
      } catch (Throwable e) {
        result = "throws " + e.getClass().getName();
      }
      System.out.println(p + "=" + result);
    }
  }
}
