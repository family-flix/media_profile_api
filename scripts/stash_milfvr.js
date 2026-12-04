// SPDX-License-Identifier: AGPL-3.0-only
// Adapted from stashapp/CommunityScrapers scrapers/MilfVR/MilfVR.py and MilfVR.yml.
// Upstream commit: 1564334cf827c97e9d5c0a247823b6eedac444ca.
// Upstream sha256: MilfVR.py b52934d63c0cdf44174f9ba9a8a6f969896b61c7b592bde8785079475c9c9b60,
//                 MilfVR.yml 2d92c811abd45cbc65123d3a504e307555f1f1b92521d89168c9d923947b45ad.
// Modified: native QuickJS port using the @media/core XPath bridge and the
// controlled fetch bridge. Upstream `sceneByName` becomes `media.search`
// (keyword → suggest.json). Upstream `sceneByQueryFragment` scrapes whatever URL
// it is given, which maps to `media.url` because the fragment input carries no
// URL field.
// Notes (limitations):
//   - Upstream sets `Code`; the media model has no catalog-number field, so the
//     scene number is dropped.
//   - The `sceneByName` search reads a `csrfst` cookie from the homepage and
//     replays it as `x-csrf-token` plus a `Cookie` header (the bridge has no
//     cookie jar, so the token is copied explicitly).
import { absolute, clean, http, item, json, parse_date, replace, xpath, xpath_text } from "@media/core";

const HOMEPAGE = "https://milfvr.com";
const SEARCH_ORIGIN = "https://www.milfvr.com";
const STUDIO_BY_HOST = {
  "brasilvr.com": "BrasilVR",
  "milfvr.com": "MilfVR",
  "tranzvr.com": "TranZVR",
  "wankzvr.com": "WankzVR",
};
const IMAGE_RULES = [
  { regex: String.raw`medium\.jpg`, with: "large.jpg" },
  { regex: String.raw`472/cover\.jpg`, with: "680/cover.jpg" },
  { regex: String.raw`cdns-i\.wankzvr\.com`, with: "images.povr.com/wvr" },
  { regex: String.raw`images\.tranzvr\.com`, with: "images.povr.com/tvr" },
  { regex: String.raw`cdns-i\.milfvr\.com`, with: "images.povr.com/mvr" },
  { regex: String.raw`cdns-i\.brasilvr\.com`, with: "images.povr.com" },
];

export const manifest = {
  id: "stash_milfvr", name: "MilfVR", version: "1.0.0",
  category: "adult", default_enabled: false,
  domains: [
    "milfvr.com", "www.milfvr.com",
    "wankzvr.com", "www.wankzvr.com",
    "tranzvr.com", "www.tranzvr.com",
    "brasilvr.com", "www.brasilvr.com",
  ],
  capabilities: { media: ["search", "url"] },
};

function host_of(url) {
  const match = /^[A-Za-z][A-Za-z0-9+.-]*:\/\/([^/?#]+)/.exec(String(url));
  return match ? match[1].toLowerCase().replace(/:\d+$/, "").replace(/^www\./, "") : "";
}

// Read the `csrfst` token out of a Set-Cookie header from the fetch response.
function csrf_token(response) {
  const headers = response && Array.isArray(response.headers) ? response.headers : [];
  for (const pair of headers) {
    if (!Array.isArray(pair) || String(pair[0]).toLowerCase() !== "set-cookie") continue;
    const match = /csrfst=([^;]+)/.exec(String(pair[1] || ""));
    if (match) return match[1];
  }
  return null;
}

function scene_thumb(scene_id) {
  if (!scene_id) return null;
  return `https://images.povr.com/general/${scene_id[0]}/${scene_id.slice(0, 4)}/${scene_id}/cover/large.webp`;
}

export async function search(ctx) {
  const keyword = String(ctx.keyword || "").trim();
  if (!keyword) return [];

  let csrf = null;
  try {
    csrf = csrf_token(await http(ctx, HOMEPAGE, { include_headers: true, allow_not_found: true }));
  } catch {
    csrf = null;
  }
  const headers = {};
  if (csrf) {
    headers["x-csrf-token"] = csrf;
    headers.Cookie = `csrfst=${csrf}`;
  }

  let data;
  try {
    data = await json(
      ctx,
      `${SEARCH_ORIGIN}/search/suggest.json?group=yes&q=${encodeURIComponent(keyword)}`,
      { headers },
    );
  } catch {
    return [];
  }
  const hits = Array.isArray(data) ? data : [];
  const results = [];
  for (const hit of hits) {
    if (!hit || hit.icon !== "movie" || !hit.url) continue;
    const segments = String(hit.url).split("-");
    const scene_id = segments[segments.length - 1];
    const homepage = `${HOMEPAGE}${hit.url}`;
    try {
      results.push(item(homepage, hit.label, homepage, {
        media_type: "video",
        overview: null,
        release_date: null,
        poster_path: scene_thumb(scene_id),
        genres: [],
        production_companies: [],
        credits: { cast: [], crew: [] },
      }));
    } catch {
      // Skip rows the media model cannot represent (e.g. missing label).
    }
  }
  return results;
}

export async function url(ctx) {
  const source = String(ctx.url || "");
  const page = await http(ctx, source);

  const title = xpath_text(page, '//div[@class="detail__header detail__header-lg"]/h1');
  if (!clean(title)) throw new Error("未在此页面找到场景标题");

  const canonicals = xpath(page, '//link[@rel="canonical"]/@href')
    .map(node => clean(node.text)).filter(Boolean);
  const homepage = canonicals.length ? absolute(canonicals[0], source) : source;

  const date = xpath_text(page, '//div[@class="detail"]//span[@class="detail__date"]');
  const details = xpath(
    page,
    '//div[@class="detail__txt detail__txt-show_lg"]/text()|//span[@class="more__body"]/text()',
  ).map(node => node.text).join(" ");

  const tags = xpath(page, '//div[@class="detail"]//div[@class="tag-list__body"]//a')
    .map(node => clean(node.text)).filter(Boolean);
  const performers = xpath(
    page,
    '//div[@class="detail__inf detail__inf-align_right"]/div[@class="detail__models"]/a',
  ).map(node => clean(node.text)).filter(Boolean);

  const images = xpath(
    page,
    '//meta[@property="og:image"]/@content|//div[@class="photo-strip__body"]/div[2]/@data-src',
  ).map(node => clean(node.text)).filter(Boolean);
  const poster = images.length ? absolute(replace(images[0], IMAGE_RULES), source) || null : null;

  const studio = STUDIO_BY_HOST[host_of(homepage)] || null;
  const extra = {
    media_type: "video",
    overview: details || null,
    release_date: date ? parse_date(date, "2 January, 2006") : null,
    poster_path: poster,
    genres: tags.map(name => ({ id: null, name })),
    production_companies: studio
      ? [{ id: null, name: studio, logo_path: null, origin_country: null }]
      : [],
    credits: {
      cast: performers.map((name, order) => ({ id: null, name, character: null, order, profile_path: null })),
      crew: [],
    },
  };
  return item(homepage, title, homepage, extra);
}
