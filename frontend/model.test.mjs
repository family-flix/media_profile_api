import test from "node:test";
import assert from "node:assert/strict";
import { MediaModel } from "./model.mjs";

const reply = (data, status = 200, code = 0, msg = "") => ({ ok: status < 400, status, text: async () => JSON.stringify({ code, msg, data }) });
const searchData = { results: [{ id: "tv:1", source: "tmdb", name: "Fixture" }], sources: [{ source: "tmdb", count: 1, error: null }] };

class FakeSocket {
  constructor(url) { this.url = url; this.closed = false; }
  close() { this.closed = true; }
  emit(message) { this.onmessage?.({ data: JSON.stringify(message) }); }
}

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

test("switching to performer searches its own endpoint and tags detail requests", async () => {
  const calls = [];
  const model = new MediaModel(async (url, options) => {
    calls.push({ parsed: new URL(url, "http://localhost"), options });
    return calls.at(-1).parsed.pathname === "/performer/search"
      ? reply({ results: [{ id: "Jane", source: "actor", name: "Jane" }], sources: [] })
      : reply({ id: "Jane", source: "actor", name: "Jane", gender: "female" });
  });
  model.setResource("performer");
  assert.equal(model.state.draft.resource, "performer");
  model.setDraft({ keyword: "Jane" });
  await model.search();
  assert.equal(calls[0].parsed.pathname, "/performer/search");
  assert.equal(calls[0].parsed.searchParams.get("keyword"), "Jane");
  assert.equal(new URLSearchParams(model.searchParams()).get("resource"), "performer");
  await model.openDetails(model.state.search.results[0]);
  assert.equal(calls[1].parsed.pathname, "/performer/details");
  assert.equal(model.state.detail.resource, "performer");
  assert.equal(model.state.detail.data.name, "Jane");
});

test("gallery lookup fetches a source URL and opens the detail", async () => {
  let called;
  const model = new MediaModel(async (url, options) => {
    called = { parsed: new URL(url, "http://localhost"), options };
    return reply({ id: "g1", source: "stashdb", title: "Gallery", performers: [] });
  });
  model.setResource("gallery");
  await model.lookup({ source: "stashdb", url: "https://stashdb.example/galleries/1" });
  assert.equal(called.parsed.pathname, "/gallery/details/url");
  assert.equal(called.parsed.searchParams.get("source"), "stashdb");
  assert.equal(called.parsed.searchParams.get("url"), "https://stashdb.example/galleries/1");
  assert.equal(called.options.method, "GET");
  assert.equal(model.state.detail.open, true);
  assert.equal(model.state.detail.resource, "gallery");
  assert.equal(model.state.detail.data.title, "Gallery");
});

test("image fragment lookup posts JSON fields to the fragment endpoint", async () => {
  let called;
  const model = new MediaModel(async (url, options) => {
    called = { parsed: new URL(url, "http://localhost"), options };
    return reply({ id: "i1", source: "stashdb", catalog_number: "ABC-123" });
  });
  model.setResource("image");
  await model.lookup({ source: "stashdb", catalog_number: "ABC-123", filename: "abc.jpg" });
  assert.equal(called.parsed.pathname, "/image/fragment");
  assert.equal(called.parsed.searchParams.size, 0);
  assert.equal(called.options.method, "POST");
  assert.equal(called.options.headers["content-type"], "application/json");
  assert.deepEqual(JSON.parse(called.options.body), { source: "stashdb", catalog_number: "ABC-123", filename: "abc.jpg" });
  assert.equal(model.state.detail.resource, "image");
  assert.equal(model.state.detail.data.catalog_number, "ABC-123");
});

test("lookup validates the source and HTTPS before fetching", async () => {
  const model = new MediaModel(async () => assert.fail("invalid lookup reached fetch"));
  model.setResource("gallery");
  await model.lookup({ source: "", url: "https://x.example" });
  assert.match(model.state.lookup.error, /选择一个来源/);
  await model.lookup({ source: "stashdb", url: "http://x.example" });
  assert.match(model.state.lookup.error, /HTTPS/);
  await model.lookup({ source: "stashdb" });
  assert.match(model.state.lookup.error, /链接|片段/);
});

