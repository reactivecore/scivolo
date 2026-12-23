package scivolo.zinc;

import java.io.IOException;
import java.net.URISyntaxException;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.util.ArrayList;
import java.util.EnumSet;
import java.util.List;
import xsbti.AnalysisCallback;
import xsbti.PathBasedFile;
import xsbti.Problem;
import xsbti.Severity;
import xsbti.UseScope;
import xsbti.VirtualFile;
import xsbti.api.DependencyContext;

/** Reads the report scivolo-jvm and scivolo-aot write with `--report` (`jvmgen::report`). */
final class Report {
  private Report() {}

  /**
   * Reports the classes, their APIs and main classes of the sources Zinc passed in `report` to
   * `callback` and adds all problems to `problems`; `out` is the output directory.
   */
  static void read(
      Path report, Invocation invocation, Path out, AnalysisCallback callback, List<Problem> problems) {
    List<String> lines;
    try {
      lines = Files.readAllLines(report, StandardCharsets.UTF_8);
    } catch (IOException e) {
      throw new IllegalStateException("reading Scivolo's report " + report, e);
    }
    ClassApi api = null;
    for (String line : lines) {
      if (line.isEmpty()) {
        continue;
      }
      List<String> f = fields(line);
      if (f.get(0).equals("def") && api != null) {
        api.addDef(f);
        continue;
      }
      if (f.get(0).equals("name") && api != null) {
        api.addName(f);
        continue;
      }
      reportApi(api, invocation, callback);
      api = null;
      VirtualFile source = f.size() > 2 ? invocation.sources.get(f.get(2)) : null;
      switch (f.get(0)) {
        case "dep":
          callback.classDependency(f.get(3), f.get(1), DependencyContext.valueOf(f.get(2)));
          break;
        case "binary":
          binary(f, invocation, callback);
          break;
        case "use":
          callback.usedName(f.get(1), f.get(2), scopes(f.get(3)));
          break;
        case "class":
          if (source != null && f.size() > 4) {
            callback.generatedNonLocalClass(source, out.resolve(f.get(1)), f.get(3), f.get(4));
          } else if (source != null) {
            callback.generatedLocalClass(source, out.resolve(f.get(1)));
          }
          break;
        case "api":
          api = new ClassApi(f);
          break;
        case "main":
          if (source != null) {
            callback.mainClass(source, f.get(1));
          }
          break;
        case "problem":
          problems.add(problem(f, source));
          break;
        default:
          throw new IllegalStateException("unknown record in Scivolo's report: " + line);
      }
    }
    reportApi(api, invocation, callback);
  }

  /**
   * Reports the dependency of `binary` record `f` (source, from, context, binary name, entry) on a
   * class of the class path to `callback`; a JDK class's entry, empty in the record, as the class
   * file in the JDK's `jrt:` file system, as dotty gives it; none for another class of an empty
   * entry, one of the libraries scivolo-aot brings itself.
   */
  private static void binary(List<String> f, Invocation invocation, AnalysisCallback callback) {
    VirtualFile source = invocation.sources.get(f.get(1));
    Path entry = f.get(5).isEmpty() ? jdkClassFile(f.get(4)) : Paths.get(f.get(5));
    if (source != null && entry != null) {
      callback.binaryDependency(entry, f.get(4), f.get(2), source, DependencyContext.valueOf(f.get(3)));
    }
  }

  /** The class file of JDK class `binaryName` in the `jrt:` file system, if this JDK has it. */
  private static Path jdkClassFile(String binaryName) {
    URL url = ClassLoader.getSystemResource(binaryName.replace('.', '/') + ".class");
    try {
      return url == null || !url.getProtocol().equals("jrt") ? null : Paths.get(url.toURI());
    } catch (URISyntaxException | RuntimeException e) {
      return null;
    }
  }

  /** The use scopes of list field `field`. */
  private static EnumSet<UseScope> scopes(String field) {
    EnumSet<UseScope> out = EnumSet.noneOf(UseScope.class);
    for (String s : field.split("\n")) {
      out.add(UseScope.valueOf(s));
    }
    return out;
  }

  /** Reports class API `api`, if any, of a source Zinc passed to `callback`. */
  private static void reportApi(ClassApi api, Invocation invocation, AnalysisCallback callback) {
    VirtualFile source = api == null ? null : invocation.sources.get(api.source());
    if (source != null) {
      callback.api(source, api.build());
    }
  }

  /** The problem of record `f`: severity, source, line, column, offset, line text, code, message. */
  private static Problem problem(List<String> f, VirtualFile source) {
    String level = f.get(1);
    Severity severity =
        level.equals("warning") ? Severity.Warn : level.equals("info") ? Severity.Info : Severity.Error;
    Integer line = number(f.get(3));
    Integer column = number(f.get(4));
    Integer offset = number(f.get(5));
    String path = source != null ? source.id() : f.get(2).isEmpty() ? null : f.get(2);
    Path file = source != null ? ((PathBasedFile) source).toPath() : null;
    ScivoloProblem.At at = new ScivoloProblem.At(path, file, line, column, offset, f.get(6));
    return new ScivoloProblem(severity, at, f.get(7), f.get(8));
  }

  private static Integer number(String field) {
    return field.isEmpty() ? null : Integer.valueOf(field);
  }

  /** Splits record `line` at tabs and unescapes each field. */
  private static List<String> fields(String line) {
    List<String> out = new ArrayList<>();
    StringBuilder field = new StringBuilder();
    for (int i = 0; i < line.length(); i++) {
      char c = line.charAt(i);
      if (c == '\t') {
        out.add(field.toString());
        field.setLength(0);
      } else if (c == '\\' && i + 1 < line.length()) {
        char e = line.charAt(++i);
        field.append(e == 't' ? '\t' : e == 'n' ? '\n' : e == 'r' ? '\r' : e);
      } else {
        field.append(c);
      }
    }
    out.add(field.toString());
    return out;
  }
}
