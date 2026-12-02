import test from "node:test";
import assert from "node:assert/strict";
import { MediaModel } from "./model.mjs";

const reply = (data, status = 200, code = 0, msg = "") => ({ ok: status < 400, status, text: async () => JSON.stringify({ code, msg, data }) });
const searchData = { results: [{ id: "tv:1", source: "tmdb", name: "Fixture" }], sources: [{ source: "tmdb", count: 1, error: null }] };

test("script metadata and errors load without changing selected sources", async () => {
  const model = new MediaModel(async url => {
    assert.equal(new URL(url, "http://localhost").pathname, "/scripts");
    return reply({ list: [{ id: "tmdb", name: "TMDB", weight: 100 }], errors: { broken: "invalid script" } });
  }, "?sources=tmdb");
  await model.loadScripts();
  assert.equal(model.state.scripts[0].weight, 100);
  assert.equal(model.state.scriptErrors.broken, "invalid script");
  assert.equal(model.state.scriptsLoading, false);
  assert.deepEqual(model.state.draft.sources, ["tmdb"]);
});

test("default aggregate request omits sources and adult flag, parses results and statuses", async () => {
  let called;
  const model = new MediaModel(async url => { called = new URL(url, "http://localhost"); return reply(searchData); });
  model.setDraft({ keyword: " 三体 " });
  await model.search();
  assert.equal(called.searchParams.get("keyword"), "三体");
  assert.equal(called.searchParams.has("sources"), false);
  assert.equal(called.searchParams.has("include_adult"), false);
  assert.deepEqual(model.state.search.results, searchData.results);
  assert.deepEqual(model.state.search.sources, searchData.sources);
  assert.equal(model.state.search.completed, true);
});

test("URL aliases, selected sources and adult flag survive pagination; drafts do not change submitted query", async () => {
  const calls = [];
  const model = new MediaModel(async url => { calls.push(new URL(url, "http://localhost")); return reply(searchData); }, "?q=A%26B&source=tmdb,fixture&include_adult=true&page=2");
  await model.search(model.initialPage);
  model.setDraft({ keyword: "Other", sources: [] });
  await model.pageBy(1);
  assert.equal(calls[1].searchParams.get("keyword"), "A&B");
  assert.equal(calls[1].searchParams.get("sources"), "tmdb,fixture");
  assert.equal(calls[1].searchParams.get("include_adult"), "true");
  assert.equal(calls[1].searchParams.get("page"), "3");
  assert.equal(new URLSearchParams(model.searchParams()).get("keyword"), "A&B");
});

test("empty or invalid keywords and out-of-range pages never reach fetch", async () => {
  const model = new MediaModel(async () => assert.fail("invalid input reached fetch"));
  for (const keyword of [" ", "x".repeat(81), "bad\nvalue"]) {
    model.setDraft({ keyword });
    await model.search();
    assert.ok(model.state.search.error);
  }
  model.setDraft({ keyword: "Valid" });
  await model.search(0);
  await model.search(51);
});

test("partial failures retain results and all-failed responses retain per-source errors", async () => {
  const sources = [{ source: "blocked", count: 0, error: "upstream rejected request" }];
  const model = new MediaModel(async () => reply({ ...searchData, sources }));
  model.setDraft({ keyword: "Fixture" });
  await model.search();
  assert.equal(model.state.search.results.length, 1);
  assert.equal(model.state.search.sources[0].error, sources[0].error);
  model.fetcher = async () => reply({ results: [], sources }, 502, 1002, "all sources failed");
  await model.search();
  assert.equal(model.state.search.error, "all sources failed");
  assert.deepEqual(model.state.search.sources, sources);
  assert.deepEqual(model.state.search.results, []);
});

test("a late earlier search cannot replace a newer result, even if fetch ignores abort", async () => {
  const pending = [];
  const model = new MediaModel((url, options) => new Promise(resolve => pending.push({ resolve, options })));
  model.setDraft({ keyword: "First" });
  const first = model.search();
  model.setDraft({ keyword: "Second" });
  const second = model.search();
  assert.equal(pending[0].options.signal.aborted, true);
  pending[1].resolve(reply({ ...searchData, results: [{ id: "new" }] }));
  await second;
  pending[0].resolve(reply({ ...searchData, results: [{ id: "old" }] }));
  await first;
  assert.equal(model.state.search.results[0].id, "new");
  assert.equal(model.state.search.loading, false);
});

test("details preserve opaque IDs, expose TMDB-style fields and support season selection", async () => {
  const item = { source: "fixture", id: "/?v=a&token=b" };
  const data = { ...item, media_type: "tv", name: "Fixture", credits: { cast: [], crew: [] }, seasons: [{ episodes: [] }, { episodes: [{ episode_number: 1, name: "Episode" }] }] };
  const model = new MediaModel(async url => {
    const parsed = new URL(url, "http://localhost");
    assert.equal(parsed.pathname, "/details");
    assert.equal(parsed.searchParams.get("id"), item.id);
    assert.equal(parsed.searchParams.get("source"), item.source);
    return reply(data);
  });
  await model.openDetails(item);
  assert.deepEqual(model.state.detail.data, data);
  model.setSeason(1);
  assert.equal(model.state.detail.seasonIndex, 1);
  model.setSeason(-1);
  model.setSeason(2);
  assert.equal(model.state.detail.seasonIndex, 1);
});

test("switching or closing details ignores late responses and resets selected season", async () => {
  const pending = [];
  const model = new MediaModel((url, options) => new Promise(resolve => pending.push({ resolve, options })));
  const first = model.openDetails({ source: "fixture", id: "1" });
  const second = model.openDetails({ source: "fixture", id: "2" });
  pending[1].resolve(reply({ id: "2" }));
  await second;
  pending[0].resolve(reply({ id: "1" }));
  await first;
  assert.equal(model.state.detail.data.id, "2");
  assert.equal(pending[0].options.signal.aborted, true);
  const third = model.openDetails({ source: "fixture", id: "3" });
  model.closeDetails();
  pending[2].resolve(reply({ id: "3" }));
  await third;
  assert.equal(model.state.detail.open, false);
  assert.equal(model.state.detail.data, null);
});

test("a series opens on its first regular season and still allows switching to specials", async () => {
  const model = new MediaModel(async () => reply({ seasons: [{ season_number: 0, episodes: [] }, { season_number: 1, episodes: [] }] }));
  await model.openDetails({ source: "tmdb", id: "tv:1" });
  assert.equal(model.state.detail.seasonIndex, 1);
  model.setSeason(0);
  assert.equal(model.state.detail.seasonIndex, 0);
});

test("HTTP errors and non-JSON responses are visible without leaking an HTML response", async () => {
  const model = new MediaModel(async () => ({ ok: false, status: 502, text: async () => "<html>upstream page</html>" }));
  await model.openDetails({ source: "fixture", id: "1" });
  assert.match(model.state.detail.error, /HTTP 502/);
  assert.doesNotMatch(model.state.detail.error, /<html>/);
  assert.equal(model.state.detail.loading, false);
});
