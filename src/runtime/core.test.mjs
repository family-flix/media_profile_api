import { test } from "node:test";
import assert from "node:assert/strict";
import { parse_date, subtract_days, gjson, dig, replace_all, replace_at, slugify, altwolia, replace, base64_encode, base64_decode, browser_http, browser_json, browser_open, browser_set_cookies, cdp, OuterBrowser, sql_query } from "./core.js";

const cases = [
  ["2006-01-02", "2020-03-04", "2020-03-04"],
  ["01/02/2006", "12/31/2019", "2019-12-31"],
  ["January 2, 2006", "March 7, 2018", "2018-03-07"],
  ["Jan 2, 2006", "Mar 7, 2018", "2018-03-07"],
  ["2 January 2006", "7 March 2018", "2018-03-07"],
  ["02 Jan 2006", "07 Mar 2018", "2018-03-07"],
  ["January 2 2006", "March 7 2018", "2018-03-07"],
  ["January 02, 2006", "March 07, 2018", "2018-03-07"],
  ["Jan 02, 2006", "Mar 07, 2018", "2018-03-07"],
  ["2 Jan 2006", "7 Mar 2018", "2018-03-07"],
  ["02/01/2006", "31/12/2019", "2019-12-31"],
  ["20060102", "20190304", "2019-03-04"],
  ["2006/01/02", "2019/03/04", "2019-03-04"],
  ["2006-01-02 15:04:05 UTC", "2019-03-04 12:34:56 UTC", "2019-03-04"],
  ["2 January, 2006", "7 March, 2018", "2018-03-07"],
  ["02.01.2006", "31.12.2019", "2019-12-31"],
  ["02-01-2006", "31-12-2019", "2019-12-31"],
  ["02 January 2006", "07 March 2018", "2018-03-07"],
  ["January 2006", "March 2018", "2018-03-01"],
  ["January _2, 2006", "March  7, 2018", "2018-03-07"],
  ["Jan. 2, 2006", "Mar. 7, 2018", "2018-03-07"],
  ["Jan 2 2006", "Mar 7 2018", "2018-03-07"],
  ["Jan 02 2006", "Mar 07 2018", "2018-03-07"],
  ["2006年1月2日", "2018年3月7日", "2018-03-07"],
  ["2006-Jan-02", "2018-Mar-07", "2018-03-07"],
  ["2006-01-02T15:04:05Z07:00", "2018-03-07T12:34:56+00:00", "2018-03-07"],
  ["2006-01-02T15:04:05+00:00", "2018-03-07T12:34:56+00:00", "2018-03-07"],
  ["2006-01-02 15:04:05", "2018-03-07 12:34:56", "2018-03-07"],
  ["2006-01-02 15:04:05 -0700", "2018-03-07 12:34:56 -0700", "2018-03-07"],
  ["2-1-2006", "7-3-2018", "2018-03-07"],
  ["1/2/2006", "3/7/2018", "2018-03-07"],
  ["1-2-2006", "3-7-2018", "2018-03-07"],
  ["01/02/06", "03/07/18", "2018-03-07"],
  ["01-02-2006", "03-07-2018", "2018-03-07"],
  ["unix", "1546300800", "2019-01-01"],
];

for (const [layout, input, expected] of cases) {
  test(`parse_date ${layout}`, () => {
    assert.equal(parse_date(input, layout), expected);
  });
}

test("parse_date rejects mismatched input and missing parts", () => {
  assert.throws(() => parse_date("not a date", "2006-01-02"));
  assert.throws(() => parse_date("2020", "2006-01")); // no day or year token
  assert.equal(parse_date("", "2006-01-02"), null);
});

test("subtract_days returns today minus the supplied day count", () => {
  const now = new Date();
  const base = Date.UTC(now.getUTCFullYear(), now.getUTCMonth(), now.getUTCDate());
  const expected = (days) => new Date(base - days * 86_400_000).toISOString().slice(0, 10);
  assert.equal(subtract_days("0"), expected(0));
  assert.equal(subtract_days(30), expected(30));
  assert.match(subtract_days("2020"), /^\d{4}-\d{2}-\d{2}$/);
});

