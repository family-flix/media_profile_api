const RESOURCES = ["media", "performer", "gallery", "image"];
const SEARCHABLE = ["media", "performer"];

function parseResource(value) {
  return RESOURCES.includes(value) ? value : "media";
}

function worksState() {
  return { works: [], worksPage: 1, worksLoading: false, worksCompleted: false, worksError: "", worksPageSize: 0 };
}

export class MediaModel {
  constructor(fetcher = globalThis.fetch.bind(globalThis), initial = "", socketFactory = null) {
    this.fetcher = fetcher;
    this.socketFactory = socketFactory;
    this.listeners = new Set();
    const params = new URLSearchParams(initial);
    const page = Number(params.get("page") || 1);
    this.state = {
      scripts: [], scriptErrors: {}, scriptsLoading: true, scriptsError: "",
      draft: {
        resource: parseResource(params.get("resource")),
        keyword: params.get("keyword") || params.get("q") || "",
        sourceQuery: "",
        sources: (params.get("sources") || params.get("source") || params.get("platform") || "").split(",").filter(Boolean),
        includeAdult: params.get("include_adult") === "true",
        mode: params.get("mode") === "sync" ? "sync" : "ws",
      },
      query: null,
      search: { loading: false, error: "", results: [], sources: [], page: 1, completed: false, sourceFilter: [] },
      lookup: { loading: false, error: "" },
      detail: { open: false, item: null, loading: false, error: "", data: null, seasonIndex: 0, resource: "media", ...worksState() },
    };
    this.initialPage = Number.isInteger(page) && page >= 1 && page <= 50 ? page : 1;
  }

  subscribe(listener) {
    this.listeners.add(listener);
    listener(this.state, "all");
    return () => this.listeners.delete(listener);
  }

  emit(part) {
    for (const listener of this.listeners) listener(this.state, part);
  }

  async request(path, params = {}, signal, options = {}) {
    const query = new URLSearchParams(params).toString();
    const headers = { Accept: "application/json", ...(options.headers || {}) };
    const request = { signal, headers, method: options.method || "GET" };
    if (options.body != null) request.body = options.body;
    const response = await this.fetcher(query ? `${path}?${query}` : path, request);
    const text = await response.text();
    let body;
    try { body = JSON.parse(text); }
    catch { throw new Error(`接口未返回 JSON（HTTP ${response.status}），请确认服务已启动。`); }
    if (!response.ok || body.code !== 0) {
      const error = new Error(body.msg || `请求失败（HTTP ${response.status}）`);
      error.data = body.data;
      throw error;
    }
    return body.data;
  }

  async loadScripts() {
    this.state.scriptsLoading = true;
    this.state.scriptsError = "";
    this.emit("scripts");
    try {
      const data = await this.request("/scripts");
      this.state.scripts = data.list;
      this.state.scriptErrors = data.errors || {};
    } catch (error) {
      this.state.scriptsError = error.message;
    } finally {
      this.state.scriptsLoading = false;
      this.emit("scripts");
    }
  }

  setDraft(patch) {
    Object.assign(this.state.draft, patch);
    this.emit("form");
  }

  toggleSource(id) {
    const sources = this.state.draft.sources;
    const next = sources.includes(id) ? sources.filter(value => value !== id) : [...sources, id];
    this.state.draft.sources = next;
    this.state.search.sourceFilter = [...next];
    this.emit("form");
    this.emit("search");
  }

  clearSources() {
    this.state.draft.sources = [];
    this.state.draft.includeAdult = false;
    this.state.draft.sourceQuery = "";
    this.state.search.sourceFilter = [];
    this.emit("form");
    this.emit("search");
  }

  setSourceQuery(value) {
    this.setDraft({ sourceQuery: String(value || "") });
  }

  setMode(mode) {
    if (mode !== "ws" && mode !== "sync") return;
    this.setDraft({ mode });
  }

  wsSearchSupported() {
    return typeof this.socketFactory === "function";
  }

