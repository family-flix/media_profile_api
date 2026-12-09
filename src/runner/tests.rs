use super::*;
use std::{cell::RefCell, fs};

mod browser_cdp;
mod configuration;
mod douban;
mod javdb;
mod javlibrary;
mod outer_browser;
mod r18dev;
mod search_not_found;
mod stash_aebn;
mod stash_altwolia;
mod stash_amamultimedia;
mod stash_analvids;
mod stash_animecharactersdatabase;
mod stash_auntjudys;
mod stash_avmoo;
mod stash_aylo;
mod stash_babepedia;
mod stash_batch;
mod stash_bellesaplus;
mod stash_browser_cdp;
mod stash_cathyscraving;
mod stash_converted;
mod stash_declarative_batch2;
mod stash_declarative_batch3;
mod stash_declarative_batch4;
mod stash_dmm_doujin;
mod stash_exploitedteens;
mod stash_fakku;
mod stash_faknetworks;
mod stash_fantiajp;
mod stash_fit18;
mod stash_fundorado;
mod stash_gloryholeswallowmembers;
mod stash_got2pee;
mod stash_html_standalone;
mod stash_ifeelmyself;
mod stash_iwantclips_cdp;
mod stash_kbproductions;
mod stash_ladyboygold;
mod stash_marsmedia;
mod stash_milfvr;
mod stash_milkycat;
mod stash_modelcentroapi;
mod stash_nastyclub;
mod stash_noodledude;
mod stash_peterskingdom;
mod stash_pornolab;
mod stash_premiumbukkake;
mod stash_realitylovers;
mod stash_realjamvr;
mod stash_redgifs;
mod stash_sarj_llc;
mod stash_standalone;
mod stash_tokyohot;
mod stash_xpath;
mod stash_xslist;
mod tmdb;
mod wasm_bridge;
mod xpath_bridge;

type Mock = Box<dyn FnMut(&str, &FetchOptions) -> Result<Value>>;
type BrowserMock = Box<dyn FnMut(&str, &str) -> Result<Value>>;
type CdpMock = Box<dyn FnMut(&str, &str, &str) -> Result<Value>>;
type SqlMock = Box<dyn FnMut(&str, &str) -> Result<Value>>;
thread_local! {
    static FETCH: RefCell<Option<Mock>> = RefCell::new(None);
    static BROWSER: RefCell<Option<BrowserMock>> = RefCell::new(None);
    static CDP: RefCell<Option<CdpMock>> = RefCell::new(None);
    static SQL: RefCell<Option<SqlMock>> = RefCell::new(None);
}

pub(super) fn mock_fetch(url: &str, options: &FetchOptions) -> Option<Result<Value>> {
    FETCH.with(|mock| mock.borrow_mut().as_mut().map(|fetch| fetch(url, options)))
}

pub(super) fn mock_browser(operation: &str, args: &str) -> Option<Result<Value>> {
    BROWSER.with(|mock| {
        mock.borrow_mut()
            .as_mut()
            .map(|browser| browser(operation, args))
    })
}

pub(super) fn mock_cdp(method: &str, params: &str, session: &str) -> Option<Result<Value>> {
    CDP.with(|mock| {
        mock.borrow_mut()
            .as_mut()
            .map(|cdp| cdp(method, params, session))
    })
}

pub(super) fn mock_sql(sql: &str, params: &str) -> Option<Result<Value>> {
    SQL.with(|mock| {
        mock.borrow_mut()
            .as_mut()
            .map(|handler| handler(sql, params))
    })
}

fn script(id: &str) -> Script {
    let source = fs::read_to_string(format!("scripts/{id}.js")).unwrap();
    // Match the run budget: batch tests load many scripts concurrently, and a
    // tighter inspect limit flakes under CPU contention without catching bugs.
    let manifest = inspect(&source, Duration::from_secs(2)).unwrap();
    manifest.validate(id).unwrap();
    Script { manifest, source }
}

fn fixture_run(
    id: &str,
    operation: &str,
    input: Value,
    response: impl FnMut(&str, &FetchOptions) -> Result<Value> + 'static,
) -> Result<Value> {
    FETCH.with(|mock| *mock.borrow_mut() = Some(Box::new(response)));
    let result = run(&script(id), operation, input, Duration::from_secs(2));
    FETCH.with(|mock| *mock.borrow_mut() = None);
    result
}

