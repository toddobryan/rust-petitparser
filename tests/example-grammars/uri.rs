use googletest::prelude::*;
use rust_petitparser::assert_success;
use rust_petitparser::prelude::*;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Authority {
    pub username: Option<String>,
    pub password: Option<String>,
    pub hostname: Option<String>,
    pub port: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct UriParts {
    pub scheme: Option<String>,
    pub authority: Option<String>,
    pub username: Option<String>,
    pub password: Option<String>,
    pub hostname: Option<String>,
    pub port: Option<String>,
    pub path: String,
    pub query: Option<String>,
    pub params: Vec<(String, Option<String>)>,
    pub fragment: Option<String>,
}

pub fn uri() -> impl Parser<UriParts> {
    seq!(
        scheme().skip_right(char(':')).opt(),
        authority_span().skip_left(string("//")).opt(),
        path_span(),
        query_span().skip_left(char('?')).opt(),
        fragment_span().skip_left(char('#')).opt(),
        => |scheme, authority, path, query, fragment| {
        let auth = parse_authority(authority.as_deref().unwrap_or(""));
        let params = parse_query(query.as_deref().unwrap_or(""));
        UriParts {
            scheme,
            authority,
            username: auth.username,
            password: auth.password,
            hostname: auth.hostname,
            port: auth.port,
            path,
            query,
            params,
            fragment,
        }
    })
}

fn scheme() -> impl Parser<String> {
    pattern("^:/?#").with_message("scheme").plus_string()
}

fn authority_span() -> impl Parser<String> {
    pattern("^/?#").with_message("authority").star_string()
}

fn path_span() -> impl Parser<String> {
    pattern("^?#").with_message("path").star_string()
}

fn query_span() -> impl Parser<String> {
    pattern("^#").with_message("query").star_string()
}

fn fragment_span() -> impl Parser<String> {
    any().with_message("fragment").star_string()
}

pub fn authority() -> impl Parser<Authority> {
    seq!(credentials().opt(), hostname().opt(), port().opt()).map(
        |(credentials, hostname, port)| Authority {
            username: credentials.clone().map(|(username, _)| username),
            password: credentials.and_then(|(_, password)| password),
            hostname,
            port,
        },
    )
}

pub fn parse_authority(input: &str) -> Authority {
    authority()
        .parse(input)
        .map(|s| s.value)
        .unwrap_or_default()
}

fn credentials() -> impl Parser<(String, Option<String>)> {
    seq2(username(), password().skip_left(char(':')).opt()).skip_right(char('@'))
}

fn username() -> impl Parser<String> {
    pattern("^:@").with_message("username").plus_string()
}

fn password() -> impl Parser<String> {
    pattern("^@").with_message("password").plus_string()
}

fn hostname() -> impl Parser<String> {
    pattern("^:").with_message("hostname").plus_string()
}

fn port() -> impl Parser<String> {
    digit()
        .with_message("port")
        .plus_string()
        .skip_left(char(':'))
}

pub fn query() -> impl Parser<Vec<(String, Option<String>)>> {
    param()
        .plus_sep(char('&'), Trailing::Disallowed)
        .map(|params| {
            params
                .into_iter()
                .filter(|(key, value)| !key.is_empty() || value.is_some())
                .collect()
        })
}

pub fn parse_query(input: &str) -> Vec<(String, Option<String>)> {
    query().parse(input).map(|s| s.value).unwrap_or_default()
}

fn param() -> impl Parser<(String, Option<String>)> {
    seq2(param_key(), param_value().skip_left(char('=')).opt())
}

fn param_key() -> impl Parser<String> {
    pattern("^=&").with_message("param key").star_string()
}

fn param_value() -> impl Parser<String> {
    pattern("^&").with_message("param value").star_string()
}

#[gtest]
fn uri_with_fragment() {
    let p = uri().end();
    assert_success!(
        p,
        "http://www.ics.uci.edu/pub/ietf/uri/#Related",
        &UriParts {
            scheme: Some("http".to_string()),
            authority: Some("www.ics.uci.edu".to_string()),
            username: None,
            password: None,
            hostname: Some("www.ics.uci.edu".to_string()),
            port: None,
            path: "/pub/ietf/uri/".to_string(),
            query: None,
            params: vec![],
            fragment: Some("Related".to_string()),
        }
    );
}

#[gtest]
fn uri_with_query_params() {
    let p = uri().end();
    assert_success!(
        p,
        "http://a/b/c/d;e?f&g=h",
        &UriParts {
            scheme: Some("http".to_string()),
            authority: Some("a".to_string()),
            username: None,
            password: None,
            hostname: Some("a".to_string()),
            port: None,
            path: "/b/c/d;e".to_string(),
            query: Some("f&g=h".to_string()),
            params: vec![
                ("f".to_string(), None),
                ("g".to_string(), Some("h".to_string())),
            ],
            fragment: None,
        }
    );
}

#[gtest]
fn uri_with_port_and_odd_query() {
    let p = uri().end();
    assert_success!(
        p,
        "ftp://www.example.org:22/foo bar/zork<>?\\^`{|}",
        &UriParts {
            scheme: Some("ftp".to_string()),
            authority: Some("www.example.org:22".to_string()),
            username: None,
            password: None,
            hostname: Some("www.example.org".to_string()),
            port: Some("22".to_string()),
            path: "/foo bar/zork<>".to_string(),
            query: Some("\\^`{|}".to_string()),
            params: vec![("\\^`{|}".to_string(), None)],
            fragment: None,
        }
    );
}

#[gtest]
fn uri_without_authority() {
    let p = uri().end();
    assert_success!(
        p,
        "data:text/plain;charset=iso-8859-7,hallo",
        &UriParts {
            scheme: Some("data".to_string()),
            authority: None,
            username: None,
            password: None,
            hostname: None,
            port: None,
            path: "text/plain;charset=iso-8859-7,hallo".to_string(),
            query: None,
            params: vec![],
            fragment: None,
        }
    );
}

#[gtest]
fn uri_with_unicode_hostname() {
    let p = uri().end();
    assert_success!(
        p,
        "https://www.übermäßig.de/müßiggänger",
        &UriParts {
            scheme: Some("https".to_string()),
            authority: Some("www.übermäßig.de".to_string()),
            username: None,
            password: None,
            hostname: Some("www.übermäßig.de".to_string()),
            port: None,
            path: "/müßiggänger".to_string(),
            query: None,
            params: vec![],
            fragment: None,
        },
        36
    );
}

#[gtest]
fn uri_without_slashes() {
    let p = uri().end();
    assert_success!(
        p,
        "http:test",
        &UriParts {
            scheme: Some("http".to_string()),
            authority: None,
            username: None,
            password: None,
            hostname: None,
            port: None,
            path: "test".to_string(),
            query: None,
            params: vec![],
            fragment: None,
        }
    );
}

#[gtest]
fn uri_with_backslashes_in_path() {
    let p = uri().end();
    assert_success!(
        p,
        "file:c:\\\\foo\\\\bar.html",
        &UriParts {
            scheme: Some("file".to_string()),
            authority: None,
            username: None,
            password: None,
            hostname: None,
            port: None,
            path: "c:\\\\foo\\\\bar.html".to_string(),
            query: None,
            params: vec![],
            fragment: None,
        }
    );
}

#[gtest]
fn uri_with_credentials() {
    let p = uri().end();
    assert_success!(
        p,
        "file://foo:bar@localhost/test",
        &UriParts {
            scheme: Some("file".to_string()),
            authority: Some("foo:bar@localhost".to_string()),
            username: Some("foo".to_string()),
            password: Some("bar".to_string()),
            hostname: Some("localhost".to_string()),
            port: None,
            path: "/test".to_string(),
            query: None,
            params: vec![],
            fragment: None,
        }
    );
}

#[gtest]
fn uri_regex_smoke_test() {
    let p = uri().end();
    let inputs = [
        "http://foo.com/blah_blah",
        "http://foo.com/blah_blah/",
        "http://foo.com/blah_blah_(wikipedia)",
        "http://foo.com/blah_blah_(wikipedia)_(again)",
        "http://www.example.com/wpstyle/?p=364",
        "https://www.example.com/foo/?bar=baz&inga=42&quux",
        "http://✪df.ws/123",
        "http://userid:password@example.com:8080",
        "http://userid:password@example.com:8080/",
        "http://userid@example.com",
        "http://userid@example.com/",
        "http://userid@example.com:8080",
        "http://userid@example.com:8080/",
        "http://userid:password@example.com",
        "http://userid:password@example.com/",
        "http://142.42.1.1/",
        "http://142.42.1.1:8080/",
        "http://➡.ws/䨹",
        "http://⌘.ws",
        "http://⌘.ws/",
        "http://foo.com/blah_(wikipedia)#cite-1",
        "http://foo.com/blah_(wikipedia)_blah#cite-1",
        "http://foo.com/unicode_(✪)_in_parens",
        "http://foo.com/(something)?after=parens",
        "http://☺.damowmow.com/",
        "http://code.google.com/events/#&product=browser",
        "http://j.mp",
        "ftp://foo.bar/baz",
        "http://foo.bar/?q=Test%20URL-encoded%20stuff",
        "http://مثال.إختبار",
        "http://例子.测试",
        "http://उदाहरण.परीक्षा",
        "http://-.~_!$&'()*+,;=:%40:80%2f::::::@example.com",
        "http://1337.net",
        "http://a.b-c.de",
        "http://223.255.255.254",
    ];
    for input in inputs {
        let result = p.parse(input);
        assert_that!(result.is_ok(), is_true(), "failed to parse: {input}");
    }
}

/// The non-Info issues, as Dart's `linter` reports by default.
fn lint<T: std::fmt::Debug + 'static>(parser: impl Parser<T>) -> Vec<String> {
    let rules: Vec<&dyn LinterRule> = ALL_LINTER_RULES
        .iter()
        .copied()
        .filter(|rule| rule.severity() != LinterType::Info)
        .collect();
    linter(std::rc::Rc::new(parser), &rules)
        .into_iter()
        .map(|issue| format!("{}: {}", issue.title, issue.description))
        .collect()
}

