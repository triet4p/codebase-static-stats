use codebase_stats::analysis::manifest::{own_package_name, parse_manifest, Dep};
use std::path::Path;

fn names(deps: &[Dep]) -> Vec<(&str, &str, &str)> {
    deps.iter()
        .map(|d| (d.ecosystem.as_str(), d.name.as_str(), d.kind.as_str()))
        .collect()
}

#[test]
fn parses_cargo_dependency_sections() {
    let toml = "[package]\nname = \"x\"\n[dependencies]\nserde = \"1\"\nignore = { version = \"0.4\" }\n# comment\n[dev-dependencies]\ncriterion = \"0.5\"\n[build-dependencies]\ncc = \"1\"\n[target.'cfg(windows)'.dependencies]\nwinapi = \"0.3\"\n";
    let deps = parse_manifest(Path::new("Cargo.toml"), toml);
    assert_eq!(
        names(&deps),
        [
            ("cargo", "serde", "dependencies"),
            ("cargo", "ignore", "dependencies"),
            ("cargo", "criterion", "dev-dependencies"),
            ("cargo", "cc", "build-dependencies"),
            ("cargo", "winapi", "dependencies"),
        ]
    );
}

#[test]
fn parses_cargo_subtable_dependencies() {
    let toml = "[dependencies.foo]\nversion = \"1\"\n";
    let deps = parse_manifest(Path::new("Cargo.toml"), toml);
    assert_eq!(names(&deps), [("cargo", "foo", "dependencies")]);
}

#[test]
fn parses_package_json_dependency_kinds() {
    let json = "{\"name\":\"x\",\"scripts\":{\"test\":\"foo\"},\"dependencies\":{\"react\":\"^18\"},\"devDependencies\":{\"vitest\":\"^1\"}}";
    let deps = parse_manifest(Path::new("package.json"), json);
    assert_eq!(
        names(&deps),
        [
            ("npm", "react", "dependencies"),
            ("npm", "vitest", "dev-dependencies"),
        ]
    );
}

#[test]
fn parses_go_mod_requires() {
    let go = "module x\n\ngo 1.22\n\nrequire github.com/a/b v1.0.0\n\nrequire (\n\tgithub.com/c/d v2.0.0 // indirect\n)\n";
    let deps = parse_manifest(Path::new("go.mod"), go);
    assert_eq!(
        names(&deps),
        [
            ("go", "github.com/a/b", "require"),
            ("go", "github.com/c/d", "require")
        ]
    );
}

#[test]
fn parses_requirements_and_pyproject() {
    let req = "# comment\nrequests>=2.0\nflask[async] # inline\n-r other.txt\n\n";
    let deps = parse_manifest(Path::new("requirements.txt"), req);
    assert_eq!(
        names(&deps),
        [("pip", "requests", "install"), ("pip", "flask", "install")]
    );

    let py = "[project]\ndependencies = [\n  \"httpx>=0.27\",\n  \"pydantic\",\n]\n";
    let deps = parse_manifest(Path::new("pyproject.toml"), py);
    assert_eq!(
        names(&deps),
        [("pip", "httpx", "install"), ("pip", "pydantic", "install")]
    );
}

#[test]
fn ignores_unknown_manifests() {
    assert!(parse_manifest(Path::new("README.md"), "serde = \"1\"").is_empty());
}

#[test]
fn reads_own_package_name_from_manifests() {
    assert_eq!(
        own_package_name(
            Path::new("Cargo.toml"),
            "[package]\nname = \"demo-stats\"\nversion = \"1\"\n\n[dependencies]\nserde = \"1\"\n",
        )
        .as_deref(),
        Some("demo-stats")
    );
    assert_eq!(
        own_package_name(Path::new("pkg/package.json"), "{\"name\": \"@acme/app\"}\n").as_deref(),
        Some("@acme/app")
    );
    assert_eq!(
        own_package_name(Path::new("go.mod"), "module example.com/demo\n\ngo 1.22\n").as_deref(),
        Some("example.com/demo")
    );
    assert_eq!(
        own_package_name(
            Path::new("pyproject.toml"),
            "[project]\nname = \"demo-pkg\"\n"
        )
        .as_deref(),
        Some("demo-pkg")
    );
    assert_eq!(
        own_package_name(Path::new("README.md"), "name = \"x\"\n"),
        None
    );
}
