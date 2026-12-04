use super::*;

const PUBLIC_URL: &str = "https://www.tokyo-hot.com/product/pub123";
const MY_URL: &str = "https://my.tokyo-hot.com/product/abc999";
const MODEL_URL: &str = "https://my.tokyo-hot.com/cast/1";
const SEARCH_URL_N: &str = "https://my.tokyo-hot.com/product/?q=n1234";
const SEARCH_URL_9999: &str = "https://my.tokyo-hot.com/product/?q=n9999";

// Public tokyo-hot.com/product page (declarative sceneByURL structure). No "Tags"
// dt, so the date selector resolves to dd[5].
const PUBLIC_PAGE: &str = r##"<html><body>
<div class="pagetitle"><h2>Public Sample Title</h2></div>
<div class="sentence">A &amp; B description</div>
<div class="infowrapper"><dl class="info">
<dt>Actress</dt><dd><a href="/cast/1">Asami</a></dd>
<dt>Genre</dt><dd>Sample Genre</dd>
<dt>Label</dt><dd>LabelX</dd>
<dt>Vendor</dt><dd>VendorX</dd>
<dt>Release</dt><dd>2023/04/05</dd>
</dl></div>
<ul><li class="package"><a href="/package/p1.jpg">cover</a></li></ul>
</body></html>"##;

// Same structure but with a "Tags" dt present, so the date shifts to dd[6].
const PUBLIC_TAGS_PAGE: &str = r##"<html><body>
<div class="pagetitle"><h2>Tagged Title</h2></div>
<div class="sentence">Tagged description</div>
<div class="infowrapper"><dl class="info">
<dt>Actress</dt><dd><a href="/cast/1">Asami</a></dd>
<dt>Genre</dt><dd>G</dd>
<dt>Label</dt><dd>L</dd>
<dt>Vendor</dt><dd>V</dd>
<dt>Tags</dt><dd>Tag DD</dd>
<dt>Release</dt><dd>2020/01/02</dd>
</dl></div>
</body></html>"##;

// my.tokyo-hot.com product page (Python ScenePage structure).
const MY_PAGE: &str = r##"<html><body>
<div class="pagetitle">My Page Title</div>
<div class="infowrapper">
<a href="/cast/1">Asami Link</a>
<a href="/vendor/9">StudioVendor</a>
<a href="/search?type=play&id=1">TagPlay1</a>
<a href="/search?type=play&id=2">TagPlay2</a>
<dl><dd>2021/12/13</dd></dl>
<video poster="https://cdn.example.com/poster/my123.jpg"></video>
</div>
<div class="sentence">My &quot;quoted&quot; description</div>
</body></html>"##;

const MODEL_PAGE: &str = r##"<html><body>
<div class="pagetitle mb0">Asami Model</div>
<div id="profile"><img src="/img/asami.jpg"></div>
</body></html>"##;

const SEARCH_HIT: &str =
    r##"<html><body><a class="rm" href="/product/abc999">result</a></body></html>"##;
const SEARCH_MISS: &str = r##"<html><body><p>no results</p></body></html>"##;

#[test]
fn tokyohot_public_url_maps_scene() {
    let result = fixture_run(
        "stash_tokyohot",
        "media.url",
        json!({"url": PUBLIC_URL}),
        |url, _| {
            assert_eq!(url, PUBLIC_URL);
            Ok(response(json!(PUBLIC_PAGE)))
        },
    )
    .unwrap();
    assert_eq!(result["source"], "stash_tokyohot");
    assert_eq!(result["adult"], true);
    assert_eq!(result["id"], "pub123");
    assert_eq!(result["title"], "Public Sample Title");
    assert_eq!(result["overview"], "A & B description");
    assert_eq!(result["release_date"], "2023-04-05");
    assert_eq!(
        result["poster_path"],
        "https://www.tokyo-hot.com/package/p1.jpg"
    );
    assert_eq!(result["homepage"], PUBLIC_URL);
    assert_eq!(result["credits"]["cast"][0]["name"], "Asami");
}