test("default media search streams results over the socket and finalizes on done", async () => {
  const sockets = [];
  const model = new MediaModel(async () => assert.fail("ws mode must not fetch"), "", url => {
    const socket = new FakeSocket(url);
    sockets.push(socket);
    return socket;
  });
  assert.equal(model.state.draft.mode, "ws");
  model.setDraft({ keyword: " Fixture " });
  await model.search();
  const socket = sockets[0];
  const parsed = new URL(socket.url, "http://localhost");
  assert.equal(parsed.pathname, "/ws/search");
  assert.equal(parsed.searchParams.get("keyword"), "Fixture");
  assert.equal(parsed.searchParams.get("page"), "1");
  socket.emit({ type: "source", source: "a", version: "1", weight: 10, elapsed_ms: 5, count: 1, results: [{ id: "a1", source: "a" }] });
  assert.equal(model.state.search.results.length, 1);
  assert.equal(model.state.search.sources.length, 1);
  assert.equal(model.state.search.loading, true);
  socket.emit({ type: "source", source: "b", version: "1", weight: 5, elapsed_ms: 6, count: 1, results: [{ id: "b1", source: "b" }] });
  assert.deepEqual(model.state.search.results.map(row => row.id), ["a1", "b1"]);
  socket.emit({ type: "done", page: 1, returned_results: 2, results: [{ id: "b1", source: "b" }, { id: "a1", source: "a" }], sources: [{ source: "a" }, { source: "b" }], script_errors: { broken: "invalid script" }, all_failed: false });
  assert.equal(model.state.search.completed, true);
  assert.equal(model.state.search.loading, false);
  assert.deepEqual(model.state.search.results.map(row => row.id), ["b1", "a1"]);
  assert.equal(model.state.scriptErrors.broken, "invalid script");
  assert.equal(socket.closed, true);
});

test("ws error and all-failed done surface search errors", async () => {
  const sockets = [];
  const model = new MediaModel(async () => assert.fail("ws mode must not fetch"), "", url => { const socket = new FakeSocket(url); sockets.push(socket); return socket; });
  model.setDraft({ keyword: "First" });
  await model.search();
  sockets[0].emit({ type: "error", msg: "upstream rejected" });
  assert.equal(model.state.search.error, "upstream rejected");
  assert.equal(model.state.search.loading, false);
  model.setDraft({ keyword: "Second" });
  await model.search();
  sockets[1].emit({ type: "done", page: 1, returned_results: 0, results: [], sources: [], script_errors: {}, all_failed: true });
  assert.equal(model.state.search.error, "all sources failed");
  assert.equal(model.state.search.completed, true);
});

test("starting a new search closes the previous socket", async () => {
  const sockets = [];
  const model = new MediaModel(async () => assert.fail("ws mode must not fetch"), "", url => { const socket = new FakeSocket(url); sockets.push(socket); return socket; });
  model.setDraft({ keyword: "First" });
  await model.search();
  model.setDraft({ keyword: "Second" });
  await model.search();
  assert.equal(sockets[0].closed, true);
  assert.equal(sockets[1].closed, false);
});

test("sync mode bypasses the socket factory even when one is available", async () => {
  let called;
  const model = new MediaModel(
    async url => { called = new URL(url, "http://localhost"); return reply(searchData); },
    "?mode=sync",
    () => assert.fail("sync mode must not open a socket"),
  );
  assert.equal(model.state.draft.mode, "sync");
  model.setDraft({ keyword: "Fixture" });
  await model.search();
  assert.equal(called.pathname, "/search");
  assert.equal(model.state.search.completed, true);
  assert.equal(new URLSearchParams(model.searchParams()).get("mode"), "sync");
});

test("without a socket factory media search falls back to HTTP", async () => {
  let called;
  const model = new MediaModel(async url => { called = new URL(url, "http://localhost"); return reply(searchData); });
  assert.equal(model.wsSearchSupported(), false);
  model.setDraft({ keyword: "Fixture" });
  await model.search();
  assert.equal(called.pathname, "/search");
  assert.equal(model.state.search.completed, true);
});

