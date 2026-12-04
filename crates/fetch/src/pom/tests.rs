use super::*;

fn module(group: &str, artifact: &str) -> Module {
    Module { group: group.into(), artifact: artifact.into() }
}

const FULL: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<project xmlns="http://maven.apache.org/POM/4.0.0">
  <modelVersion>4.0.0</modelVersion>
  <parent>
    <groupId>org.example</groupId>
    <artifactId>parent</artifactId>
    <version>2</version>
  </parent>
  <artifactId>lib</artifactId>
  <packaging>bundle</packaging>
  <properties>
    <dep.version> 1.${minor} </dep.version>
  </properties>
  <dependencies>
    <dependency>
      <groupId>org.example</groupId>
      <artifactId>a</artifactId>
      <version>${dep.version}</version>
      <scope> test </scope>
      <type>test-jar</type>
      <classifier>tests</classifier>
      <optional>true</optional>
      <exclusions>
        <exclusion><groupId>org.x</groupId></exclusion>
        <exclusion><groupId>org.y</groupId><artifactId>z</artifactId></exclusion>
      </exclusions>
    </dependency>
    <dependency><groupId>org.example</groupId><artifactId>b</artifactId></dependency>
  </dependencies>
  <dependencyManagement>
    <dependencies>
      <dependency>
        <groupId>org.example</groupId><artifactId>bom</artifactId><version>3</version>
        <type>pom</type><scope>import</scope>
      </dependency>
    </dependencies>
  </dependencyManagement>
  <profiles>
    <profile>
      <id>p</id>
      <activation>
        <activeByDefault>true</activeByDefault>
        <property><name>flag</name></property>
        <os><family>unix</family></os>
        <jdk>[11,)</jdk>
      </activation>
      <properties><minor>4</minor></properties>
    </profile>
  </profiles>
  <distributionManagement><relocation><artifactId>lib2</artifactId></relocation></distributionManagement>
</project>
"#;

#[test]
fn reads_every_field_coursier_reads() {
    let pom = Pom::parse(FULL).unwrap();
    assert_eq!(pom.module, module("org.example", "lib"));
    assert_eq!(pom.version, "2");
    assert_eq!(pom.parent, Some(Coordinate { module: module("org.example", "parent"), version: "2".into() }));
    assert_eq!(pom.packaging.as_deref(), Some("bundle"));
    assert_eq!(pom.properties, vec![("dep.version".into(), " 1.${minor} ".into())]);

    let a = &pom.dependencies[0];
    assert_eq!((a.version.as_str(), a.scope.as_str()), ("${dep.version}", "test"));
    assert_eq!((a.kind.as_str(), a.classifier.as_str(), a.optional), ("test-jar", "tests", Some(true)));
    assert_eq!(a.exclusions, vec![module("org.x", "*"), module("org.y", "z")]);
    let b = &pom.dependencies[1];
    assert_eq!((b.version.as_str(), b.scope.as_str(), b.optional), ("", "", None));
    assert_eq!(pom.managed[0].scope, "import");

    let p = &pom.profiles[0];
    assert_eq!((p.id.as_str(), p.active_by_default), ("p", Some(true)));
    assert_eq!(p.activation.properties, vec![("flag".into(), None)]);
    assert_eq!(
        (p.activation.os_family.as_deref(), p.activation.jdk.as_deref()),
        (Some("unix"), Some("[11,)"))
    );
    assert_eq!(p.properties, vec![("minor".into(), "4".into())]);
    assert_eq!(pom.relocation, Some(Relocation { artifact: Some("lib2".into()), ..Relocation::default() }));
}

#[test]
fn refuses_poms_without_coordinates() {
    let pom = |body: &str| Pom::parse(&format!("<project>{body}</project>"));
    assert_eq!(pom("<artifactId>a</artifactId><version>1</version>"), Err("No organization found".into()));
    assert_eq!(pom("<groupId>g</groupId><version>1</version>"), Err("No artifactId found".into()));
    assert_eq!(pom("<groupId>g</groupId><artifactId>a</artifactId>"), Err("No version found".into()));
    let parent_without_version = "<parent><groupId>g</groupId><artifactId>p</artifactId></parent><artifactId>a</artifactId><version>1</version>";
    assert_eq!(pom(parent_without_version), Err("No parent version found".into()));
    let unnamed_property = "<groupId>g</groupId><artifactId>a</artifactId><version>1</version>\
        <profiles><profile><activation><property><value>v</value></property></activation></profile></profiles>";
    assert_eq!(pom(unnamed_property), Err("an activation property without name".into()));
    let slash = pom("<groupId>g</groupId><artifactId>a/b</artifactId><version>1</version>");
    assert_eq!(slash, Err("artifactId a/b contains invalid '/' character".into()));
    assert!(Pom::parse("<notapom/>").is_err() && Pom::parse("<project>").is_err());
}

#[test]
fn takes_group_and_version_from_an_incomplete_parent() {
    let text = "<project><parent><groupId>pg</groupId><version>9</version></parent><artifactId>a</artifactId></project>";
    let pom = Pom::parse(text).unwrap();
    assert_eq!((pom.module, pom.version.as_str(), pom.parent), (module("pg", "a"), "9", None));
    for parent in [
        "<groupId>p/g</groupId><artifactId>p</artifactId><version>1</version>",
        "<groupId>g</groupId><artifactId>p</artifactId><version>1/2</version>",
    ] {
        let text = format!(
            "<project><parent>{parent}</parent><groupId>g</groupId><artifactId>a</artifactId><version>1</version></project>"
        );
        assert_eq!(Pom::parse(&text).unwrap().parent, None, "{parent}");
    }
}

#[test]
fn reads_html_entities_and_repeated_sections() {
    let dep = |a: &str| {
        format!(
            "<dependencies><dependency><groupId>g</groupId><artifactId>{a}</artifactId></dependency></dependencies>"
        )
    };
    let text = format!(
        "<project><groupId>g</groupId><artifactId>a</artifactId><version>1.0&#x20;&#x20;</version>\
         <description>&copy; 2020&nbsp;x &amp; &unknown;</description>{}{}\
         <properties><p>1</p></properties><properties><q>x<b/>2</q></properties>\
         <distributionManagement><relocation><message>m</message></relocation></distributionManagement></project>",
        dep("x"),
        dep("y")
    );
    let pom = Pom::parse(&text.replace(" &unknown;", "")).unwrap();
    let artifacts: Vec<_> = pom.dependencies.iter().map(|d| d.module.artifact.as_str()).collect();
    assert_eq!(artifacts, ["x", "y"]);
    assert_eq!(pom.properties, vec![("p".into(), "1".into()), ("q".into(), "2".into())]);
    assert_eq!((pom.version.as_str(), pom.relocation), ("1.0", None));
    assert!(Pom::parse(&text).is_err());
}
