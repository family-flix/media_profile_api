use super::*;

const MC_PAGE: &str = r#"<html><head><title>Movie</title></head><body>
<div id="BodyContainer">
  <h4>DOMINIC7</h4>
  <video poster="/media/dominic7.jpg"></video>
  <div class="MovieBlurb"><div class="Right">Released 2020-05-14</div></div>
  <h4>HOW IT WENT DOWN</h4>
  <p>First paragraph.</p>
  <p>Second paragraph.</p>
</div>
</body></html>"#;

const MC_SEARCH: &str = r#"<html><body>
<div class="RecruitBox"><div class="RecruitBoxText">DOMINIC7 / BLOWJOB-FEET</div></div>
<div class="RecruitBox"><div class="RecruitBoxText">OTHER1 / SOMETHING</div></div>
</body></html>"#;

#[test]
fn militaryclassified_reads_slug_title_and_search_description() {
    let result = fixture_run(
        "stash_militaryclassified",
        "media.url",
        json!({"url": "https://militaryclassified.com/dt/classic/Movies/DOMINIC7.html"}),
        |url, _| {
            if url.contains("ClassicSearch.pl") {
                assert_eq!(
                    url,
                    "https://militaryclassified.com/dt/classic/ClassicSearch.pl?search=DOMINIC7"
                );
                return Ok(response(json!(MC_SEARCH)));
            }
            assert_eq!(
                url,
                "https://militaryclassified.com/dt/classic/Movies/DOMINIC7.html"
            );
            Ok(response(json!(MC_PAGE)))
        },
    )
    .unwrap();
    assert_eq!(result["title"], "Dominic 7: Blowjob Feet");
    assert_eq!(result["source"], "stash_militaryclassified");
    assert_eq!(result["adult"], true);
    assert_eq!(result["release_date"], "2020-05-14");
    // The item() helper flattens overview whitespace.
    assert_eq!(result["overview"], "First paragraph. Second paragraph.");
    assert_eq!(
        result["poster_path"],
        "https://militaryclassified.com/media/dominic7.jpg"
    );
    assert_eq!(
        result["production_companies"][0]["name"],
        "Military Classified"
    );
    assert_eq!(result["credits"]["cast"][0]["name"], "Dominic");
    assert_eq!(result["credits"]["crew"][0]["name"], "Rob Navarro");
    assert_eq!(result["credits"]["crew"][0]["job"], "Director");
}

#[test]
fn militaryclassified_handles_multi_performer_and_special_names() {
    let page = r#"<html><body><div id="BodyContainer">
      <h4>TJ-BOOKER2</h4>
      <video poster="/media/x.jpg"></video>
    </div></body></html>"#;
    let search = r#"<html><body>
      <div class="RecruitBox"><div class="RecruitBoxText">TJ-BOOKER2 / DIRTY-DEEDS</div></div>
    </body></html>"#;
    let result = fixture_run(
        "stash_militaryclassified",
        "media.url",
        json!({"url": "https://www.militaryclassified.com/dt/classic/Movies/TJ-BOOKER2.html"}),
        move |url, _| {
            if url.contains("ClassicSearch.pl") {
                return Ok(response(json!(search)));
            }
            Ok(response(json!(page)))
        },
    )
    .unwrap();
    assert_eq!(result["title"], "TJ & Booker: Dirty Deeds");
    let cast = result["credits"]["cast"].as_array().unwrap();
    assert_eq!(cast.len(), 2);
    assert_eq!(cast[0]["name"], "TJ");
    assert_eq!(cast[1]["name"], "Booker");
}

#[test]
fn militaryclassified_without_a_title_is_not_a_fake_success() {
    let result = fixture_run(
        "stash_militaryclassified",
        "media.url",
        json!({"url": "https://militaryclassified.com/dt/classic/Movies/EMPTY.html"}),
        |_, _| {
            Ok(response(json!(
                "<html><body><div id=\"BodyContainer\"></div></body></html>"
            )))
        },
    );
    assert!(result.is_err());
}

const VNA_PAGE: &str = r#"<html><head><title>Fallback</title></head><body>
<div class="customcontent">
  <h1>Sample Scene Title</h1>
  <h3>Jane Doe, John Smith</h3>
  <h4>Tag One, Tag Two</h4>
  <div class="customhcolor2">First line<br>Second line &amp; more</div>
  <div class="date-and-covers"><span class="date">July 9th 2021</span></div>
  <img src="/sd3.php?show=file&path=/x/thumb_1.jpg">
</div>
</body></html>"#;

#[test]
fn vnagirls_reads_content_studio_and_assets() {
    let result = fixture_run(
        "stash_vnagirls",
        "media.url",
        json!({"url": "https://sarajay.com/scene/1"}),
        |url, _| {
            assert_eq!(url, "https://sarajay.com/scene/1");
            Ok(response(json!(VNA_PAGE)))
        },
    )
    .unwrap();
    assert_eq!(result["title"], "Sample Scene Title");
    assert_eq!(result["source"], "stash_vnagirls");
    assert_eq!(result["adult"], true);
    assert_eq!(result["overview"], "First line Second line & more");
    assert_eq!(result["release_date"], "2021-07-09");
    assert_eq!(result["homepage"], "https://sarajay.com/scene/1");
    assert_eq!(
        result["poster_path"],
        "https://sarajay.com/sd3.php?show=file&path=/x/thumb_1.jpg"
    );
    assert_eq!(result["production_companies"][0]["name"], "Sara Jay");
    let cast = result["credits"]["cast"].as_array().unwrap();
    assert_eq!(cast.len(), 2);
    assert_eq!(cast[0]["name"], "Jane Doe");
    assert_eq!(cast[1]["name"], "John Smith");
    assert_eq!(result["genres"][0]["name"], "Tag One");
    assert_eq!(result["genres"][1]["name"], "Tag Two");
}

#[test]
fn vnagirls_handles_nested_headings_and_trailer_cover() {
    let page = r#"<html><body>
<div class="customcontent">
  <h1>Nested Title</h1>
  <h3>Jane Doe<h4>Tag One, Tag Two</h4></h3>
  <div class="customhcolor2">Body text<h4>Ignored</h4></div>
  <video id="trailer_ABC"></video>
</div>
</body></html>"#;
    let result = fixture_run(
        "stash_vnagirls",
        "media.url",
        json!({"url": "https://www.maxinex.com/scene/2"}),
        move |_, _| Ok(response(json!(page))),
    )
    .unwrap();
    // The nested <h4> is removed from the performers heading.
    let cast = result["credits"]["cast"].as_array().unwrap();
    assert_eq!(cast.len(), 1);
    assert_eq!(cast[0]["name"], "Jane Doe");
    assert_eq!(result["genres"][0]["name"], "Tag One");
    assert_eq!(result["genres"][1]["name"], "Tag Two");
    // The nested heading is stripped from the description too.
    assert_eq!(result["overview"], "Body text");
    // No inline image, so the trailer ID drives the cover path.
    assert_eq!(
        result["poster_path"],
        "https://www.maxinex.com/sd3.php?show=file&path=/videos/ABC/thumb_1.jpg"
    );
    // MaxineX has no parent; this model has no parent field either.
    assert_eq!(result["production_companies"][0]["name"], "MaxineX");
}

#[test]
fn vnagirls_without_content_is_not_a_fake_success() {
    let result = fixture_run(
        "stash_vnagirls",
        "media.url",
        json!({"url": "https://sarajay.com/empty"}),
        |_, _| {
            Ok(response(json!(
                "<html><body><p>nothing here</p></body></html>"
            )))
        },
    );
    assert!(result.is_err());
}
