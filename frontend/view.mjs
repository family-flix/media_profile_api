import { MediaModel } from "./model.mjs";

function node(tag, name, text, attributes = {}) {
  const element = document.createElement(tag);
  element.dataset.n = name;
  if (text != null) element.textContent = text;
  for (const [key, value] of Object.entries(attributes)) element.setAttribute(key, String(value));
  return element;
}

function safeURL(value) {
  try {
    // Resolve relative paths (e.g. locally cached `/images/...`) against this
    // origin; absolute image/page URLs pass through unchanged.
    const url = new URL(value, location.origin);
    return ["https:", "http:"].includes(url.protocol) && !url.username && !url.password ? url.href : null;
  } catch { return null; }
}

function image(value, name, fallback = "▤") {
  const container = node("span", `${name}-container`, null, { class: "poster-image" });
  const placeholder = node("span", `${name}-fallback`, fallback, { class: "poster-fallback", "aria-hidden": "true" });
  const url = safeURL(value);
  if (!url) container.append(placeholder);
  else {
    const picture = node("img", name, null, { src: url, alt: "", class: "poster-image", loading: "lazy", referrerpolicy: "no-referrer" });
    picture.addEventListener("error", () => container.replaceChildren(placeholder), { once: true });
    container.append(picture);
  }
  return container;
}

function link(url, name, text, className = "") {
  const href = safeURL(url);
  return href
    ? node("a", name, text, { href, target: "_blank", rel: "noopener noreferrer", class: className })
    : node("span", name, text, { class: className });
}

const RESOURCE_LABELS = { media: "影视", performer: "演员", gallery: "图库", image: "图片" };
const SEARCHABLE = ["media", "performer"];
const resourceLabel = resource => RESOURCE_LABELS[resource] || "资料";
const title = item => item.name || item.title || "未命名作品";
const date = item => item.first_air_date || item.release_date || item.birth_date || item.date || (item.year ? String(item.year) : "");
const posterOf = item => item.poster_path || item.image || null;
const typeName = type => ({ movie: "电影", tv: "剧集", video: "视频", music: "音乐", book: "书籍" })[type] || "影视";
const errorText = error => String(error).split("\n")[0].replace(/^Error:\s*/, "");

export class MediaView {
  constructor(model) {
    this.model = model;
    this.refs = Object.fromEntries([...document.querySelectorAll("[id]")].map(element => [element.id, element]));
    this.bind();
    model.subscribe((state, part) => this.render(state, part));
  }

  sourceName(id) { return this.model.state.scripts.find(script => script.id === id)?.name || id; }

  performerDetailsSupported(source) {
    const script = this.model.state.scripts.find(entry => entry.id === source);
    return Boolean(script?.capabilities?.performer?.includes("details"));
  }

  performerWorksSupported(source) {
    const script = this.model.state.scripts.find(entry => entry.id === source);
    return Boolean(script?.capabilities?.performer?.includes("works"));
  }

  disconnectWorksObserver() {
    this.worksObserver?.disconnect();
    this.worksObserver = null;
  }

  observeWorksMore(sentinel) {
    if (!sentinel || typeof IntersectionObserver !== "function") return;
    const observer = new IntersectionObserver(entries => {
      if (!entries.some(entry => entry.isIntersecting)) return;
      observer.disconnect();
      if (this.worksObserver === observer) this.worksObserver = null;
      this.model.loadMoreWorks();
    }, { rootMargin: "240px 0px" });
    this.worksObserver = observer;
    observer.observe(sentinel);
  }

