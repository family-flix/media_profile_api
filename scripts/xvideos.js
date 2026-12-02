// Selectors adapted from findrss-scripts/rss/xvideos.js (MIT; see THIRD_PARTY_NOTICES.md).
import { html_source } from "@media/core";

export const manifest = {"id": "xvideos", "name": "XVideos", "version": "1.1.0", "category": "adult", "domains": ["www.xvideos.com"]};
const source = html_source({
  origin: "https://www.xvideos.com",
  search_path: (keyword, page) => "/?k=" + encodeURIComponent(keyword) + "&p=" + (page - 1),
  cards: ".thumb-block", link: "a[href*=\"/video\"]", title: "p.title a",
  id_pattern: /^\/video(?:\.|)[A-Za-z0-9]+\/[^?#]+(?:[?#].*)?$/, media_type: "video",
});
export const search = ctx => source.search(ctx);
export const details = ctx => source.details(ctx);

export { cookie_config_schema as config_schema } from "@media/core";
