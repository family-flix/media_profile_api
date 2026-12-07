use super::*;
use crate::outer_browser::OuterBrowser;
use std::{
    io::{BufRead, BufReader, Write},
    net::TcpListener,
    thread,
};

// Only a synthetic HTTP control plane: these tests never connect to a browser.
pub(super) struct Reply {
    method: &'static str,
    path: &'static str,
    request: Value,
    status: u16,
    body: String,
}

pub(super) fn reply(
    method: &'static str,
    path: &'static str,
    request: Value,
    data: Value,
) -> Reply {
    Reply {
        method,
        path,
        request,
        status: 200,
        body: json!({"code":0,"message":"ok","data":data}).to_string(),
    }
}

pub(super) fn server(replies: Vec<Reply>) -> (String, thread::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let task = thread::spawn(move || {
        for expected in replies {
            let deadline = Instant::now() + Duration::from_secs(10);
            let stream = loop {
                match listener.accept() {
                    Ok((stream, _)) => break stream,
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        assert!(Instant::now() < deadline, "mock request did not arrive");
                        thread::sleep(Duration::from_millis(5));
                    }
                    Err(error) => panic!("{error}"),
                }
            };
            stream.set_nonblocking(false).unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(3)))
                .unwrap();
            let mut reader = BufReader::new(stream);
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            assert_eq!(
                line.trim(),
                format!("{} {} HTTP/1.1", expected.method, expected.path)
            );
            let mut length = 0;
            let mut authorization = None;
            loop {
                line.clear();
                reader.read_line(&mut line).unwrap();
                if line == "\r\n" {
                    break;
                }
                let (key, value) = line.split_once(':').unwrap();
                match key.to_ascii_lowercase().as_str() {
                    "content-length" => length = value.trim().parse().unwrap(),
                    "authorization" => authorization = Some(value.trim().to_string()),
                    _ => {}
                }
            }
            assert_eq!(
                authorization.as_deref(),
                if expected.path == "/healthz" {
                    None
                } else {
                    Some("Bearer test-secret")
                }
            );
            let mut body = vec![0; length];
            reader.read_exact(&mut body).unwrap();
            if expected.method == "POST" {
                let actual: Value = serde_json::from_slice(&body).unwrap();
                // Solver budgets are derived from the remaining script time.
                if expected.request["solver_budget"] == true {
                    assert_eq!(actual["url"], expected.request["url"]);
                    assert_eq!(actual["flaresolverr"], 1);
                    assert!((1000..=45000).contains(&actual["max_timeout_ms"].as_u64().unwrap()));
                } else {
                    assert_eq!(actual, expected.request);
                }
            } else {
                assert!(body.is_empty());
            }
            let stream = reader.get_mut();
            write!(stream, "HTTP/1.1 {} Mock\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", expected.status, expected.body.len(), expected.body).unwrap();
        }
    });
    (base, task)
}

fn inline(body: &str) -> Script {
    let source = format!(
        r#"
        import {{ OuterBrowser }} from '@media/core';
        export const manifest={{id:'fixture',name:'Fixture',version:'1',category:'video',domains:['example.com']}};
        const browser = new OuterBrowser();
        export function search(){{return [];}}
        export function details(){{ {body} }}
    "#
    );
    Script {
        manifest: inspect(&source, Duration::from_secs(2)).unwrap(),
        source,
    }
}

fn run_outer(source: &str, browser: OuterBrowser) -> Result<Value> {
    run_with_context(
        &inline(source),
        "details",
        json!({}),
        Duration::from_secs(5),
        RunServices {
            outer_browser: Some(Arc::new(browser)),
            ..RunServices::default()
        },
    )
}

