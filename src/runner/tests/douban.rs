use super::*;

#[test]
fn douban_movie_search_maps_movie_and_tv() {
    let payload = json!([
        {
            "title": "盗梦空间",
            "img": "https://img9.doubanio.com/view/photo/s_ratio_poster/public/p513344864.jpg",
            "sub_title": "Inception",
            "year": "2010",
            "episode": "",
            "url": "https://movie.douban.com/subject/3541415/?suggest=%E7%9B%97%E6%A2%A6%E7%A9%BA%E9%97%B4",
            "id": "3541415",
            "type": "movie"
        },
        {
            "title": "绝命毒师 第一季",
            "img": "https://img3.doubanio.com/p2886443948.jpg",
            "sub_title": "Breaking Bad",
            "year": "2008",
            "episode": "7",
            "url": "https://movie.douban.com/subject/2373195/?suggest=x",
            "id": "2373195",
            "type": "movie"
        }
    ]);
    let result = fixture_run(
        "douban_movie",
        "search",
        json!({"keyword": "盗梦空间", "page": 1}),
        move |url, options| {
            assert_eq!(
                url,
                "https://movie.douban.com/j/subject_suggest?q=%E7%9B%97%E6%A2%A6%E7%A9%BA%E9%97%B4"
            );
            assert!(
                options
                    .headers
                    .get("User-Agent")
                    .is_some_and(|value| value.contains("Macintosh"))
            );
            Ok(response(payload.clone()))
        },
    )
    .unwrap();
    let items = result.as_array().unwrap();
    assert_eq!(items.len(), 2);
    assert_eq!(items[0]["id"], "movie:3541415");
    assert_eq!(items[0]["media_type"], "movie");
    assert_eq!(items[0]["title"], "盗梦空间");
    assert_eq!(items[0]["original_title"], "Inception");
    assert_eq!(
        items[0]["homepage"],
        "https://movie.douban.com/subject/3541415/"
    );
    assert_eq!(items[0]["year"], 2010);
    assert_eq!(items[1]["id"], "tv:2373195");
    assert_eq!(items[1]["media_type"], "tv");
    assert_eq!(items[1]["name"], "绝命毒师 第一季");
    assert_eq!(items[1]["original_name"], "Breaking Bad");
    assert_eq!(items[1]["year"], 2008);
}

#[test]
fn douban_movie_search_later_pages_are_empty() {
    let result = fixture_run(
        "douban_movie",
        "search",
        json!({"keyword": "x", "page": 2}),
        |_, _| panic!("page 2 must not fetch upstream"),
    )
    .unwrap();
    assert_eq!(result.as_array().unwrap().len(), 0);
}

#[test]
fn douban_movie_details_maps_credits_and_runtime() {
    let payload = json!({
        "id": "1292052",
        "title": "肖申克的救赎",
        "original_title": "The Shawshank Redemption",
        "url": "https://movie.douban.com/subject/1292052/",
        "cover_url": "https://img3.doubanio.com/view/photo/m_ratio_poster/public/p2936346968.jpg",
        "intro": "一场谋杀案使银行家安迪蒙冤入狱。",
        "year": "1994",
        "pubdate": ["1994-09-10(美国)"],
        "genres": ["剧情", "犯罪"],
        "durations": ["142分钟"],
        "rating": {"value": 9.7, "count": 3370494},
        "directors": [{"name": "弗兰克·德拉邦特"}],
        "actors": [{"name": "蒂姆·罗宾斯"}, {"name": "摩根·弗里曼"}],
    });
    let result = fixture_run(
        "douban_movie",
        "details",
        json!({"id": "movie:1292052"}),
        move |url, options| {
            assert_eq!(url, "https://m.douban.com/rexxar/api/v2/movie/1292052");
            assert!(
                options
                    .headers
                    .get("User-Agent")
                    .is_some_and(|value| value.contains("iPhone"))
            );
            Ok(response(payload.clone()))
        },
    )
    .unwrap();
    assert_eq!(result["media_type"], "movie");
    assert_eq!(result["title"], "肖申克的救赎");
    assert_eq!(result["original_title"], "The Shawshank Redemption");
    assert_eq!(result["release_date"], "1994-09-10");
    assert_eq!(result["year"], 1994);
    assert_eq!(result["runtime"], 142);
    assert_eq!(result["vote_average"], 9.7);
    assert_eq!(result["vote_count"], 3370494);
    assert_eq!(result["genres"][1]["name"], "犯罪");
    assert_eq!(result["credits"]["cast"][0]["name"], "蒂姆·罗宾斯");
    assert_eq!(result["credits"]["crew"][0]["job"], "Director");
}

