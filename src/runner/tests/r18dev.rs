use super::*;

fn params(raw: &str) -> Value {
    serde_json::from_str(raw).unwrap()
}

fn scene_video(
    service_code: &str,
    jacket: &str,
    maker_id: Value,
    label_id: Value,
    runtime_mins: Value,
) -> Value {
    json!({
        "content_id": "abp00123",
        "dvd_id": "ABP-123",
        "title_ja": "テスト作品",
        "title_en": null,
        "title_mt": "Test Work",
        "comment_ja": "日本語の説明",
        "comment_en": null,
        "comment_mt": "Translated comment",
        "release_date": "2021-05-06",
        "jacket_full_url": jacket,
        "maker_id": maker_id,
        "label_id": label_id,
        "service_code": service_code,
        "runtime_mins": runtime_mins,
    })
}

#[test]
fn r18dev_search_merges_digital_and_mono_into_one_summary() {
    let result = fixture_sql_run(
        "r18dev",
        "media.search",
        json!({"keyword":"abp","page":1}),
        |sql, query| {
            assert!(sql.contains("ILIKE"), "{sql}");
            assert_eq!(params(query), json!(["%abp%", 40]));
            Ok(json!([
                {"content_id":"abp00123","dvd_id":"ABP-123","title_ja":"日本語","title_en":"English Title","release_date":"2021-05-06","jacket_full_url":"digital/abp00123","service_code":"digital"},
                {"content_id":"abp123","dvd_id":"ABP-123","title_ja":"日本語","title_en":null,"release_date":"2021-05-06","jacket_full_url":"mono/abp123","service_code":"mono"},
                {"content_id":"abp999","dvd_id":"ABP-123","title_ja":"別作品","title_en":null,"release_date":"2020-01-02","jacket_full_url":"mono/abp999","service_code":"mono"},
                {"content_id":"ssis00001","dvd_id":"SSIS-001","title_ja":"二作目","title_en":null,"release_date":null,"jacket_full_url":"mono/ssis00001","service_code":"mono"}
            ]))
        },
    )
    .unwrap();
    let list = result.as_array().unwrap();
    assert_eq!(list.len(), 3);
    // Digital and mono rows of the same work share dvd_id AND title_ja, so they
    // collapse into one result; the digital row is the canonical identity.
    assert_eq!(list[0]["id"], "abp00123");
    assert_eq!(list[0]["title"], "English Title");
    assert_eq!(list[0]["original_title"], "日本語");
    assert_eq!(list[0]["media_type"], "movie");
    assert_eq!(list[0]["source"], "r18dev");
    assert_eq!(list[0]["adult"], true);
    assert_eq!(list[0]["release_date"], "2021-05-06");
    assert_eq!(list[0]["year"], 2021);
    assert_eq!(list[0]["catalog_number"], "ABP-123");
    assert_eq!(
        list[0]["poster_path"],
        "https://pics.dmm.co.jp/digital/abp00123.jpg"
    );
    // A different title under the SAME dvd_id is a different work and must not
    // be merged (dvd_id is not unique in the dump).
    assert_eq!(list[1]["id"], "abp999");
    assert_eq!(list[1]["title"], "別作品");
    assert_eq!(list[1]["original_title"], "別作品");
    assert_eq!(list[1]["catalog_number"], "ABP-123");
    assert_eq!(list[2]["id"], "ssis00001");
    assert_eq!(list[2]["title"], "二作目");
    assert_eq!(list[2]["original_title"], "二作目");
    assert_eq!(list[2]["release_date"], Value::Null);
    assert_eq!(list[2]["year"], Value::Null);
    assert_eq!(
        list[2]["poster_path"],
        "https://pics.dmm.co.jp/mono/ssis00001.jpg"
    );
}