/// Run a bundled script whose page fetches go through the browser bridge. The
/// mock receives the browser operation (`open`, `source`, …) and its raw JSON
/// arguments; a raw CDP mock can be installed separately.
fn fixture_browser_run(
    id: &str,
    operation: &str,
    input: Value,
    browser: impl FnMut(&str, &str) -> Result<Value> + 'static,
) -> Result<Value> {
    set_browser_mock(Some(Box::new(browser)));
    let result = run(&script(id), operation, input, Duration::from_secs(2));
    set_browser_mock(None);
    set_cdp_mock(None);
    result
}

/// Run a bundled script that talks to both the plain HTTP bridge (JSON catalogue)
/// and the browser bridge (rendered pages).
fn fixture_fetch_browser_run(
    id: &str,
    operation: &str,
    input: Value,
    fetch: impl FnMut(&str, &FetchOptions) -> Result<Value> + 'static,
    browser: impl FnMut(&str, &str) -> Result<Value> + 'static,
) -> Result<Value> {
    FETCH.with(|mock| *mock.borrow_mut() = Some(Box::new(fetch)));
    set_browser_mock(Some(Box::new(browser)));
    let result = run(&script(id), operation, input, Duration::from_secs(2));
    FETCH.with(|mock| *mock.borrow_mut() = None);
    set_browser_mock(None);
    set_cdp_mock(None);
    result
}

/// Run a bundled script whose SQL queries are answered by `sql`. The mock
/// receives the raw query text and its JSON parameter array.
fn fixture_sql_run(
    id: &str,
    operation: &str,
    input: Value,
    sql: impl FnMut(&str, &str) -> Result<Value> + 'static,
) -> Result<Value> {
    SQL.with(|mock| *mock.borrow_mut() = Some(Box::new(sql)));
    let result = run(&script(id), operation, input, Duration::from_secs(2));
    SQL.with(|mock| *mock.borrow_mut() = None);
    result
}

fn set_browser_mock(mock: Option<BrowserMock>) {
    BROWSER.with(|slot| *slot.borrow_mut() = mock);
}

fn set_cdp_mock(mock: Option<CdpMock>) {
    CDP.with(|slot| *slot.borrow_mut() = mock);
}

fn response(value: Value) -> Value {
    json!({"text":if let Some(text) = value.as_str() {text.into()} else {value.to_string()}, "headers":[]})
}

#[test]
fn all_bundled_modules_compile_and_validate() {
    let registry = crate::registry::Registry::new(PathBuf::from("scripts")).unwrap();
    let snapshot = registry.snapshot().unwrap();
    assert!(snapshot.errors.is_empty(), "{:?}", snapshot.errors);
    assert_eq!(snapshot.scripts.len(), 630);
    for script in &snapshot.scripts {
        let expected = match script.manifest.id.as_str() {
            "tmdb" => 100,
            "hongguo" => 0,
            _ => 50,
        };
        assert_eq!(script.manifest.weight, expected);
    }
    assert_eq!(
        snapshot
            .scripts
            .iter()
            .filter(|s| s.manifest.category == "adult")
            .count(),
        619
    );
}

use std::path::PathBuf;

#[test]
fn sandbox_interrupts_loops_and_rejects_invalid_results_and_imports() {
    let base = r#"export const manifest={id:'fixture',name:'Fixture',version:'1',category:'video',domains:['example.com']}; export function details(){return {id:'1',media_type:'movie',title:'Title',homepage:'https://example.com/1'}};"#;
    let source = format!("{base} export function search(){{while(true){{}}}}");
    let script = Script {
        manifest: inspect(&source, Duration::from_millis(200)).unwrap(),
        source,
    };
    assert!(run(&script, "search", json!({}), Duration::from_millis(30)).is_err());
    let source = format!(
        "{base} export function search(){{return [{{id:'1',media_type:'movie',homepage:'https://example.com/1'}}]}}"
    );
    let script = Script {
        manifest: inspect(&source, Duration::from_millis(200)).unwrap(),
        source,
    };
    let error = run(&script, "search", json!({}), Duration::from_secs(1)).unwrap_err();
    assert!(format!("{error:#}").contains("title"));
    assert!(inspect("while(true){}", Duration::from_millis(30)).is_err());
    assert!(inspect("import fs from 'node:fs';", Duration::from_millis(100)).is_err());
    let source = format!("{base} export async function search(){{return new Promise(()=>{{}})}}");
    let script = Script {
        manifest: inspect(&source, Duration::from_millis(200)).unwrap(),
        source,
    };
    assert!(run(&script, "search", json!({}), Duration::from_millis(50)).is_err());
}

