use super::*;

const SCENE_URL: &str = "https://ifeelmyself.com/public/main.php?page=view&id=23922";
const COVER_URL: &str = "https://ifeelmyself.com/23922/f16642-15vg.jpg";
const PLAYER_URL: &str = "https://ifeelmyself.com/public/main.php?page=flash_player&out=bkg&media_id=23922&artist_id=f16642";

// A scene table with an `entryHeading` (title + performer), a datestamp, a
// description, a CDN cover that carries the media/artist ids, and two tags.
const SCENE_PAGE: &str = r##"<html><body>
<table class="ppss-scene" data-scene-id="23922">
<tr><td>
<div class="entryHeading">
  <a href="/public/main.php?page=view&id=23922">Sample Scene Title</a>
  <a href="/public/main.php?page=model&artist_id=f16642">Jane_Doe</a>
</div>
<span class="blog-title-right">15 Jan 2020</span>
<img src="https://bcdn.ifeelmyself.com/23922/f16642-15vg.jpg">
<span class="tags-list-item-tag">Tag One</span>
<span class="tags-list-item-tag">Tag Two</span>
</td></tr>
<tr><td class="blog_wide_new_text">Scene details here.</td></tr>
</table>
</body></html>"##;

// Search listing: one valid scene, a duplicate `data-scene-id`, a photo-preview
// row (skipped), and a row without a resolvable id (dropped).
const SEARCH_PAGE: &str = r##"<html><body>
<table class="ppss-scene" data-scene-id="23922">
<tr><td>
<div class="entryHeading"><a href="/x">Scene One</a><a href="/m?artist_id=f16642">Jane_Doe</a></div>
<span class="blog-title-right">15 Jan 2020</span>
<img src="https://bcdn.ifeelmyself.com/23922/f16642-15vg.jpg">
</td></tr>
</table>
<table class="ppss-scene" data-scene-id="23922">
<tr><td>
<div class="entryHeading"><a href="/y">Duplicate</a></div>
<img src="https://bcdn.ifeelmyself.com/23922/f16642-15vg.jpg">
</td></tr>
</table>
<table class="ppss-scene" data-scene-id="11111">
<tr><td>
<div class="entryHeading"><a href="/z">Photo Row</a></div>
<img class="blog-photo-preview" src="https://bcdn.ifeelmyself.com/11111/f22222-1vg.jpg">
</td></tr>
</table>
<table class="ppss-scene">
<tr><td>
<div class="entryHeading"><a href="/w">No Id Row</a></div>
</td></tr>
</table>
</body></html>"##;

const PERFORMER_PAGE: &str = r##"<html><body>
<div class="entryHeading"><a href="/public/main.php?page=view&id=1">Scene</a><a href="/public/main.php?page=model&artist_id=f16642">Jane_Doe</a></div>
<div class="entryHeading"><a href="/x">Scene Two</a><a href="/public/main.php?page=model&artist_id=f16642">Jane_Doe</a></div>
<div class="entryHeading"><a href="/y">Scene Three</a><a href="/public/main.php?page=model&artist_id=m23922">John_Doe</a></div>
</body></html>"##;

const EMPTY_PAGE: &str = r##"<html><body><div>not a scene</div></body></html>"##;

#[test]
fn ifeelmyself_url_maps_scene() {
    let result = fixture_run(
        "stash_ifeelmyself",
        "media.url",
        json!({"url": SCENE_URL}),
        |url, _| {
            assert_eq!(url, SCENE_URL);
            Ok(response(json!(SCENE_PAGE)))
        },
    )
    .unwrap();
    assert_eq!(result["source"], "stash_ifeelmyself");
    assert_eq!(result["adult"], true);
    assert_eq!(result["id"], PLAYER_URL);
    assert_eq!(result["homepage"], SCENE_URL);
    assert_eq!(result["title"], "Sample Scene Title");
    assert_eq!(result["release_date"], "2020-01-15");
    assert_eq!(result["overview"], "Scene details here.");
    assert_eq!(
        result["poster_path"],
        "https://bcdn.ifeelmyself.com/23922/f16642-15vg.jpg"
    );
    assert_eq!(result["production_companies"][0]["name"], "I Feel Myself");
    assert_eq!(result["genres"].as_array().unwrap().len(), 2);
    assert_eq!(result["genres"][0]["name"], "Tag One");
    assert_eq!(result["genres"][1]["name"], "Tag Two");
    assert_eq!(result["credits"]["cast"][0]["name"], "Jane Doe");
}

