// SPDX-License-Identifier: AGPL-3.0-only
// Adapted from stashapp/CommunityScrapers scrapers/AnalVids/AnalVids.py and AnalVids.yml.
// Upstream commit: 1564334cf827c97e9d5c0a247823b6eedac444ca.
// Upstream sha256: AnalVids.py e59fbc99eb60b315e088f27197fa9d6066c8f4de0947728f115ff30fdb389a76,
//                 AnalVids.yml 4fbd8df01c7b092305a1f03b1940b2ec914a2af6a5670ba0853170afd6eee1c3.
// Modified: native QuickJS port using the @media/core XPath bridge and the
// controlled fetch bridge. The sceneByFragment resolver (autocomplete lookup)
// is wired into `media.fragment`; because the media model has no catalog-number
// field, the scraped `Code` (e.g. AA123) is dropped.
// Notes (limitations):
//   - The media model represents cast members by name only, so the performer
//     URLs attached to scene performers are dropped (the performer URL
//     operation still returns them).
//   - The studio URL has no field in the production-company model and is
//     dropped; the studio name is kept.
//   - `media.fragment` re-derives the title from the scene page's <title> rather
//     than the autocomplete term name; both normally agree.
import { absolute, clean, http, item, json, parse_date, replace, xpath, xpath_text } from "@media/core";

const ANALVIDS = "https://www.analvids.com";
const TITLE_SUFFIX = String.raw`\s*([A-Z]{2,4}\d+\s*)?-\s*((Piss|Anal)Vids|BustyPornWorld)$`;
const KNOWN_GENDERS = ["male", "female", "transgender_male", "transgender_female", "intersex", "non_binary", "unknown"];

export const manifest = {
  id: "stash_analvids", name: "AnalVids", version: "1.0.0",
  category: "adult", default_enabled: false,
  domains: [
    "analvids.com", "www.analvids.com",
    "pissvids.com", "www.pissvids.com",
    "bustyworld.com", "www.bustyworld.com",
  ],
  capabilities: { media: ["url", "fragment"], performer: ["url"] },
};

function host_of(url) {
  const match = /^[A-Za-z][A-Za-z0-9+.-]*:\/\/([^/?#]+)/.exec(String(url));
  return match ? match[1].toLowerCase().replace(/:\d+$/, "").replace(/^www\./, "") : "";
}

// Split on the first delimiter present, mirroring the upstream resolver. When
// none is found the string is split on whitespace.
function detect_delimiter(title) {
  for (const delimiter of [" ", "_", "-", "."]) {
    if (title.includes(delimiter)) return delimiter;
  }
  return null;
}

// Recover the studio-code scene identifier (e.g. "AA123") from a scene title.
function find_scene_id(title) {
  let stem = String(title || "").replace(/\.[^./\\]+$/, "").replace(/'/g, "");
  const delimiter = detect_delimiter(stem);
  const parts = delimiter ? stem.split(delimiter) : stem.split(/\s+/);
  for (const part of parts) {
    if (part.length > 3 && /^\w{2,3}\d{3,4}$/.test(part)) {
      if (!/\d/.test(part[0]) && /\d/.test(part[part.length - 1])) return part;
    }
  }
  return null;
}

function studio_name(page, host) {
  if (host === "bustyworld.com") return "DDF Busty";
  return xpath_text(page, '//div[contains(@class, "genres-list")]//a[contains(@href, "/studios/")]') || null;
}

function scene_from_page(source, host, page) {
  const raw_title = xpath_text(page, "//title");
  const title = replace(raw_title, [{ regex: TITLE_SUFFIX, with: "" }]);
  if (!clean(title)) throw new Error("未在此页面找到场景标题");

  const date = xpath_text(page, '//i[contains(@class, "bi-calendar3")]');

  const details = xpath(
    page,
    '//div[contains(@class, "text-mob-more")]//text()[not(parent::span[contains(@class, "dots")])]',
  ).map(node => node.text).join(" ");

  const performers = xpath(page, '//h1[contains(@class, "watch__title")]//a')
    .map(node => clean(node.text)).filter(Boolean);

  const tags = xpath(page, '//div[contains(@class, "genres-list")]//a[contains(@href, "/genre/")]')
    .map(node => clean(node.text)).filter(Boolean);

  const posters = xpath(page, "//video/@data-poster");
  const poster = posters.length ? absolute(posters[0].text, source) : null;

  const studio = studio_name(page, host);
  const extra = {
    media_type: "video",
    overview: details || null,
    release_date: date ? parse_date(date, "2006-01-02") : null,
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
  return item(source, title, source, extra);
}

function is_supported_watch(url) {
  const host = host_of(url);
  return ["analvids.com", "pissvids.com", "bustyworld.com"].includes(host)
    && /\/watch\//.test(String(url));
}

export async function url(ctx) {
  const source = String(ctx.url || "");
  if (!is_supported_watch(source)) throw new Error("不是受支持的影片链接");
  const page = await http(ctx, source);
  return scene_from_page(source, host_of(source), page);
}

export async function fragment(ctx) {
  const source_title = String(ctx.title || ctx.filename || "");
  const scene_id = find_scene_id(source_title);
  if (!scene_id) throw new Error(`无法从标题确定 AnalVids 场景编号: ${JSON.stringify(source_title)}`);
  const data = await json(ctx, `${ANALVIDS}/api/autocomplete/search?q=${encodeURIComponent(scene_id)}`);
  const terms = data && Array.isArray(data.terms) ? data.terms : [];
  if (!terms.length) throw new Error(`AnalVids 自动补全未找到场景 ${scene_id}`);
  const term = terms[0];
  if (!term || term.type !== "scene") throw new Error(`AnalVids 自动补全结果不是场景 ${scene_id}`);
  const scene_url = String(term.url || "");
  if (!scene_url) throw new Error(`AnalVids 自动补全结果缺少场景链接 ${scene_id}`);
  const page = await http(ctx, scene_url);
  return scene_from_page(scene_url, host_of(scene_url), page);
}

export async function performer_url(ctx) {
  const source = String(ctx.url || "");
  const host = host_of(source);
  if (!["analvids.com", "pissvids.com"].includes(host) || !/\/model\//.test(source)) {
    throw new Error("不是受支持的演员链接");
  }
  const page = await http(ctx, source);
  const name = xpath_text(page, "//h1");
  if (!clean(name)) throw new Error("未在此页面找到演员姓名");

  const gender_href = xpath(page, '//a[contains(@href, "/models/sex/")]/@href')[0]?.text || "";
  let gender = replace(gender_href, [{ regex: String.raw`.*/models/sex/(\w+)/.*`, with: "$1" }]) || "";
  gender = gender.trim().toLowerCase().replace(/[ -]/g, "_");
  if (!KNOWN_GENDERS.includes(gender)) gender = null;

  const country = xpath_text(page, '//a[contains(@href, "nationality")]') || null;
  const canonical = xpath(page, '//link[@rel="canonical"]/@href')
    .map(node => clean(node.text)).filter(Boolean);
  const images = xpath(page, "//div[contains(@class, 'model__left')]//img/@src")
    .map(node => clean(node.text)).filter(Boolean);
  const urls = canonical.length ? canonical : [source];

  return {
    id: urls[0],
    name: clean(name),
    gender,
    country,
    urls,
    image: images.length ? absolute(images[0], source) : null,
  };
}