#[test]
fn host_restricts_urls_and_public_addresses() {
    let domains = vec!["example.com".to_string()];
    for url in [
        "http://example.com/",
        "https://127.0.0.1/",
        "https://example.com:444/",
        "https://example.com.evil.test/",
        "https://user:pass@example.com/",
    ] {
        assert!(checked_url(url, &domains).is_err(), "{url}");
    }
    assert!(checked_url("https://example.com/media", &domains).is_ok());
    let wildcard = vec!["*.algolia.net".to_string()];
    assert!(checked_url("https://abc-dsn.algolia.net/1/indexes/x/query", &wildcard).is_ok());
    // A wildcard never matches the bare suffix or a look-alike host.
    assert!(checked_url("https://algolia.net/", &wildcard).is_err());
    assert!(checked_url("https://evil-algolia.net/", &wildcard).is_err());
    for ip in [
        "127.0.0.1",
        "10.0.0.1",
        "169.254.169.254",
        "100.64.0.1",
        "192.168.1.1",
        "0.0.0.0",
        "::1",
        "::ffff:127.0.0.1",
        "fc00::1",
        "2002:7f00:1::",
        "2001:db8::1",
    ] {
        assert!(!public_ip(ip.parse().unwrap()), "{ip}");
    }
    for ip in ["1.1.1.1", "8.8.8.8", "2606:4700:4700::1111"] {
        assert!(public_ip(ip.parse().unwrap()));
    }
}

#[test]
fn upstream_request_errors_do_not_expose_query_credentials() {
    let client = Client::builder().no_proxy().build().unwrap();
    let error = fetch(
        &client,
        "https://api.themoviedb.org/3/movie/1?api_key=fixture-secret-key",
        r#"{"headers":{"X-Test":"\n"}}"#,
        &["api.themoviedb.org".into()],
        Instant::now() + Duration::from_secs(1),
        None,
        None,
    )
    .unwrap_err();
    let message = format!("{error:#}");
    assert!(message.contains("upstream request failed"));
    assert!(!message.contains("fixture-secret-key"));
}

#[test]
fn bilibili_search_and_details_keep_season_ids_and_episode_order() {
    let result = fixture_run("bilibili", "search", json!({"keyword":"三体","page":2}), |url, options| {
        assert!(url.contains("page=2"));
        assert_eq!(options.headers["Referer"], "https://www.bilibili.com/");
        Ok(response(json!({"code":0,"data":{"result":[{"season_id":123,"title":"<em>三体</em>","cover":"//images.example/1.jpg"}]}})))
    }).unwrap();
    assert_eq!(result.as_array().unwrap().len(), 1);
    assert_eq!(result[0]["id"], "123");
    assert_eq!(result[0]["name"], "三体");
    let result = fixture_run("bilibili", "details", json!({"id":"123"}), |url,_| {
        assert!(url.ends_with("season_id=123"));
        Ok(response(json!({"code":0,"result":{"season_id":123,"title":"三体","cover":"https://images.example/1.jpg","publish":{"pub_time":"2026-12-02 20:00:00"},"episodes":[{"id":9,"title":"1","long_title":"开端","duration":125000},{"id":10,"title":"2","long_title":"重逢"}]}})))
    }).unwrap();
    assert_eq!(result["seasons"][0]["episodes"][0]["id"], "9");
    assert_eq!(result["seasons"][0]["episodes"][1]["episode_number"], 2);
    assert_eq!(result["first_air_date"], "2026-12-02");
    assert_eq!(result["seasons"][0]["season_number"], Value::Null);
    assert_eq!(result["seasons"][0]["episodes"][0]["runtime"], 2);
    assert_eq!(result["number_of_seasons"], Value::Null);
}