test("subtract_days rejects non-numeric values", () => {
  assert.throws(() => subtract_days("1.5"));
  assert.throws(() => subtract_days("-2"));
  assert.throws(() => subtract_days(""));
});

test("gjson reads dot paths, indices, and array length", () => {
  const data = { scene: { performers: [{ name: "A" }, { name: "B" }] } };
  assert.equal(gjson(data, "scene.performers.1.name"), "B");
  assert.equal(gjson(data, "scene.performers.#"), 2);
  assert.equal(gjson(data, "scene.missing"), null);
});

test("gjson queries first and all matches with a condition", () => {
  const data = { data: { resources: { data: [
    { type: "scene", title: "S" },
    { type: "model", title: "A" },
    { type: "model", title: "B" },
  ] } } };
  assert.equal(gjson(data, 'data.resources.data.#(type=="model").title'), "A");
  assert.deepEqual(gjson(data, 'data.resources.data.#(type=="model")#.title'), ["A", "B"]);
  assert.equal(gjson(data, 'data.resources.data.#(type=="none")'), null);
});

test("gjson projects over arrays and filters element-level nulls", () => {
  const data = { clips: [{ title: "One" }, { title: "Two" }], links: { a: "x" } };
  assert.deepEqual(gjson(data, "clips.#.title"), ["One", "Two"]);
  assert.deepEqual(gjson(data, "[links.a,links.missing]"), ["x", undefined]);
  assert.deepEqual(gjson(data, "[links.a,links.missing]|#(!=null)#"), ["x"]);
});

test("gjson supports pipes and the flatten/reverse/values/tostr modifiers", () => {
  const data = {
    thumb: {
      b: [{ fileuri: "u2", signature: "s2" }],
      a: [{ fileuri: "u1", signature: "s1" }],
    },
    models: [{ name: "M1" }],
    male_models: [{ name: "M2" }],
  };
  assert.deepEqual(gjson(data, "[models.#.name,male_models.#.name].@flatten"), ["M1", "M2"]);
  assert.equal(gjson(data, "thumb.@values|@reverse.0.0.[fileuri,signature].@tostr"), '["u1","s1"]');
  assert.equal(gjson(data, "thumb.@values|@reverse.#"), 2);
});

test("gjson builds objects and supports nested and quoted selectors", () => {
  const data = {
    shootLocation: "Here",
    description: "Desc",
    clips: [{ title: "T1", description: "D1" }, { title: "T2", description: "D2" }],
    terms: [{ taxonomy: "product_tag", name: "Tag" }, { taxonomy: "other", name: "No" }],
  };
  // GJSON object results surface as JSON text so `JSON.parse(value)` works.
  const object = gjson(data, '{shootLocation,description,clips.#.title,"descriptions":clips.#.description}');
  assert.equal(typeof object, "string");
  assert.deepEqual(JSON.parse(object), {
    shootLocation: "Here",
    description: "Desc",
    title: ["T1", "T2"],
    descriptions: ["D1", "D2"],
  });
  assert.deepEqual(gjson(data, 'terms|#(taxonomy=="product_tag")#.name'), ["Tag"]);
});

test("gjson rejects unknown modifiers", () => {
  assert.throws(() => gjson({ a: 1 }, "a.@modify"), /unsupported GJSON modifier/);
});

test("dig reads nested values with ordered fallbacks", () => {
  const data = { a: { b: ["c", "d"], f: { g: "h" } } };
  assert.equal(dig(data, "a", "b", 1), "d");
  assert.equal(dig(data, "a", ["e", "f"], "g"), "h");
  assert.equal(dig(data, "a", "f", ["missing", "g"]), "h");
  assert.equal(dig(data, "a", "b", -1), "d");
  assert.equal(dig(data, "a", "z", "g"), null);
  assert.equal(dig({ a: null }, "a", "b"), null);
});