#[test]
fn tokyohot_public_url_date_offset_with_tags() {
    let result = fixture_run(
        "stash_tokyohot",
        "media.url",
        json!({"url": "https://tokyo-hot.com/product/tagged1"}),
        |_, _| Ok(response(json!(PUBLIC_TAGS_PAGE))),
    )
    .unwrap();
    assert_eq!(result["id"], "tagged1");
    assert_eq!(result["title"], "Tagged Title");
    assert_eq!(result["release_date"], "2020-01-02");
}

#[test]
fn tokyohot_my_url_maps_scene() {
    let result = fixture_run(
        "stash_tokyohot",
        "media.url",
        json!({"url": MY_URL}),
        |url, _| {
            if url == MODEL_URL {
                return Ok(response(json!(MODEL_PAGE)));
            }
            assert_eq!(url, MY_URL);
            Ok(response(json!(MY_PAGE)))
        },
    )
    .unwrap();
    assert_eq!(result["id"], "abc999");
    assert_eq!(result["title"], "My Page Title");
    assert_eq!(result["overview"], "My \"quoted\" description");
    assert_eq!(result["release_date"], "2021-12-13");
    assert_eq!(
        result["poster_path"],
        "https://cdn.example.com/poster/my123.jpg"
    );
    assert_eq!(result["production_companies"][0]["name"], "StudioVendor");
    assert_eq!(result["genres"].as_array().unwrap().len(), 2);
    assert_eq!(result["genres"][0]["name"], "TagPlay1");
    assert_eq!(result["credits"]["cast"][0]["name"], "Asami Model");
    assert_eq!(
        result["credits"]["cast"][0]["profile_path"],
        "https://my.tokyo-hot.com/img/asami.jpg"
    );
}

#[test]
fn tokyohot_fragment_resolves_scene() {
    let result = fixture_run(
        "stash_tokyohot",
        "media.fragment",
        json!({"title": "N1234 Sample Name"}),
        |url, _| match url {
            u if u == SEARCH_URL_N => Ok(response(json!(SEARCH_HIT))),
            u if u == MODEL_URL => Ok(response(json!(MODEL_PAGE))),
            u if u == MY_URL => Ok(response(json!(MY_PAGE))),
            other => panic!("unexpected fetch {other}"),
        },
    )
    .unwrap();
    assert_eq!(result["id"], "n1234");
    assert_eq!(result["catalog_number"], "n1234");
    assert_eq!(result["title"], "n1234 - My Page Title");
    assert_eq!(result["release_date"], "2021-12-13");
    assert_eq!(result["credits"]["cast"][0]["name"], "Asami Model");
}

#[test]
fn tokyohot_fragment_multipart_title() {
    let result = fixture_run(
        "stash_tokyohot",
        "media.fragment",
        json!({"title": "n1234_ab7"}),
        |url, _| match url {
            u if u == SEARCH_URL_N => Ok(response(json!(SEARCH_HIT))),
            u if u == MODEL_URL => Ok(response(json!(MODEL_PAGE))),
            u if u == MY_URL => Ok(response(json!(MY_PAGE))),
            other => panic!("unexpected fetch {other}"),
        },
    )
    .unwrap();
    assert_eq!(result["catalog_number"], "n1234");
    assert_eq!(result["title"], "n1234 - Part 7 - My Page Title");
}

#[test]
fn tokyohot_fragment_without_code_errors() {
    let result = fixture_run(
        "stash_tokyohot",
        "media.fragment",
        json!({"title": "No Code Here"}),
        |_, _| panic!("no fetch expected without a code"),
    );
    assert!(result.is_err());
}

#[test]
fn tokyohot_fragment_not_found_errors() {
    let result = fixture_run(
        "stash_tokyohot",
        "media.fragment",
        json!({"title": "n9999 whatever"}),
        |url, _| {
            assert_eq!(url, SEARCH_URL_9999);
            Ok(response(json!(SEARCH_MISS)))
        },
    );
    assert!(result.is_err());
}

#[test]
fn tokyohot_rejects_foreign_host() {
    let result = fixture_run(
        "stash_tokyohot",
        "media.url",
        json!({"url": "https://example.com/product/pub123"}),
        |_, _| panic!("no fetch expected for a foreign host"),
    );
    assert!(result.is_err());
}