#[test]
fn r18dev_search_honours_language_for_display_name() {
    let rows = json!([
        {"content_id":"ipx00359","dvd_id":"IPX-359","title_ja":"日本語のタイトル","title_en":"English Title","release_date":"2019-08-13","jacket_full_url":"digital/video/ipx00359/ipx00359pl","service_code":"digital"},
        {"content_id":"ipx359","dvd_id":"IPX-359","title_ja":"日本語のタイトル","title_en":null,"release_date":"2019-08-13","jacket_full_url":"mono/movie/adult/ipx359/ipx359pl","service_code":"mono"}
    ]);
    let english_rows = rows.clone();
    let english = fixture_sql_run(
        "r18dev",
        "media.search",
        json!({"keyword":"IPX-359","page":1}),
        move |_, _| Ok(english_rows.clone()),
    )
    .unwrap();
    let list = english.as_array().unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0]["title"], "English Title");
    assert_eq!(list[0]["original_title"], "日本語のタイトル");

    let japanese_rows = rows;
    let japanese = fixture_sql_run(
        "r18dev",
        "media.search",
        json!({"keyword":"IPX-359","page":1,"language":"ja-JP"}),
        move |_, _| Ok(japanese_rows.clone()),
    )
    .unwrap();
    let list = japanese.as_array().unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0]["title"], "日本語のタイトル");
    assert_eq!(list[0]["original_title"], "日本語のタイトル");
}

#[test]
fn r18dev_search_code_uses_indexed_lookup() {
    let result = fixture_sql_run(
        "r18dev",
        "media.search",
        json!({"keyword":"ABP-123","page":1}),
        |sql, query| {
            // A printed code takes the indexed fast path, not the title ILIKE.
            assert!(sql.contains("lower(replace(dvd_id"), "{sql}");
            assert!(!sql.contains("ILIKE"), "{sql}");
            assert_eq!(params(query), json!(["abp123", 40]));
            Ok(json!([
                {"content_id":"abp00123","dvd_id":"ABP-123","title_ja":"日本語","title_en":"English Title","release_date":"2021-05-06","jacket_full_url":"sample/abp00123","service_code":"digital"}
            ]))
        },
    )
    .unwrap();
    let list = result.as_array().unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0]["id"], "abp00123");
    assert_eq!(list[0]["catalog_number"], "ABP-123");
    assert_eq!(list[0]["title"], "English Title");
    assert_eq!(list[0]["original_title"], "日本語");
}