test("replace_all rewrites every value under a key", () => {
  const data = { a: { b: ["c", "d"], f: { g: "h" } } };
  const upper = value => String(value).toUpperCase();
  assert.deepEqual(replace_all(data, "g", upper), { a: { b: ["c", "d"], f: { g: "H" } } });
  assert.deepEqual(replace_all(data, "b", upper), { a: { b: ["C", "D"], f: { g: "h" } } });
  assert.deepEqual(replace_all(data, "z", upper), data);
  // The input is not mutated.
  assert.deepEqual(data, { a: { b: ["c", "d"], f: { g: "h" } } });
});

test("replace_at rewrites only the targeted path", () => {
  const data = { a: { b: ["c", "d"], f: { g: "h" } } };
  const upper = value => String(value).toUpperCase();
  assert.deepEqual(replace_at(data, ["a", "f", "g"], upper), { a: { b: ["c", "d"], f: { g: "H" } } });
  assert.deepEqual(replace_at(data, ["a", "b"], upper), { a: { b: ["C", "D"], f: { g: "h" } } });
  assert.deepEqual(replace_at(data, ["a", "z", "g"], upper), data);
});

test("slugify builds lodash-style kebab slugs", () => {
  assert.equal(slugify("ABCD1234 Sample Scene"), "abcd1234-sample-scene");
  assert.equal(slugify("She's Gonna Squirt"), "shes-gonna-squirt");
  assert.equal(slugify("BrazzersVR"), "brazzers-vr");
  assert.equal(slugify("Café Delight"), "cafe-delight");
  assert.equal(slugify("  Big  Tits  "), "big-tits");
});

test("altwolia clean_text strips tags and normalises line breaks", () => {
  assert.equal(altwolia.clean_text("A <b>bold</b> scene"), "A bold scene");
  assert.equal(altwolia.clean_text("one<br>two<br/>three"), "one\ntwo\nthree");
  assert.equal(altwolia.clean_text("Tom &amp; Jerry &quot;quoted&quot;"), "Tom & Jerry \"quoted\"");
});

test("altwolia scene-number helpers mirror the upstream utils", () => {
  assert.equal(altwolia.without_scene_number("Movie, Scene 2"), "Movie");
  assert.equal(altwolia.without_scene_number("Movie - Scene #3"), "Movie");
  assert.equal(altwolia.same_title("Movie Scene 2", "movie scene 2"), true);
  assert.equal(altwolia.same_title("Movie", "Other"), false);
  const raw = { movie_title: "Sample Movie", clip_path: "/media/sample_2" };
  assert.equal(altwolia.append_scene_number({ title: "Sample Movie" }, raw).title, "Sample Movie, Scene 2");
  assert.equal(altwolia.append_scene_number({ title: "Sample Movie" }, raw, " - ").title, "Sample Movie - Scene 2");
  // Already-numbered titles and mismatched movie titles are left untouched.
  assert.equal(altwolia.append_scene_number({ title: "Movie, Scene 9" }, raw).title, "Movie, Scene 9");
  assert.equal(altwolia.append_scene_number({ title: "Other" }, raw).title, "Other");
});

test("altwolia url builders and partner studios follow the network maps", () => {
  assert.equal(
    altwolia.build_scene_url("OpenLife", "AshleyFires", "sample-scene", 123),
    "https://www.openlife.com/en/video/ashleyfires/sample-scene/123",
  );
  assert.equal(
    altwolia.build_gallery_url("openlife", "sample-set", 9),
    "https://www.openlife.com/en/photo/sample-set/9",
  );
  assert.equal(
    altwolia.own_site_url({ sitename: "devonlee", url_title: "clip", clip_id: 7 }, "openlife"),
    "https://www.openlife.com/en/video/devonlee/clip/7",
  );
  assert.deepEqual(
    altwolia.partner_studio({ channels: [{ type: "Partner Channel", name: "Hardx" }] }),
    { name: "HardX" },
  );
  assert.deepEqual(
    altwolia.partner_studio({ channels: [{ type: "Partner Channel", name: "Some Studio" }] }),
    { name: "Some Studio" },
  );
  // "Bonus Content" is explicitly not a partner studio.
  assert.equal(altwolia.partner_studio({ channels: [{ type: "Partner Channel", name: "Bonus Content" }] }), null);
  assert.equal(altwolia.partner_studio({ channels: [{ type: "Network Channel", name: "X" }] }), null);
});

