package scivolo.zinc;

import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import xsbti.AnalysisCallback;
import xsbti.PathBasedFile;
import xsbti.Problem;
import xsbti.Severity;
import xsbti.VirtualFile;

/** Reads the report scivolo-jvm writes with `--report` (described in its `report.rs`). */
final class Report {
  private Report() {}

  /**
   * Reports the classes and main classes of `report` to `callback` and adds its problems to
   * `problems`; `out` is the output directory.
   */
  static void read(
      Path report, Invocation invocation, Path out, AnalysisCallback callback, List<Problem> problems) {
    List<String> lines;
    try {
      lines = Files.readAllLines(report, StandardCharsets.UTF_8);
    } catch (IOException e) {
      throw new IllegalStateException("reading Scivolo's report " + report, e);
    }
    for (String line : lines) {
      if (line.isEmpty()) {
        continue;
      }
      List<String> f = fields(line);
      VirtualFile source = f.size() > 2 ? invocation.sources.get(f.get(2)) : null;
      switch (f.get(0)) {
        case "class":
          callback.generatedLocalClass(known(source, line), out.resolve(f.get(1)));
          break;
        case "main":
          callback.mainClass(known(source, line), f.get(1));
          break;
        case "problem":
          problems.add(problem(f, source));
          break;
        default:
          throw new IllegalStateException("unknown record in Scivolo's report: " + line);
      }
    }
  }

  /** The problem of record `f`: severity, source, line, column, offset, line text, code, message. */
  private static Problem problem(List<String> f, VirtualFile source) {
    Severity severity = f.get(1).equals("warning") ? Severity.Warn : Severity.Error;
    Integer line = number(f.get(3));
    Integer column = number(f.get(4));
    Integer offset = number(f.get(5));
    String path = source != null ? source.id() : f.get(2).isEmpty() ? null : f.get(2);
    Path file = source != null ? ((PathBasedFile) source).toPath() : null;
    ScivoloProblem.At at = new ScivoloProblem.At(path, file, line, column, offset, f.get(6));
    return new ScivoloProblem(severity, at, f.get(7), f.get(8));
  }

  private static VirtualFile known(VirtualFile source, String line) {
    if (source == null) {
      throw new IllegalStateException("a record of Scivolo's report without a known source: " + line);
    }
    return source;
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