  setResource(resource) {
    const next = parseResource(resource);
    if (next === this.state.draft.resource) return;
    this.searchController?.abort();
    this.lookupController?.abort();
    this.state.draft.resource = next;
    this.state.query = null;
    this.state.search = { loading: false, error: "", results: [], sources: [], page: 1, completed: false, sourceFilter: [] };
    this.state.lookup = { loading: false, error: "" };
    this.worksController?.abort();
    this.worksController = null;
    this.state.detail = { open: false, item: null, loading: false, error: "", data: null, seasonIndex: 0, resource: next, ...worksState() };
    this.emit("resource");
  }

  async search(page = 1, reuseQuery = false) {
    if (!SEARCHABLE.includes(this.state.draft.resource)) return;
    const query = reuseQuery && this.state.query ? this.state.query : {
      ...this.state.draft, keyword: this.state.draft.keyword.trim(), sources: [...this.state.draft.sources],
    };
    if (!query.keyword || [...query.keyword].length > 80 || /[\u0000-\u001f\u007f-\u009f]/u.test(query.keyword)) {
      this.state.search.error = query.resource === "performer" ? "请输入 1–80 字的演员名称或关键词。" : "请输入 1–80 字的影视名称或关键词。";
      this.emit("search");
      return;
    }
    if (!Number.isInteger(page) || page < 1 || page > 50) return;
    this.searchController?.abort();
    this.searchSocket?.close();
    this.searchSocket = null;
    const controller = new AbortController();
    this.searchController = controller;
    this.closeDetails();
    this.state.query = query;
    this.state.search = { loading: true, error: "", results: [], sources: [], page, completed: false, sourceFilter: [...query.sources] };
    this.emit("search");
    const params = { keyword: query.keyword, page: String(page) };
    if (query.sources.length) params.sources = query.sources.join(",");
    if (query.includeAdult) params.include_adult = "true";
    if (this.wsSearchSupported() && query.mode !== "sync" && query.resource === "media") {
      this.searchWs(controller, params);
      return;
    }
    const path = query.resource === "media" ? "/search" : `/${query.resource}/search`;
    try {
      const data = await this.request(path, params, controller.signal);
      if (this.searchController !== controller) return;
      this.state.search.results = data.results;
      this.state.search.sources = data.sources;
      this.state.search.completed = true;
      this.state.scriptErrors = data.script_errors || {};
    } catch (error) {
      if (this.searchController !== controller) return;
      this.state.search.error = error.message;
      this.state.search.sources = error.data?.sources || [];
    } finally {
      if (this.searchController === controller) {
        this.state.search.loading = false;
        this.emit("search");
      }
    }
  }

  wsUrl(path, params) {
    const query = new URLSearchParams(params).toString();
    const location = globalThis.location;
    const base = location && location.host
      ? `${location.protocol === "https:" ? "wss:" : "ws:"}//${location.host}`
      : "";
    return `${base}${path}${query ? `?${query}` : ""}`;
  }

  searchWs(controller, params) {
    let socket;
    try {
      socket = this.socketFactory(this.wsUrl("/ws/search", params));
    } catch (error) {
      this.state.search.error = error?.message || "无法建立实时连接";
      this.state.search.loading = false;
      this.emit("search");
      return;
    }
    this.searchSocket = socket;
    const collected = [];
    const sourceMap = new Map();
    const current = () => this.searchController === controller;
    const fail = message => {
      if (!current() || this.state.search.completed) return;
      this.state.search.error = message;
      this.state.search.loading = false;
      this.emit("search");
    };
    controller.signal.addEventListener("abort", () => { try { socket.close(); } catch { /* already closed */ } }, { once: true });
    socket.onmessage = event => {
      if (!current()) return;
      let message;
      try { message = JSON.parse(event.data); } catch { return; }
      if (message.type === "source") {
        sourceMap.set(message.source, {
          source: message.source, version: message.version, weight: message.weight,
          elapsed_ms: message.elapsed_ms, count: message.count, error: message.error,
        });
        if (Array.isArray(message.results)) collected.push(...message.results);
        this.state.search.results = collected.slice();
        this.state.search.sources = [...sourceMap.values()];
        this.emit("search");
      } else if (message.type === "done") {
        this.state.search.results = Array.isArray(message.results) ? message.results : collected.slice();
        this.state.search.sources = Array.isArray(message.sources) ? message.sources : [...sourceMap.values()];
        this.state.scriptErrors = message.script_errors || {};
        this.state.search.completed = true;
        this.state.search.loading = false;
        if (message.all_failed && !this.state.search.results.length) this.state.search.error = "all sources failed";
        this.searchSocket = null;
        this.emit("search");
        try { socket.close(); } catch { /* already closed */ }
      } else if (message.type === "error") {
        fail(message.msg || "搜索失败");
      }
    };
    socket.onerror = () => fail("实时连接出错");
    socket.onclose = () => {
      if (!current()) return;
      this.searchSocket = null;
      if (!this.state.search.completed && !this.state.search.error && this.state.search.loading) {
        this.state.search.error = "实时连接已关闭";
        this.state.search.loading = false;
        this.emit("search");
      }
    };
  }