test("source filter narrows visible results while keeping full-list indices", async () => {
  const model = new MediaModel(async () => reply({
    results: [
      { id: "a1", source: "a" },
      { id: "b1", source: "b" },
      { id: "a2", source: "a" },
    ],
    sources: [{ source: "a", count: 2, error: null }, { source: "b", count: 1, error: null }],
  }));
  model.setDraft({ keyword: "Fixture" });
  await model.search();
  assert.deepEqual(model.filteredResults().map(({ item, index }) => [item.id, index]), [["a1", 0], ["b1", 1], ["a2", 2]]);
  model.toggleSourceFilter("a");
  assert.deepEqual(model.state.search.sourceFilter, ["a"]);
  assert.deepEqual(model.filteredResults().map(({ item, index }) => [item.id, index]), [["a1", 0], ["a2", 2]]);
  model.toggleSourceFilter("b");
  assert.deepEqual(model.state.search.sourceFilter, ["a", "b"]);
  assert.deepEqual(model.filteredResults().map(({ item }) => item.id), ["a1", "b1", "a2"]);
  model.clearSourceFilter();
  assert.deepEqual(model.state.search.sourceFilter, []);
  assert.equal(model.filteredResults().length, 3);
});

test("a new search or resource switch clears the source filter", async () => {
  const model = new MediaModel(async () => reply({
    results: [{ id: "a1", source: "a" }],
    sources: [{ source: "a", count: 1, error: null }],
  }));
  model.setDraft({ keyword: "Fixture" });
  await model.search();
  model.toggleSourceFilter("a");
  assert.deepEqual(model.state.search.sourceFilter, ["a"]);
  await model.search();
  assert.deepEqual(model.state.search.sourceFilter, []);
  model.toggleSourceFilter("a");
  model.setResource("performer");
  assert.deepEqual(model.state.search.sourceFilter, []);
});

test("the source picker query filters names without changing selection or requests", async () => {
  let called;
  const model = new MediaModel(async url => { called = new URL(url, "http://localhost"); return reply(searchData); });
  model.setSourceQuery("TM");
  assert.equal(model.state.draft.sourceQuery, "TM");
  model.toggleSource("tmdb");
  assert.deepEqual(model.state.draft.sources, ["tmdb"]);
  assert.equal(model.state.draft.sourceQuery, "TM");
  model.setDraft({ keyword: "Fixture" });
  await model.search();
  assert.equal(called.searchParams.has("sourceQuery"), false);
  assert.equal(called.searchParams.get("sources"), "tmdb");
});

test("toggling a popup source refreshes the displayed results without searching again", async () => {
  let calls = 0;
  const model = new MediaModel(async () => {
    calls += 1;
    return reply({
      results: [{ id: "a1", source: "a" }, { id: "b1", source: "b" }],
      sources: [{ source: "a", count: 1, error: null }, { source: "b", count: 1, error: null }],
    });
  });
  model.setDraft({ keyword: "Fixture" });
  await model.search();
  assert.equal(calls, 1);
  model.toggleSource("a");
  assert.deepEqual(model.state.draft.sources, ["a"]);
  assert.deepEqual(model.state.search.sourceFilter, ["a"]);
  assert.deepEqual(model.filteredResults().map(({ item }) => item.id), ["a1"]);
  assert.equal(calls, 1);
  model.toggleSource("b");
  assert.deepEqual(model.state.search.sourceFilter, ["a", "b"]);
  assert.deepEqual(model.filteredResults().map(({ item }) => item.id), ["a1", "b1"]);
  model.toggleSource("a");
  model.toggleSource("b");
  assert.deepEqual(model.state.draft.sources, []);
  assert.deepEqual(model.state.search.sourceFilter, []);
  assert.deepEqual(model.filteredResults().map(({ item }) => item.id), ["a1", "b1"]);
  assert.equal(calls, 1);
});

const worksPage = ids => ids.map(id => ({ id, source: "r18dev", name: `Work ${id}`, release_date: "2024-01-02" }));

