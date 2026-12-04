// Selectors adapted from findrss-scripts/rss/javlibrary.js (MIT; see THIRD_PARTY_NOTICES.md).
import { absolute, attribute, browser_solve, check_page, clean, field, html_source, http, item, select } from "@media/core";

export const manifest = {"id": "javlibrary", "name": "JAVLibrary", "version": "1.4.0", "category": "adult", "domains": ["www.javlibrary.com"]};

const ORIGIN = "https://www.javlibrary.com";
const SEARCH_BASE = "https://www.javlibrary.com/cn/";
const CARDS = ".videothumblist .video, .videotextlist .video";
const ID_PATTERN = /^\/cn\/(?:[A-Za-z0-9_-]+\.html|\?v=[A-Za-z0-9_-]+)$/;
const EMPTY_PATTERN = /no (?:videos|results|matching)|nothing found|没有(?:找到|相关|影片|视频)|沒有(?:找到|相關|影片|視頻)|搜索结果为空/i;

// Build a single Cookie header from the CDP cookie objects returned by
// `browser_cookies()`, skipping nameless entries and later duplicates.
function cookie_header(cookies) {
  const seen = new Set();
  const parts = [];
  for (const cookie of cookies || []) {
    const name = String(cookie?.name ?? "").trim();
    if (!name || seen.has(name)) continue;
    seen.add(name);
    parts.push(name + "=" + String(cookie?.value ?? ""));
  }
  return parts.join("; ");
}

// Solve the page's Cloudflare challenge through the browser bridge and read the
// resulting cookies plus User-Agent. `cf_clearance` is bound to the UA that
// solved the challenge, so both must be replayed together. With the sandbrowser
// backend this uses its built-in solver; a bare CDP browser cannot pass an
// interactive challenge on its own.
function browser_session(url) {
  const solution = browser_solve(url);
  const user_agent = typeof solution?.user_agent === "string" ? solution.user_agent : "";
  const cookies = Array.isArray(solution?.cookies) ? solution.cookies : [];
  return { cookie: cookie_header(cookies), user_agent };
}

// Fetch a javlibrary page. If the plain HTTP request is rejected (Cloudflare
// answers 403), warm up a browser session for fresh cookies and retry once with
// those cookies and the matching User-Agent.
async function fetch_page(ctx, url, options = {}) {
  try {
    return await http(ctx, url, options);
  } catch (error) {
    if (!/HTTP 403/.test(String(error))) throw error;
    let session;
    try {
      session = await browser_session(url);
    } catch {
      // No browser bridge configured, or the challenge could not be solved:
      // surface the original 403 rather than a confusing secondary error.
      throw error;
    }
    const headers = { ...(options.headers || {}) };
    const present = Object.keys(headers).map(name => name.toLowerCase());
    if (session.cookie && !present.includes("cookie")) headers.Cookie = session.cookie;
    if (session.user_agent && !present.includes("user-agent")) headers["User-Agent"] = session.user_agent;
    return await http(ctx, url, { ...options, headers });
  }
}

// Parse one listing card into a summary. Mirrors html_source's card reader but
// runs here so a search only fetches once (the exact-ID path needs the same HTML).
function listing_item(card) {
  const anchor = select(card, "a[href]").find(node => {
    const href = absolute(node.attrs.href, SEARCH_BASE);
    return href.startsWith(ORIGIN + "/") && ID_PATTERN.test(href.slice(ORIGIN.length));
  });
  if (!anchor) throw new Error("upstream card has no media link");
  const url = absolute(anchor.attrs.href, SEARCH_BASE);
  if (!url.startsWith(ORIGIN + "/")) throw new Error("upstream returned a link for a different source");
  const path = url.slice(ORIGIN.length);
  if (!ID_PATTERN.test(path)) throw new Error("upstream media link format changed");
  const image = select(card, "img")[0]?.attrs || {};
  const name = field(card, ".title") || anchor.attrs.title || image.title || image.alt;
  const cover = image["data-src"] || image["data-original"] || image["data-image"] || image["data-poster"] || image.src;
  return item(path, name, url, { poster_path: absolute(/^data:/i.test(cover || "") ? "" : cover, ORIGIN), media_type: "movie" });
}

function strip_suffix(value) {
  return String(value || "").replace(/\s*-\s*JAVLibrary\s*$/i, "").trim();
}

// An exact code (e.g. `ABP-123`) makes vl_searchbyid.php 302 straight to the
// detail page, which has no result cards. Turn that page into a one-item result
// using its canonical URL, `<title>`, and og:image.
function detail_item(html) {
  if (select(html, CARDS).length) return null;
  const canonical = attribute(html, 'meta[property="og:url"]', "content") || attribute(html, 'link[rel="canonical"]', "href");
  if (!canonical) return null;
  const match = /^https?:\/\/[^/]+(\/[^?#]*(?:\?[^#]*)?)$/i.exec(absolute(canonical, SEARCH_BASE));
  if (!match || !ID_PATTERN.test(match[1])) return null;
  const path = match[1];
  const name = field(html, "#video_title h3") || strip_suffix(attribute(html, 'meta[property="og:title"]', "content")) || strip_suffix(field(html, "title"));
  if (!name) return null;
  const poster = attribute(html, 'meta[property="og:image"]', "content") || attribute(html, "#video_jacket_img", "src") || attribute(html, 'link[rel="image_src"]', "href");
  return item(path, name, ORIGIN + path, { poster_path: poster, media_type: "movie" });
}

const source = html_source({
  origin: ORIGIN,
  link_base: SEARCH_BASE,
  search_path: (keyword, page) => "/cn/vl_searchbyid.php?keyword=" + encodeURIComponent(keyword) + "&page=" + page,
  cards: CARDS, link: "a[href]", title: ".title",
  id_pattern: ID_PATTERN, media_type: "movie",
  fetch: fetch_page,
});

export async function search(ctx) {
  const url = ORIGIN + "/cn/vl_searchbyid.php?keyword=" + encodeURIComponent(ctx.keyword) + "&page=" + ctx.page;
  const response = await fetch_page(ctx, url, { headers: { Referer: ORIGIN + "/" }, include_headers: true });
  const html = response.text;
  check_page(html);
  const rows = select(html, CARDS);
  if (rows.length) {
    const seen = new Set();
    return rows.map(listing_item).filter(row => !seen.has(row.id) && seen.add(row.id));
  }
  const detail = detail_item(html);
  if (detail) return [detail];
  if (EMPTY_PATTERN.test(clean(html))) return [];
  throw new Error("upstream search markup changed or requires verification");
}

export const details = ctx => source.details(ctx);

export { cookie_config_schema as config_schema } from "@media/core";
