// Selectors adapted from findrss-scripts/rss/javbus.js (MIT; see THIRD_PARTY_NOTICES.md).
import { html_source, http } from "@media/core";

export const manifest = {"id": "javbus", "name": "JavBus", "version": "1.1.1", "category": "adult", "domains": ["www.javbus.com"]};
// JavBus fingerprints request headers: without a browser-like Accept/Accept-Language it
// serves the "Age Verification" interstitial even with a valid age=verified cookie.
// html_source only sends Referer, so inject the browser headers on every fetch.
const browserHeaders = {
  Accept: "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8",
  "Accept-Language": "zh-CN,zh;q=0.9,en;q=0.8",
};
const source = html_source({
  origin: "https://www.javbus.com",
  search_path: (keyword, page) => "/search/" + encodeURIComponent(keyword) + "/" + page,
  cards: "a.movie-box", link: "a.movie-box", title: ".photo-info span",
  id_pattern: /^\/[A-Za-z0-9_-]+\/?$/, media_type: "movie",
  // Current detail markup has neither og:title nor an <h1>/#video_title; the title lives in a bare <h3>.
  detail_title: "h3",
  fetch: (ctx, url, opts = {}) => http(ctx, url, { ...opts, headers: { ...browserHeaders, ...(opts.headers || {}) } }),
});
export const search = ctx => source.search(ctx);
export const details = ctx => source.details(ctx);

export { cookie_config_schema as config_schema } from "@media/core";