test("performer details keep inline works and load further pages on demand", async () => {
  const calls = [];
  const model = new MediaModel(async url => {
    const parsed = new URL(url, "http://localhost");
    calls.push(parsed);
    if (parsed.pathname === "/performer/details") {
      return reply({ id: "a1", source: "r18dev", name: "Actor", works: worksPage(["w1", "w2"]) });
    }
    const page = parsed.searchParams.get("page");
    if (page === "2") return reply({ page: 2, results: worksPage(["w2", "w3"]) });
    return reply({ page: 3, results: worksPage(["w4"]) });
  });
  model.setResource("performer");
  await model.openDetails({ source: "r18dev", id: "a1", name: "Actor" });
  assert.deepEqual(model.state.detail.works.map(work => work.id), ["w1", "w2"]);
  assert.equal(model.state.detail.worksCompleted, false);
  await model.loadMoreWorks();
  const worksCall = calls.at(-1);
  assert.equal(worksCall.pathname, "/performer/works");
  assert.equal(worksCall.searchParams.get("source"), "r18dev");
  assert.equal(worksCall.searchParams.get("id"), "a1");
  assert.equal(worksCall.searchParams.get("page"), "2");
  assert.deepEqual(model.state.detail.works.map(work => work.id), ["w1", "w2", "w3"]);
  assert.equal(model.state.detail.worksPage, 2);
  assert.equal(model.state.detail.worksCompleted, false);
  await model.loadMoreWorks();
  assert.equal(calls.at(-1).searchParams.get("page"), "3");
  assert.deepEqual(model.state.detail.works.map(work => work.id), ["w1", "w2", "w3", "w4"]);
  assert.equal(model.state.detail.worksCompleted, true);
  const count = calls.length;
  await model.loadMoreWorks();
  assert.equal(calls.length, count);
});

test("loadMoreWorks skips overlapping calls and completes on an empty page", async () => {
  let pending;
  let worksCalls = 0;
  const model = new MediaModel((url, options) => {
    const parsed = new URL(url, "http://localhost");
    if (parsed.pathname === "/performer/details") {
      return Promise.resolve(reply({ id: "a1", source: "r18dev", works: worksPage(["w1"]) }));
    }
    worksCalls += 1;
    return new Promise(resolve => { pending = { resolve, parsed, options }; });
  });
  model.setResource("performer");
  await model.openDetails({ source: "r18dev", id: "a1" });
  const first = model.loadMoreWorks();
  assert.equal(model.state.detail.worksLoading, true);
  await model.loadMoreWorks();
  assert.equal(worksCalls, 1);
  pending.resolve(reply({ page: 2, results: [] }));
  await first;
  assert.equal(model.state.detail.worksLoading, false);
  assert.equal(model.state.detail.worksCompleted, true);
  assert.deepEqual(model.state.detail.works.map(work => work.id), ["w1"]);
  await model.loadMoreWorks();
  assert.equal(worksCalls, 1);
});

test("loadMoreWorks surfaces errors for retry and ignores late pages after closing", async () => {
  const pending = [];
  let worksCalls = 0;
  const model = new MediaModel((url, options) => {
    const parsed = new URL(url, "http://localhost");
    if (parsed.pathname === "/performer/details") {
      return Promise.resolve(reply({ id: "a1", source: "r18dev", works: worksPage(["w1"]) }));
    }
    worksCalls += 1;
    return new Promise(resolve => pending.push({ resolve, parsed, options }));
  });
  model.setResource("performer");
  await model.openDetails({ source: "r18dev", id: "a1" });
  const failed = model.loadMoreWorks();
  pending.shift().resolve(reply(null, 500, 1, "upstream failed"));
  await failed;
  assert.equal(model.state.detail.worksError, "upstream failed");
  assert.equal(model.state.detail.worksLoading, false);
  const retried = model.loadMoreWorks();
  assert.equal(model.state.detail.worksError, "");
  assert.equal(model.state.detail.worksLoading, true);
  assert.equal(worksCalls, 2);
  model.closeDetails();
  pending.shift().resolve(reply({ page: 2, results: worksPage(["w2", "w3"]) }));
  await retried;
  assert.deepEqual(model.state.detail.works.map(work => work.id), ["w1"]);
  assert.equal(model.state.detail.worksPage, 1);
  assert.equal(model.state.detail.worksLoading, false);
});