  bind() {
    const refs = this.refs;
    refs["search-form"].addEventListener("submit", event => {
      event.preventDefault();
      this.model.setDraft({ keyword: refs.keyword.value });
      refs["source-picker"].open = false;
      this.model.search();
    });
    refs.keyword.addEventListener("input", () => this.model.setDraft({ keyword: refs.keyword.value }));
    refs["include-adult"].addEventListener("change", () => this.model.setDraft({ includeAdult: refs["include-adult"].checked }));
    refs["mode-toggle"].addEventListener("click", event => {
      const button = event.target.closest("[data-mode]");
      if (button && !button.disabled) this.model.setMode(button.dataset.mode);
    });
    refs["source-options"].addEventListener("change", event => {
      const id = event.target.getAttribute("data-source");
      if (id) this.model.toggleSource(id);
    });
    refs["source-query"].addEventListener("input", () => this.model.setSourceQuery(refs["source-query"].value));
    refs["clear-sources"].addEventListener("click", () => this.model.clearSources());
    refs["resource-tabs"].addEventListener("click", event => {
      const button = event.target.closest("[data-resource]");
      if (button) this.model.setResource(button.dataset.resource);
    });
    refs["lookup-form"].addEventListener("submit", event => {
      event.preventDefault();
      this.model.lookup({
        source: refs["lookup-source"].value,
        url: refs["lookup-url"].value,
        title: refs["lookup-title"].value,
        catalog_number: refs["lookup-code"].value,
        filename: refs["lookup-filename"].value,
        fingerprint: refs["lookup-fingerprint"].value,
      });
    });
    refs["previous-page"].addEventListener("click", () => this.model.pageBy(-1));
    refs["next-page"].addEventListener("click", () => this.model.pageBy(1));
    refs.results.addEventListener("click", event => {
      const card = event.target.closest("[data-index]");
      if (card) this.model.openDetails(this.model.state.search.results[Number(card.dataset.index)]);
    });
    refs["source-filter"].addEventListener("click", event => {
      const chip = event.target.closest("[data-filter-source]");
      if (!chip) return;
      const id = chip.dataset.filterSource;
      if (id) this.model.toggleSourceFilter(id);
      else this.model.clearSourceFilter();
    });
    document.addEventListener("keydown", event => {
      if (event.key === "Escape") refs["source-picker"].open = false;
    });
  }

  render(state, part) {
    if (["all", "scripts", "resource"].includes(part)) this.renderScripts(state);
    if (["all", "scripts", "form", "resource"].includes(part)) this.renderForm(state);
    if (["all", "scripts", "resource"].includes(part)) this.renderResource(state);
    if (["all", "search", "resource"].includes(part)) this.renderSearch(state);
    if (["all", "lookup", "resource"].includes(part)) this.renderLookup(state);
    if (["all", "detail", "resource"].includes(part)) { this.renderDetail(state); this.renderSelection(state); }
    if (part === "episodes") this.renderEpisodes(state);
  }

  renderResource(state) {
    const resource = state.draft.resource;
    const searchable = SEARCHABLE.includes(resource);
    for (const button of this.refs["resource-tabs"].querySelectorAll("[data-resource]")) {
      button.setAttribute("aria-pressed", String(button.dataset.resource === resource));
    }
    this.refs["search-form"].hidden = !searchable;
    this.refs["lookup-form"].hidden = searchable;
    this.refs["search-options"].hidden = !searchable;
    this.refs.heading.textContent = `${resourceLabel(resource)}资料`;
    this.refs.intro.textContent = searchable
      ? resource === "performer"
        ? "搜索演员，查看资料与关联链接。"
        : "搜索电影、剧集与短剧，查看简介、演职员和分集。"
      : `按来源链接或片段信息查询${resourceLabel(resource)}资料。`;
    if (resource === "performer") this.refs.keyword.placeholder = "输入演员名称，例如：Jane Doe";
    else this.refs.keyword.placeholder = "输入影视名称，例如：三体";
    this.refs.detail.setAttribute("aria-label", `${resourceLabel(resource)}详情`);
    this.renderLookupSources(state);
  }

  renderLookupSources(state) {
    const resource = state.draft.resource;
    const select = this.refs["lookup-source"];
    const capable = state.scripts.filter(script => {
      const operations = script.capabilities?.[resource];
      return Array.isArray(operations) && (operations.includes("url") || operations.includes("fragment"));
    });
    const previous = select.value;
    select.replaceChildren(...capable.map(script => node("option", "lookup-source-option", script.name, { value: script.id })));
    if (!capable.length) select.append(node("option", "lookup-source-empty", "没有支持该类型的来源", { value: "", disabled: "disabled" }));
    else if (capable.some(script => script.id === previous)) select.value = previous;
  }

  renderLookup(state) {
    const lookup = state.lookup;
    this.refs["lookup-button"].disabled = lookup.loading;
    this.refs["lookup-button"].textContent = lookup.loading ? "查询中…" : "查询";
    this.refs["lookup-error"].replaceChildren();
    if (lookup.error) this.refs["lookup-error"].append(node("p", "lookup-error-message", lookup.error, { class: "message" }));
  }