#[test]
fn r18dev_details_by_content_id_falls_back_to_translation_and_maps_credits() {
    let result = fixture_sql_run(
        "r18dev",
        "media.details",
        json!({"id":"abp00123"}),
        |sql, query| {
            if sql.contains("WHERE content_id=$1 LIMIT 1") {
                assert_eq!(params(query), json!(["abp00123"]));
                return Ok(json!([{"content_id":"abp00123"}]));
            }
            if sql.contains("LEFT JOIN machine_translation") {
                assert_eq!(params(query), json!(["abp00123"]));
                return Ok(json!([scene_video(
                    "digital",
                    "sample/abp00123",
                    json!("10"),
                    json!("20"),
                    json!(123)
                )]));
            }
            if sql.contains("derived_video_actress") {
                return Ok(json!([
                    {"id":101,"name_kanji":"杏","name_romaji":"Anzu","image_url":"anzu.jpg"},
                    {"id":102,"name_kanji":"咲","name_romaji":null,"image_url":null}
                ]));
            }
            if sql.contains("derived_video_director") {
                return Ok(json!([{"name_kanji":"監督","name_romaji":"Director One"}]));
            }
            if sql.contains("derived_video_category") {
                return Ok(json!([{"name_ja":"巨乳","name_en":"Big Tits"}]));
            }
            if sql.contains("FROM derived_maker") {
                assert_eq!(params(query), json!(["10"]));
                return Ok(json!([{"name_ja":"メーカー","name_en":"Maker Inc"}]));
            }
            if sql.contains("FROM derived_label") {
                assert_eq!(params(query), json!(["20"]));
                return Ok(json!([{"name_ja":"レーベル","name_en":"Label Ltd"}]));
            }
            panic!("unexpected query: {sql}");
        },
    )
    .unwrap();
    assert_eq!(result["id"], "abp00123");
    assert_eq!(result["source"], "r18dev");
    assert_eq!(result["adult"], true);
    assert_eq!(result["title"], "Test Work");
    assert_eq!(result["original_title"], "テスト作品");
    assert_eq!(result["overview"], "Translated comment");
    assert_eq!(result["release_date"], "2021-05-06");
    assert_eq!(result["catalog_number"], "ABP-123");
    assert_eq!(
        result["homepage"],
        "https://r18.dev/videos/vod/movies/detail/-/id=abp00123/"
    );
    assert_eq!(
        result["poster_path"],
        "https://pics.dmm.co.jp/sample/abp00123.jpg"
    );
    assert_eq!(
        result["backdrop_path"],
        "https://pics.dmm.co.jp/sample/abp00123.jpg"
    );
    assert_eq!(result["runtime"], 7380);
    assert_eq!(result["genres"][0]["name"], "Big Tits");
    let companies: Vec<&str> = result["production_companies"]
        .as_array()
        .unwrap()
        .iter()
        .map(|company| company["name"].as_str().unwrap())
        .collect();
    assert_eq!(companies, ["Maker Inc", "Label Ltd"]);
    let cast = result["credits"]["cast"].as_array().unwrap();
    assert_eq!(cast.len(), 2);
    assert_eq!(cast[0]["id"], "101");
    assert_eq!(cast[0]["name"], "Anzu");
    assert_eq!(cast[0]["order"], 0);
    assert_eq!(
        cast[0]["profile_path"],
        "https://awsimgsrc.dmm.com/dig/mono/actjpgs/anzu.jpg"
    );
    assert_eq!(cast[1]["id"], "102");
    assert_eq!(cast[1]["name"], "咲");
    assert_eq!(cast[1]["order"], 1);
    assert_eq!(cast[1]["profile_path"], Value::Null);
    assert_eq!(result["credits"]["crew"][0]["name"], "Director One");
    assert_eq!(result["credits"]["crew"][0]["job"], "Director");
}