test("replace honours Go-derived flags and named groups", () => {
  // (?s) => dotAll: `.` must cross newlines when the rule requests it.
  assert.equal(
    replace("head\ndatePublished: 2020-05-06\ntail", [
      { regex: ".*datePublished: (\\d{4}-\\d{2}-\\d{2}).*", with: "$1", flags: "s" },
    ]),
    "2020-05-06",
  );
  // (?i) => case-insensitive.
  assert.equal(
    replace("VRBANGERS_My_Scene_oculus", [
      { regex: "^(vrbangers)_(.+)_oculus", with: "https://$1.com/$2", flags: "i" },
    ]),
    "https://VRBANGERS.com/My_Scene",
  );
  // Python/Go named groups become JS (?<name>) with $<name> replacement.
  assert.equal(
    replace("https://a.com/x__SEP__https://cdn.mjedge.net/p/name.jpg?w=1", [
      {
        regex: "https://(?<domain>[^/]+).+__SEP__https://([^/]+mjedge\\.net)/(?<path>[^?]+).+",
        with: "https://$<domain>/$<path>",
      },
    ]),
    "https://a.com/p/name.jpg",
  );
});

test("base64 helpers round-trip bytes and UTF-8 text", () => {
  assert.equal(base64_encode(""), "");
  assert.equal(base64_encode("f"), "Zg==");
  assert.equal(base64_encode("fo"), "Zm8=");
  assert.equal(base64_encode("foo"), "Zm9v");
  assert.equal(base64_encode("hello wasm"), "aGVsbG8gd2FzbQ==");
  assert.equal(base64_encode("你好"), "5L2g5aW9");

  assert.deepEqual(Array.from(base64_decode("aGVsbG8gd2FzbQ==")), Array.from(Buffer.from("hello wasm")));
  assert.deepEqual(Array.from(base64_decode("5L2g5aW9")), Array.from(Buffer.from("你好")));
  assert.equal(base64_decode("").length, 0);

  for (const sample of ["", "a", "ab", "abc", "ünïcode"]) {
    assert.equal(Buffer.from(base64_decode(base64_encode(sample))).toString("utf8"), sample);
  }
});

test("base64_decode rejects malformed input", () => {
  assert.throws(() => base64_decode("abc"));
  assert.throws(() => base64_decode("!!!!"));
  assert.throws(() => base64_decode("Zg==Zg=="));
});

test("browser_http merges config cookies and splits UA/cookie into CDP options", async () => {
  let captured;
  globalThis.__browser = (operation, args) => {
    captured = [operation, JSON.parse(args)];
    return JSON.stringify({ data: { text: "<html/>", url: "https://example.com/", title: "T" } });
  };
  const result = await browser_http(
    { config: { cookie: "a=1", user_agent: "UA/1" } },
    "https://example.com/x",
    { headers: { "X-Test": "y" } },
  );
  assert.equal(result, "<html/>");
  assert.equal(captured[0], "source");
  assert.equal(captured[1].cookies, "a=1");
  assert.equal(captured[1].user_agent, "UA/1");
  assert.deepEqual(captured[1].headers, { "X-Test": "y" });
  delete globalThis.__browser;
});

test("browser_http prefers explicit headers and can return page metadata", async () => {
  let captured;
  globalThis.__browser = (_, args) => {
    captured = JSON.parse(args);
    return JSON.stringify({ data: { text: "body", url: "https://example.com/final", title: "Final" } });
  };
  const result = await browser_http(
    { config: { cookie: "cfg=1", user_agent: "cfgUA" } },
    "https://example.com/",
    { headers: { Cookie: "script=2", "User-Agent": "scriptUA" }, include_headers: true },
  );
  assert.deepEqual(result, { text: "body", url: "https://example.com/final", title: "Final" });
  assert.equal(captured.cookies, "script=2");
  assert.equal(captured.user_agent, "scriptUA");
  assert.deepEqual(captured.headers, {});
  delete globalThis.__browser;
});