#[test]
fn outer_browser_routes_http_operations_without_fetch_or_cdp() {
    let mut health = reply("GET", "/healthz", json!({}), Value::Null);
    health.body = json!({"status":"ok"}).to_string();
    let (base, task) = server(vec![
        health,
        reply("GET", "/sandbox", json!({}), json!([{"id":"sb_selected"}])),
        reply(
            "GET",
            "/sandbox/sb_selected",
            json!({}),
            json!({"id":"sb_selected"}),
        ),
        reply(
            "POST",
            "/sandbox/sb_selected/browser/navigate",
            json!({"url":"http://example.com:8080/","flaresolverr":0}),
            json!({"url":"http://example.com:8080/","flaresolverr":0}),
        ),
        reply(
            "POST",
            "/sandbox/sb_selected/browser/content",
            json!({"target_id":"page-1"}),
            json!({"url":"http://example.com:8080/","title":"Rendered","content":"<h1>Rendered</h1>"}),
        ),
        reply(
            "POST",
            "/sandbox/sb_selected/browser/screenshot",
            json!({"type":"page","format":"png"}),
            json!({"data_base64":"cG5n"}),
        ),
        reply(
            "POST",
            "/sandbox/sb_selected/browser/actions",
            json!({"actions":[{"type":"key_press","key":"Return"}],"continue_on_error":false}),
            json!({"ok":true,"executed":1,"errors":null}),
        ),
        reply(
            "GET",
            "/sandbox/sb_selected/browser/diagnose",
            json!({}),
            json!({"reachable":true}),
        ),
        reply(
            "POST",
            "/sandbox/sb_selected/cdp/apply",
            json!({"mode":"one_time"}),
            json!({"cdp_url":"ws://unused.test/"}),
        ),
    ]);
    let result = run_outer(
        &format!(
            r#"
        browser.health();
        const id = browser.list_sandboxes()[0].id;
        const selected = new OuterBrowser({{ hostname: {hostname}, sandbox: id }});
        selected.get_sandbox();
        selected.navigate('http://example.com:8080/', {{flaresolverr:0}});
        const page = selected.content({{target_id:'page-1'}});
        selected.screenshot({{type:'page',format:'png'}});
        selected.actions([{{type:'key_press',key:'Return'}}], {{continue_on_error:false}});
        selected.diagnose(); selected.cdp_ticket({{mode:'one_time'}});
        return {{id:'1',media_type:'movie',title:page.title,homepage:page.url}};
    "#,
            hostname = json!(base)
        ),
        OuterBrowser::new(&base, "test-secret", "sb_default").unwrap(),
    );
    task.join().unwrap();
    assert_eq!(result.unwrap()["title"], "Rendered");
}