#[test]
fn douban_movie_details_maps_tv_without_runtime() {
    let payload = json!({
        "id": "2373195",
        "title": "绝命毒师 第一季",
        "original_title": "Breaking Bad Season 1",
        "url": "https://movie.douban.com/subject/2373195/",
        "cover_url": "https://img3.doubanio.com/p2886443948.jpg",
        "intro": "高中化学老师",
        "year": "2008",
        "pubdate": ["2008-01-20(美国)"],
        "genres": ["剧情", "犯罪"],
        "rating": {"value": 9.6, "count": 300000},
        "directors": [],
        "actors": [{"name": "布莱恩·科兰斯顿"}],
    });
    let result = fixture_run(
        "douban_movie",
        "details",
        json!({"id": "tv:2373195"}),
        move |url, _| {
            assert_eq!(url, "https://m.douban.com/rexxar/api/v2/tv/2373195");
            Ok(response(payload.clone()))
        },
    )
    .unwrap();
    assert_eq!(result["media_type"], "tv");
    assert_eq!(result["name"], "绝命毒师 第一季");
    assert_eq!(result["original_name"], "Breaking Bad Season 1");
    assert_eq!(result["first_air_date"], "2008-01-20");
    assert_eq!(result["seasons"].as_array().unwrap().len(), 0);
    assert!(result.get("runtime").is_none());
}

#[test]
fn douban_movie_details_reject_bad_ids_and_error_payloads() {
    assert!(
        fixture_run(
            "douban_movie",
            "details",
            json!({"id": "12345"}),
            |_, _| panic!("invalid id must not fetch")
        )
        .is_err()
    );
    let result = fixture_run(
        "douban_movie",
        "details",
        json!({"id": "movie:1292052"}),
        move |_, _| Ok(response(json!({"code": 1, "msg": "not found"}))),
    );
    assert!(result.is_err());
}

#[test]
fn douban_music_search_and_details() {
    let cards = json!({
        "q": "周杰伦",
        "cards": [
            {
                "type": "music",
                "url": "https://music.douban.com/subject/27077263/",
                "title": "周杰伦同名专辑",
                "cover_url": "https://img3.doubanio.com/s29483048.jpg",
                "abstract": "",
                "card_subtitle": "9.5分 / 周杰伦 / 2000"
            },
            {
                "type": "movie",
                "url": "https://movie.douban.com/subject/123/",
                "title": "某部电影",
                "cover_url": "",
                "abstract": "",
                "card_subtitle": "8.0分 / 2020"
            }
        ],
        "words": []
    });
    let search = fixture_run(
        "douban_music",
        "search",
        json!({"keyword": "周杰伦", "page": 1}),
        move |url, _| {
            assert_eq!(
                url,
                "https://www.douban.com/j/search_suggest?q=%E5%91%A8%E6%9D%B0%E4%BC%A6"
            );
            Ok(response(cards.clone()))
        },
    )
    .unwrap();
    let items = search.as_array().unwrap();
    assert_eq!(items.len(), 1, "non-music cards are dropped");
    assert_eq!(items[0]["id"], "music:27077263");
    assert_eq!(items[0]["media_type"], "music");
    assert_eq!(items[0]["title"], "周杰伦同名专辑");
    assert_eq!(items[0]["vote_average"], 9.5);
    assert_eq!(items[0]["year"], 2000);

    let payload = json!({
        "id": "27077263",
        "title": "周杰伦同名专辑",
        "url": "https://music.douban.com/subject/27077263/",
        "cover_url": "https://img3.doubanio.com/s29483048.jpg",
        "intro": "首张专辑",
        "pubdate": ["2000-11-07"],
        "genres": ["流行"],
        "rating": {"value": 9.5, "count": 1241},
        "singer": [{"name": "周杰伦"}],
        "publisher": ["阿尔发音乐"],
    });
    let details = fixture_run(
        "douban_music",
        "details",
        json!({"id": "music:27077263"}),
        move |url, _| {
            assert_eq!(url, "https://m.douban.com/rexxar/api/v2/music/27077263");
            Ok(response(payload.clone()))
        },
    )
    .unwrap();
    assert_eq!(details["media_type"], "music");
    assert_eq!(details["release_date"], "2000-11-07");
    assert_eq!(details["year"], 2000);
    assert_eq!(details["credits"]["cast"][0]["name"], "周杰伦");
    assert_eq!(details["production_companies"][0]["name"], "阿尔发音乐");
    assert_eq!(details["genres"][0]["name"], "流行");
}

