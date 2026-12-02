// Selectors adapted from findrss-scripts/rss/youporn.js (MIT; see THIRD_PARTY_NOTICES.md).
import { html_source } from "@media/core";

export const manifest = {"id": "youporn", "name": "YouPorn", "version": "1.1.0", "category": "adult", "domains": ["www.youporn.com"]};
const source = html_source({
  origin: "https://www.youporn.com",
  search_path: (keyword, page) => "/search/?query=" + encodeURIComponent(keyword) + "&page=" + page,
  cards: "article.video-box", link: "a[href^=\"/watch/\"]", title: ".video-title-text",
  id_pattern: /^\/watch\/[A-Za-z0-9_-]{3,64}\/(?:[^?#]+)?(?:[?#].*)?$/, media_type: "video",
});
export const search = ctx => source.search(ctx);
export const details = ctx => source.details(ctx);

export { cookie_config_schema as config_schema } from "@media/core";
