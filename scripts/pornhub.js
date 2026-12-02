// Selectors adapted from findrss-scripts/rss/pornhub.js (MIT; see THIRD_PARTY_NOTICES.md).
import { html_source } from "@media/core";

export const manifest = {"id": "pornhub", "name": "Pornhub", "version": "1.1.1", "category": "adult", "domains": ["www.pornhub.com"]};
const source = html_source({
  origin: "https://www.pornhub.com",
  search_path: (keyword, page) => "/video/search?search=" + encodeURIComponent(keyword) + "&page=" + page,
  cards: "li.pcVideoListItem", link: ".phimage a, a[href^=\"/view_video.php?viewkey=\"]", title: ".title a",
  empty_search: { selector: ".video-search-page h1", pattern: /^Error Page Not Found$/i },
  id_pattern: /^\/view_video\.php\?viewkey=[A-Za-z0-9]+(?:&[^#]*)?$/, media_type: "video",
});
export const search = ctx => source.search(ctx);
export const details = ctx => source.details(ctx);

export { cookie_config_schema as config_schema } from "@media/core";