#[test]
fn r18dev_details_accepts_r18_path_url() {
    let result = fixture_sql_run(
        "r18dev",
        "media.details",
        json!({"id":"https://r18.dev/videos/vod/movies/detail/-/id=abp00123/"}),
        |sql, _query| {
            if sql.contains("LEFT JOIN machine_translation") {
                return Ok(json!([{
                    "content_id":"abp00123","dvd_id":"ABP-123","title_ja":"作品","title_en":null,"title_mt":null,
                    "comment_ja":null,"comment_en":null,"comment_mt":null,"release_date":null,
                    "jacket_full_url":"mono/movie/adult/sample/abp00123","maker_id":null,"label_id":null,"service_code":"mono"
                }]));
            }
            Ok(json!([]))
        },
    )
    .unwrap();
    assert_eq!(result["title"], "作品");
    assert_eq!(result["release_date"], Value::Null);
    assert_eq!(
        result["poster_path"],
        "https://pics.dmm.co.jp/mono/movie/adult/sample/abp00123.jpg"
    );
    assert!(
        result["production_companies"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    assert!(result["credits"]["cast"].as_array().unwrap().is_empty());
}

#[test]
fn r18dev_url_resolves_printed_code_through_dvd_id() {
    let result = fixture_sql_run(
        "r18dev",
        "media.url",
        json!({"url":"https://r18.dev/search/?q=ABP-123"}),
        |sql, query| {
            if sql.contains("UPPER(dvd_id)") {
                assert_eq!(params(query), json!(["ABP-123"]));
                return Ok(json!([{"content_id":"abp00123"}]));
            }
            if sql.contains("LEFT JOIN machine_translation") {
                return Ok(json!([{
                    "content_id":"abp00123","dvd_id":"ABP-123","title_ja":"作品","title_en":"Work","title_mt":null,
                    "comment_ja":null,"comment_en":null,"comment_mt":null,"release_date":"2020-01-02",
                    "jacket_full_url":"sample/abp00123","maker_id":null,"label_id":null,"service_code":"digital"
                }]));
            }
            Ok(json!([]))
        },
    )
    .unwrap();
    assert_eq!(result["id"], "abp00123");
    assert_eq!(
        result["homepage"],
        "https://r18.dev/videos/vod/movies/detail/-/id=abp00123/"
    );
    assert_eq!(result["title"], "Work");
}

#[test]
fn r18dev_fragment_resolves_catalog_number() {
    let result = fixture_sql_run(
        "r18dev",
        "media.fragment",
        json!({"catalog_number":"ABP-123","title":"Some title"}),
        |sql, query| {
            if sql.contains("UPPER(dvd_id)") {
                assert_eq!(params(query), json!(["ABP-123"]));
                return Ok(json!([{"content_id":"abp00123"}]));
            }
            if sql.contains("LEFT JOIN machine_translation") {
                return Ok(json!([{
                    "content_id":"abp00123","dvd_id":"ABP-123","title_ja":"作品","title_en":"Work","title_mt":null,
                    "comment_ja":null,"comment_en":null,"comment_mt":null,"release_date":null,
                    "jacket_full_url":"sample/abp00123","maker_id":null,"label_id":null,"service_code":"digital"
                }]));
            }
            Ok(json!([]))
        },
    )
    .unwrap();
    assert_eq!(result["id"], "abp00123");
    assert_eq!(result["title"], "Work");
}

#[test]
fn r18dev_missing_record_is_an_error() {
    let error = fixture_sql_run(
        "r18dev",
        "media.details",
        json!({"id":"zzz99999"}),
        |sql, _query| {
            if sql.contains("LEFT JOIN machine_translation") {
                return Ok(json!([]));
            }
            Ok(json!([]))
        },
    )
    .unwrap_err();
    assert!(format!("{error:#}").contains("未找到"), "{error:#}");
}

#[test]
fn r18dev_performer_search_maps_actresses() {
    let result = fixture_sql_run(
        "r18dev",
        "performer.search",
        json!({"keyword":"岬","page":1}),
        |sql, query| {
            assert!(sql.contains("FROM derived_actress"), "{sql}");
            assert_eq!(params(query), json!(["%岬%", "岬%", 0]));
            Ok(json!([
                {"id":1041833,"name_romaji":"Nanami Misaki","name_kanji":"岬ななみ","name_kana":"みさきななみ","image_url":"misaki_nanami.jpg"},
                {"id":17802,"name_romaji":"Tsubomi","name_kanji":"つぼみ","name_kana":null,"image_url":null}
            ]))
        },
    )
    .unwrap();
    let list = result.as_array().unwrap();
    assert_eq!(list.len(), 2);
    assert_eq!(list[0]["id"], "1041833");
    assert_eq!(list[0]["name"], "Nanami Misaki");
    assert_eq!(list[0]["source"], "r18dev");
    assert_eq!(list[0]["adult"], true);
    assert_eq!(list[0]["aliases"], json!(["岬ななみ", "みさきななみ"]));
    assert_eq!(
        list[0]["urls"][0],
        "https://r18.dev/videos/vod/movies/list/?id=1041833&type=actress"
    );
    assert_eq!(
        list[0]["image"],
        "https://awsimgsrc.dmm.com/dig/mono/actjpgs/misaki_nanami.jpg"
    );
    assert_eq!(list[1]["id"], "17802");
    assert_eq!(list[1]["name"], "Tsubomi");
    assert_eq!(list[1]["aliases"], json!(["つぼみ"]));
    assert_eq!(list[1]["image"], Value::Null);
}

#[test]
fn r18dev_performer_works_paginates_by_actress_id() {
    let result = fixture_sql_run(
        "r18dev",
        "performer.works",
        json!({"id":"1041833","page":2}),
        |sql, query| {
            assert!(sql.contains("derived_video_actress"), "{sql}");
            assert_eq!(params(query), json!([1041833, 20, 20]));
            Ok(json!([
                {"content_id":"rki00178","dvd_id":"RKI-178","title_ja":"作品A","title_en":"Work A","release_date":"2024-03-01","jacket_full_url":"sample/rki00178","service_code":"mono"},
                {"content_id":"abp00123","dvd_id":"ABP-123","title_ja":"作品B","title_en":null,"release_date":null,"jacket_full_url":"mono/abp00123","service_code":"mono"}
            ]))
        },
    )
    .unwrap();
    let list = result.as_array().unwrap();
    assert_eq!(list.len(), 2);
    assert_eq!(list[0]["id"], "rki00178");
    assert_eq!(list[0]["title"], "Work A");
    assert_eq!(list[0]["media_type"], "movie");
    assert_eq!(list[0]["source"], "r18dev");
    assert_eq!(list[0]["adult"], true);
    assert_eq!(list[0]["release_date"], "2024-03-01");
    assert_eq!(list[0]["year"], 2024);
    assert_eq!(list[0]["catalog_number"], "RKI-178");
    assert_eq!(
        list[0]["poster_path"],
        "https://pics.dmm.co.jp/sample/rki00178.jpg"
    );
    assert_eq!(list[1]["id"], "abp00123");
    assert_eq!(list[1]["title"], "作品B");
    assert_eq!(list[1]["release_date"], Value::Null);
    assert_eq!(list[1]["year"], Value::Null);
}

#[test]
fn r18dev_performer_works_accepts_a_name() {
    let result = fixture_sql_run(
        "r18dev",
        "performer.works",
        json!({"id":"Nanami Misaki","page":1}),
        |sql, query| {
            if sql.contains("derived_video_actress") {
                assert_eq!(params(query), json!([1041833, 20, 0]));
                return Ok(json!([
                    {"content_id":"rki00178","dvd_id":"RKI-178","title_ja":"作品A","title_en":"Work A","release_date":"2024-03-01","jacket_full_url":"sample/rki00178","service_code":"mono"}
                ]));
            }
            assert!(sql.contains("FROM derived_actress"), "{sql}");
            assert_eq!(params(query), json!(["Nanami Misaki"]));
            Ok(json!([{"id":1041833}]))
        },
    )
    .unwrap();
    let list = result.as_array().unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0]["id"], "rki00178");
}

