use codebase_stats::analysis::imports::{build_graph, extract_imports, resolve};
use codebase_stats::collect::FileStat;
use codebase_stats::languages::detect;
use std::path::Path;

fn file(rel: &str, lang: &str, imports: &[&str]) -> FileStat {
    FileStat {
        rel_path: rel.to_string(),
        lang: lang.to_string(),
        ext: ".rs".to_string(),
        bytes: 0,
        lines: 0,
        code: 0,
        blank: 0,
        comment: 0,
        markers: [0; 4],
        long_lines: 0,
        max_line_len: 0,
        no_trailing_newline: false,
        modified: None,
        top_dir: "src".to_string(),
        hash: 0,
        is_test: false,
        functions: Vec::new(),
        crlf_lines: 0,
        lf_lines: 0,
        tab_lines: 0,
        space_lines: 0,
        clone_shingles: Vec::new(),
        clone_lines: 0,
        clone_shingles_type2: Vec::new(),
        asserts: 0,
        has_license: false,
        is_generated: false,
        is_minified: false,
        has_bom: false,
        imports: imports.iter().map(|s| s.to_string()).collect(),
    }
}

fn ext(content: &str, name: &str) -> Vec<String> {
    extract_imports(content, detect(Path::new(name)))
}

#[test]
fn extracts_rust_use_mod_and_extern_crate() {
    let src = "use crate::foo::Bar;\npub use std::collections::HashMap as Map;\nuse std::{\n    fmt,\n};\nmod helper;\npub mod inline {\n}\nextern crate serde;\n";
    assert_eq!(
        ext(src, "a.rs"),
        [
            "crate::foo::Bar",
            "std::collections::HashMap",
            "std",
            "mod:helper",
            "serde"
        ]
    );
}

#[test]
fn extracts_python_imports_including_relative() {
    let src =
        "import os, sys as system\nfrom .pkg import thing\nfrom ..up import other\nimport json\n";
    assert_eq!(ext(src, "a.py"), ["os", "sys", ".pkg", "..up", "json"]);
}

#[test]
fn extracts_js_imports_exports_require_and_dynamic() {
    let src = "import {\n  a,\n} from \"./foo\";\nexport * from './bar';\nconst x = require(\"./baz\");\nconst p = import(\"./dyn\");\nexport const z = \"nope\";\n";
    assert_eq!(ext(src, "a.ts"), ["./foo", "./bar", "./baz", "./dyn"]);
}

#[test]
fn extracts_go_java_csharp_and_include_imports() {
    let go = "import (\n\t\"fmt\"\n\talias \"github.com/a/b\" // indirect\n)\nimport \"os\"\n";
    assert_eq!(ext(go, "a.go"), ["fmt", "github.com/a/b", "os"]);

    let java = "import java.util.List;\nimport static java.lang.Math.max;\n";
    assert_eq!(
        ext(java, "A.java"),
        ["java.util.List", "java.lang.Math.max"]
    );

    let cs = "using System;\nusing Foo.Bar;\nusing Alias = Some.Long.Name;\nusing var x = y();\n";
    assert_eq!(ext(cs, "A.cs"), ["System", "Foo.Bar", "Some.Long.Name"]);

    let cpp = "#include \"foo.h\"\n#include <vector>\n#include \"sub/bar.hpp\"\n";
    assert_eq!(ext(cpp, "a.cpp"), ["foo.h", "sub/bar.hpp"]);
}

#[test]
fn unsupported_languages_have_no_imports() {
    assert!(ext("require_relative 'x'\n", "a.rb").is_empty());
    assert!(ext("hello\n", "a.txt").is_empty());
}

#[test]
fn resolves_rust_python_and_js_relative_specs() {
    let files = vec![
        file("src/lib.rs", "Rust", &["crate::a::A"]),
        file("src/a.rs", "Rust", &[]),
        file("src/pkg/mod.py", "Python", &[".helper", "..shared.util"]),
        file("src/pkg/helper.py", "Python", &[]),
        file("src/shared/util.py", "Python", &[]),
        file("src/ui/app.ts", "TypeScript", &["../lib/util"]),
        file("src/lib/util.ts", "TypeScript", &[]),
    ];
    assert_eq!(
        resolve(&files[0], "crate::a::A", &files).as_deref(),
        Some("src/a.rs")
    );
    assert_eq!(
        resolve(&files[2], ".helper", &files).as_deref(),
        Some("src/pkg/helper.py")
    );
    assert_eq!(
        resolve(&files[2], "..shared.util", &files).as_deref(),
        Some("src/shared/util.py")
    );
    assert_eq!(
        resolve(&files[5], "../lib/util", &files).as_deref(),
        Some("src/lib/util.ts")
    );
    assert_eq!(
        resolve(&files[0], "std::collections::HashMap", &files),
        None
    );
}

#[test]
fn graph_reports_fan_in_out_pairs_external_and_cycles() {
    let files = vec![
        file("src/lib.rs", "Rust", &["crate::a::A"]),
        file("src/a.rs", "Rust", &["crate::b::B"]),
        file(
            "src/b.rs",
            "Rust",
            &["crate::a::A", "std::collections::HashMap"],
        ),
        file("src/self.rs", "Rust", &["crate::self::X"]),
    ];
    let g = build_graph(&files);
    assert_eq!(g.internal_count(), 4);
    assert_eq!(g.external_count(), 1);
    assert_eq!(
        g.external_specs(10),
        [("std::collections::HashMap".to_string(), 1)]
    );
    assert_eq!(g.fan_in(10)[0], ("src/a.rs".to_string(), 2));
    assert_eq!(g.fan_out(10)[0].0, "src/a.rs");
    assert_eq!(
        g.top_pairs(1)[0],
        ("src/a.rs".to_string(), "src/b.rs".to_string(), 1)
    );
    assert_eq!(
        g.cycles,
        [
            vec!["src/a.rs".to_string(), "src/b.rs".to_string()],
            vec!["src/self.rs".to_string()],
        ]
    );
}
