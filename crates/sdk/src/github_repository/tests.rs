use super::*;

#[test]
fn only_repository_root_urls_are_allowed() {
    for valid in [
        "https://github.com/Owner/my_mod",
        "https://github.com/Owner/my-mod.git",
        "https://github.com/Owner/my.mod/",
    ] {
        assert!(parse_repository(valid).is_ok(), "{valid}");
    }
    assert_eq!(parse_repository("Owner/my_mod"), Ok("Owner/my_mod"));
    for invalid in [
        "http://github.com/a/b",
        "https://github.com.evil.test/a/b",
        "https://github.com@evil.test/a/b",
        "https://github.com/a/b/tree/main",
        "https://github.com/a/../b",
        "https://github.com/a/b?x=y",
        "https://github.com/a/b#main",
        "https://github.com/a/b%2f..",
        "https://github.com/a\\b/c",
        "https://github.com/a/b.",
        "https://github.com/-a/b",
        "https://github.com/a--b/c",
        "org.example.mod",
        "github.repository.r123",
        "owner/repo/extra",
        "owner/../repo",
        "github.com/owner/repo",
    ] {
        assert_eq!(
            parse_repository(invalid),
            Err(RepositoryError::InvalidUrl),
            "{invalid}"
        );
    }
}

#[test]
fn numeric_identity_is_stable_across_repository_renames() {
    let before = parse_response(
        "owner/old-name",
        br#"{"id":123,"full_name":"Owner/old-name","private":false}"#,
    )
    .unwrap();
    let after = parse_response(
        "owner/new-name",
        br#"{"id":123,"full_name":"Owner/new-name","private":false}"#,
    )
    .unwrap();
    assert_eq!(before.package_id(), "github.repository.r123");
    assert_eq!(before.package_id(), after.package_id());
    assert_eq!(after.folder_name(), "mod-new-name");
    assert_eq!(
        serde_json::to_value(after.identity()).unwrap(),
        serde_json::json!({
            "repository_full_name": "Owner/new-name",
            "repository_id": 123,
            "package_id": "github.repository.r123",
        })
    );
}

#[test]
fn refuses_bad_identity_and_checks_review_binding() {
    for value in [
        br#"{"id":0,"full_name":"a/b","private":false}"#.as_slice(),
        br#"{"id":9007199254740992,"full_name":"a/b","private":false}"#,
        br#"{"id":1,"full_name":"a/other","private":false}"#,
        br#"{"id":1,"id":2,"full_name":"a/b","private":false}"#,
        br#"{"id":1,"full_name":"a/b"}"#,
    ] {
        assert!(parse_response("a/b", value).is_err());
    }
    assert!(matches!(
        parse_response("a/b", br#"{"id":1,"full_name":"a/b","private":true}"#),
        Err(RepositoryError::NotPublic)
    ));
    assert!(matches_repository_id("github.repository.r123", 123));
    assert!(!matches_repository_id("github.repository.r123", 124));
    assert!(!matches_repository_id("github.repository.r0123", 123));
    assert!(matches_repository_id("org.example.legacy", 123));
}

#[test]
fn new_author_identity_requires_canonical_positive_numeric_id() {
    for valid in [
        "github.repository.r1",
        "github.repository.r9007199254740991",
    ] {
        assert!(is_canonical_package_id(valid), "{valid}");
    }
    for invalid in [
        "org.example.mod",
        "github.repository.r",
        "github.repository.r0",
        "github.repository.r0123",
        "github.repository.r+123",
        "github.repository.r123x",
        "github.repository.r9007199254740992",
        "github.repository.r18446744073709551616",
    ] {
        assert!(!is_canonical_package_id(invalid), "{invalid}");
    }
}

#[test]
fn only_successful_bounded_public_metadata_is_accepted() {
    let body = br#"{"id":123,"full_name":"a/b","private":false,"extra":null}"#;
    for (status, error) in [
        ("301", RepositoryError::LookupFailed),
        ("403", RepositoryError::RequestLimited),
        ("404", RepositoryError::NotPublic),
        ("429", RepositoryError::RequestLimited),
        ("500", RepositoryError::LookupFailed),
    ] {
        let mut output = body.to_vec();
        output.extend_from_slice(format!("\n{status}").as_bytes());
        assert!(matches!(parse_http_output("a/b", &output), Err(e) if e == error));
    }
    let mut output = body.to_vec();
    output.extend_from_slice(b"\n200");
    assert_eq!(
        parse_http_output("a/b", &output).unwrap().package_id(),
        "github.repository.r123"
    );
    assert!(parse_http_output("a/b", body).is_err());
    let mut oversized = vec![b' '; MAX_RESPONSE + 1];
    oversized.extend_from_slice(b"\n200");
    assert!(parse_http_output("a/b", &oversized).is_err());
}

#[test]
fn request_uses_fixed_https_origin_and_no_author_credentials() {
    let path = if cfg!(windows) {
        PathBuf::from(r"C:\Windows\System32\curl.exe")
    } else {
        PathBuf::from("/usr/bin/curl")
    };
    let command = lookup_command(&path, parse_repository("https://github.com/a/b").unwrap());
    let args: Vec<_> = command
        .get_args()
        .map(|arg| arg.to_str().unwrap())
        .collect();
    assert_eq!(args[0], "--disable");
    assert_eq!(args.last(), Some(&"https://api.github.com/repos/a/b"));
    assert!(args.contains(&"--no-netrc"));
    assert!(args.contains(&"--no-location"));
    assert!(args.contains(&"=https"));
    assert!(!args.contains(&"--insecure"));
    assert!(!args.iter().any(|arg| arg.starts_with("Authorization:")));
}
