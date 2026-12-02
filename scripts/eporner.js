// Selectors adapted from findrss-scripts/rss/eporner.js (MIT; see THIRD_PARTY_NOTICES.md).
import { html_source } from "@media/core";

export const manifest = {"id": "eporner", "name": "Eporner", "version": "1.1.1", "category": "adult", "domains": ["www.eporner.com"]};
const source = html_source({
  origin: "https://www.eporner.com",
  search_path: (keyword, page) => "/search/" + encodeURIComponent(keyword) + "/" + page + "/",
  cards: "#vidresults .mb[data-id]", link: ".mbtit a, .mbimg a", title: ".mbtit a",
  empty_search: { selector: "#vidresults #error", pattern: /\bno results\b/i },
  id_pattern: /^\/(?:hd-porn\/|video-)[A-Za-z0-9]+\/[^?#]+(?:[?#].*)?$/, media_type: "video",
});
export const search = ctx => source.search(ctx);
export const details = ctx => source.details(ctx);

export { cookie_config_schema as config_schema } from "@media/core";
