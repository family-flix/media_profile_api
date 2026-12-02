// Selectors adapted from findrss-scripts/rss/avmoo.js (MIT; see THIRD_PARTY_NOTICES.md).
import { html_source } from "@media/core";

export const manifest = {"id": "avmoo", "name": "AVMOO", "version": "1.1.0", "category": "adult", "domains": ["avmoo.shop"]};
const source = html_source({
  origin: "https://avmoo.shop",
  search_path: (keyword, page) => "/cn/search/" + encodeURIComponent(keyword) + "/page/" + page,
  cards: "a.movie-card, a.movie-box", link: "a.movie-card, a.movie-box", title: ".movie-name span, .photo-info span",
  id_pattern: /^\/(?:cn\/)?movies?\/[A-Za-z0-9_-]+\/?$/, media_type: "movie",
});
export const search = ctx => source.search(ctx);
export const details = ctx => source.details(ctx);

export { cookie_config_schema as config_schema } from "@media/core";
