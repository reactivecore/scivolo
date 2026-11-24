import java.io.File;
import java.lang.reflect.InvocationTargetException;
import java.net.URL;
import java.net.URLClassLoader;
import java.util.ArrayList;

/**
 * Calls `main` of class `Test` through reflection, whatever its result type, as dotty's test runner
 * (vulpix's `ChildJVMMain.runMain`) does: with a class path argument, from a `URLClassLoader` over
 * it that is also prepended to `java.class.path`; without one, from the system class loader.
 */
public class DottyRun {
  public static void main(String[] args) throws Throwable {
    ClassLoader loader = ClassLoader.getSystemClassLoader();
    if (args.length > 0) {
      String jcp = System.getProperty("java.class.path");
      System.setProperty("java.class.path", jcp == null ? args[0] : args[0] + File.pathSeparator + jcp);
      ArrayList<URL> urls = new ArrayList<>();
      for (String path : args[0].split(File.pathSeparator)) urls.add(new File(path).toURI().toURL());
      loader = new URLClassLoader(urls.toArray(new URL[0]));
    }
    try {
      loader.loadClass("Test").getMethod("main", String[].class).invoke(null, (Object) new String[0]);
    } catch (InvocationTargetException e) {
      throw e.getCause();
    }
  }
}
