use codebase_stats::github::{clone_dir_name, parse_listed_json, parse_spec, valid_username};

#[test]
fn parses_shorthand_owner_repo() {
    let s = parse_spec("triet4p/codebase-stats").unwrap();
    assert_eq!(s.label, "triet4p/codebase-stats");
    assert_eq!(s.clone_url, "https://github.com/triet4p/codebase-stats.git");
    let s = parse_spec("owner/repo.git").unwrap();
    assert_eq!(s.label, "owner/repo");
    assert_eq!(s.clone_url, "https://github.com/owner/repo.git");
}

#[test]
fn parses_urls_and_ssh_specs() {
    let s = parse_spec("https://github.com/owner/repo.git").unwrap();
    assert_eq!(s.label, "owner/repo");
    assert_eq!(s.clone_url, "https://github.com/owner/repo.git");
    let s = parse_spec("https://github.com/owner/repo").unwrap();
    assert_eq!(s.label, "owner/repo");
    let s = parse_spec("git@github.com:owner/repo.git").unwrap();
    assert_eq!(s.label, "owner/repo");
    assert_eq!(s.clone_url, "git@github.com:owner/repo.git");
    // Non-GitHub URL: label is the final component.
    let s = parse_spec("https://gitlab.example.com/group/sub/repo.git").unwrap();
    assert_eq!(s.label, "repo");
}

#[test]
fn rejects_invalid_specs_and_usernames() {
    assert!(parse_spec("").is_err());
    assert!(parse_spec("justone").is_err());
    assert!(parse_spec("a/b/c d").is_err());
    assert!(parse_spec("https://").is_err());
    assert!(valid_username("triet4p"));
    assert!(valid_username("a-b-c"));
    assert!(!valid_username(""));
    assert!(!valid_username("-bad"));
    assert!(!valid_username("bad-"));
    assert!(!valid_username("bad name"));
    assert!(!valid_username("bad_name"));
}

#[test]
fn parses_gh_repo_list_json() {
    let text = r#"[{"nameWithOwner":"o/one","url":"https://github.com/o/one","sshUrl":"git@github.com:o/one.git","isFork":false,"isArchived":false},{"nameWithOwner":"o/two","url":"https://github.com/o/two","sshUrl":"git@github.com:o/two.git","isFork":true,"isArchived":true}]"#;
    let repos = parse_listed_json(text);
    assert_eq!(repos.len(), 2);
    assert_eq!(repos[0].full_name, "o/one");
    assert_eq!(repos[0].clone_url, "git@github.com:o/one.git");
    assert!(!repos[0].is_fork && !repos[0].is_archived);
    assert!(repos[1].is_fork && repos[1].is_archived);
}

#[test]
fn parses_github_api_page_with_nested_objects() {
    // Nested owner object and braces inside strings must not split
    // or misalign the top-level repo objects.
    let text = r#"[{"name":"one","full_name":"o/one","clone_url":"https://github.com/o/one.git","fork":false,"archived":false,"owner":{"login":"o","type":"User"}},{"name":"two } brace","full_name":"o/two","clone_url":"https://github.com/o/two.git","fork":true,"archived":false,"owner":{"login":"o"}}]"#;
    let repos = parse_listed_json(text);
    assert_eq!(repos.len(), 2);
    assert_eq!(repos[0].full_name, "o/one");
    assert_eq!(repos[1].full_name, "o/two");
    assert_eq!(repos[1].clone_url, "https://github.com/o/two.git");
    assert!(repos[1].is_fork);
    assert!(parse_listed_json("[]").is_empty());
    assert!(parse_listed_json("not json").is_empty());
}

#[test]
fn clone_dir_name_is_filesystem_safe() {
    assert_eq!(clone_dir_name("owner/repo"), "owner__repo");
    assert_eq!(clone_dir_name("a/b:c"), "a__b_c");
}