#[test]
fn outer_browser_reports_http_envelope_and_action_failures() {
    let cases = [
        (
            "list_sandboxes",
            401,
            r#"{"code":401,"message":"unauthorized"}"#,
            "HTTP 401",
        ),
        ("list_sandboxes", 302, "redirect", "HTTP 302"),
        ("list_sandboxes", 200, "<html/>", "valid JSON"),
        (
            "list_sandboxes",
            200,
            r#"{"code":9,"message":"rejected"}"#,
            "rejected",
        ),
        (
            "list_sandboxes",
            200,
            r#"{"message":"missing code"}"#,
            "missing code",
        ),
        ("content", 200, r#"{"code":0}"#, "no data"),
        (
            "actions",
            200,
            r#"{"code":0,"data":{"ok":false,"errors":["click failed"]}}"#,
            "click failed",
        ),
    ];
    for (operation, status, body, error) in cases {
        let mut expected = reply(
            if operation == "list_sandboxes" {
                "GET"
            } else {
                "POST"
            },
            match operation {
                "content" => "/sandbox/sb_test/browser/content",
                "actions" => "/sandbox/sb_test/browser/actions",
                _ => "/sandbox",
            },
            json!({}),
            Value::Null,
        );
        expected.status = status;
        expected.body = body.into();
        let (base, task) = server(vec![expected]);
        let browser = OuterBrowser::new(&base, "test-secret", "sb_test").unwrap();
        let result = browser.call(
            "{}",
            operation,
            "{}",
            &[],
            Instant::now() + Duration::from_secs(3),
        );
        task.join().unwrap();
        assert!(
            format!("{:#}", result.unwrap_err()).contains(error),
            "{operation}: expected {error}"
        );
    }
    let mut empty = reply("GET", "/sandbox", json!({}), Value::Null);
    empty.body = r#"{"code":0,"message":"ok"}"#.into();
    let (base, task) = server(vec![empty]);
    let result = run_outer(
        "return {id:'1',media_type:'movie',title:String(browser.list_sandboxes().length),homepage:'https://example.com/'};",
        OuterBrowser::new(&base, "test-secret", "").unwrap(),
    );
    task.join().unwrap();
    assert_eq!(result.unwrap()["title"], "0");
}

#[test]
fn outer_browser_rejects_invalid_configuration_and_navigation_before_io() {
    for base in [
        "",
        "ftp://example.com",
        "http://user:password@example.com",
        "http://example.com/?token=secret",
        "http://example.com/#x",
    ] {
        assert!(OuterBrowser::new(base, "", "").is_err(), "{base}");
    }
    let browser = OuterBrowser::new("127.0.0.1:1/", "", "sb_test").unwrap();
    let domains = vec!["example.com".into()];
    for (options, operation, args, expected) in [
        (
            r#"{"hostname":"http://other.test"}"#,
            "content",
            "{}",
            "must match",
        ),
        (
            r#"{"sandbox":"../other"}"#,
            "content",
            "{}",
            "SANDBROWSER_SANDBOX",
        ),
        ("{}", "delete_sandbox", "{}", "unsupported"),
        (
            "{}",
            "navigate",
            r#"{"url":"https://evil.test/"}"#,
            "manifest.domains",
        ),
        (
            "{}",
            "navigate",
            r#"{"url":"file:///etc/passwd"}"#,
            "HTTP(S)",
        ),
        (
            "{}",
            "navigate",
            r#"{"url":"https://u:p@example.com/"}"#,
            "HTTP(S)",
        ),
        (
            "{}",
            "navigate",
            r#"{"url":"https://example.com/","flaresolverr":true}"#,
            "integer 0 or 1",
        ),
        (
            "{}",
            "solve",
            r#"{"url":"https://example.com/"}"#,
            "16 seconds",
        ),
        ("{}", "content", "[]", "must be an object"),
    ] {
        let error = browser
            .call(
                options,
                operation,
                args,
                &domains,
                Instant::now() + Duration::from_secs(2),
            )
            .unwrap_err();
        assert!(format!("{error:#}").contains(expected), "{error:#}");
    }
    let no_sandbox = OuterBrowser::new("127.0.0.1:1", "", "").unwrap();
    let error = no_sandbox
        .call(
            "{}",
            "content",
            "{}",
            &domains,
            Instant::now() + Duration::from_secs(2),
        )
        .unwrap_err();
    assert!(error.to_string().contains("requires sandbox"));
    let error = run(
        &inline("return browser.content();"),
        "details",
        json!({}),
        Duration::from_secs(2),
    )
    .unwrap_err();
    assert!(format!("{error:#}").contains("OuterBrowser is not configured"));
    let error = run_outer("for(let i=0;i<65;i++) { try { browser.call('invalid'); } catch(e) { if(i===64) throw e; } }", browser).unwrap_err();
    assert!(format!("{error:#}").contains("64 sandbox API operations"));
}

#[test]
fn outer_browser_solver_respects_script_deadline_and_keeps_response() {
    let (base, task) = server(vec![reply(
        "POST",
        "/sandbox/sb_test/browser/navigate",
        json!({"solver_budget":true,"url":"https://example.com/"}),
        json!({"url":"https://example.com/","flaresolverr":1,"solution":{"html":"solved","cookies":[]}}),
    )]);
    let browser = OuterBrowser::new(&base, "test-secret", "sb_test").unwrap();
    let result = browser.call(
        "{}",
        "navigate",
        r#"{"url":"https://example.com/"}"#,
        &["example.com".into()],
        Instant::now() + Duration::from_secs(60),
    );
    task.join().unwrap();
    assert_eq!(result.unwrap()["solution"]["html"], "solved");
    let error = browser
        .call(
            "{}",
            "solve",
            r#"{"url":"https://example.com/","max_timeout_ms":120000}"#,
            &["example.com".into()],
            Instant::now() + Duration::from_secs(60),
        )
        .unwrap_err();
    assert!(error.to_string().contains("exceeds remaining"));
}