  pageBy(offset) {
    return this.search(this.state.search.page + offset, true);
  }

  toggleSourceFilter(id) {
    if (!id) return;
    const filter = this.state.search.sourceFilter;
    this.state.search.sourceFilter = filter.includes(id)
      ? filter.filter(value => value !== id)
      : [...filter, id];
    this.emit("search");
  }

  clearSourceFilter() {
    if (!this.state.search.sourceFilter.length) return;
    this.state.search.sourceFilter = [];
    this.emit("search");
  }

  filteredResults() {
    const { results, sourceFilter } = this.state.search;
    const indexed = results.map((item, index) => ({ item, index }));
    if (!sourceFilter.length) return indexed;
    const selected = new Set(sourceFilter);
    return indexed.filter(({ item }) => selected.has(item.source));
  }

  searchParams() {
    const query = this.state.query;
    if (!query) return "";
    const params = new URLSearchParams({ keyword: query.keyword });
    if (query.resource && query.resource !== "media") params.set("resource", query.resource);
    if (query.sources.length) params.set("sources", query.sources.join(","));
    if (query.includeAdult) params.set("include_adult", "true");
    if ((query.mode || "ws") === "sync") params.set("mode", "sync");
    if (this.state.search.page > 1) params.set("page", String(this.state.search.page));
    return params.toString();
  }

  async openDetails(item, resourceOverride = null) {
    this.detailController?.abort();
    this.worksController?.abort();
    this.worksController = null;
    const controller = new AbortController();
    this.detailController = controller;
    const resource = resourceOverride || this.state.query?.resource || this.state.draft.resource;
    const path = resource === "media" ? "/details" : `/${resource}/details`;
    this.state.detail = { open: true, item, loading: true, error: "", data: null, seasonIndex: 0, resource, ...worksState() };
    this.emit("detail");
    try {
      const data = await this.request(path, { source: item.source, id: item.id }, controller.signal);
      if (this.detailController !== controller) return;
      this.state.detail.data = data;
      if (resource === "performer") {
        const works = Array.isArray(data.works) ? data.works : [];
        this.state.detail.works = works;
        this.state.detail.worksPageSize = works.length;
        this.state.detail.worksCompleted = works.length === 0;
      }
      const firstRegularSeason = data.seasons?.findIndex(season => season.season_number !== 0) ?? -1;
      this.state.detail.seasonIndex = Math.max(0, firstRegularSeason);
    } catch (error) {
      if (this.detailController !== controller) return;
      this.state.detail.error = error.message;
    } finally {
      if (this.detailController === controller) {
        this.state.detail.loading = false;
        this.emit("detail");
      }
    }
  }

