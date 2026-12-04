use super::*;

const PERFORMER_URL: &str = "https://www.babepedia.com/babe/Jane_Doe";

const PERFORMER_PAGE: &str = r##"<html><body>
<h1 id="babename">Jane Doe</h1>
<h2 id="aka">Alias A - Alias B</h2>
<div class="row"><span class="label">Born:</span><span class="value"><a>9th of July</a> <a>1991</a></span></div>
<div class="row"><span class="label">Died:</span><span>1st of January 2010</span></div>
<div class="row"><span class="label">Nationality:</span><span><span class="fi fi-us"></span></span></div>
<div class="row"><span class="label">Ethnicity:</span><span><a>Caucasian</a></span></div>
<div class="row"><span class="label">Eye color:</span><span><a>blue</a></span></div>
<div class="row"><span class="label">Hair color:</span><span><a>blonde</a></span></div>
<div class="row"><span class="label">Height:</span><span>170 cm</span></div>
<div class="row"><span class="label">Weight:</span><span>55 kg</span></div>
<div class="row"><span class="label">Measurements:</span><span>36–23–32 in</span></div>
<div class="row"><span class="label">Bra/cup size:</span><span>34DD</span></div>
<div class="row"><span class="label">Tattoos:</span><span>Rose on wrist</span></div>
<div class="row"><span class="label">Piercings:</span><span>None</span></div>
<p id="biotext">A <b>great</b> performer.</p>
<div id="socialicons"><a href="/onlyfans/janedoe">OF</a><a href="https://twitter.example/jane">TW</a><a href="/relative/x">Bad</a></div>
<div id="profbox2"><a class="img" href="/pics/jane1.jpg">x</a></div>
</body></html>"##;

#[test]
fn babepedia_performer_url_maps_profile() {
    let result = fixture_run(
        "stash_babepedia",
        "performer.url",
        json!({"url": PERFORMER_URL}),
        |url, _| {
            assert_eq!(url, PERFORMER_URL);
            Ok(response(json!(PERFORMER_PAGE)))
        },
    )
    .unwrap();
    assert_eq!(result["source"], "stash_babepedia");
    assert_eq!(result["adult"], true);
    assert_eq!(result["id"], PERFORMER_URL);
    assert_eq!(result["name"], "Jane Doe");
    assert_eq!(result["gender"], "female");
    assert_eq!(result["birth_date"], "1991-07-09");
    assert_eq!(result["death_date"], "2010-01-01");
    assert_eq!(result["country"], "US");
    assert_eq!(result["ethnicity"], "Caucasian");
    assert_eq!(result["eye_color"], "Blue");
    assert_eq!(result["hair_color"], "Blonde");
    assert_eq!(result["height"], 170);
    assert_eq!(result["weight"], 55);
    assert_eq!(result["measurements"], "34DD-23-32");
    assert_eq!(result["tattoos"], "Rose on wrist");
    assert!(result["piercings"].is_null());
    assert_eq!(result["overview"], "A great performer.");
    assert_eq!(result["image"], "https://www.babepedia.com/pics/jane1.jpg");
    let aliases: Vec<_> = result["aliases"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a.as_str().unwrap())
        .collect();
    assert_eq!(aliases, ["Alias A", "Alias B"]);
    let urls: Vec<_> = result["urls"]
        .as_array()
        .unwrap()
        .iter()
        .map(|u| u.as_str().unwrap())
        .collect();
    assert_eq!(
        urls,
        [
            PERFORMER_URL,
            "https://onlyfans.com/janedoe",
            "https://twitter.example/jane"
        ]
    );
}

#[test]
fn babepedia_year_only_birth_is_null() {
    let page = r##"<html><body>
<h1 id="babename">Year Only</h1>
<span>Born:</span><span><a>1991</a></span>
</body></html>"##;
    let result = fixture_run(
        "stash_babepedia",
        "performer.url",
        json!({"url": PERFORMER_URL}),
        move |_, _| Ok(response(json!(page))),
    )
    .unwrap();
    assert!(result["birth_date"].is_null());
    assert_eq!(result["name"], "Year Only");
}

#[test]
fn babepedia_missing_name_is_an_error() {
    let result = fixture_run(
        "stash_babepedia",
        "performer.url",
        json!({"url": PERFORMER_URL}),
        |_, _| Ok(response(json!("<html><body>no name</body></html>"))),
    );
    assert!(result.is_err());
}

#[test]
fn babepedia_performer_search_skips_search_pseudo_rows() {
    let result = fixture_run(
        "stash_babepedia",
        "performer.search",
        json!({"keyword": "Jane-Doe"}),
        |url, _| {
            assert_eq!(url, "https://www.babepedia.com/ajax-search.php?term=Jane%20Doe");
            Ok(response(json!(r#"[{"label":"Jane Doe","value":"Jane Doe","type":"performer"},{"label":"Search for Jane Doe...","value":"x","type":"search"}]"#)))
        },
    )
    .unwrap();
    let rows = result.as_array().unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["name"], "Jane Doe");
    assert_eq!(rows[0]["id"], "https://www.babepedia.com/babe/Jane_Doe");
}

#[test]
fn babepedia_rejects_foreign_host() {
    let result = fixture_run(
        "stash_babepedia",
        "performer.url",
        json!({"url": "https://example.com/babe/Jane_Doe"}),
        |_, _| panic!("no fetch expected for a foreign host"),
    );
    assert!(result.is_err());
}