test("browser_json parses page source and rejects invalid JSON", async () => {
  globalThis.__browser = () => JSON.stringify({ data: { text: "{\"ok\":true}", url: "https://e.com/", title: "E" } });
  assert.deepEqual(await browser_json({}, "https://e.com/"), { ok: true });
  globalThis.__browser = () => JSON.stringify({ data: { text: "not json", url: "https://e.com/", title: "E" } });
  await assert.rejects(() => browser_json({}, "https://e.com/"), /valid JSON/);
  delete globalThis.__browser;
});

test("cdp and browser helpers pass structured arguments and unwrap envelopes", () => {
  const calls = [];
  globalThis.__cdp = (method, params, session) => {
    calls.push([method, JSON.parse(params), session]);
    return JSON.stringify({ data: { ok: true } });
  };
  assert.deepEqual(cdp("Page.navigate", { url: "https://e.com" }, "s1"), { ok: true });
  assert.deepEqual(calls[0], ["Page.navigate", { url: "https://e.com" }, "s1"]);

  globalThis.__browser = (operation, args) => {
    calls.push([operation, JSON.parse(args)]);
    return JSON.stringify({ data: { operation } });
  };
  assert.deepEqual(browser_open("https://e.com", { wait_ms: 50 }), { operation: "open" });
  assert.equal(calls[1][1].wait_ms, 50);
  assert.deepEqual(browser_set_cookies([{ name: "a", value: "1" }]), { operation: "set_cookies" });
  delete globalThis.__browser;
  delete globalThis.__cdp;
});

test("browser helpers surface host errors instead of falling back to http", () => {
  globalThis.__browser = () => JSON.stringify({ error: "browser is not configured; set SANDBROWSER_URL/SANDBROWSER_SANDBOX or CDP_URL" });
  assert.throws(() => browser_open("https://e.com"), /browser is not configured/);
  delete globalThis.__browser;
});

test("sql_query encodes the parameter array and unwraps the envelope", () => {
  let captured = null;
  globalThis.__sql = (sql, params) => {
    captured = { sql, params };
    return JSON.stringify({ data: [{ content_id: "abp00123" }] });
  };
  try {
    const rows = sql_query("SELECT content_id FROM derived_video WHERE content_id=$1", ["ABP-123"]);
    assert.equal(captured.sql, "SELECT content_id FROM derived_video WHERE content_id=$1");
    assert.equal(captured.params, JSON.stringify(["ABP-123"]));
    assert.deepEqual(rows, [{ content_id: "abp00123" }]);
  } finally {
    delete globalThis.__sql;
  }
});

test("sql_query surfaces host errors", () => {
  globalThis.__sql = () => JSON.stringify({ error: "SQL bridge is not configured; set SQL_DATABASE_URL" });
  assert.throws(() => sql_query("SELECT 1"), /SQL bridge is not configured/);
  delete globalThis.__sql;
});

test("OuterBrowser navigation enables FlareSolverr by default and accepts explicit zero", () => {
  const requests = [];
  globalThis.__outer_browser = (_, operation, args) => {
    assert.equal(operation, "navigate");
    requests.push(JSON.parse(args));
    return JSON.stringify({ data: { url: requests.at(-1).url } });
  };
  try {
    const browser = new OuterBrowser();
    browser.navigate("https://example.com/");
    browser.navigate("about:blank", { flaresolverr: 0 });
    assert.deepEqual(requests, [
      { url: "https://example.com/", flaresolverr: 1 },
      { url: "about:blank", flaresolverr: 0 },
    ]);
  } finally {
    delete globalThis.__outer_browser;
  }
});
