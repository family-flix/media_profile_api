use super::*;

const MOVIE_URL: &str = "https://straight.aebn.com/straight/movies/12345";
const SECTION_URL: &str = "https://straight.aebn.com/straight/movies/12345#scene-2";
const MANSURFER_URL: &str = "https://www.mansurfer.tv/?movieId=555&genreId=102";
const MANSURFER_TARGET: &str = "https://gay.aebn.com/gay/movies/555";
const PERFORMER_URL: &str = "https://straight.aebn.com/straight/pornstars/999/jane-doe";

const MOVIE_PAGE: &str = r##"<html><head>
<link rel="canonical" href="https://straight.aebn.com/straight/movies/12345">
</head><body>
<div class="dts-section-page-heading-title"><h1>Movie Title</h1></div>
<div class="dts-section-page-detail-description-body">Some details here</div>
<ul>
<li class="section-detail-list-item-release-date">Jan 5, 2020</li>
<li class="section-detail-list-item-director"><a>Dir One</a></li>
<li class="section-detail-list-item-studio"><a>Studio X,</a></li>
<li class="section-detail-list-item-duration"><span>Running Time</span>: 01:30:00</li>
</ul>
<div class="dts-detail-movie-categories-content"><a>Cat A</a><a>Cat A</a><a>Cat B</a></div>
<img class="dts-modal-boxcover-front" src="/cover.jpg">
<div class="movie-meta-information">
  <a class="dts-movie-star-wrapper">Jane Doe</a>
  <a class="dts-movie-star-wrapper">John Roe</a>
</div>
</body></html>"##;

const SECTION_PAGE: &str = r##"<html><head>
<link rel="canonical" href="https://straight.aebn.com/straight/movies/12345">
</head><body>
<div class="dts-section-page-heading-title"><h1>Movie Title</h1></div>
<ul>
<li class="section-detail-list-item-release-date">Jan 5, 2020</li>
<li class="section-detail-list-item-director"><a>Dir One</a></li>
<li class="section-detail-list-item-studio"><a>Studio X,</a></li>
</ul>
<div class="dts-detail-movie-categories-content"><a>Cat A</a><a>Cat B</a></div>
<section id="scene-2">
  <span class="dts-panel-header-title-no-link">Scene Two</span>
  <picture class="dts-primary-scene-image"><img alt="Scene Two Title" src="/s2.jpg?x=1"></picture>
  <span class="dts-scene-title-metadata"><span>00:10:00</span></span>
  <a class="dts-movie-star-wrapper">Jane Doe</a>
  <div class="scene-strip-meta-data"><div><a>Tag S</a></div></div>
</section>
</body></html>"##;

const MANSURFER_PAGE: &str = r##"<html><head>
<link rel="canonical" href="https://gay.aebn.com/gay/movies/555">
</head><body>
<div class="dts-section-page-heading-title"><h1>Gay Movie</h1></div>
<div class="dts-section-page-detail-description-body">Gay details</div>
<ul>
<li class="section-detail-list-item-release-date">Feb 3, 2021</li>
</ul>
</body></html>"##;

const PERFORMER_PAGE: &str = r##"<html><head>
<link rel="canonical" href="https://straight.aebn.com/straight/pornstars/999/jane-doe">
</head><body>
<div class="dts-star-name"><h1>Jane Doe</h1></div>
<div class="dts-star-detail-avatar">
  <picture><img src="//cdn.aebn.com/jane.jpg?x=1"></picture>
</div>
<section class="dts-star-details">
  <a href="https://twitter.com/janedoe"><i class="dts-icon-twitter"></i></a>
</section>
<ul>
<li class="section-detail-list-item-gender">TS</li>
<li class="section-detail-list-item-ethnicity">White</li>
<li class="section-detail-list-item-eye-color">Brown</li>
<li class="section-detail-list-item-hair-color">Black</li>
<li class="section-detail-list-item-height">5'7" (170 cm)</li>
<li class="section-detail-list-item-weight">120 lbs (55 kg)</li>
</ul>
<div class="dts-star-attributes-bio"><ul><li>Birth Date: Jan 2, 1990</li></ul></div>
<div class="dts-star-bio">A bio.</div>
</body></html>"##;

fn page(text: &'static str) -> Value {
    json!({"text": text, "headers": [], "status": 200})
}

