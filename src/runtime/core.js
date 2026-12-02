// Host bridges expose JSON only; providers have no filesystem, process, or Node APIs.
function unwrap(raw) {
  const result = JSON.parse(raw);
  if (result.error) throw new Error(result.error);
  return result.data;
}

export const Result = {
  Ok: data => ({ data, error: null }),
  Err: (error, code = "UPSTREAM_INVALID_RESPONSE") => ({ data: null, error: { message: String(error?.message || error), code } }),
};
export class RSSScript { run(ctx) { return this.fetch(ctx); } }

export const cookie_config_schema = {
  type: "object", additionalProperties: false, properties: {
    cookie: { type: "string", title: "站点 Cookie", description: "可选，仅填写该来源站点的 Cookie", writeOnly: true, minLength: 1, maxLength: 16384 },
  },
};

export function select(node, selector) {
  return unwrap(__select(typeof node === "string" ? node : node?.html || "", selector));
}
export function field(node, selector) { return clean(select(node, selector)[0]?.text); }
export function attribute(node, selector, name) { return select(node, selector)[0]?.attrs[name] || ""; }
export function absolute(value, base = "") {
  if (!value) return "";
  return unwrap(__url(String(value).replace(/^\/\//, "https://"), base));
}
export function clean(value) {
  return String(value ?? "").replace(/<[^>]*>/g, "").replace(/&(?:amp|quot|lt|gt|apos|#39|#039|nbsp);/g, entity => ({"&amp;":"&","&quot;":'"',"&lt;":"<","&gt;":">","&apos;":"'","&#39;":"'","&#039;":"'","&nbsp;":" "})[entity]).replace(/\s+/g, " ").trim();
}
export async function http(ctx, url, options = {}) {
  const headers = { ...options.headers };
  if (ctx.config?.cookie && !Object.keys(headers).some(name => name.toLowerCase() === "cookie")) headers.Cookie = ctx.config.cookie;
  const response = unwrap(__fetch(url, JSON.stringify({ ...options, headers })));
  return options.include_headers ? response : response.text;
}
export async function json(ctx, url, options = {}) {
  const text = await http(ctx, url, options);
  try { return JSON.parse(text); } catch { throw new Error("upstream did not return valid JSON"); }
}
export function query(values) { return Object.entries(values).map(([key,value]) => encodeURIComponent(key) + "=" + encodeURIComponent(value)).join("&"); }
export function require_array(value, label = "upstream list") {
  if (!Array.isArray(value)) throw new Error(label + " is missing or invalid");
  return value;
}
export function date(value) {
  if (value == null || value === "") return null;
  const match = /^(\d{4}-\d{2}-\d{2})(?:T[^\s]+)?$/.exec(String(value));
  if (!match) throw new Error("date must be YYYY-MM-DD or an ISO timestamp");
  return match[1];
}
export function item(id, name, homepage, extra = {}) {
  if (id == null || !String(id).trim() || !clean(name) || !homepage) throw new Error("upstream item is missing ID, name, or homepage");
  const media_type = extra.media_type || "video";
  if (!["movie", "tv", "video"].includes(media_type)) throw new Error("invalid media_type");
  return {
    ...extra, id: String(id), media_type, homepage: absolute(homepage),
    overview: clean(extra.overview) || null, poster_path: absolute(extra.poster_path) || null,
    backdrop_path: absolute(extra.backdrop_path) || null,
    ...(media_type === "tv"
      ? { name: clean(name), original_name: extra.original_name ?? null, first_air_date: date(extra.first_air_date) }
      : { title: clean(name), original_title: extra.original_title ?? null, release_date: date(extra.release_date) }),
    year: extra.year == null || extra.year === "" ? null : Number(extra.year),
  };
}
export function episode(id, name, homepage, extra = {}) {
  if (id == null || !String(id).trim() || !clean(name) || !homepage) throw new Error("upstream episode is missing ID, name, or homepage");
  return { ...extra, id: String(id), name: clean(name), homepage: absolute(homepage),
    overview: clean(extra.overview) || null, still_path: absolute(extra.still_path) || null,
    air_date: date(extra.air_date), season_number: extra.season_number ?? null };
}
export function credits(names = []) {
  return { cast: require_array(names).map((name,order) => ({ id: null, name: clean(name), character: null, order, profile_path: null })), crew: [] };
}
export function tv_details(summary, episodes, extra = {}) {
  if (summary.media_type !== "tv") throw new Error("tv_details requires a TV summary");
  const season_number = extra.season_number ?? null;
  return { ...summary, ...extra, seasons: episodes.length ? [{
    id: summary.id, name: summary.name, season_number, overview: summary.overview,
    poster_path: summary.poster_path, air_date: summary.first_air_date,
    episode_count: episodes.length, episodes: episodes.map(row => ({ ...row, season_number })),
  }] : [] };
}
export function context(ctx, params = {}) {
  return { ...ctx, params, query: { page: ctx.page || 1 }, log() {} };
}
export function from_result(result) {
  if (result.error) throw new Error(result.error.code + ": " + result.error.message);
  return result.data;
}
export function from_feed(feed, id) {
  const summary = item(id, feed.title.replace(/ · 剧集更新$/, ""), feed.link, {
    overview: feed.description, poster_path: feed.image, media_type: feed.media_type || "tv",
  });
  const warnings = feed.episode_error ? [feed.episode_error] : [];
  if (summary.media_type !== "tv") return { ...summary, warnings };
  const episodes = require_array(feed.items).slice().reverse().map((row,index) => episode(row.id, row.title, row.link, {
    overview: row.description, still_path: row.image, episode_number: index + 1, air_date: row.published,
  }));
  return tv_details(summary, episodes, { warnings });
}
export function match_id(value, pattern, label) {
  const match = pattern.exec(String(value));
  if (!match) throw new Error("invalid " + label);
  return match[1] || match[0];
}
export function check_page(html) {
  const title = field(html, "title");
  if (/just a moment|attention required|age verification|verify (?:your|you are)|验证|驗證|captcha|access denied/i.test(title) || select(html, "#challenge-form, #challenge-error-text").length) throw new Error("upstream requires verification or a valid Cookie");
}

// Site-specific selectors and URL rules live in each replaceable provider module.
export function html_source(options) {
  const { origin, search_path, cards, link, title, id_pattern, detail_path } = options;
  function local_url(value) {
    const url = absolute(value, origin);
    if (!url.startsWith(origin + "/")) throw new Error("upstream returned a link for a different source");
    return url;
  }
  function read_item(card) {
    const anchor = select(card, link).find(node => {
      const href = absolute(node.attrs.href, origin);
      return href.startsWith(origin + "/") && id_pattern.test(href.slice(origin.length));
    });
    if (!anchor) throw new Error("upstream card has no media link");
    const url = local_url(anchor.attrs.href);
    const path = url.slice(origin.length);
    if (!id_pattern.test(path)) throw new Error("upstream media link format changed");
    const image = select(card, "img")[0]?.attrs || {};
    const name = field(card, title) || anchor.attrs.title || image.title || image.alt;
    const cover = image["data-src"] || image["data-original"] || image["data-image"] || image["data-poster"] || image.src;
    return item(path, name, url, { poster_path: absolute(/^data:/i.test(cover || "") ? "" : cover, origin), media_type: options.media_type || "video" });
  }
  return {
    async search(ctx) {
      const response = await http(ctx, origin + search_path(ctx.keyword, ctx.page), {
        headers: { Referer: origin + "/" }, include_headers: true, allow_not_found: !!options.empty_search,
      });
      const html = response.text;
      check_page(html);
      if (options.empty_search) {
        const message = field(html, options.empty_search.selector);
        if (message && options.empty_search.pattern.test(message)) return [];
      }
      if (response.status === 404) throw new Error("upstream returned HTTP 404; search page has no confirmed empty-result marker");
      const rows = select(html, cards);
      if (!rows.length && !/no (?:videos|results|matching)|nothing found|没有(?:找到|相关|影片|视频)|沒有(?:找到|相關|影片|視頻)|搜索结果为空/i.test(clean(html))) throw new Error("upstream search markup changed or requires verification");
      const seen = new Set();
      return rows.map(read_item).filter(row => !seen.has(row.id) && seen.add(row.id));
    },
    async details(ctx) {
      const path = String(ctx.id).startsWith(origin + "/") ? ctx.id.slice(origin.length) : String(ctx.id);
      if (!id_pattern.test(path)) throw new Error("invalid media ID; use the id returned by search");
      const url = local_url(detail_path ? detail_path(path) : path);
      const html = await http(ctx, url, { headers: { Referer: origin + "/" } });
      check_page(html);
      const structured = [];
      function collect(value) {
        if (Array.isArray(value)) value.forEach(collect);
        else if (value && typeof value === "object") { structured.push(value); if (value["@graph"]) collect(value["@graph"]); }
      }
      for (const node of select(html, 'script[type="application/ld+json"]')) {
        try { collect(JSON.parse(node.text)); } catch { /* Other metadata can still identify the film. */ }
      }
      const movie = structured.find(row => ["VideoObject", "Movie", "TVSeries"].includes(row["@type"])) || {};
      const name = movie.name || attribute(html, 'meta[property="og:title"]', "content") || field(html, options.detail_title || "h1, #video_title h3");
      if (!name) throw new Error("upstream detail page has no identifiable media title");
      const image = movie.thumbnailUrl || movie.image || attribute(html, 'meta[property="og:image"]', "content") || attribute(html, "#video_jacket_img, .bigImage img", "src");
      const media_type = movie["@type"] === "TVSeries" ? "tv" : movie["@type"] === "Movie" ? "movie" : options.media_type || "video";
      const published = date(movie.uploadDate || movie.datePublished || field(html, "#video_date .text"));
      const summary = item(path, name, url, {
        media_type, overview: clean(movie.description || attribute(html, 'meta[name="description"], meta[property="og:description"]', "content")),
        poster_path: absolute(Array.isArray(image) ? image[0] : typeof image === "object" ? image?.url : image, origin),
        ...(media_type === "tv" ? { first_air_date: published } : { release_date: published }),
        credits: credits(select(html, options.actors || ".star-name a, .performer-container a, .cast a").map(node => clean(node.text)).filter(Boolean)),
      });
      return media_type === "tv" ? tv_details(summary, []) : summary;
    },
  };
}

// Small compatibility surface for the metadata parsers adapted from findrss-scripts.
export const utils = {
  plain_text: clean,
  identity(value) { return typeof value === "number" && !Number.isSafeInteger(value) ? Result.Err("unsafe numeric ID") : value == null ? Result.Err("missing ID") : Result.Ok(String(value)); },
  absolute_url(value, base) { try { return Result.Ok(absolute(value, base)); } catch(error) { return Result.Err(error); } },
  timestamp(value) {
    if (!value) return Result.Ok(null);
    const date = new Date(value);
    return Number.isNaN(date.getTime()) ? Result.Err("invalid upstream date") : Result.Ok(date.toISOString());
  },
  async request_text(ctx, url, options) { try { return Result.Ok(await http(ctx, url, options)); } catch(error) { return Result.Err(error); } },
  async request_json(ctx, url, options) { try { return Result.Ok(await json(ctx, url, options)); } catch(error) { return Result.Err(error); } },
};