#[test]
fn r18dev_performer_works_unknown_name_is_empty() {
    let result = fixture_sql_run(
        "r18dev",
        "performer.works",
        json!({"id":"Nobody","page":1}),
        |sql, _query| {
            assert!(sql.contains("FROM derived_actress"), "{sql}");
            Ok(json!([]))
        },
    )
    .unwrap();
    assert!(result.as_array().unwrap().is_empty());
}

#[test]
fn r18dev_performer_details_includes_summary_and_inline_works() {
    let result = fixture_sql_run(
        "r18dev",
        "performer.details",
        json!({"id":"1041833"}),
        |sql, query| {
            if sql.contains("derived_video_actress") {
                assert_eq!(params(query), json!([1041833, 20, 0]));
                return Ok(json!([
                    {"content_id":"rki00178","dvd_id":"RKI-178","title_ja":"作品A","title_en":"Work A","release_date":"2024-03-01","jacket_full_url":"sample/rki00178","service_code":"mono"},
                    {"content_id":"abp00123","dvd_id":"ABP-123","title_ja":"作品B","title_en":null,"release_date":null,"jacket_full_url":"mono/abp00123","service_code":"mono"}
                ]));
            }
            assert!(sql.contains("FROM derived_actress"), "{sql}");
            assert_eq!(params(query), json!([1041833]));
            Ok(json!([{
                "id":1041833,"name_romaji":"Nanami Misaki","name_kanji":"岬ななみ",
                "name_kana":"みさきななみ","image_url":"misaki_nanami.jpg"
            }]))
        },
    )
    .unwrap();
    assert_eq!(result["id"], "1041833");
    assert_eq!(result["name"], "Nanami Misaki");
    assert_eq!(result["source"], "r18dev");
    assert_eq!(result["adult"], true);
    assert_eq!(result["aliases"], json!(["岬ななみ", "みさきななみ"]));
    assert_eq!(
        result["urls"][0],
        "https://r18.dev/videos/vod/movies/list/?id=1041833&type=actress"
    );
    assert_eq!(
        result["image"],
        "https://awsimgsrc.dmm.com/dig/mono/actjpgs/misaki_nanami.jpg"
    );
    assert_eq!(result["warnings"], json!([]));
    let works = result["works"].as_array().unwrap();
    assert_eq!(works.len(), 2);
    assert_eq!(works[0]["id"], "rki00178");
    assert_eq!(works[0]["source"], "r18dev");
    assert_eq!(works[0]["adult"], true);
    assert_eq!(works[0]["title"], "Work A");
    assert_eq!(works[0]["catalog_number"], "RKI-178");
    assert_eq!(
        works[0]["poster_path"],
        "https://pics.dmm.co.jp/sample/rki00178.jpg"
    );
    assert_eq!(works[1]["id"], "abp00123");
    assert_eq!(works[1]["title"], "作品B");
    assert_eq!(works[1]["release_date"], Value::Null);
}

