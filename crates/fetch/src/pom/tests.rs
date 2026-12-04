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
    let parent_without_version = "<parent><groupId>g</groupId><artifactId>p</artifactId></parent>";
    assert_eq!(pom(parent_without_version), Err("No parent version found".into()));
    let slash = pom("<groupId>g</groupId><artifactId>a/b</artifactId><version>1</version>");
    assert_eq!(slash, Err("artifactId a/b contains invalid '/' character".into()));
    assert!(Pom::parse("<notapom/>").is_err() && Pom::parse("<project>").is_err());
}

#[test]
fn ignores_a_parent_without_artifact() {
    let text = "<project><parent><groupId>g</groupId></parent>\
                <groupId>g</groupId><artifactId>a</artifactId><version>1</version></project>";
    assert_eq!(Pom::parse(text).unwrap().parent, None);
}
