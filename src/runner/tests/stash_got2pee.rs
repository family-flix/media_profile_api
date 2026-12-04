use super::*;

const SCENE_URL: &str = "https://got2pee.com/videos/1/sample";

const SCENE_MARKUP: &str = r##"
<h1>Sample Scene</h1>
<div class="video-trailer"><img src="/images/cover.jpg"></div>
<div class="movie-description">First para. <a href="#">See more</a>Second para.</div>
<div class="movie-data"><strong>Duration:</strong> 01' 27''</div>
<span class="tags-list"><a href="#">#piss</a><a href="#">#outdoor</a></span>
"##;

// The upstream relative-video listing is a fixed absolute XPath. This builds a page
// whose markup matches that path so the date walk can be exercised.
fn listing_body(link: &str, date: &str) -> String {
    let filler = "<div></div>".repeat(11);
    format!(
        r#"<div></div><div></div><div>
  <div>
    <div></div>
    <div>{filler}
      <div>
        <section>
          <div>
            <div>
              <div>
                <div>
                  <div><a href="{link}">t</a></div>
                  <div><span>ignored</span><span>{date}</span></div>
                </div>
              </div>
            </div>
          </div>
        </section>
      </div>
    </div>
  </div>
</div>"#
    )
}

fn page_with(scene: &str, listing: &str) -> Value {
    json!(format!("<html><body>{listing}{scene}</body></html>"))
}

#[test]
fn got2pee_scene_url_maps_details_and_related_date() {
    let related_url = "https://got2pee.com/videos/2/related";
    let main = page_with(SCENE_MARKUP, &listing_body(related_url, "ignored"));
    let related = json!(format!(
        "<html><body>{}</body></html>",
        listing_body(SCENE_URL, "Oct 9, 2017")
    ));
    let result = fixture_run(
        "stash_got2pee",
        "media.url",
        json!({"url": SCENE_URL}),
        move |url, _| match url {
            u if u == SCENE_URL => Ok(response(main.clone())),
            u if u == related_url => Ok(response(related.clone())),
            other => panic!("unexpected fetch: {other}"),
        },
    )
    .unwrap();
    assert_eq!(result["source"], "stash_got2pee");
    assert_eq!(result["adult"], true);
    assert_eq!(result["title"], "Sample Scene");
    assert_eq!(result["overview"], "First para. Second para.");
    assert_eq!(
        result["poster_path"],
        "https://got2pee.com/images/cover.jpg"
    );
    assert_eq!(result["runtime"], 87);
    assert_eq!(result["release_date"], "2017-10-09");
    assert_eq!(result["production_companies"][0]["name"], "Got2Pee");
    let genres: Vec<_> = result["genres"]
        .as_array()
        .unwrap()
        .iter()
        .map(|g| g["name"].as_str().unwrap())
        .collect();
    assert_eq!(genres, ["piss", "outdoor"]);
    assert!(result["credits"]["cast"].as_array().unwrap().is_empty());
}

#[test]
fn got2pee_scene_without_related_listing_omits_date() {
    let main = page_with(SCENE_MARKUP, "");
    let result = fixture_run(
        "stash_got2pee",
        "media.url",
        json!({"url": SCENE_URL}),
        move |url, _| {
            assert_eq!(url, SCENE_URL);
            Ok(response(main.clone()))
        },
    )
    .unwrap();
    assert_eq!(result["title"], "Sample Scene");
    assert_eq!(result["release_date"], Value::Null);
    assert_eq!(result["runtime"], 87);
}

#[test]
fn got2pee_without_a_title_is_an_error() {
    let result = fixture_run(
        "stash_got2pee",
        "media.url",
        json!({"url": SCENE_URL}),
        |_, _| Ok(response(json!("<html><body></body></html>"))),
    );
    assert!(result.is_err());
}

#[test]
fn got2pee_rejects_foreign_host() {
    let result = fixture_run(
        "stash_got2pee",
        "media.url",
        json!({"url": "https://example.com/videos/1/x"}),
        |_, _| panic!("no fetch expected for a foreign host"),
    );
    assert!(result.is_err());
}
