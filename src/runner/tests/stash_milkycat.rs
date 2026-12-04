use super::*;

const SCENE_URL: &str = "https://www.milky-cat.com/movie/indexe.php?dmc36";
const COVER_URL: &str = "https://www.milky-cat.com/movie/parts/package/dmc36f.jpg";

// A store notice paragraph (filtered by the text rule), a help-link paragraph and a
// Chinese paragraph (both excluded by the XPath rule), plus a <br>-broken block.
const SCENE_PAGE: &str = r##"<html><body>
<p class="title_p">DMC-36 Sample Title</p>
<div class="product_2"><table>
<tr><td>title No：</td><td>dmc36</td></tr>
<tr><td>update</td><td>2019.5.7</td></tr>
<tr><td>total time</td><td>120 min</td></tr>
<tr><td>category</td><td>Sample Cat</td></tr>
<tr><td>single cell</td></tr>
</table></div>
<p class="main_p">First block line one<br>First block line two</p>
<p class="main_p"><a href="?help">store help</a> hidden notice</p>
<p class="main_p d_cn">中文段落</p>
<p class="main_p">We re-encode this release</p>
<a class="jacket" href="https://www.milky-cat.com/movie/parts/package/dmc36f.jpg">cover</a>
</body></html>"##;

const LISTING_PAGE: &str = r##"<html><body>
<div class="MCtitle"><a class="title_link" href="https://www.milky-cat.com/movie/indexe.php?dmc36"><p class="title_name">DMC-36 Sample Title</p><img src="https://www.milky-cat.com/movie/parts/cover/dmc36s.jpg"></a></div>
</body></html>"##;

fn reply(value: Value, status: u16) -> Value {
    let text = if let Some(text) = value.as_str() {
        text.into()
    } else {
        value.to_string()
    };
    json!({ "text": text, "headers": [], "status": status })
}

#[test]
fn milkycat_scene_url_maps_table_and_cover() {
    let result = fixture_run(
        "stash_milkycat",
        "media.url",
        json!({"url": SCENE_URL}),
        |url, options| {
            if options.method.as_deref() == Some("HEAD") {
                assert_eq!(url, COVER_URL);
                return Ok(reply(json!(""), 200));
            }
            assert_eq!(url, SCENE_URL);
            Ok(response(json!(SCENE_PAGE)))
        },
    )
    .unwrap();
    assert_eq!(result["source"], "stash_milkycat");
    assert_eq!(result["adult"], true);
    assert_eq!(result["id"], SCENE_URL);
    assert_eq!(result["title"], "DMC-36 Sample Title");
    assert_eq!(result["catalog_number"], "dmc36");
    assert_eq!(result["release_date"], "2019-05-07");
    assert_eq!(result["runtime"], 7200);
    assert_eq!(
        result["overview"],
        "First block line one First block line two"
    );
    assert_eq!(result["poster_path"], COVER_URL);
    assert_eq!(result["homepage"], SCENE_URL);
    assert_eq!(result["genres"][0]["name"], "Sample Cat");
    assert_eq!(result["production_companies"][0]["name"], "Milky-Cat");
    assert_eq!(result["credits"]["cast"].as_array().unwrap().len(), 0);
}

#[test]
fn milkycat_scene_without_title_is_an_error() {
    let result = fixture_run(
        "stash_milkycat",
        "media.url",
        json!({"url": SCENE_URL}),
        |_, _| Ok(response(json!("<html><body>no title</body></html>"))),
    );
    assert!(result.is_err());
}

#[test]
fn milkycat_search_returns_summaries() {
    let result = fixture_run(
        "stash_milkycat",
        "media.search",
        json!({"keyword": "sample"}),
        |url, _| {
            assert_eq!(url, "https://www.milky-cat.com/movie/indexe.php?q=sample");
            Ok(response(json!(LISTING_PAGE)))
        },
    )
    .unwrap();
    let rows = result.as_array().unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["title"], "DMC-36 Sample Title");
    assert_eq!(
        rows[0]["homepage"],
        "https://www.milky-cat.com/movie/indexe.php?dmc36"
    );
    assert_eq!(
        rows[0]["poster_path"],
        "https://www.milky-cat.com/movie/parts/cover/dmc36s.jpg"
    );
}

#[test]
fn milkycat_fragment_searches_by_filename_code() {
    let result = fixture_run(
        "stash_milkycat",
        "media.fragment",
        json!({"filename": "dmc36f.mp4", "title": ""}),
        |url, options| {
            if options.method.as_deref() == Some("HEAD") {
                assert_eq!(url, COVER_URL);
                return Ok(reply(json!(""), 200));
            }
            if url == "https://www.milky-cat.com/movie/indexe.php?q=DMC-36" {
                return Ok(response(json!(LISTING_PAGE)));
            }
            assert_eq!(url, SCENE_URL);
            Ok(response(json!(SCENE_PAGE)))
        },
    )
    .unwrap();
    assert_eq!(result["title"], "DMC-36 Sample Title");
    assert_eq!(result["catalog_number"], "dmc36");
    assert_eq!(result["release_date"], "2019-05-07");
}

#[test]
fn milkycat_fragment_without_code_is_an_error() {
    let result = fixture_run(
        "stash_milkycat",
        "media.fragment",
        json!({"filename": "movie.mp4", "title": "No Code Here"}),
        |_, _| panic!("no fetch expected without a code"),
    );
    assert!(result.is_err());
}

#[test]
fn milkycat_rejects_foreign_host() {
    let result = fixture_run(
        "stash_milkycat",
        "media.url",
        json!({"url": "https://example.com/movie/indexe.php?dmc36"}),
        |_, _| panic!("no fetch expected for a foreign host"),
    );
    assert!(result.is_err());
}
