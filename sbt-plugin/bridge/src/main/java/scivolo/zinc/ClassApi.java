package scivolo.zinc;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import xsbti.api.Access;
import xsbti.api.Annotation;
import xsbti.api.AnnotationArgument;
import xsbti.api.ClassDefinition;
import xsbti.api.ClassLike;
import xsbti.api.Def;
import xsbti.api.DefinitionType;
import xsbti.api.EmptyType;
import xsbti.api.Id;
import xsbti.api.MethodParameter;
import xsbti.api.Modifiers;
import xsbti.api.ParameterList;
import xsbti.api.ParameterModifier;
import xsbti.api.Parameterized;
import xsbti.api.Path;
import xsbti.api.PathComponent;
import xsbti.api.Private;
import xsbti.api.Projection;
import xsbti.api.Public;
import xsbti.api.SafeLazy;
import xsbti.api.Singleton;
import xsbti.api.Structure;
import xsbti.api.This;
import xsbti.api.Type;
import xsbti.api.TypeParameter;
import xsbti.api.Unqualified;

/**
 * The API of a class from an `api` record of scivolo-jvm's report and its `def` records: the part
 * sbt's test discovery reads (`xsbt.api.Discovery`), as dotty's `ExtractAPI` builds it.
 */
final class ClassApi {
  private final List<String> fields;
  private final List<Def> defs = new ArrayList<>();

  /** The API of `api` record `fields`: source, name, kind, top-level, public, abstract, bases, annotations. */
  ClassApi(List<String> fields) {
    this.fields = fields;
  }

  String source() {
    return fields.get(1);
  }

  /** Adds the method of `def` record `f`: name, public, main, annotations. */
  void addDef(List<String> f) {
    boolean main = Boolean.parseBoolean(f.get(3));
    ParameterList[] params = new ParameterList[0];
    Type result = EmptyType.of();
    if (main) {
      Type strings = Parameterized.of(named("scala.Array"), new Type[] {named("java.lang.String")});
      MethodParameter args = MethodParameter.of("args", strings, false, ParameterModifier.Plain);
      params = new ParameterList[] {ParameterList.of(new MethodParameter[] {args}, false)};
      result = named("scala.Unit");
    }
    Modifiers modifiers = modifiers(false);
    defs.add(
        Def.of(
            f.get(1),
            access(Boolean.parseBoolean(f.get(2))),
            modifiers,
            annotations(f.get(4)),
            new TypeParameter[0],
            params,
            result));
  }

  /** Builds the `ClassLike` Zinc stores. */
  ClassLike build() {
    String name = fields.get(2);
    DefinitionType kind = kind(fields.get(3));
    boolean topLevel = Boolean.parseBoolean(fields.get(4));
    Access access = access(Boolean.parseBoolean(fields.get(5)));
    Modifiers modifiers = modifiers(Boolean.parseBoolean(fields.get(6)));
    Type[] bases = words(fields.get(7)).stream().map(ClassApi::named).toArray(Type[]::new);
    ClassDefinition[] declared = defs.toArray(new ClassDefinition[0]);
    Structure structure =
        Structure.of(
            SafeLazy.strict(bases), SafeLazy.strict(declared), SafeLazy.strict(new ClassDefinition[0]));
    return ClassLike.of(
        name,
        access,
        modifiers,
        annotations(fields.get(8)),
        kind,
        SafeLazy.strict(EmptyType.of()),
        SafeLazy.strict(structure),
        new String[0],
        new Type[0],
        topLevel,
        new TypeParameter[0]);
  }

  private static DefinitionType kind(String kind) {
    switch (kind) {
      case "trait":
        return DefinitionType.Trait;
      case "object":
        return DefinitionType.Module;
      default:
        return DefinitionType.ClassDef;
    }
  }

  private static Access access(boolean isPublic) {
    return isPublic ? Public.of() : Private.of(Unqualified.of());
  }

  private static Modifiers modifiers(boolean isAbstract) {
    return new Modifiers(isAbstract, false, false, false, false, false, false, false);
  }

  private static Annotation[] annotations(String names) {
    return words(names).stream()
        .map(n -> Annotation.of(named(n), new AnnotationArgument[0]))
        .toArray(Annotation[]::new);
  }

  /** The type of class `full`, which `Discovery.simpleName` reads back as `full`. */
  private static Type named(String full) {
    int dot = full.lastIndexOf('.');
    if (dot < 0) {
      return Projection.of(EmptyType.of(), full);
    }
    List<PathComponent> path = new ArrayList<>();
    for (String part : full.substring(0, dot).split("\\.")) {
      path.add(Id.of(part));
    }
    path.add(This.of());
    return Projection.of(
        Singleton.of(Path.of(path.toArray(new PathComponent[0]))), full.substring(dot + 1));
  }

  /** The names of list field `field`, separated by line feeds. */
  private static List<String> words(String field) {
    return field.isEmpty() ? new ArrayList<>() : Arrays.asList(field.split("\n"));
  }
}
