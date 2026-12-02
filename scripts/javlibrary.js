// Selectors adapted from findrss-scripts/rss/javlibrary.js (MIT; see THIRD_PARTY_NOTICES.md).
import { html_source } from "@media/core";

export const manifest = {"id": "javlibrary", "name": "JAVLibrary", "version": "1.1.0", "category": "adult", "domains": ["www.javlibrary.com"]};
const source = html_source({
  origin: "https://www.javlibrary.com",
  search_path: (keyword, page) => "/cn/vl_searchbyid.php?keyword=" + encodeURIComponent(keyword) + "&page=" + page,
  cards: ".videothumblist .video, .videotextlist .video", link: "a[href]", title: ".title",
  id_pattern: /^\/(?:cn\/)?\?v=[A-Za-z0-9_-]+$/, media_type: "movie",
});
export const search = ctx => source.search(ctx);
export const details = ctx => source.details(ctx);

export { cookie_config_schema as config_schema } from "@media/core";