#[test]
fn hongguo_search_and_details_parse_router_json_without_evaluating_it() {
    let result = fixture_run("hongguo", "search", json!({"keyword":"总裁","page":1}), |_,_| Ok(response(json!({"searchList":[{"video_data":{"series_id":"7688352674999176254","series_title":"总裁的测试短剧","series_intro":"剧情","series_cover":"https://images.example/1.jpg"}}]})))).unwrap();
    let id = result[0]["id"].clone();
    let result = fixture_run("hongguo", "details", json!({"id":id}), |_,_| {
        let data = json!({"loaderData":{"detail":{"seriesDetail":{"series_id":"7688352674999176254","series_name":"测试 } 短剧","vid_list":["v1_sample_101","v1_sample_102"]}}}});
        Ok(response(json!(format!("<script>window._ROUTER_DATA = {data}; throw Error('must not run');</script>"))))
    }).unwrap();
    assert_eq!(result["seasons"][0]["episodes"][1]["id"], "v1_sample_102");
    assert_eq!(result["name"], "测试 } 短剧");
    assert_eq!(result["number_of_episodes"], Value::Null);
}

#[test]
fn hongguo_details_reports_preview_limit_from_episode_counts() {
    let result = fixture_run(
        "hongguo",
        "details",
        json!({"id":"7688352674999176254"}),
        |_, _| {
            let data = json!({"loaderData":{"player_(series_id)/page":{"isSuccess":true,"seriesDetail":{
                "series_id":"7688352674999176254",
                "series_name":"预览短剧",
                "series_cover":"https://images.example/c.jpg",
                "vid_list":["v1_AAAAAAAAAAAA","v1_BBBBBBBBBBBB"],
                "episode_cnt":"39",
                "accessible_episode_cnt":"2",
                "series_episode_info":{"episode_cnt":39,"episode_total_cnt":39},
                "tags":["都市","逆袭"]
            }}}});
            Ok(response(json!(format!(
                "<script>window._ROUTER_DATA = {data};</script>"
            ))))
        },
    )
    .unwrap();
    let episodes = result["seasons"][0]["episodes"].as_array().unwrap();
    assert_eq!(episodes.len(), 2);
    assert_eq!(episodes[0]["id"], "v1_AAAAAAAAAAAA");
    assert_eq!(episodes[1]["episode_number"], 2);
    assert_eq!(result["number_of_episodes"], 39);
    assert_eq!(result["seasons"][0]["episode_count"], 2);
    let warnings = result["warnings"].as_array().unwrap();
    assert_eq!(warnings.len(), 1);
    assert!(warnings[0].as_str().unwrap().contains("2 集"));
    assert!(warnings[0].as_str().unwrap().contains("39"));
}

#[test]
fn hongguo_details_without_truncation_has_no_warning() {
    let result = fixture_run(
        "hongguo",
        "details",
        json!({"id":"7688352674999176254"}),
        |_, _| {
            let data = json!({"loaderData":{"detail_page":{"isSuccess":true,"seriesDetail":{
                "series_id":"7688352674999176254","series_name":"短剧",
                "vid_list":["v1_AAAAAAAAAAAA","v1_BBBBBBBBBBBB"],"episode_cnt":2
            }}}});
            Ok(response(json!(format!(
                "<script>window._ROUTER_DATA = {data};</script>"
            ))))
        },
    )
    .unwrap();
    assert_eq!(result["number_of_episodes"], 2);
    assert_eq!(result["warnings"], json!([]));
}

#[test]
fn hongguo_search_excludes_related_recommendations_and_returns_only_title_matches() {
    let result = fixture_run(
        "hongguo",
        "search",
        json!({"keyword":"三体","page":2}),
        |url, _| {
            let parsed = Url::parse(url).unwrap();
            assert_eq!(parsed.path(), "/api/search/result");
            let params = parsed.query_pairs().collect::<BTreeMap<_, _>>();
            assert_eq!(params["query"], "三体");
            assert_eq!(params["page"], "2");
            let mut data: Value =
                serde_json::from_str(include_str!("../../tests/fixtures/hongguo_search.json"))
                    .unwrap();
            // A synopsis mentioning the keyword must not turn an unrelated title into a hit.
            data["searchList"][0]["video_data"]["series_intro"] = json!("三体相关科幻推荐");
            let duplicate = data["searchList"][1].clone();
            data["searchList"].as_array_mut().unwrap().push(duplicate);
            Ok(response(data))
        },
    )
    .unwrap();
    assert_eq!(result.as_array().unwrap().len(), 1);
    assert_eq!(result[0]["id"], "7677784480471321662");
    assert_eq!(result[0]["name"], "黑森林求生：只有我解锁三体科技");
}