#[test]
fn douban_book_search_and_details() {
    let rows = json!([
        {
            "title": "小王子",
            "url": "https://book.douban.com/subject/1084336/",
            "pic": "https://img3.doubanio.com/s1237549.jpg",
            "author_name": "[法] 圣埃克苏佩里",
            "year": "2003",
            "type": "b",
            "id": "1084336"
        }
    ]);
    let search = fixture_run(
        "douban_book",
        "search",
        json!({"keyword": "小王子", "page": 1}),
        move |url, _| {
            assert_eq!(
                url,
                "https://book.douban.com/j/subject_suggest?q=%E5%B0%8F%E7%8E%8B%E5%AD%90"
            );
            Ok(response(rows.clone()))
        },
    )
    .unwrap();
    let items = search.as_array().unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0]["id"], "book:1084336");
    assert_eq!(items[0]["media_type"], "book");
    assert_eq!(items[0]["title"], "小王子");
    assert_eq!(items[0]["year"], 2003);

    let payload = json!({
        "id": "1084336",
        "title": "小王子",
        "url": "https://book.douban.com/subject/1084336/",
        "cover_url": "https://img3.doubanio.com/view/subject/l/public/s1237549.jpg",
        "intro": "小王子是一个超凡脱俗的仙童",
        "pubdate": ["2003-8"],
        "rating": {"value": 9.1, "count": 806233},
        "author": ["圣埃克苏佩里"],
        "press": ["人民文学出版社"],
        "card_subtitle": "[法] 圣埃克苏佩里 / 2003 / 人民文学出版社",
    });
    let details = fixture_run(
        "douban_book",
        "details",
        json!({"id": "book:1084336"}),
        move |url, _| {
            assert_eq!(url, "https://m.douban.com/rexxar/api/v2/book/1084336");
            Ok(response(payload.clone()))
        },
    )
    .unwrap();
    assert_eq!(details["media_type"], "book");
    assert_eq!(details["title"], "小王子");
    assert!(
        details["release_date"].is_null(),
        "year-month only is not a full date"
    );
    assert_eq!(details["year"], 2003);
    assert_eq!(details["credits"]["crew"][0]["name"], "圣埃克苏佩里");
    assert_eq!(details["credits"]["crew"][0]["job"], "Author");
    assert_eq!(details["production_companies"][0]["name"], "人民文学出版社");
}

