use super::*;

const MANIFEST: &str = "export const manifest={id:'fixture',name:'Fixture',version:'1',category:'video',domains:['example.com']};";

fn inline(source: &str) -> Script {
    Script {
        manifest: inspect(source, Duration::from_secs(2)).unwrap(),
        source: source.into(),
    }
}

#[test]
fn browser_operations_reject_undeclared_hosts_before_mocking() {
    let source = format!(
        "{MANIFEST} import {{ browser_http }} from '@media/core'; \
         export function search(){{return [];}} \
         export async function details(){{return await browser_http({{}}, 'https://evil.test/x');}}"
    );
    // No browser mock is installed: the navigation must be rejected by validation,
    // never reach the (absent) host bridge.
    let error = run(
        &inline(&source),
        "details",
        json!({}),
        Duration::from_secs(2),
    )
    .unwrap_err();
    assert!(
        format!("{error:#}").contains("manifest.domains"),
        "{error:#}"
    );
}

#[test]
fn browser_operations_require_configuration() {
    let source = format!(
        "{MANIFEST} import {{ browser_open }} from '@media/core'; \
         export function search(){{return [];}} \
         export function details(){{return browser_open('https://example.com/1');}}"
    );
    let error = run(
        &inline(&source),
        "details",
        json!({}),
        Duration::from_secs(2),
    )
    .unwrap_err();
    assert!(
        format!("{error:#}").contains("browser is not configured"),
        "{error:#}"
    );
}

#[test]
fn browser_source_returns_page_text_and_forwards_headers_and_wait() {
    let source = format!(
        "{MANIFEST} import {{ browser_http }} from '@media/core'; \
         export function search(){{return [];}} \
         export async function details(){{const text=await browser_http({{}}, 'https://example.com/movie/1', \
           {{headers:{{'X-Test':'y','Cookie':'script=2'}}, wait_ms:25}}); \
           return {{id:'1',media_type:'movie',title:text,homepage:'https://example.com/movie/1'}};}}"
    );
    set_browser_mock(Some(Box::new(|operation, args| {
        assert_eq!(operation, "source");
        let args: Value = serde_json::from_str(args).unwrap();
        assert_eq!(args["url"], "https://example.com/movie/1");
        assert_eq!(args["cookies"], "script=2");
        assert_eq!(args["wait_ms"], 25);
        assert_eq!(args["headers"]["X-Test"], "y");
        assert!(args["headers"].get("Cookie").is_none());
        Ok(json!({"text":"Rendered","url":"https://example.com/movie/1","title":"Movie"}))
    })));
    let result = run(
        &inline(&source),
        "details",
        json!({}),
        Duration::from_secs(2),
    );
    set_browser_mock(None);
    assert_eq!(result.unwrap()["title"], "Rendered");
}

#[test]
fn browser_source_can_return_page_metadata() {
    let source = format!(
        "{MANIFEST} import {{ browser_http }} from '@media/core'; \
         export function search(){{return [];}} \
         export async function details(){{const page=await browser_http({{}}, 'https://example.com/1', {{include_headers:true}}); \
           return {{id:'1',media_type:'movie',title:page.title,homepage:page.url}};}}"
    );
    set_browser_mock(Some(Box::new(|_, _| {
        Ok(json!({"text":"<html/>","url":"https://example.com/final","title":"Final"}))
    })));
    let result = run(
        &inline(&source),
        "details",
        json!({}),
        Duration::from_secs(2),
    );
    set_browser_mock(None);
    let result = result.unwrap();
    assert_eq!(result["title"], "Final");
    assert_eq!(result["homepage"], "https://example.com/final");
}

#[test]
fn raw_cdp_passes_method_params_and_session_through() {
    let source = format!(
        "{MANIFEST} import {{ cdp }} from '@media/core'; \
         export function search(){{return [];}} \
         export function details(){{const value=cdp('Runtime.evaluate', {{expression:'1+1'}}, 'session-1'); \
           return {{id:'1',media_type:'movie',title:String(value.result.value),homepage:'https://example.com/1'}};}}"
    );
    set_cdp_mock(Some(Box::new(|method, params, session| {
        assert_eq!(method, "Runtime.evaluate");
        assert_eq!(session, "session-1");
        let params: Value = serde_json::from_str(params).unwrap();
        assert_eq!(params["expression"], "1+1");
        Ok(json!({"result":{"value":2}}))
    })));
    let result = run(
        &inline(&source),
        "details",
        json!({}),
        Duration::from_secs(2),
    );
    set_cdp_mock(None);
    assert_eq!(result.unwrap()["title"], "2");
}

#[test]
fn raw_cdp_rejects_blacklisted_and_undeclared_navigation_without_mock() {
    let blacklisted = format!(
        "{MANIFEST} import {{ cdp }} from '@media/core'; \
         export function search(){{return [];}} \
         export function details(){{cdp('Browser.close', {{}}); return {{id:'1',media_type:'movie',title:'x',homepage:'https://example.com/1'}};}}"
    );
    let error = run(
        &inline(&blacklisted),
        "details",
        json!({}),
        Duration::from_secs(2),
    )
    .unwrap_err();
    assert!(format!("{error:#}").contains("not allowed"), "{error:#}");

    let navigation = format!(
        "{MANIFEST} import {{ cdp }} from '@media/core'; \
         export function search(){{return [];}} \
         export function details(){{cdp('Page.navigate', {{url:'https://evil.test/'}}); return {{id:'1',media_type:'movie',title:'x',homepage:'https://example.com/1'}};}}"
    );
    let error = run(
        &inline(&navigation),
        "details",
        json!({}),
        Duration::from_secs(2),
    )
    .unwrap_err();
    assert!(
        format!("{error:#}").contains("manifest.domains"),
        "{error:#}"
    );
}

#[test]
fn high_level_and_raw_browser_calls_share_a_budget() {
    let source = format!(
        "{MANIFEST} import {{ browser_eval, cdp }} from '@media/core'; \
         export function search(){{return [];}} \
         export function details(){{for(let i=0;i<64;i++) browser_eval('1'); \
           let limited=false; try {{ cdp('Runtime.evaluate', {{expression:'1'}}); }} catch (e) {{ limited=String(e.message).includes('64 browser operations'); }} \
           return {{id:'1',media_type:'movie',title:limited?'limited':'no-limit',homepage:'https://example.com/1'}};}}"
    );
    set_browser_mock(Some(Box::new(|operation, _| {
        assert_eq!(operation, "eval");
        Ok(json!(1))
    })));
    set_cdp_mock(Some(Box::new(|_, _, _| Ok(Value::Null))));
    let result = run(
        &inline(&source),
        "details",
        json!({}),
        Duration::from_secs(2),
    );
    set_browser_mock(None);
    set_cdp_mock(None);
    assert_eq!(result.unwrap()["title"], "limited");
}
