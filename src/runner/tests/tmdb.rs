use super::*;

fn input() -> Value {
    json!({"config":{"api_key":"fixture-key"},"keyword":"Example","page":2})
}

fn movie() -> Value {
    json!({"id":550,"title":"电影","original_title":"Original Movie","release_date":"1999-10-15","original_language":"en","adult":false,"overview":"简介","poster_path":"/poster.jpg","backdrop_path":"/backdrop.jpg","genres":[{"id":18,"name":"剧情"}],"popularity":5.1,"vote_average":8.4,"vote_count":100,"runtime":139,"status":"Released","credits":{"cast":[{"id":7,"name":"Actor","character":"Character","order":0,"profile_path":"/actor.jpg"}],"crew":[{"id":8,"name":"Director","job":"Director","department":"Directing","profile_path":null}]}})
}

fn series() -> Value {
    json!({"id":1399,"name":"剧集","original_name":"Series","origin_country":["US"],"first_air_date":"2011-04-17","genres":[{"id":18,"name":"剧情"}],"credits":{"cast":[],"crew":[]},"number_of_seasons":1,"number_of_episodes":2,"seasons":[{"id":30,"season_number":0,"episode_count":1},{"id":31,"season_number":1,"episode_count":2}]})
}

fn season(number: u32) -> Value {
    json!({"id":30+number,"name":if number==0 {"特别季"} else {"第一季"},"season_number":number,"air_date":null,"poster_path":null,"episodes":if number==0 {
        vec![json!({"id":300,"name":"Special","season_number":0,"episode_number":1,"runtime":null})]
    } else {
        vec![json!({"id":312,"name":"第二集","season_number":1,"episode_number":2,"runtime":43,"still_path":"/still.jpg","vote_average":0,"vote_count":0}),json!({"id":311,"name":"第一集","season_number":1,"episode_number":1,"runtime":42,"air_date":"2011-04-17"})]
    }})
}

#[test]
fn multi_search_filters_people_preserves_types_and_namespaces_ids() {
    let output = fixture_run("tmdb", "search", input(), |url,_| {
        let url = Url::parse(url).unwrap();
        assert_eq!(url.path(), "/3/search/multi");
        let params = url.query_pairs().collect::<BTreeMap<_,_>>();
        assert_eq!(params["api_key"], "fixture-key");
        assert_eq!(params["language"], "zh-CN");
        assert_eq!(params["page"], "2");
        assert_eq!(params["include_adult"], "false");
        Ok(response(json!({"page":2,"results":[
            {"id":5,"media_type":"person","name":"Person"},
            {"id":5,"media_type":"movie","title":"Movie","original_title":"Original","genre_ids":[18],"vote_count":0,"vote_average":0,"poster_path":"/poster.jpg"},
            {"id":5,"media_type":"tv","name":"Series","genre_ids":[],"first_air_date":"2026-01-01"},
            {"id":6,"media_type":"movie","title":"Adult","genre_ids":[],"adult":true},
            {"id":5,"media_type":"movie","title":"Movie duplicate","genre_ids":[]}
        ]})))
    }).unwrap();
    assert_eq!(output.as_array().unwrap().len(), 2);
    assert_eq!(output[0]["id"], "movie:5");
    assert_eq!(output[1]["id"], "tv:5");
    assert_eq!(output[0]["genre_ids"], json!([18]));
    assert_eq!(output[0]["vote_average"], Value::Null);
    assert_eq!(output[0]["original_title"], "Original");
    assert_eq!(
        output[0]["poster_path"],
        "https://image.tmdb.org/t/p/original/poster.jpg"
    );
    assert_eq!(output[1]["name"], "Series");
    assert!(output[1].get("title").is_none());
}

#[test]
fn adult_search_is_explicit_and_keeps_upstream_adult_flag() {
    let mut args = input();
    args["include_adult"] = json!(true);
    args["config"]["language"] = json!("en-US");
    let output = fixture_run("tmdb", "search", args, |url,_| {
        let url = Url::parse(url).unwrap();
        let params = url.query_pairs().collect::<BTreeMap<_,_>>();
        assert_eq!(params["include_adult"], "true");
        assert_eq!(params["language"], "en-US");
        Ok(response(json!({"page":2,"results":[{"id":5,"media_type":"movie","title":"Adult","genre_ids":[],"adult":true}]})))
    }).unwrap();
    assert_eq!(output[0]["adult"], true);
    assert_eq!(output[0]["source"], "tmdb");
}

