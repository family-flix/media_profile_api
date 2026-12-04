use super::*;

const POST_URL: &str = "https://pornolab.net/forum/viewtopic.php?t=12345";
const ACTRESS_URL: &str = "https://pornolab.net/forum/viewtopic.php?t=999";

// Forum post with the full set of `post-b` labelled fields, a `var.postImg`
// poster, an actress list with parenthetical aliases, and a spoiler nested in
// the description that must be stripped before the description is read.
const POST_PAGE: &str = r##"<html><body>
<h1 class="maintitle">[HD] Header Title (2020) / Sub</h1>
<div class="post-user-message">
<span class="post-b">Название ролика:</span> [HD] Full Title (2020) / Sub<br>
<span class="post-b">Студия:</span> Studio Name<br>
<span class="post-b">Студийный код фильма:</span> ABC-123<br>
<span class="post-b">Режиссер:</span> Dir Name<br>
<span class="post-b">Жанр:</span> Drama, Action<br>
<span class="post-b">В ролях:</span> Alice (Ali1, Ali2), Bob &amp; Carol<br>
<span class="post-b">Описание:</span> Visible part.<div class="sp-wrap">SECRET</div><br>
<span class="post-b">Другое поле:</span> ignored value<br>
<var class="postImg" title="https://img.example.com/poster.jpg"></var>
</div>
</body></html>"##;

// Single-actress form: no "В ролях", so the "Имя актрисы" field is used.
const ACTRESS_PAGE: &str = r##"<html><body>
<div class="post-user-message">
<span class="post-b">Название ролика:</span> Actress Movie (2017) / X<br>
<span class="post-b">Имя актрисы:</span> Solo Actress, Second Woman<br>
</div>
</body></html>"##;

// Title derived from the first `div.post-align > span` when no title field.
const ALIGN_PAGE: &str = r##"<html><body>
<div class="post-user-message"><div class="post-align"><span>Align Title (2019) / Studio</span></div></div>
</body></html>"##;

// Title derived from `h1.maintitle` when the message body has no title markers.
const H1_PAGE: &str = r##"<html><body>
<h1 class="maintitle">Header Title (2018) / Sub</h1>
<div class="post-user-message">plain content</div>
</body></html>"##;

const NO_TITLE_PAGE: &str = r##"<html><body>
<div class="post-user-message">plain text with no markers</div>
</body></html>"##;

const INVALID_PAGE: &str = r##"<html><body><div>not a post</div></body></html>"##;

#[test]
fn pornolab_url_maps_scene() {
    let result = fixture_run(
        "stash_pornolab",
        "media.url",
        json!({"url": POST_URL}),
        |url, _| {
            assert_eq!(url, POST_URL);
            Ok(response(json!(POST_PAGE)))
        },
    )
    .unwrap();
    assert_eq!(result["source"], "stash_pornolab");
    assert_eq!(result["adult"], true);
    assert_eq!(result["id"], "ABC-123");
    assert_eq!(result["catalog_number"], "ABC-123");
    assert_eq!(result["title"], "Full Title");
    assert_eq!(result["overview"], "Visible part.");
    assert_eq!(result["poster_path"], "https://img.example.com/poster.jpg");
    assert_eq!(result["production_companies"][0]["name"], "Studio Name");
    assert_eq!(result["genres"].as_array().unwrap().len(), 2);
    assert_eq!(result["genres"][0]["name"], "Drama");
    assert_eq!(result["genres"][1]["name"], "Action");
    assert_eq!(result["credits"]["cast"][0]["name"], "Alice");
    assert_eq!(result["credits"]["cast"][1]["name"], "Bob");
    assert_eq!(result["credits"]["cast"][2]["name"], "Carol");
    assert_eq!(result["credits"]["crew"][0]["name"], "Dir Name");
    assert_eq!(result["credits"]["crew"][0]["job"], "Director");
}

#[test]
fn pornolab_actress_field_maps_cast() {
    let result = fixture_run(
        "stash_pornolab",
        "media.url",
        json!({"url": ACTRESS_URL}),
        |_, _| Ok(response(json!(ACTRESS_PAGE))),
    )
    .unwrap();
    assert_eq!(result["id"], ACTRESS_URL);
    assert_eq!(result["title"], "Actress Movie");
    assert_eq!(result["credits"]["cast"][0]["name"], "Solo Actress");
    assert_eq!(result["credits"]["cast"][1]["name"], "Second Woman");
    assert_eq!(result["overview"], serde_json::Value::Null);
    assert!(result["genres"].as_array().unwrap().is_empty());
}

#[test]
fn pornolab_align_title_fallback() {
    let result = fixture_run(
        "stash_pornolab",
        "media.url",
        json!({"url": POST_URL}),
        |_, _| Ok(response(json!(ALIGN_PAGE))),
    )
    .unwrap();
    assert_eq!(result["title"], "Align Title");
    assert_eq!(result["id"], POST_URL);
}

#[test]
fn pornolab_h1_title_fallback() {
    let result = fixture_run(
        "stash_pornolab",
        "media.url",
        json!({"url": POST_URL}),
        |_, _| Ok(response(json!(H1_PAGE))),
    )
    .unwrap();
    assert_eq!(result["title"], "Header Title");
    assert_eq!(result["id"], POST_URL);
}

#[test]
fn pornolab_missing_title_errors() {
    let result = fixture_run(
        "stash_pornolab",
        "media.url",
        json!({"url": POST_URL}),
        |_, _| Ok(response(json!(NO_TITLE_PAGE))),
    );
    assert!(result.is_err());
}

#[test]
fn pornolab_invalid_page_errors() {
    let result = fixture_run(
        "stash_pornolab",
        "media.url",
        json!({"url": POST_URL}),
        |_, _| Ok(response(json!(INVALID_PAGE))),
    );
    assert!(result.is_err());
}

#[test]
fn pornolab_rejects_foreign_host() {
    let result = fixture_run(
        "stash_pornolab",
        "media.url",
        json!({"url": "https://example.com/forum/viewtopic.php?t=1"}),
        |_, _| panic!("no fetch expected for a foreign host"),
    );
    assert!(result.is_err());
}