  renderScripts(state) {
    const status = this.refs["service-state"];
    status.textContent = state.scriptsLoading ? "正在连接来源…" : state.scriptsError ? "来源连接失败" : `${state.scripts.length} 个来源已就绪`;
    status.dataset.ready = String(!state.scriptsLoading && !state.scriptsError && state.scripts.length > 0);
    this.refs["source-options"].replaceChildren(...state.scripts.map(script => {
      const label = node("label", "source-option", null, { class: "source-option" });
      label.append(node("input", "source-checkbox", null, { type: "checkbox", value: script.id, "data-source": script.id }), node("span", "source-name", script.name));
      if (script.category === "adult") label.append(node("span", "adult-source-label", "成人", { class: "adult-label" }));
      return label;
    }));
    const target = this.refs["scripts-error"];
    target.replaceChildren();
    if (state.scriptsError) {
      const message = node("p", "scripts-error-message", state.scriptsError, { class: "message" });
      const retry = node("button", "reload-scripts", "重新连接", { type: "button", class: "text-button" });
      retry.addEventListener("click", () => this.model.loadScripts());
      message.append(retry);
      target.append(message);
    }
  }

  renderForm(state) {
    const draft = state.draft;
    if (this.refs.keyword.value !== draft.keyword) this.refs.keyword.value = draft.keyword;
    if (this.refs["source-query"].value !== draft.sourceQuery) this.refs["source-query"].value = draft.sourceQuery;
    this.refs["include-adult"].checked = draft.includeAdult;
    this.refs["source-summary"].textContent = draft.sources.length ? `已选 ${draft.sources.length} 个来源` : draft.includeAdult ? "全部来源" : "全部普通来源";
    const query = draft.sourceQuery.trim().toLowerCase();
    let visible = 0;
    for (const option of this.refs["source-options"].querySelectorAll(".source-option")) {
      const input = option.querySelector("input");
      input.checked = draft.sources.includes(input.value);
      const name = option.querySelector(".source-name")?.textContent || "";
      const match = !query || `${name} ${input.value}`.toLowerCase().includes(query);
      option.hidden = !match;
      if (match) visible += 1;
    }
    this.refs["source-empty"].hidden = !query || visible > 0;
    const wsSupported = this.model.wsSearchSupported();
    const effective = !wsSupported && draft.mode !== "sync" ? "sync" : draft.mode;
    for (const button of this.refs["mode-toggle"].querySelectorAll("[data-mode]")) {
      button.disabled = button.dataset.mode === "ws" && !wsSupported;
      button.setAttribute("aria-pressed", String(button.dataset.mode === effective));
    }
  }

