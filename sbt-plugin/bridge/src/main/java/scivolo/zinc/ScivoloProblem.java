package scivolo.zinc;

import java.io.File;
import java.nio.file.Path;
import java.util.Optional;
import xsbti.DiagnosticCode;
import xsbti.Position;
import xsbti.Problem;
import xsbti.Severity;

/** A problem of scivolo-jvm's report as Zinc takes it. */
final class ScivoloProblem implements Problem {
  private final Severity severity;
  private final At at;
  private final String code;
  private final String message;

  ScivoloProblem(Severity severity, At at, String code, String message) {
    this.severity = severity;
    this.at = at;
    this.code = code;
    this.message = message;
  }

  /** An error without a position. */
  static ScivoloProblem unpositioned(String message) {
    return new ScivoloProblem(Severity.Error, new At(null, null, null, null, null, ""), "", message);
  }

  @Override
  public String category() {
    return "";
  }

  @Override
  public Severity severity() {
    return severity;
  }

  @Override
  public String message() {
    return message;
  }

  @Override
  public Position position() {
    return at;
  }

  @Override
  public Optional<DiagnosticCode> diagnosticCode() {
    if (code.isEmpty()) {
      return Optional.empty();
    }
    return Optional.of(
        new DiagnosticCode() {
          @Override
          public String code() {
            return code;
          }

          @Override
          public Optional<String> explanation() {
            return Optional.empty();
          }
        });
  }

  /**
   * A position: the source's Zinc id and file, the line 1-based, the column 0-based, the offset
   * and the line's text; all but the text may be missing.
   */
  static final class At implements Position {
    private final String path;
    private final Path file;
    private final Integer line;
    private final Integer column;
    private final Integer offset;
    private final String text;

    At(String path, Path file, Integer line, Integer column, Integer offset, String text) {
      this.path = path;
      this.file = file;
      this.line = line;
      this.column = column;
      this.offset = offset;
      this.text = text;
    }

    @Override
    public Optional<Integer> line() {
      return Optional.ofNullable(line);
    }

    @Override
    public String lineContent() {
      return text;
    }

    @Override
    public Optional<Integer> offset() {
      return Optional.ofNullable(offset);
    }

    @Override
    public Optional<Integer> pointer() {
      return Optional.ofNullable(column);
    }

    @Override
    public Optional<String> pointerSpace() {
      if (column == null) {
        return Optional.empty();
      }
      StringBuilder space = new StringBuilder();
      for (int i = 0; i < column && i < text.length(); i++) {
        space.append(text.charAt(i) == '\t' ? '\t' : ' ');
      }
      return Optional.of(space.toString());
    }

    @Override
    public Optional<String> sourcePath() {
      return Optional.ofNullable(path);
    }

    @Override
    public Optional<File> sourceFile() {
      return Optional.ofNullable(file).map(Path::toFile);
    }
  }
}