#[test]
fn douban_scripts_declare_upstream_hosts() {
    // The domains gate is enforced by the runner, not the script; verify each
    // manifest declares the hosts its search and details fetch actually hit.
    let cases = [
        ("douban_movie", "movie.douban.com"),
        ("douban_music", "www.douban.com"),
        ("douban_book", "book.douban.com"),
        ("douban_mobile", "m.douban.com"),
    ];
    for (id, search_host) in cases {
        let manifest = script(id).manifest;
        for host in [search_host, "m.douban.com"] {
            assert!(
                manifest.domains.iter().any(|domain| domain == host),
                "{id} must declare {host}"
            );
        }
        assert_eq!(manifest.category, "video");
        assert!(!manifest.default_enabled, "Douban sources are opt-in");
    }
}

#[test]
fn douban_mobile_search_maps_movie_and_tv_from_rexxar() {
    let payload = json!({
        "banned": "",
        "subjects": {
            "items": [
                {
                    "layout": "subject",
                    "target_type": "tv",
                    "target_id": "34874646",
                    "type_name": "电视剧",
                    "target": {
                        "id": "34874646",
                        "title": "繁花",
                        "card_subtitle": "中国大陆 / 剧情 爱情 / 王家卫 / 胡歌 马伊琍",
                        "cover_url": "https://qnmob3-sign.doubanio.com/view/photo/large/public/p2902705337.jpg",
                        "rating": {"count": 566223, "value": 8.7},
                        "year": "2023",
                        "uri": "douban://douban.com/tv/34874646"
                    }
                },
                {
                    "layout": "subject",
                    "target_type": "movie",
                    "target_id": "3541415",
                    "type_name": "电影",
                    "target": {
                        "id": "3541415",
                        "title": "盗梦空间",
                        "card_subtitle": "美国 英国 / 剧情 科幻 / 克里斯托弗·诺兰 / 莱昂纳多",
                        "cover_url": "https://qnmob3-sign.doubanio.com/view/photo/large/public/p513344864.jpg",
                        "rating": {"count": 2100000, "value": 9.4},
                        "year": "2010",
                        "uri": "douban://douban.com/movie/3541415"
                    }
                }
            ]
        }
    });
    let result = fixture_run(
        "douban_mobile",
        "search",
        json!({"keyword": "繁花", "page": 1}),
        move |url, options| {
            assert_eq!(
                url,
                "https://m.douban.com/rexxar/api/v2/search/subjects?q=%E7%B9%81%E8%8A%B1&type=movie&count=20&start=0"
            );
            assert!(
                options
                    .headers
                    .get("User-Agent")
                    .is_some_and(|value| value.contains("iPhone"))
            );
            Ok(response(payload.clone()))
        },
    )
    .unwrap();
    let items = result.as_array().unwrap();
    assert_eq!(items.len(), 2);
    assert_eq!(items[0]["id"], "tv:34874646");
    assert_eq!(items[0]["media_type"], "tv");
    assert_eq!(items[0]["name"], "繁花");
    assert_eq!(items[0]["year"], 2023);
    assert_eq!(items[0]["vote_average"], 8.7);
    assert_eq!(items[0]["vote_count"], 566223);
    assert_eq!(
        items[0]["homepage"],
        "https://movie.douban.com/subject/34874646/"
    );
    assert_eq!(
        items[0]["poster_path"],
        "https://qnmob3-sign.doubanio.com/view/photo/large/public/p2902705337.jpg"
    );
    assert_eq!(items[1]["id"], "movie:3541415");
    assert_eq!(items[1]["media_type"], "movie");
    assert_eq!(items[1]["title"], "盗梦空间");
    assert_eq!(items[1]["year"], 2010);
    assert_eq!(items[1]["vote_average"], 9.4);
}

#[test]
fn douban_mobile_search_pages_via_start_offset() {
    let result = fixture_run(
        "douban_mobile",
        "search",
        json!({"keyword": "王家卫", "page": 2}),
        move |url, _| {
            assert_eq!(
                url,
                "https://m.douban.com/rexxar/api/v2/search/subjects?q=%E7%8E%8B%E5%AE%B6%E5%8D%AB&type=movie&count=20&start=20"
            );
            Ok(response(json!({"subjects": {"items": []}})))
        },
    )
    .unwrap();
    assert_eq!(result.as_array().unwrap().len(), 0);
}