  renderSearch(state) {
    const search = state.search;
    const refs = this.refs;
    const resource = state.draft.resource;
    if (!SEARCHABLE.includes(resource)) {
      refs.results.setAttribute("aria-busy", "false");
      refs["search-error"].replaceChildren();
      refs["source-status"].replaceChildren();
      refs["source-filter"].replaceChildren();
      refs["source-filter"].hidden = true;
      refs["results-caption"].textContent = `按来源链接或片段信息查询${resourceLabel(resource)}资料。`;
      refs.pagination.hidden = true;
      refs["ordering-note"].hidden = true;
      refs.results.replaceChildren();
      const empty = node("div", "search-empty", null, { class: "empty-state" });
      empty.append(
        node("strong", "search-empty-title", `${resourceLabel(resource)}没有关键词搜索`),
        node("p", "search-empty-help", "请在上方选择一个来源，粘贴链接或填写片段信息后查询。"),
      );
      refs.results.append(empty);
      this.renderSelection(state);
      return;
    }
    refs.results.setAttribute("aria-busy", String(search.loading));
    refs["search-button"].textContent = search.loading ? "搜索中…" : "搜索";
    const filtered = this.model.filteredResults();
    const filterActive = search.completed && search.sourceFilter.length > 0;
    refs["results-caption"].textContent = search.loading
      ? search.results.length ? `正在实时接收来源结果，已收到 ${search.results.length} 项…` : "正在并发搜索，等待来源返回…"
      : search.completed
        ? `“${state.query.keyword}”的本页结果，共 ${search.results.length} 项${filterActive ? `，已筛选显示 ${filtered.length} 项` : ""}`
        : "输入名称，开始查找影视资料。";
    refs["search-error"].replaceChildren();
    if (search.error) refs["search-error"].append(node("p", "search-error-message", search.error === "all sources failed" ? "所有来源搜索失败，请查看下方来源状态后重试。" : search.error, { class: "message" }));
    this.renderSourceStatus(state);
    this.renderSourceFilter(state);
    refs.results.replaceChildren();
    if (search.loading && !search.results.length) {
      for (let i = 0; i < 8; i++) {
        const skeleton = node("div", "result-skeleton", null, { class: "media-card skeleton", "aria-hidden": "true" });
        skeleton.append(node("span", "skeleton-poster", null, { class: "poster-wrap" }), node("span", "skeleton-title", null, { class: "skeleton-line" }));
        refs.results.append(skeleton);
      }
    } else if (filtered.length) {
      refs.results.append(...filtered.map(({ item, index }) => this.resultCard(item, index)));
    } else if (search.results.length) {
      const empty = node("div", "search-empty", null, { class: "empty-state" });
      const reset = node("button", "clear-source-filter", "显示全部来源", { type: "button", class: "text-button" });
      reset.addEventListener("click", () => this.model.clearSourceFilter());
      empty.append(node("strong", "search-empty-title", "当前来源筛选下本页没有结果"), node("p", "search-empty-help", "本页结果都来自其他来源，可切换来源或显示全部。"), reset);
      refs.results.append(empty);
    } else {
      const empty = node("div", "search-empty", null, { class: "empty-state" });
      empty.append(node("strong", "search-empty-title", search.completed ? "本页没有匹配的作品" : search.error ? "暂时未能取得搜索结果" : "从一部作品开始"), node("p", "search-empty-help", search.completed ? "换一个关键词、调整来源，或返回上一页试试。" : "输入影视名称，或从来源菜单选择要搜索的网站。"));
      refs.results.append(empty);
    }
    refs.results.scrollLeft = 0;
    refs.pagination.hidden = !state.query;
    refs["page-label"].textContent = `第 ${search.page} 页`;
    refs["previous-page"].disabled = search.loading || search.page <= 1;
    refs["next-page"].disabled = search.loading || !search.completed || !search.results.length || search.page >= 50;
    refs["ordering-note"].hidden = !search.completed;
    refs["ordering-note"].textContent = state.query?.sources.length ? "按来源原始顺序展示。页码对应各来源的当前页。" : "按名称匹配度优先，匹配度相同时按来源权重排序。页码对应各来源的当前页。";
    if (state.query) history.replaceState(null, "", `${location.pathname}?${this.model.searchParams()}`);
    this.renderSelection(state);
  }

  renderSourceStatus(state) {
    const failures = state.search.sources.filter(source => source.error).map(source => [this.sourceName(source.source), errorText(source.error)]);
    failures.push(...Object.entries(state.scriptErrors).map(([id, error]) => [this.sourceName(id), `脚本加载失败：${errorText(error)}`]));
    const target = this.refs["source-status"];
    target.replaceChildren();
    if (!failures.length) return;
    const disclosure = node("details", "source-errors", null, { class: "source-status" });
    disclosure.append(node("summary", "source-errors-summary", `${failures.length} 个来源未能完成搜索，查看原因`));
    const list = node("ul", "source-errors-list");
    list.append(...failures.map(([name, error]) => node("li", "source-error", `${name}：${error}`)));
    disclosure.append(list);
    target.append(disclosure);
  }

  renderSourceFilter(state) {
    const target = this.refs["source-filter"];
    const search = state.search;
    target.replaceChildren();
    if (!SEARCHABLE.includes(state.draft.resource) || !search.results.length) {
      target.hidden = true;
      return;
    }
    target.hidden = false;
    const selected = new Set(search.sourceFilter);
    const counts = new Map();
    for (const item of search.results) counts.set(item.source, (counts.get(item.source) || 0) + 1);
    const order = [];
    for (const source of search.sources) {
      if (counts.has(source.source) && !order.includes(source.source)) order.push(source.source);
    }
    for (const item of search.results) {
      if (!order.includes(item.source)) order.push(item.source);
    }
    for (const id of search.sourceFilter) {
      if (!order.includes(id)) order.push(id);
    }
    const chip = (id, name, count, pressed) => {
      const button = node("button", "source-filter-chip", null, { type: "button", class: "source-filter-chip", "data-filter-source": id, "aria-pressed": String(pressed) });
      button.append(node("span", "source-filter-name", name), node("span", "source-filter-count", String(count), { class: "source-filter-count" }));
      return button;
    };
    target.append(chip("", "全部", search.results.length, !search.sourceFilter.length));
    for (const id of order) target.append(chip(id, this.sourceName(id), counts.get(id) || 0, selected.has(id)));
  }

