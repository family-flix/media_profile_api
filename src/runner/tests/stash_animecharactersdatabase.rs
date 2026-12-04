use super::*;

const PERFORMER_URL: &str = "https://www.animecharactersdatabase.com/characters.php?id=123";

const PERFORMER_PAGE: &str = r##"<html><head>
<meta property="og:image" content="https://www.animecharactersdatabase.com/img/jane.jpg">
</head><body>
<h3 id="section001_summary">Summary</h3>
<p><a href="characters.php?id=1">Jane Doe</a></p>
<div style="padding: 0 15px 15px 15px; text-align: left;">A fictional character.</div>
<table>
<tr><th>Nationality</th><td><a>Japan</a></td></tr>
<tr><th>Birthday</th><td><a>December 12</a></td></tr>
<tr><th>Birthyear</th><td><a>1990</a></td></tr>
<tr><th>Bust</th><td><a>85cm</a></td></tr>
<tr><th>Waist</th><td><a>60cm</a></td></tr>
<tr><th>Hip</th><td><a>90cm</a></td></tr>
<tr><th>Height</th><td><a>160cm</a></td></tr>
<tr><th>Gender</th><td>Female</td></tr>
<tr><th>Eye Color</th><td>Blue</td></tr>
<tr><th>Hair Color</th><td>Black</td></tr>
</table>
</body></html>"##;

const SEARCH_PAGE: &str = r##"<html><body><ul>
<li><div class="tile3top"><a href="characters.php?id=123">Jane Doe</a></div></li>
<li><div class="tile3top"><a href="characters.php?id=456">John Roe</a></div></li>
</ul></body></html>"##;

#[test]
fn acdb_performer_url_maps_profile() {
    let result = fixture_run(
        "stash_animecharactersdatabase",
        "performer.url",
        json!({"url": PERFORMER_URL}),
        |url, options| {
            assert_eq!(url, PERFORMER_URL);
            assert!(
                options
                    .headers
                    .get("Cookie")
                    .map(|value| value.starts_with("NOTABOT="))
                    .unwrap_or(false),
                "NOTABOT cookie expected"
            );
            Ok(response(json!(PERFORMER_PAGE)))
        },
    )
    .unwrap();
    assert_eq!(result["source"], "stash_animecharactersdatabase");
    assert_eq!(result["adult"], true);
    assert_eq!(result["id"], PERFORMER_URL);
    assert_eq!(result["name"], "Jane Doe");
    assert_eq!(result["gender"], "female");
    assert_eq!(result["country"], "Japan");
    assert_eq!(result["birth_date"], "1990-12-12");
    assert_eq!(result["height"], 160);
    assert_eq!(result["measurements"], "85-60-90");
    assert_eq!(result["eye_color"], "Blue");
    assert_eq!(result["hair_color"], "Black");
    assert_eq!(result["overview"], "A fictional character.");
    assert_eq!(
        result["image"],
        "https://www.animecharactersdatabase.com/img/jane.jpg"
    );
    let urls: Vec<_> = result["urls"]
        .as_array()
        .unwrap()
        .iter()
        .map(|u| u.as_str().unwrap())
        .collect();
    assert_eq!(urls, [PERFORMER_URL]);
}

#[test]
fn acdb_missing_name_is_an_error() {
    let result = fixture_run(
        "stash_animecharactersdatabase",
        "performer.url",
        json!({"url": PERFORMER_URL}),
        |_, _| Ok(response(json!("<html><body>no name</body></html>"))),
    );
    assert!(result.is_err());
}

#[test]
fn acdb_search_appends_franchise() {
    let result = fixture_run(
        "stash_animecharactersdatabase",
        "performer.search",
        json!({"keyword": "Jane Doe"}),
        |url, _| {
            if url == "https://www.animecharactersdatabase.com/searchall.php?in=characters&sq=Jane%20Doe" {
                return Ok(response(json!(SEARCH_PAGE)));
            }
            if url == "https://www.animecharactersdatabase.com/api_series_characters.php?character_q=Jane%20Doe" {
                return Ok(response(json!({"search_results": [{"id": 123, "anime_name": "Naruto"}]})));
            }
            if url == "https://www.animecharactersdatabase.com/api_series_characters.php?character_id=456" {
                return Ok(response(json!({"origin": "Bleach"})));
            }
            panic!("unexpected url {url}");
        },
    )
    .unwrap();
    let rows = result.as_array().unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0]["name"], "Jane Doe (Naruto)");
    assert_eq!(
        rows[0]["id"],
        "https://www.animecharactersdatabase.com/characters.php?id=123"
    );
    assert_eq!(rows[1]["name"], "John Roe (Bleach)");
    assert_eq!(
        rows[1]["urls"][0],
        "https://www.animecharactersdatabase.com/characters.php?id=456"
    );
}

#[test]
fn acdb_rejects_foreign_host() {
    let result = fixture_run(
        "stash_animecharactersdatabase",
        "performer.url",
        json!({"url": "https://example.com/characters.php?id=1"}),
        |_, _| panic!("no fetch expected for a foreign host"),
    );
    assert!(result.is_err());
}