#[test]
fn douban_mobile_details_maps_credits_and_runtime() {
    let payload = json!({
        "id": "1292052",
        "title": "肖申克的救赎",
        "original_title": "The Shawshank Redemption",
        "url": "https://movie.douban.com/subject/1292052/",
        "cover_url": "https://img3.doubanio.com/view/photo/m_ratio_poster/public/p2936346968.jpg",
        "intro": "一场谋杀案使银行家安迪蒙冤入狱。",
        "year": "1994",
        "pubdate": ["1994-09-10(美国)"],
        "genres": ["剧情", "犯罪"],
        "durations": ["142分钟"],
        "rating": {"value": 9.7, "count": 3370494},
        "directors": [{"name": "弗兰克·德拉邦特"}],
        "actors": [{"name": "蒂姆·罗宾斯"}, {"name": "摩根·弗里曼"}],
    });
    let result = fixture_run(
        "douban_mobile",
        "details",
        json!({"id": "movie:1292052"}),
        move |url, options| {
            assert_eq!(
                url,
                "https://m.douban.com/rexxar/api/v2/movie/1292052?for_mobile=1"
            );
            assert!(
                options
                    .headers
                    .get("User-Agent")
                    .is_some_and(|value| value.contains("iPhone"))
            );
            Ok(response(payload.clone()))
        },
    )
    .unwrap();
    assert_eq!(result["media_type"], "movie");
    assert_eq!(result["title"], "肖申克的救赎");
    assert_eq!(result["original_title"], "The Shawshank Redemption");
    assert_eq!(result["release_date"], "1994-09-10");
    assert_eq!(result["year"], 1994);
    assert_eq!(result["runtime"], 142);
    assert_eq!(result["vote_average"], 9.7);
    assert_eq!(result["genres"][1]["name"], "犯罪");
    assert_eq!(result["credits"]["cast"][0]["name"], "蒂姆·罗宾斯");
    assert_eq!(result["credits"]["crew"][0]["job"], "Director");
}

#[test]
fn douban_mobile_details_maps_tv_without_runtime() {
    let payload = json!({
        "id": "34874646",
        "title": "繁花",
        "original_title": "",
        "url": "https://movie.douban.com/subject/34874646/",
        "cover_url": "https://img3.doubanio.com/view/photo/m_ratio_poster/public/p2902705337.jpg",
        "intro": "十里洋场，雪月风花。",
        "year": "2023",
        "pubdate": ["2023-12-27(中国大陆)"],
        "genres": ["剧情", "爱情"],
        "durations": ["46分钟"],
        "rating": {"value": 8.7, "count": 566223},
        "directors": [{"name": "王家卫"}],
        "actors": [{"name": "胡歌"}, {"name": "马伊琍"}],
    });
    let result = fixture_run(
        "douban_mobile",
        "details",
        json!({"id": "tv:34874646"}),
        move |url, _| {
            assert_eq!(
                url,
                "https://m.douban.com/rexxar/api/v2/tv/34874646?for_mobile=1"
            );
            Ok(response(payload.clone()))
        },
    )
    .unwrap();
    assert_eq!(result["media_type"], "tv");
    assert_eq!(result["name"], "繁花");
    assert_eq!(result["first_air_date"], "2023-12-27");
    assert_eq!(result["seasons"].as_array().unwrap().len(), 0);
    assert!(result.get("runtime").is_none());
}

#[test]
fn douban_mobile_details_reject_bad_ids_and_error_payloads() {
    assert!(
        fixture_run(
            "douban_mobile",
            "details",
            json!({"id": "12345"}),
            |_, _| panic!("invalid id must not fetch")
        )
        .is_err()
    );
    let result = fixture_run(
        "douban_mobile",
        "details",
        json!({"id": "movie:1292052"}),
        move |_, _| Ok(response(json!({"code": 1, "msg": "not found"}))),
    );
    assert!(result.is_err());
}