#[test]
fn r18dev_performer_details_accepts_a_name() {
    let result = fixture_sql_run(
        "r18dev",
        "performer.details",
        json!({"id":"Nanami Misaki"}),
        |sql, query| {
            if sql.contains("derived_video_actress") {
                assert_eq!(params(query), json!([1041833, 20, 0]));
                return Ok(json!([
                    {"content_id":"rki00178","dvd_id":"RKI-178","title_ja":"作品A","title_en":"Work A","release_date":"2024-03-01","jacket_full_url":"sample/rki00178","service_code":"mono"}
                ]));
            }
            if sql.contains("WHERE id::bigint=$1 LIMIT 1") {
                assert_eq!(params(query), json!([1041833]));
                return Ok(json!([{
                    "id":1041833,"name_romaji":"Nanami Misaki","name_kanji":"岬ななみ",
                    "name_kana":null,"image_url":null
                }]));
            }
            assert!(sql.contains("FROM derived_actress"), "{sql}");
            assert_eq!(params(query), json!(["Nanami Misaki"]));
            Ok(json!([{"id":1041833}]))
        },
    )
    .unwrap();
    assert_eq!(result["id"], "1041833");
    assert_eq!(result["name"], "Nanami Misaki");
    assert_eq!(result["works"].as_array().unwrap().len(), 1);
}

#[test]
fn r18dev_performer_details_unknown_name_is_an_error() {
    let error = fixture_sql_run(
        "r18dev",
        "performer.details",
        json!({"id":"Nobody"}),
        |sql, _query| {
            assert!(sql.contains("FROM derived_actress"), "{sql}");
            Ok(json!([]))
        },
    )
    .unwrap_err();
    assert!(format!("{error:#}").contains("未找到该演员"), "{error:#}");
}

#[test]
fn r18dev_performer_url_resolves_actress_id() {
    let result = fixture_sql_run(
        "r18dev",
        "performer.url",
        json!({"url":"https://r18.dev/videos/vod/movies/list/?id=1041833&type=actress"}),
        |sql, query| {
            if sql.contains("derived_video_actress") {
                assert_eq!(params(query), json!([1041833, 20, 0]));
                return Ok(json!([]));
            }
            assert!(sql.contains("WHERE id::bigint=$1 LIMIT 1"), "{sql}");
            assert_eq!(params(query), json!([1041833]));
            Ok(json!([{
                "id":1041833,"name_romaji":"Nanami Misaki","name_kanji":"岬ななみ",
                "name_kana":null,"image_url":null
            }]))
        },
    )
    .unwrap();
    assert_eq!(result["id"], "1041833");
    assert_eq!(result["name"], "Nanami Misaki");
    assert!(result["works"].as_array().unwrap().is_empty());
}