  resultCard(item, index) {
    const name = title(item);
    const kind = item.media_type ? typeName(item.media_type) : resourceLabel(this.model.state.draft.resource);
    const card = node("button", "result-card", null, { type: "button", class: "media-card", "data-index": index, "aria-label": `查看《${name}》详情，${this.sourceName(item.source)}`, "aria-pressed": "false" });
    const poster = node("span", "result-poster", null, { class: "poster-wrap" });
    poster.append(image(posterOf(item), "result-poster-image"));
    if (item.vote_average != null) poster.append(node("span", "result-score", Number(item.vote_average).toFixed(1), { class: "score" }));
    card.append(poster, node("span", "result-title", name, { class: "card-title", title: name }), node("span", "result-metadata", [date(item), kind, item.adult ? "成人" : ""].filter(Boolean).join(" / "), { class: "card-meta" }), node("span", "result-id", `ID ${item.id}`, { class: "card-id", title: item.id }), node("span", "result-source", this.sourceName(item.source), { class: "card-source" }));
    return card;
  }

  renderSelection(state) {
    const selected = state.detail.open ? state.detail.item : null;
    for (const card of this.refs.results.querySelectorAll("[data-index]")) {
      const item = state.search.results[Number(card.dataset.index)];
      card.setAttribute("aria-pressed", String(!!selected && selected.id === item.id && selected.source === item.source));
    }
  }