#[gtest]
fn linter_reports_nothing() {
    expect_that!(lint(uri().end()), is_empty());
    expect_that!(lint(authority()), is_empty());
    expect_that!(lint(query()), is_empty());
}

// authority failure edge-cases

fn authority_fails(inputs: &[&str]) {
    let parser = authority().end();
    for input in inputs {
        expect_true!(parser.parse(input).is_err(), "{input:?}");
        expect_that!(
            parser.fast_parse_on(&Context::new(input, 0)),
            none(),
            "fast path for {input:?}"
        );
    }
}

#[gtest]
fn authority_malformed_port_with_non_digits() {
    authority_fails(&[
        "example.com:abc",
        "example.com:80a",
        "example.com:80b9",
        "example.com:x1y2",
    ]);
}

#[gtest]
fn authority_malformed_port_with_trailing_colon_and_no_digits() {
    authority_fails(&["example.com:", "user:pass@example.com:"]);
}

#[gtest]
fn authority_malformed_port_with_negative_sign_or_whitespace() {
    authority_fails(&[
        "example.com:-80",
        "example.com:+80",
        "example.com: 80",
        "example.com:80 ",
    ]);
}

#[gtest]
fn authority_multiple_port_delimiters() {
    authority_fails(&["example.com:80:80", "example.com:80:"]);
}

