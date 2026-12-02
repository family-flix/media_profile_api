// Selectors adapted from findrss-scripts/rss/tube8.js (MIT; see THIRD_PARTY_NOTICES.md).
import { html_source } from "@media/core";

export const manifest = {"id": "tube8", "name": "Tube8", "version": "1.1.0", "category": "adult", "domains": ["www.tube8.com"]};
const source = html_source({
  origin: "https://www.tube8.com",
  search_path: (keyword, page) => "/searches.html?q=" + encodeURIComponent(keyword) + "&page=" + page,
  cards: "article.video-box", link: "a[href^='/porn-video/']", title: ".video-title-text",
  id_pattern: /^\/porn-video\/[A-Za-z0-9_-]{3,64}\/?(?:[?#].*)?$/, media_type: "video",
});
export const search = ctx => source.search(ctx);
export const details = ctx => source.details(ctx);

export { cookie_config_schema as config_schema } from "@media/core";