  renderDetail(state) {
    const detail = state.detail;
    const target = this.refs.detail;
    this.disconnectWorksObserver();
    target.setAttribute("aria-busy", String(detail.loading));
    target.replaceChildren();
    if (!detail.open) {
      const empty = node("div", "detail-placeholder", null, { class: "detail-placeholder" });
      empty.append(node("span", "detail-placeholder-icon", "▤", { class: "placeholder-icon", "aria-hidden": "true" }), node("h2", "detail-placeholder-title", "在这里了解一部作品"), node("p", "detail-placeholder-help", "点击上方海报，查看完整资料。"));
      target.append(empty);
      return;
    }
    const resource = detail.resource || state.draft.resource;
    if (resource !== "media") return this.renderResourceDetail(state, resource);
    const item = detail.data || detail.item;
    const layout = node("div", "detail-layout", null, { class: "detail-layout" });
    const poster = node("div", "detail-poster", null, { class: "detail-poster poster-wrap" });
    poster.append(image(item.poster_path, "detail-poster-image"));
    const content = node("div", "detail-content", null, { class: "detail-content" });
    const titleBlock = node("div", "detail-title-block", null, { class: "detail-title-block" });
    const heading = node("div", "detail-heading", null, { class: "detail-heading" });
    const close = node("button", "close-detail", "×", { type: "button", class: "icon-button", "aria-label": "关闭详情" });
    close.addEventListener("click", () => {
      const index = state.search.results.findIndex(row => row.id === item.id && row.source === item.source);
      this.model.closeDetails();
      this.refs.results.querySelector(`[data-index="${index}"]`)?.focus({ preventScroll: true });
    });
    heading.append(node("h2", "detail-title", title(item)), close);
    titleBlock.append(heading);
    const original = item.original_name || item.original_title;
    if (original && original !== title(item)) titleBlock.append(node("p", "detail-original-title", original, { class: "detail-original" }));
    const metadata = node("div", "detail-metadata", null, { class: "detail-meta" });
    const tags = [this.sourceName(item.source), typeName(item.media_type), item.id ? `ID ${item.id}` : "", item.catalog_number ? `编号 ${item.catalog_number}` : "", date(item), item.runtime != null ? `${item.runtime} 分钟` : "", (item.origin_country || []).join(" / "), ...(item.genres || []).map(genre => genre.name), ...(item.production_companies || []).map(company => company.name), item.adult ? "成人内容" : ""];
    for (const tag of tags.filter(Boolean)) metadata.append(node("span", "detail-metadata-item", tag));
    if (item.vote_average != null) metadata.append(node("span", "detail-rating", `评分 ${Number(item.vote_average).toFixed(1)}`, { class: "detail-rating" }));
    titleBlock.append(metadata);
    content.append(titleBlock);
    const body = node("div", "detail-body", null, { class: "detail-body" });
    if (detail.loading) {
      const loading = node("p", "detail-loading", "正在获取完整详情…", { class: "detail-loading", role: "status" });
      loading.prepend(node("span", "detail-loading-spinner", null, { class: "loading-dot", "aria-hidden": "true" }));
      body.append(loading);
    } else if (detail.error) {
      const message = node("p", "detail-error", errorText(detail.error), { class: "message", role: "alert" });
      const retry = node("button", "retry-detail", "重试", { type: "button", class: "text-button" });
      retry.addEventListener("click", () => this.model.openDetails(detail.item));
      message.append(retry);
      body.append(message);
    }
    body.append(node("p", "detail-overview", item.overview || (detail.loading ? "" : "该来源暂未提供简介。"), { class: "detail-overview" }));
    const cast = item.credits?.cast || [];
    if (cast.length) {
      body.append(node("h3", "cast-heading", "演职员", { class: "detail-subheading" }));
      const strip = node("div", "cast-strip", null, { class: "cast-strip" });
      for (const person of cast) {
        const identifier = person.id || person.name;
        const canOpen = Boolean(identifier) && this.performerDetailsSupported(item.source);
        const figure = canOpen
          ? node("button", "cast-person", null, { type: "button", class: "cast-person cast-button", "aria-label": `查看 ${person.name} 详情` })
          : node("div", "cast-person", null, { class: "cast-person" });
        const avatar = node("div", "cast-avatar", null, { class: "cast-avatar" });
        avatar.append(image(person.profile_path, "cast-portrait", [...person.name][0]));
        figure.append(avatar, node("p", "cast-name", person.name, { class: "cast-name" }));
        if (person.character) figure.append(node("p", "cast-character", person.character, { class: "cast-role" }));
        if (canOpen) {
          figure.addEventListener("click", () => this.model.openDetails({
            source: item.source,
            id: identifier,
            name: person.name,
            image: person.profile_path || null,
          }, "performer"));
        }
        strip.append(figure);
      }
      body.append(strip);
    }
    const directors = (item.credits?.crew || []).filter(person => person.job === "Director");
    if (directors.length) body.append(node("p", "detail-directors", `导演：${directors.map(person => person.name).join(" / ")}`, { class: "muted" }));
    if (item.warnings?.length) body.append(node("p", "detail-warnings", item.warnings.join("\n"), { class: "message" }));
    const actions = node("div", "detail-links", null, { class: "detail-links" });
    actions.append(link(item.homepage, "detail-homepage", "在来源网站查看"));
    body.append(actions);
    content.append(body);
    layout.append(poster, content);
    target.append(layout);
    const backdropUrl = safeURL(item.backdrop_path);
    if (backdropUrl) {
      const spread = node("figure", "detail-backdrop", null, { class: "detail-backdrop", hidden: "" });
      spread.append(node("img", "detail-backdrop-image", null, { src: backdropUrl, alt: "", class: "detail-backdrop-image", loading: "lazy", referrerpolicy: "no-referrer" }));
      const toggleButton = node("button", "detail-backdrop-toggle", "查看前后展开大图", { type: "button", class: "text-button" });
      const toggleSpread = () => {
        const willOpen = spread.hidden;
        spread.hidden = !willOpen;
        poster.classList.toggle("is-open", willOpen);
        poster.setAttribute("aria-expanded", String(willOpen));
        toggleButton.textContent = willOpen ? "收起前后展开图" : "查看前后展开大图";
      };
      poster.classList.add("detail-poster-zoomable");
      poster.setAttribute("role", "button");
      poster.setAttribute("tabindex", "0");
      poster.setAttribute("aria-expanded", "false");
      poster.setAttribute("title", "查看前后展开大图");
      poster.addEventListener("click", toggleSpread);
      poster.addEventListener("keydown", event => { if (event.key === "Enter" || event.key === " ") { event.preventDefault(); toggleSpread(); } });
      toggleButton.addEventListener("click", toggleSpread);
      actions.append(toggleButton);
      target.append(spread);
    }
    if (detail.data?.media_type === "tv") {
      const seasons = detail.data.seasons || [];
      const section = node("section", "seasons-section", null, { class: "seasons-section", "aria-label": "分季与分集" });
      const header = node("div", "seasons-header", null, { class: "seasons-header" });
      header.append(node("h3", "seasons-heading", "分集"));
      if (seasons.length) {
        const select = node("select", "season-select", null, { class: "season-select", "aria-label": "选择季" });
        for (const [index, season] of seasons.entries()) select.append(node("option", "season-option", `${season.name || (season.season_number === 0 ? "特别篇" : season.season_number != null ? `第 ${season.season_number} 季` : "剧集目录")}（${season.episodes.length} 集）`, { value: index }));
        select.value = String(detail.seasonIndex);
        select.addEventListener("change", () => this.model.setSeason(Number(select.value)));
        header.append(select);
      }
      section.append(header, node("div", "episodes", null, { class: "episodes", id: "episodes" }));
      target.append(section);
      this.renderEpisodes(state);
    }
    if (detail.loading && matchMedia("(max-width: 700px)").matches) target.scrollIntoView({ block: "start" });
  }

