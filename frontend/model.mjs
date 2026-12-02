export class MediaModel {
  constructor(fetcher = globalThis.fetch.bind(globalThis), initial = "") {
    this.fetcher = fetcher;
    this.listeners = new Set();
    const params = new URLSearchParams(initial);
    const page = Number(params.get("page") || 1);
    this.state = {
      scripts: [], scriptErrors: {}, scriptsLoading: true, scriptsError: "",
      draft: {
        keyword: params.get("keyword") || params.get("q") || "",
        sources: (params.get("sources") || params.get("source") || params.get("platform") || "").split(",").filter(Boolean),
        includeAdult: params.get("include_adult") === "true",
      },
      query: null,
      search: { loading: false, error: "", results: [], sources: [], page: 1, completed: false },
      detail: { open: false, item: null, loading: false, error: "", data: null, seasonIndex: 0 },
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

  async request(path, params = {}, signal) {
    const response = await this.fetcher(`${path}?${new URLSearchParams(params)}`, { signal, headers: { Accept: "application/json" } });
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
    this.setDraft({ sources: sources.includes(id) ? sources.filter(value => value !== id) : [...sources, id] });
  }

  async search(page = 1, reuseQuery = false) {
    const query = reuseQuery && this.state.query ? this.state.query : {
      ...this.state.draft, keyword: this.state.draft.keyword.trim(), sources: [...this.state.draft.sources],
    };
    if (!query.keyword || [...query.keyword].length > 80 || /[\u0000-\u001f\u007f-\u009f]/u.test(query.keyword)) {
      this.state.search.error = "请输入 1–80 字的影视名称或关键词。";
      this.emit("search");
      return;
    }
    if (!Number.isInteger(page) || page < 1 || page > 50) return;
    this.searchController?.abort();
    const controller = new AbortController();
    this.searchController = controller;
    this.closeDetails();
    this.state.query = query;
    this.state.search = { loading: true, error: "", results: [], sources: [], page, completed: false };
    this.emit("search");
    const params = { keyword: query.keyword, page: String(page) };
    if (query.sources.length) params.sources = query.sources.join(",");
    if (query.includeAdult) params.include_adult = "true";
    try {
      const data = await this.request("/search", params, controller.signal);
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

  pageBy(offset) {
    return this.search(this.state.search.page + offset, true);
  }

  searchParams() {
    const query = this.state.query;
    if (!query) return "";
    const params = new URLSearchParams({ keyword: query.keyword });
    if (query.sources.length) params.set("sources", query.sources.join(","));
    if (query.includeAdult) params.set("include_adult", "true");
    if (this.state.search.page > 1) params.set("page", String(this.state.search.page));
    return params.toString();
  }

  async openDetails(item) {
    this.detailController?.abort();
    const controller = new AbortController();
    this.detailController = controller;
    this.state.detail = { open: true, item, loading: true, error: "", data: null, seasonIndex: 0 };
    this.emit("detail");
    try {
      const data = await this.request("/details", { source: item.source, id: item.id }, controller.signal);
      if (this.detailController !== controller) return;
      this.state.detail.data = data;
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

  closeDetails() {
    this.detailController?.abort();
    this.detailController = null;
    this.state.detail.open = false;
    this.emit("detail");
  }

  setSeason(index) {
    const seasons = this.state.detail.data?.seasons || [];
    if (!Number.isInteger(index) || index < 0 || index >= seasons.length) return;
    this.state.detail.seasonIndex = index;
    this.emit("episodes");
  }
}