  async lookup({ source, url = "", title = "", catalog_number = "", filename = "", fingerprint = "" } = {}) {
    const resource = this.state.draft.resource;
    if (!["gallery", "image"].includes(resource)) return;
    const fail = message => {
      this.state.lookup = { loading: false, error: message };
      this.emit("lookup");
    };
    if (!source) return fail("请选择一个来源。");
    const fields = {};
    for (const [key, value] of Object.entries({ title, catalog_number, filename, fingerprint })) {
      const clean = String(value || "").trim();
      if (!clean) continue;
      if ([...clean].length > 4096 || /[\u0000-\u001f\u007f-\u009f]/u.test(clean)) return fail("片段信息无效。");
      fields[key] = clean;
    }
    let path, params = {}, options = {};
    const target = String(url || "").trim();
    if (target) {
      let parsed;
      try { parsed = new URL(target); } catch { return fail("请输入有效的来源链接。"); }
      if (parsed.protocol !== "https:" || parsed.username || parsed.password) return fail("来源链接必须是 HTTPS 地址。");
      path = `/${resource}/details/url`;
      params = { source, url: parsed.href };
    } else if (Object.keys(fields).length) {
      path = `/${resource}/fragment`;
      options = { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ source, ...fields }) };
    } else {
      return fail("请提供来源链接，或至少一项片段信息。");
    }
    this.lookupController?.abort();
    const controller = new AbortController();
    this.lookupController = controller;
    this.closeDetails();
    this.state.lookup = { loading: true, error: "" };
    this.state.detail = { open: true, item: { source, id: "" }, loading: true, error: "", data: null, seasonIndex: 0, resource, ...worksState() };
    this.emit("lookup");
    this.emit("detail");
    try {
      const data = await this.request(path, params, controller.signal, options);
      if (this.lookupController !== controller) return;
      this.state.detail.data = data;
    } catch (error) {
      if (this.lookupController !== controller) return;
      this.state.detail.error = error.message;
    } finally {
      if (this.lookupController === controller) {
        this.state.detail.loading = false;
        this.state.lookup = { loading: false, error: this.state.detail.error };
        this.emit("detail");
        this.emit("lookup");
      }
    }
  }

  closeDetails() {
    this.detailController?.abort();
    this.detailController = null;
    this.worksController?.abort();
    this.worksController = null;
    this.state.detail.worksLoading = false;
    this.state.detail.open = false;
    this.emit("detail");
  }

  /// Loads the next page of a performer's works. The inline `works` returned by
  /// performer/details is page 1; further pages come from performer/works. The
  /// service does not report totals, so a short (or empty) page ends paging.
  async loadMoreWorks() {
    const detail = this.state.detail;
    if (!detail.open || detail.resource !== "performer" || detail.loading ||
        detail.worksLoading || detail.worksCompleted) return;
    const item = detail.data || detail.item || {};
    const source = item.source;
    const id = item.id;
    if (!source || !id) return;
    const page = detail.worksPage + 1;
    if (page > 50) {
      detail.worksCompleted = true;
      this.emit("detail");
      return;
    }
    const controller = new AbortController();
    this.worksController = controller;
    detail.worksLoading = true;
    detail.worksError = "";
    this.emit("detail");
    try {
      const data = await this.request("/performer/works", { source, id, page: String(page) }, controller.signal);
      if (this.worksController !== controller) return;
      const results = Array.isArray(data.results) ? data.results : [];
      const seen = new Set(detail.works.map(work => `${work.source}\u0000${work.id}`));
      const fresh = results.filter(work => !seen.has(`${work.source}\u0000${work.id}`));
      detail.works = [...detail.works, ...fresh];
      detail.worksPage = page;
      const pageSize = detail.worksPageSize || results.length;
      if (!detail.worksPageSize) detail.worksPageSize = results.length;
      detail.worksCompleted = results.length === 0 || (pageSize > 0 && results.length < pageSize);
    } catch (error) {
      if (this.worksController !== controller) return;
      detail.worksError = error.message;
    } finally {
      if (this.worksController === controller) {
        this.worksController = null;
        detail.worksLoading = false;
        this.emit("detail");
      }
    }
  }

  setSeason(index) {
    const seasons = this.state.detail.data?.seasons || [];
    if (!Number.isInteger(index) || index < 0 || index >= seasons.length) return;
    this.state.detail.seasonIndex = index;
    this.emit("episodes");
  }
}