#[test]
fn movie_details_include_credits_genres_scores_and_runtime() {
    let mut args = input();
    args["id"] = json!("movie:550");
    let output = fixture_run("tmdb", "details", args, |url, _| {
        let url = Url::parse(url).unwrap();
        assert_eq!(url.path(), "/3/movie/550");
        assert!(
            url.query_pairs()
                .any(|(key, value)| key == "append_to_response" && value == "credits")
        );
        let mut data = movie();
        data["production_companies"] = json!([{"id":9,"name":"Fixture Company","logo_path":"/logo.png","origin_country":"US"},{"id":10,"name":"Other Company","logo_path":null,"origin_country":""}]);
        Ok(response(data))
    })
    .unwrap();
    assert_eq!(output["id"], "movie:550");
    assert_eq!(output["homepage"], "https://www.themoviedb.org/movie/550");
    assert_eq!(output["runtime"], 139);
    assert_eq!(output["vote_average"], 8.4);
    assert_eq!(output["genres"][0]["id"], 18);
    assert_eq!(output["genre_ids"], json!([18]));
    assert_eq!(output["credits"]["cast"][0]["id"], "7");
    assert_eq!(
        output["credits"]["cast"][0]["profile_path"],
        "https://image.tmdb.org/t/p/original/actor.jpg"
    );
    assert_eq!(output["credits"]["crew"][0]["job"], "Director");
    assert_eq!(output["production_companies"][0]["id"], "9");
    assert_eq!(
        output["production_companies"][0]["logo_path"],
        "https://image.tmdb.org/t/p/original/logo.png"
    );
    assert_eq!(
        output["production_companies"][1]["origin_country"],
        Value::Null
    );
    assert!(output.get("seasons").is_none());
}

#[test]
fn tv_details_load_every_season_and_specials_without_inflating_regular_counts() {
    let mut args = input();
    args["id"] = json!("tv:1399");
    let output = fixture_run("tmdb", "details", args, |url, _| {
        let path = Url::parse(url).unwrap().path().to_string();
        let data = match path.as_str() {
            "/3/tv/1399" => series(),
            "/3/tv/1399/season/0" => season(0),
            "/3/tv/1399/season/1" => season(1),
            _ => panic!("unexpected request path"),
        };
        Ok(response(data))
    })
    .unwrap();
    assert_eq!(output["id"], "tv:1399");
    assert_eq!(output["number_of_seasons"], 1);
    assert_eq!(output["number_of_episodes"], 2);
    assert_eq!(output["seasons"].as_array().unwrap().len(), 2);
    assert_eq!(output["seasons"][0]["season_number"], 0);
    assert_eq!(output["seasons"][1]["episodes"][0]["id"], "311");
    assert_eq!(output["seasons"][1]["episodes"][0]["runtime"], 42);
    assert_eq!(
        output["seasons"][1]["episodes"][1]["vote_average"],
        Value::Null
    );
}

#[test]
fn missing_config_and_invalid_ids_fail_before_requesting_upstream() {
    for (operation, args) in [
        ("search", json!({"keyword":"test","page":1})),
        (
            "search",
            json!({"keyword":"test","page":1,"config":{"api_key":"key","language":"../invalid"}}),
        ),
        ("details", json!({"id":"550","config":{"api_key":"key"}})),
        (
            "details",
            json!({"id":"movie:1/../../secrets","config":{"api_key":"key"}}),
        ),
        (
            "details",
            json!({"id":"person:5","config":{"api_key":"key"}}),
        ),
    ] {
        let result = fixture_run("tmdb", operation, args, |_, _| {
            panic!("invalid input made a request")
        });
        assert!(result.is_err());
    }
}

#[test]
fn upstream_errors_and_identity_mismatches_are_not_empty_successes() {
    assert!(
        fixture_run("tmdb", "search", input(), |_, _| Ok(response(
            json!({"success":false,"status_code":7})
        )))
        .is_err()
    );
    assert!(
        fixture_run("tmdb", "search", input(), |_, _| Ok(response(
            json!({"page":1,"results":[]})
        )))
        .is_err()
    );
    let mut args = input();
    args["id"] = json!("movie:550");
    assert!(
        fixture_run("tmdb", "details", args, |_, _| {
            let mut data = movie();
            data["id"] = json!(551);
            Ok(response(data))
        })
        .is_err()
    );
    let output = fixture_run("tmdb", "search", input(), |_, _| {
        Ok(response(json!({"page":2,"results":[]})))
    })
    .unwrap();
    assert_eq!(output, json!([]));
}

#[test]
fn changed_or_mismatched_season_catalogues_fail_instead_of_returning_partial_data() {
    for failure in ["count", "season_id", "episode_season", "duplicate_episode"] {
        let mut args = input();
        args["id"] = json!("tv:1399");
        let result = fixture_run("tmdb", "details", args, move |url, _| {
            let path = Url::parse(url).unwrap().path().to_string();
            if path == "/3/tv/1399" {
                return Ok(response(series()));
            }
            if failure == "duplicate_episode" && path.ends_with("/season/0") {
                return Ok(response(season(0)));
            }
            let mut data = season(0);
            match failure {
                "count" => data["episodes"] = json!([]),
                "season_id" => data["id"] = json!(999),
                "episode_season" => data["episodes"][0]["season_number"] = json!(1),
                "duplicate_episode" => {
                    data = season(1);
                    data["episodes"][1] = data["episodes"][0].clone();
                }
                _ => unreachable!(),
            }
            Ok(response(data))
        });
        assert!(result.is_err(), "{failure}");
    }
}
