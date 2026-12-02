// Selectors adapted from findrss-scripts/rss/javbus.js (MIT; see THIRD_PARTY_NOTICES.md).
import { html_source } from "@media/core";

export const manifest = {"id": "javbus", "name": "JavBus", "version": "1.1.0", "category": "adult", "domains": ["www.javbus.com"]};
const source = html_source({
  origin: "https://www.javbus.com",
  search_path: (keyword, page) => "/search/" + encodeURIComponent(keyword) + "/" + page,
  cards: "a.movie-box", link: "a.movie-box", title: ".photo-info span",
  id_pattern: /^\/[A-Za-z0-9_-]+\/?$/, media_type: "movie",
});
export const search = ctx => source.search(ctx);
export const details = ctx => source.details(ctx);

export { cookie_config_schema as config_schema } from "@media/core";
