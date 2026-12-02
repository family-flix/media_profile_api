// Selectors adapted from findrss-scripts/rss/redtube.js (MIT; see THIRD_PARTY_NOTICES.md).
import { html_source } from "@media/core";

export const manifest = {"id": "redtube", "name": "RedTube", "version": "1.1.0", "category": "adult", "domains": ["www.redtube.com"]};
const source = html_source({
  origin: "https://www.redtube.com",
  search_path: (keyword, page) => "/?search=" + encodeURIComponent(keyword) + "&page=" + page,
  cards: "li.videoblock_list, li.videoBox", link: "a[href]", title: ".video-title-text, .video-title",
  id_pattern: /^\/\d+\/?(?:[?#].*)?$/, media_type: "video",
});
export const search = ctx => source.search(ctx);
export const details = ctx => source.details(ctx);

export { cookie_config_schema as config_schema } from "@media/core";