#[test]
fn ifeelmyself_url_rewrites_cover_url() {
    let result = fixture_run(
        "stash_ifeelmyself",
        "media.url",
        json!({"url": COVER_URL}),
        |url, _| {
            assert_eq!(url, PLAYER_URL);
            Ok(response(json!(SCENE_PAGE)))
        },
    )
    .unwrap();
    assert_eq!(result["id"], PLAYER_URL);
    assert_eq!(result["title"], "Sample Scene Title");
}

#[test]
fn ifeelmyself_search_maps_and_dedupes() {
    let result = fixture_run(
        "stash_ifeelmyself",
        "media.search",
        json!({"keyword": "jane"}),
        |url, _| {
            assert!(url.contains("page=quick_search"));
            assert!(url.contains("keyword=jane"));
            Ok(response(json!(SEARCH_PAGE)))
        },
    )
    .unwrap();
    let rows = result.as_array().unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["id"], PLAYER_URL);
    assert_eq!(rows[0]["title"], "Scene One");
    assert_eq!(rows[0]["release_date"], "2020-01-15");
    assert_eq!(
        rows[0]["poster_path"],
        "https://bcdn.ifeelmyself.com/23922/f16642-15vg.jpg"
    );
}

#[test]
fn ifeelmyself_fragment_resolves_file_id() {
    let result = fixture_run(
        "stash_ifeelmyself",
        "media.fragment",
        json!({"filename": "scene_f16642-15.mp4"}),
        |url, _| {
            assert!(url.contains("page=quick_search"));
            assert!(url.contains("keyword=f16642"));
            assert!(url.contains("offset=0"));
            Ok(response(json!(SCENE_PAGE)))
        },
    )
    .unwrap();
    assert_eq!(result["id"], PLAYER_URL);
    assert_eq!(result["title"], "Sample Scene Title");
    assert_eq!(result["credits"]["cast"][0]["name"], "Jane Doe");
}

#[test]
fn ifeelmyself_fragment_without_code_errors() {
    let result = fixture_run(
        "stash_ifeelmyself",
        "media.fragment",
        json!({"filename": "no-code-here.mp4"}),
        |_, _| panic!("no fetch expected without a file id"),
    );
    assert!(result.is_err());
}

#[test]
fn ifeelmyself_performer_search_maps() {
    let result = fixture_run(
        "stash_ifeelmyself",
        "performer.search",
        json!({"keyword": "doe"}),
        |url, _| {
            assert!(url.contains("page=quick_search"));
            assert!(url.contains("keyword=doe"));
            Ok(response(json!(PERFORMER_PAGE)))
        },
    )
    .unwrap();
    let rows = result.as_array().unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0]["name"], "Jane Doe");
    assert_eq!(rows[0]["gender"], "female");
    assert_eq!(
        rows[0]["image"],
        "https://bcdn.ifeelmyself.com/artists/f16642.jpg"
    );
    assert_eq!(rows[1]["name"], "John Doe");
    assert_eq!(rows[1]["gender"], "male");
}

#[test]
fn ifeelmyself_url_missing_scene_errors() {
    let result = fixture_run(
        "stash_ifeelmyself",
        "media.url",
        json!({"url": SCENE_URL}),
        |_, _| Ok(response(json!(EMPTY_PAGE))),
    );
    assert!(result.is_err());
}

#[test]
fn ifeelmyself_rejects_foreign_host() {
    let result = fixture_run(
        "stash_ifeelmyself",
        "media.url",
        json!({"url": "https://example.com/23922/f16642-15vg.jpg"}),
        |_, _| panic!("no fetch expected for a foreign host"),
    );
    assert!(result.is_err());
}