#[test]
fn hongguo_no_title_matches_is_empty_and_upstream_rejection_is_an_error() {
    assert!(
        fixture_run(
            "hongguo",
            "search",
            json!({"keyword":"  ","page":1}),
            |_, _| panic!("empty keyword requested upstream")
        )
        .is_err()
    );
    let result = fixture_run(
        "hongguo",
        "search",
        json!({"keyword":"zzqkfnw839174noresult","page":1}),
        |_, _| {
            Ok(response(
                serde_json::from_str(include_str!("../../tests/fixtures/hongguo_search.json"))
                    .unwrap(),
            ))
        },
    )
    .unwrap();
    assert_eq!(result, json!([]));
    assert!(
        fixture_run(
            "hongguo",
            "search",
            json!({"keyword":"三体","page":1}),
            |_, _| Ok(response(
                json!({"code":"search_rejected","message":"Search is temporarily unavailable."})
            ))
        )
        .is_err()
    );
}

#[test]
fn mainland_search_parsers_return_ids_accepted_by_details() {
    let result = fixture_run("youku", "search", json!({"keyword":"测试","page":1}), |_,_| Ok(response(json!(r#"<div class="h5-show-card-wrapper"><a data-spm="dplaybutton" href="https://v.youku.com/v_nextstage/id_abc123.html"></a><div class="show-name">测试</div><div style="background-image:url(https://images.example/1.jpg)"></div></div>"#)))).unwrap();
    assert!(
        result[0]["id"]
            .as_str()
            .unwrap()
            .ends_with("id_abc123.html")
    );
    let result = fixture_run("iqiyi", "search", json!({"keyword":"测试","page":1}), |_,_| Ok(response(json!({"code":0,"data":{"templates":[{"albumInfo":{"siteId":"iqiyi","qipuId":123,"pageUrl":"https://www.iqiyi.com/v_abc.html","title":"测试","img":"//images.example/1.jpg"}}]}})))).unwrap();
    assert_eq!(result[0]["id"], "123");
    let result = fixture_run("mgtv", "search", json!({"keyword":"测试","page":1}), |_,_| Ok(response(json!({"code":200,"data":{"contents":[{"type":"media","data":[{"title":"测试","url":"/b/123/456.html","img":"https://images.example/1.jpg"}]}]}})))).unwrap();
    assert_eq!(result[0]["id"], "123/456");
    let result = fixture_run("qq", "search", json!({"keyword":"测试","page":2}), |_,options| {
        assert_eq!(options.method.as_deref(), Some("POST"));
        assert_eq!(serde_json::from_str::<Value>(options.body.as_ref().unwrap()).unwrap()["pagenum"], 1);
        Ok(response(json!({"data":{"errcode":0,"normalList":{"itemList":[{"doc":{"id":"abc123"},"videoInfo":{"title":"测试","imgUrl":"https://images.example/1.jpg"}}]}}})))
    }).unwrap();
    assert_eq!(result[0]["id"], "abc123");
}

#[test]
fn iqiyi_details_check_identity_and_complete_episode_sequence() {
    let result = fixture_run("iqiyi", "details", json!({"id":"123"}), |url,_| {
        assert!(url.contains("sign="));
        Ok(response(json!({"status_code":0,"data":{"base_data":{"qipu_id":"123","title":"测试","total_episode":2,"image_url":"https://images.example/1.jpg"},"template":{"tabs":[{"blocks":[{"bk_id":"selector_bk","data":{"videos":[{"qipu_id":"456","album_order":1,"title":"第一集"},{"qipu_id":"457","album_order":2,"title":"第二集"}]}}]}]}}})))
    }).unwrap();
    assert_eq!(result["id"], "123");
    assert_eq!(result["seasons"][0]["episodes"][0]["name"], "第一集");
    assert_eq!(result["seasons"][0]["episodes"][1]["episode_number"], 2);
    assert!(
        fixture_run("iqiyi", "details", json!({"id":"123"}), |_, _| Ok(
            response(json!({"data":{"base_data":{"qipu_id":"999","title":"Wrong"}}}))
        ))
        .is_err()
    );
}

#[test]
fn mgtv_details_retain_catalogue_validation() {
    let result = fixture_run("mgtv", "details", json!({"id":"123/456"}), |_,_| Ok(response(json!({"code":200,"data":{"info":{"title":"测试","desc":"剧情"},"total_page":1,"current_page":1,"count":2,"list":[{"video_id":"456","clip_id":"123","url":"/b/123/456.html","isIntact":"1","isnew":"0","t1":"1","t3":"第一集"},{"video_id":"457","clip_id":"123","url":"/b/123/457.html","isIntact":"1","isnew":"0","t1":"2","t3":"第二集"}]}})))).unwrap();
    assert_eq!(
        result["seasons"][0]["episodes"].as_array().unwrap().len(),
        2
    );
    assert_eq!(result["seasons"][0]["episodes"][0]["name"], "第一集");
}

#[test]
fn youku_details_refresh_tokens_and_validate_mtop_catalogue() {
    let mut count = 0;
    let result = fixture_run(
        "youku",
        "details",
        json!({"id":"abc123"}),
        move |_, options| {
            count += 1;
            if count == 1 {
                return Ok(
                    json!({"text":"{\"ret\":[\"FAIL_SYS_TOKEN_EMPTY::expired\"]}","headers":[["set-cookie","_m_h5_tk=token_123; Path=/"]]}),
                );
            }
            assert!(options.headers["Cookie"].contains("_m_h5_tk=token_123"));
            let payload = json!({"ret":["SUCCESS::ok"],"data":{"2019030100":{"success":true,"data":{"type":10001,"data":{"extra":{"showId":"abc123","showName":"测试","showImgV":"https://images.example/1.jpg"}},"nodes":[{"type":10013,"nodes":[{"data":{"episodeInfo":{"isZp":true},"videoType":"正片","action":{"type":"JUMP_TO_VIDEO","value":"Xabc123","extra":{"showId":"abc123"}},"stage":1,"title":"第一集"}}]}]}}}});
            Ok(response(payload))
        },
    );
    assert!(result.is_ok(), "{result:?}");
    assert_eq!(
        result.unwrap()["seasons"][0]["episodes"][0]["name"],
        "第一集"
    );
}

#[test]
fn youku_mobile_search_links_and_missing_catalogue_keep_metadata() {
    let result = fixture_run("youku", "search", json!({"keyword":"测试","page":1}), |_,_| {
        Ok(response(json!(r#"<div class="h5-show-card-wrapper"><a data-spm="dplaybutton" href="https://m.youku.com/alipay_video/id_abc123.html"></a><div class="show-name">测试</div></div>"#)))
    }).unwrap();
    assert_eq!(result[0]["id"], "abc123");
    let result = fixture_run("youku", "details", json!({"id":"abc123"}), |_,_| {
        Ok(response(json!({"ret":["SUCCESS::ok"],"data":{"2019030100":{"success":true,"data":{"type":10001,"data":{"extra":{"showId":"abc123","showName":"未上映影片"}},"nodes":[]}}}})))
    }).unwrap();
    assert_eq!(result["name"], "未上映影片");
    assert_eq!(result["seasons"], json!([]));
    assert_eq!(result["warnings"].as_array().unwrap().len(), 1);
}

#[test]
fn upcoming_qq_details_do_not_invent_episodes() {
    let result = fixture_run("qq", "details", json!({"id":"abc123"}), |_,_| {
        Ok(response(json!({"ret":0,"data":{"CardList":[{"type":"pc_introduction","params":{"title":"未上映影片","holly_online_time":"敬请期待"}},{"type":"pc_web_episode_list","params":{},"children_list":{}}]}})))
    }).unwrap();
    assert_eq!(result["name"], "未上映影片");
    assert_eq!(result["seasons"], json!([]));
}

#[test]
fn qq_details_preserve_episode_filters() {
    let result = fixture_run("qq", "details", json!({"id":"abc123"}), |_,_| Ok(response(json!({"ret":0,"data":{"CardList":[{"type":"pc_introduction","params":{"title":"测试","new_pic_vt":"https://images.example/1.jpg"}},{"type":"pc_web_episode_list","params":{},"children_list":{"list":{"cards":[{"params":{"is_trailer":"0","title":"1","duration":"1200","vid":"episode1","play_title":"第一集","cid":"abc123"}},{"params":{"is_trailer":"1","title":"2","vid":"trailer"}}]}}}]}})))).unwrap();
    assert_eq!(
        result["seasons"][0]["episodes"].as_array().unwrap().len(),
        1
    );
    assert_eq!(result["seasons"][0]["episodes"][0]["name"], "第一集");
}

#[test]
fn every_adult_adapter_searches_and_fetches_details_with_shared_schema() {
    let fixtures: Value =
        serde_json::from_str(include_str!("../../tests/fixtures/adult_search.json")).unwrap();
    for fixture in fixtures.as_array().unwrap() {
        let id = fixture["source"].as_str().unwrap();
        let html = fixture["html"].clone();
        let result = if id == "javlibrary" {
            javlibrary::fixture_page_run(
                "search",
                json!({"keyword":"ABP-123","page":1}),
                "https://www.javlibrary.com/cn/vl_searchbyid.php?keyword=ABP-123&page=1",
                html.as_str().unwrap(),
            )
        } else {
            fixture_run(
                id,
                "search",
                json!({"keyword":"ABP-123","page":1}),
                move |url, _| {
                    assert!(url.contains("ABP-123"), "search keyword was not forwarded");
                    Ok(response(html.clone()))
                },
            )
        }
        .unwrap_or_else(|e| panic!("{id}: {e:#}"));
        assert_eq!(result.as_array().unwrap().len(), 1, "{id}");
        assert_eq!(result[0]["source"], id);
        assert_eq!(result[0]["adult"], true);
        assert_eq!(result[0]["title"], "Sample movie");
        assert_eq!(result[0]["poster_path"], "https://images.example/1.jpg");
        assert_eq!(result[0]["vote_average"], Value::Null);
        assert_eq!(result[0]["release_date"], Value::Null);
        assert!(["movie", "video"].contains(&result[0]["media_type"].as_str().unwrap()));
        let media_id = result[0]["id"].clone();
        let homepage = result[0]["homepage"].clone();
        let media_type = result[0]["media_type"].clone();
        let expected_url = homepage.as_str().unwrap().to_owned();
        let detail_html = r#"<html><meta property="og:title" content="Sample movie"><meta property="og:image" content="https://images.example/1.jpg"><meta name="description" content="Sample description"><h1>Sample movie</h1><div class="cast"><a>Sample performer</a></div><script type="application/ld+json">{"@type":"VideoObject","name":"Sample movie","uploadDate":"2026-01-01"}</script></html>"#;
        let result = if id == "javlibrary" {
            javlibrary::fixture_page_run(
                "details",
                json!({"id":media_id}),
                &expected_url,
                detail_html,
            )
        } else {
            fixture_run(id, "details", json!({"id":media_id}), move |url, _| {
                assert_eq!(url, expected_url);
                Ok(response(json!(detail_html)))
            })
        }
        .unwrap_or_else(|e| panic!("{id}: {e:#}"));
        assert_eq!(result["id"], media_id);
        assert_eq!(result["homepage"], homepage);
        assert_eq!(result["media_type"], media_type);
        assert_eq!(result["title"], "Sample movie");
        assert_eq!(result["adult"], true);
        assert_eq!(result["release_date"], "2026-01-01");
        assert_eq!(result["source"], id);
        assert_eq!(result["overview"], "Sample description");
        assert_eq!(result["poster_path"], "https://images.example/1.jpg");
        assert_eq!(result["credits"]["cast"][0]["name"], "Sample performer");
        assert_eq!(result["credits"]["crew"], json!([]));
        assert_eq!(result["genres"], json!([]));
        assert_eq!(result["runtime"], Value::Null);
        assert!(result.get("url").is_none());
        assert!(result.get("actors").is_none());
        assert!(
            fixture_run(
                id,
                "details",
                json!({"id":"https://127.0.0.1/"}),
                |_, _| panic!("invalid URL reached host")
            )
            .is_err()
        );
    }
}

#[test]
fn upstream_errors_and_markup_changes_are_not_empty_successes() {
    assert!(
        fixture_run(
            "bilibili",
            "search",
            json!({"keyword":"sample","page":1}),
            |_, _| Ok(response(json!({"code":-412,"message":"request blocked"})))
        )
        .is_err()
    );
    for html in [
        "<title>Just a moment</title>",
        "<title>Unexpected markup</title>",
    ] {
        assert!(
            fixture_run(
                "javbus",
                "search",
                json!({"keyword":"sample","page":1}),
                move |_, _| Ok(response(json!(html)))
            )
            .is_err()
        );
    }
    let result = fixture_run(
        "javbus",
        "search",
        json!({"keyword":"sample","page":1}),
        |_, _| Ok(response(json!("<h1>No results</h1>"))),
    )
    .unwrap();
    assert_eq!(result, json!([]));
}

#[test]
fn clearance_credentials_are_replayed_on_fetch() {
    use crate::clearance::{ClearanceCookie, ClearanceStore, Credentials};
    let source = r#"import { http } from "@media/core";
export const manifest={id:'fixture',name:'Fixture',version:'1',category:'video',domains:['example.com']};
export function search(){return [];}
export async function details(){const text=await http({}, 'https://example.com/movie/1'); return {id:'1',media_type:'movie',title:text,homepage:'https://example.com/movie/1'};}"#;
    let script = Script {
        manifest: inspect(source, Duration::from_secs(2)).unwrap(),
        source: source.into(),
    };
    let store = Arc::new(ClearanceStore::new("http://127.0.0.1:8000", "", "sandbox-1").unwrap());
    store.seed(
        &Url::parse("https://example.com/").unwrap(),
        Credentials {
            host: String::new(),
            user_agent: "Browser/9.0".into(),
            cookies: vec![ClearanceCookie {
                name: "cf_clearance".into(),
                value: "token".into(),
                domain: ".example.com".into(),
                path: "/".into(),
                secure: true,
                expires: 0.0,
            }],
        },
    );
    FETCH.with(|mock| {
        *mock.borrow_mut() = Some(Box::new(|_, options| {
            assert_eq!(
                options.headers.get("Cookie").map(String::as_str),
                Some("cf_clearance=token")
            );
            assert_eq!(
                options.headers.get("User-Agent").map(String::as_str),
                Some("Browser/9.0")
            );
            Ok(response(json!("Sample")))
        }))
    });
    let result = run_with_context(
        &script,
        "details",
        json!({}),
        Duration::from_secs(2),
        RunServices {
            clearance: Some(store),
            ..RunServices::default()
        },
    );
    FETCH.with(|mock| *mock.borrow_mut() = None);
    assert!(result.is_ok(), "{result:?}");
}

#[test]
fn cookie_file_is_replayed_and_exposed_to_scripts() {
    let source = r#"import { http, cookies_for } from "@media/core";
export const manifest={id:'fixture',name:'Fixture',version:'1',category:'video',domains:['www.javlibrary.com']};
export function search(){return [];}
export async function details(){await http({}, 'https://www.javlibrary.com/cn/vl_searchbyid.php'); const header=cookies_for('https://www.javlibrary.com/cn/')||'none'; return {id:'1',media_type:'movie',title:header,homepage:'https://www.javlibrary.com/cn/1.html'};}"#;
    let script = Script {
        manifest: inspect(source, Duration::from_secs(2)).unwrap(),
        source: source.into(),
    };
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("cookies.json");
    std::fs::write(
        &path,
        r#"{"url":"https://www.javlibrary.com/cn/","cookies":[
            {"name":"dm","value":"javlibrary","domain":".javlibrary.com","path":"/","expires":0,"secure":false},
            {"name":"timezone","value":"0","domain":"www.javlibrary.com","path":"/","expires":0},
            {"name":"cf_clearance","value":"token","domain":".javlibrary.com","path":"/","expires":0,"secure":true}
        ],"headers":{"User-Agent":"Browser/9.0"}}"#,
    )
    .unwrap();
    let jar = Arc::new(crate::clearance::CookieJar::load(&path).unwrap());
    FETCH.with(|mock| {
        *mock.borrow_mut() = Some(Box::new(|_, options| {
            assert_eq!(
                options.headers.get("Cookie").map(String::as_str),
                Some("dm=javlibrary; timezone=0; cf_clearance=token")
            );
            assert_eq!(
                options.headers.get("User-Agent").map(String::as_str),
                Some("Browser/9.0")
            );
            Ok(response(json!("Sample")))
        }))
    });
    let result = run_with_context(
        &script,
        "details",
        json!({}),
        Duration::from_secs(2),
        RunServices {
            cookies: Some(jar),
            ..RunServices::default()
        },
    );
    FETCH.with(|mock| *mock.borrow_mut() = None);
    let result = result.unwrap();
    assert_eq!(
        result["title"],
        "dm=javlibrary; timezone=0; cf_clearance=token"
    );
}