#[test]
fn aebn_movie_url_maps_scene() {
    let result = fixture_run(
        "stash_aebn",
        "media.url",
        json!({"url": MOVIE_URL}),
        |url, options| {
            assert_eq!(url, MOVIE_URL);
            assert_eq!(options.headers.get("Cookie").unwrap(), "ageGated=true");
            Ok(page(MOVIE_PAGE))
        },
    )
    .unwrap();
    assert_eq!(result["source"], "stash_aebn");
    assert_eq!(result["adult"], true);
    assert_eq!(result["id"], MOVIE_URL);
    assert_eq!(result["homepage"], MOVIE_URL);
    assert_eq!(result["title"], "Movie Title");
    assert_eq!(result["release_date"], "2020-01-05");
    assert_eq!(result["overview"], "Some details here");
    assert_eq!(result["runtime"], 5400);
    assert_eq!(result["poster_path"], "https://straight.aebn.com/cover.jpg");
    assert_eq!(result["genres"].as_array().unwrap().len(), 2);
    assert_eq!(result["genres"][0]["name"], "Cat A");
    assert_eq!(result["production_companies"][0]["name"], "Studio X");
    assert_eq!(result["credits"]["cast"][0]["name"], "Jane Doe");
    assert_eq!(result["credits"]["cast"][1]["name"], "John Roe");
    assert_eq!(result["credits"]["crew"][0]["name"], "Dir One");
    assert_eq!(result["credits"]["crew"][0]["job"], "Director");
}

#[test]
fn aebn_section_url_maps_scene() {
    let result = fixture_run(
        "stash_aebn",
        "media.url",
        json!({"url": SECTION_URL}),
        |url, _| {
            assert_eq!(url, MOVIE_URL);
            Ok(page(SECTION_PAGE))
        },
    )
    .unwrap();
    assert_eq!(result["id"], SECTION_URL);
    assert_eq!(result["homepage"], SECTION_URL);
    assert_eq!(result["title"], "Scene Two Title");
    assert_eq!(result["release_date"], "2020-01-05");
    assert_eq!(result["runtime"], 600);
    assert_eq!(result["poster_path"], "https://straight.aebn.com/s2.jpg");
    assert_eq!(result["genres"].as_array().unwrap().len(), 3);
    assert_eq!(result["genres"][0]["name"], "Tag S");
    assert_eq!(result["credits"]["cast"][0]["name"], "Jane Doe");
}

#[test]
fn aebn_mansurfer_dispatches_to_genre_host() {
    let result = fixture_run(
        "stash_aebn",
        "media.url",
        json!({"url": MANSURFER_URL}),
        |url, _| {
            assert_eq!(url, MANSURFER_TARGET);
            Ok(page(MANSURFER_PAGE))
        },
    )
    .unwrap();
    assert_eq!(result["id"], MANSURFER_TARGET);
    assert_eq!(result["title"], "Gay Movie");
    assert_eq!(result["release_date"], "2021-02-03");
}

#[test]
fn aebn_performer_url_maps_profile() {
    let result = fixture_run(
        "stash_aebn",
        "performer.url",
        json!({"url": PERFORMER_URL}),
        |url, _| {
            assert_eq!(url, PERFORMER_URL);
            Ok(page(PERFORMER_PAGE))
        },
    )
    .unwrap();
    assert_eq!(result["id"], PERFORMER_URL);
    assert_eq!(result["name"], "Jane Doe");
    assert_eq!(result["gender"], "transgender_female");
    assert_eq!(result["birth_date"], "1990-01-02");
    assert_eq!(result["ethnicity"], "Caucasian");
    assert_eq!(result["eye_color"], "Brown");
    assert_eq!(result["hair_color"], "Black");
    assert_eq!(result["height"], 170);
    assert_eq!(result["weight"], 55);
    assert_eq!(result["image"], "https://cdn.aebn.com/jane.jpg");
    assert_eq!(result["overview"], "A bio.");
    assert_eq!(result["urls"][0], PERFORMER_URL);
    assert_eq!(result["urls"][1], "https://twitter.com/janedoe");
}

#[test]
fn aebn_missing_page_errors() {
    let result = fixture_run(
        "stash_aebn",
        "media.url",
        json!({"url": MOVIE_URL}),
        |_, _| Ok(json!({"text": "", "headers": [], "status": 404})),
    );
    assert!(result.is_err());
}

#[test]
fn aebn_rejects_foreign_host() {
    let result = fixture_run(
        "stash_aebn",
        "media.url",
        json!({"url": "https://example.com/straight/movies/1"}),
        |_, _| panic!("no fetch expected for a foreign host"),
    );
    assert!(result.is_err());
}
