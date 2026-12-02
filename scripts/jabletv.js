// Selectors adapted from findrss-scripts/rss/jabletv.js (MIT; see THIRD_PARTY_NOTICES.md).
import { html_source } from "@media/core";

export const manifest = {"id": "jabletv", "name": "Jable.TV", "version": "1.1.0", "category": "adult", "domains": ["jable.tv"]};
const source = html_source({
  origin: "https://jable.tv",
  search_path: (keyword, page) => "/search/" + encodeURIComponent(keyword) + "/?page=" + page,
  cards: ".video-img-box", link: ".detail h6.title a", title: "h6.title",
  id_pattern: /^\/videos\/[A-Za-z0-9_-]+\/?$/, media_type: "video",
});
export const search = ctx => source.search(ctx);
export const details = ctx => source.details(ctx);

export { cookie_config_schema as config_schema } from "@media/core";