  renderResourceDetail(state, resource) {
    const detail = state.detail;
    const target = this.refs.detail;
    const item = detail.data || detail.item || {};
    let worksSentinel = null;
    const layout = node("div", "detail-layout", null, { class: "detail-layout" });
    const poster = node("div", "detail-poster", null, { class: "detail-poster poster-wrap" });
    poster.append(image(posterOf(item), "detail-poster-image", resource === "performer" ? [...title(item)][0] : "▤"));
    const content = node("div", "detail-content", null, { class: "detail-content" });
    const titleBlock = node("div", "detail-title-block", null, { class: "detail-title-block" });
    const heading = node("div", "detail-heading", null, { class: "detail-heading" });
    const close = node("button", "close-detail", "×", { type: "button", class: "icon-button", "aria-label": "关闭详情" });
    close.addEventListener("click", () => this.model.closeDetails());
    heading.append(node("h2", "detail-title", title(item)), close);
    titleBlock.append(heading);
    if (resource === "performer" && item.disambiguation) titleBlock.append(node("p", "detail-disambiguation", item.disambiguation, { class: "detail-original" }));
    const metadata = node("div", "detail-metadata", null, { class: "detail-meta" });
    const tags = [this.sourceName(item.source), resourceLabel(resource), item.id ? `ID ${item.id}` : "", item.adult ? "成人内容" : "", item.catalog_number ? `编号 ${item.catalog_number}` : ""];
    if (resource === "performer") {
      tags.push(item.gender, date(item), item.death_date ? `卒于 ${item.death_date}` : "", item.country, item.ethnicity, item.eye_color, item.hair_color, item.height != null ? `${item.height} cm` : "", item.weight != null ? `${item.weight} kg` : "", item.measurements, item.tattoos ? `纹身：${item.tattoos}` : "", item.piercings ? `穿孔：${item.piercings}` : "");
    } else {
      tags.push(item.studio, date(item));
    }
    for (const tag of tags.filter(Boolean)) metadata.append(node("span", "detail-metadata-item", tag));
    if (item.rating != null) metadata.append(node("span", "detail-rating", `评分 ${Number(item.rating).toFixed(1)}`, { class: "detail-rating" }));
    titleBlock.append(metadata);
    content.append(titleBlock);
    const body = node("div", "detail-body", null, { class: "detail-body" });
    if (detail.loading) {
      const loading = node("p", "detail-loading", "正在获取完整详情…", { class: "detail-loading", role: "status" });
      loading.prepend(node("span", "detail-loading-spinner", null, { class: "loading-dot", "aria-hidden": "true" }));
      body.append(loading);
    } else if (detail.error) {
      body.append(node("p", "detail-error", errorText(detail.error), { class: "message", role: "alert" }));
    }
    body.append(node("p", "detail-overview", item.overview || (detail.loading ? "" : "该来源暂未提供简介。"), { class: "detail-overview" }));
    if (resource === "performer") {
      if (item.aliases?.length) body.append(node("p", "detail-aliases", `别名：${item.aliases.join(" / ")}`, { class: "muted" }));
      if (item.urls?.length) {
        const linkList = node("div", "detail-links", null, { class: "detail-links" });
        for (const url of item.urls) linkList.append(link(url, "detail-external-link", url, "detail-external-link"));
        body.append(linkList);
      }
      const works = detail.works || [];
      if (works.length || detail.worksLoading || detail.worksError) {
        body.append(node("h3", "works-heading", "关联作品", { class: "detail-subheading" }));
        const grid = node("div", "works-grid", null, { class: "works-grid" });
        for (const work of works) {
          const name = title(work);
          const card = node("button", "work-card", null, { type: "button", class: "media-card work-card", "aria-label": `查看《${name}》详情，${this.sourceName(work.source)}` });
          const poster = node("span", "work-poster", null, { class: "poster-wrap" });
          poster.append(image(posterOf(work), "work-poster-image"));
          card.append(poster, node("span", "work-title", name, { class: "card-title", title: name }), node("span", "work-metadata", [date(work), work.catalog_number].filter(Boolean).join(" / "), { class: "card-meta" }), node("span", "work-id", `ID ${work.id}`, { class: "card-id", title: work.id }));
          card.addEventListener("click", () => this.model.openDetails(work, "media"));
          grid.append(card);
        }
        body.append(grid);
        if (detail.worksError) {
          const message = node("p", "works-error", errorText(detail.worksError), { class: "message", role: "alert" });
          const retry = node("button", "works-retry", "重试", { type: "button", class: "text-button" });
          retry.addEventListener("click", () => this.model.loadMoreWorks());
          message.append(retry);
          body.append(message);
        } else if (detail.worksLoading) {
          const loading = node("p", "works-loading", "正在加载更多作品…", { class: "works-status", role: "status" });
          loading.prepend(node("span", "works-loading-spinner", null, { class: "loading-dot", "aria-hidden": "true" }));
          body.append(loading);
        } else if (!detail.worksCompleted && this.performerWorksSupported(item.source)) {
          const more = node("button", "works-more", "加载更多作品", { type: "button", class: "text-button", title: "滚动到底部自动加载" });
          more.addEventListener("click", () => this.model.loadMoreWorks());
          worksSentinel = more;
          body.append(more);
        }
      }
    } else {
      if (item.tags?.length) {
        const tagList = node("div", "detail-tags", null, { class: "detail-tags" });
        for (const tag of item.tags) tagList.append(node("span", "detail-tag", tag, { class: "tag" }));
        body.append(tagList);
      }
      const performers = item.performers || [];
      if (performers.length) {
        body.append(node("h3", "cast-heading", "演员", { class: "detail-subheading" }));
        const strip = node("div", "cast-strip", null, { class: "cast-strip" });
        for (const person of performers) {
          const figure = node("div", "cast-person", null, { class: "cast-person" });
          const avatar = node("div", "cast-avatar", null, { class: "cast-avatar" });
          avatar.append(image(person.image, "cast-portrait", [...(person.name || "?")][0]));
          figure.append(avatar, node("p", "cast-name", person.name || "未命名演员", { class: "cast-name" }));
          strip.append(figure);
        }
        body.append(strip);
      }
      const actions = node("div", "detail-links", null, { class: "detail-links" });
      actions.append(link(item.homepage, "detail-homepage", "在来源网站查看"));
      body.append(actions);
    }
    if (item.warnings?.length) body.append(node("p", "detail-warnings", item.warnings.join("\n"), { class: "message" }));
    content.append(body);
    layout.append(poster, content);
    target.append(layout);
    if (worksSentinel) this.observeWorksMore(worksSentinel);
    if (detail.loading && matchMedia("(max-width: 700px)").matches) target.scrollIntoView({ block: "start" });
  }

  renderEpisodes(state) {
    const target = document.getElementById("episodes");
    if (!target) return;
    const season = state.detail.data?.seasons?.[state.detail.seasonIndex];
    const episodes = season?.episodes || [];
    target.replaceChildren();
    if (!episodes.length) {
      target.append(node("p", "episodes-empty", "该来源暂未提供分集目录。", { class: "muted" }));
      return;
    }
    for (const episode of episodes) {
      const card = link(episode.homepage, "episode-card", null, "episode-card");
      const cover = node("div", "episode-image", null, { class: "episode-image" });
      cover.append(image(episode.still_path, "episode-still", String(episode.episode_number)));
      card.append(cover, node("p", "episode-name", `${episode.episode_number}. ${episode.name}`, { class: "episode-name" }), node("p", "episode-metadata", [episode.air_date, episode.runtime != null ? `${episode.runtime} 分钟` : ""].filter(Boolean).join(" / "), { class: "episode-meta" }));
      target.append(card);
    }
  }
}

const model = new MediaModel(globalThis.fetch.bind(globalThis), location.search, url => new WebSocket(url));
new MediaView(model);
await model.loadScripts();
if (model.state.draft.keyword) model.search(model.initialPage);