#[gtest]
fn authority_missing_username_before_password_colon() {
    authority_fails(&[":secret@example.com", ":secret@example.com:8080"]);
}

#[gtest]
fn authority_malformed_port_with_user_credentials() {
    authority_fails(&[
        "user:pass@example.com:abc",
        "user:pass@example.com:80xyz",
        "user@example.com:invalid",
    ]);
}

#[gtest]
fn authority_malformed_ipv6_host_port_separation() {
    authority_fails(&["[::1]:abc", "[::1]:", "[2001:db8::1]:badport"]);
}

#[gtest]
fn authority_trailing_path_or_query_delimiters_unconsumed() {
    authority_fails(&[
        "example.com:80/path",
        "example.com:80?query",
        "example.com:80#frag",
    ]);
}

// query

fn key_value(key: &str, value: Option<&str>) -> (String, Option<String>) {
    (key.to_string(), value.map(str::to_string))
}

#[gtest]
fn query_parses_multiple_parameters() {
    assert_success!(
        query(),
        "key1=val1&key2=val2&noval&empty=",
        &vec![
            key_value("key1", Some("val1")),
            key_value("key2", Some("val2")),
            key_value("noval", None),
            key_value("empty", Some("")),
        ],
        32
    );
}

#[gtest]
fn query_handles_empty_input_and_separator_edge_cases() {
    assert_success!(query(), "", &vec![], 0);
    assert_success!(
        query(),
        "&a=1&&b=2&",
        &vec![key_value("a", Some("1")), key_value("b", Some("2"))],
        10
    );
}
