use super::*;

#[test]
fn pull_request_status_caps_comments_and_maps_missing_head() {
    let pull = pr(4, "feature/work", "main");
    let comments = (0..31)
        .map(|index| PullRequestComment {
            author: format!("user{index}"),
            body: "x".repeat(501),
            path: Some("src/lib.rs".into()),
            line: Some(9),
        })
        .collect::<Vec<_>>();
    let text = super::super::remote::test_status_text(
        &pull,
        vec![CheckRun {
            name: "build".into(),
            status: "completed".into(),
            conclusion: Some("success".into()),
            details_url: None,
        }],
        &comments,
    );
    let card: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(card["number"], 4);
    assert_eq!(card["checks"][0]["name"], "build");
    assert_eq!(card["comments"]["count"], 31);
    assert_eq!(card["comments"]["latest"].as_array().unwrap().len(), 3);
    assert_eq!(card["comments"]["latest"][0]["author"], "user30");
    assert_eq!(card["comments"]["latest"][2]["body"], "x".repeat(500));
    assert_eq!(
        super::super::remote::test_create_error(GithubError::Validation {
            messages: vec!["head branch does not exist".into()],
        }),
        "Push the branch first"
    );
    assert_eq!(
        super::super::remote::test_create_error(GithubError::BadCredentials),
        "GitHub credentials were rejected"
    );
    assert_eq!(
        super::super::remote::test_create_error(GithubError::RateLimited { reset_at: 42 }),
        "GitHub rate limit exceeded until 42"
    );
    assert_eq!(
        super::super::remote::test_create_error(GithubError::Validation {
            messages: vec!["title is too short".into()],
        }),
        "GitHub request was invalid: [\"title is too short\"]"
    );
}
