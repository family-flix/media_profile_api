// SPDX-License-Identifier: AGPL-3.0-only
// Adapted from stashapp/CommunityScrapers scrapers/Tokyohot/Tokyohot.yml and
// scrapers/Tokyohot/Tokyohot.py.
// Upstream commit: 1564334cf827c97e9d5c0a247823b6eedac444ca.
//   Tokyohot.yml sha256: d69f64b955ac14f8e9f2d2e60791fdd03fbabd2561bb70914b22daccaf9a5f74
//   Tokyohot.py  sha256: 279c8ef97b8752bc3b747ddb04eb631878fde3d400410f83bea403a0f7aca929
// Modified: native QuickJS port.
//  - The YAML sceneByURL declarative XPath (public tokyo-hot.com/product/ pages)
//    is the `media.url` public branch.
//  - The Python sceneByFragment search (my.tokyo-hot.com) is `media.fragment`;
//    my.tokyo-hot.com product pages are also accepted by `media.url`.
//  - Cover and model images are NOT base64-embedded (the fetch bridge returns
//    text, not binary); the raw image URLs are kept instead.
//  - Performer height/weight/measurements are parsed upstream into the model
//    JSON but there is no scene cast field for them, so they are dropped.
import { absolute, clean, http, item, parse_date, xpath } from "@media/core";

export const manifest = {
  id: "stash_tokyohot", name: "Tokyo Hot", version: "1.0.0",
  category: "adult",
  domains: ["tokyo-hot.com", "www.tokyo-hot.com", "my.tokyo-hot.com"],
  default_enabled: false,
  capabilities: { media: ["url", "fragment"] },
};

const BASE_DETAIL_URL = "https://my.tokyo-hot.com";
const SEARCH_URL = "https://my.tokyo-hot.com/product/?q=";
const DATE_DD = /(\d{4})\/(\d{2})\/(\d{2})/;
// [pattern, has-part-capture-group]
const MEDIA_CONFIGURATIONS = [
  [/(n\d{4})\D*_\D{2}(\d)\S*/, true], // multi-part N series
  [/(n\d{4})\S*/, false], // single-part N series
  [/(k\d{4})\S*/, false], // single-part K series
  [/(kb\d{4})\S*/, false], // single-part KB series
];

function host_of(url) {
  const match = /^https?:\/\/([^/]+)/i.exec(String(url || ""));
  return match ? match[1].toLowerCase() : "";
}
function origin_of(url) {
  const match = /^(https?:\/\/[^/]+)/i.exec(String(url || ""));
  return match ? match[1] : "";
}
function is_my(host) { return host === "my.tokyo-hot.com"; }
function is_public(host) { return host === "tokyo-hot.com" || host === "www.tokyo-hot.com"; }
function text_of(page, expression) { return clean(xpath(page, expression)[0]?.text); }

function extract_media_id(title) {
  const name = String(title || "").replace(/\s/g, "_").toLowerCase();
  for (const [pattern, multipart] of MEDIA_CONFIGURATIONS) {
    const match = pattern.exec(name);
    if (match) return { code: match[1], multipart, partnum: multipart ? match[2] : null };
  }
  return null;
}

// Public tokyo-hot.com/product/ page (declarative sceneByURL structure).
function parse_public(page, source) {
  const title = text_of(page, '//div[@class="pagetitle"]/h2/text()');
  if (!title) throw new Error("未在此页面找到场景标题");
  const details = text_of(page, '//div[@class="sentence"]//text()');
  let release_date = null;
  const info = xpath(page, '//div[@class="infowrapper"]/dl[@class="info"]')[0];
  if (info) {
    const tag_count = xpath(info, './/dt[text()="Tags"]').length;
    const date_text = clean(xpath(info, ".//dd[" + (tag_count + 5) + "]/text()")[0]?.text);
    if (date_text) release_date = parse_date(date_text, "2006/01/02");
  }
  const cast = xpath(page, '//div[@class="infowrapper"]/dl[@class="info"]/dd[1]/a/text()')
    .map(node => clean(node.text)).filter(Boolean)
    .map((name, order) => ({ id: null, name, character: null, order, profile_path: null }));
  const poster = absolute(xpath(page, '//li[@class="package"]/a[1]/@href')[0]?.text, origin_of(source));
  const id_match = /\/product\/([^/?#]+)/.exec(source);
  return item(id_match ? id_match[1] : source, title, source, {
    media_type: "video",
    overview: details || null,
    release_date,
    poster_path: poster || null,
    credits: { cast, crew: [] },
  });
}

// my.tokyo-hot.com product page (Python ScenePage structure).
async function parse_my(ctx, page, source, code, multipart, partnum) {
  const page_title = text_of(page, '//div[@class="pagetitle"]');
  let title = code || "";
  if (multipart) title += " - Part " + partnum;
  if (code && page_title) title += " - " + page_title;
  if (!code) title = page_title;
  if (!title) throw new Error("未在此页面找到场景标题");

  let studio = "";
  let order = 0;
  const cast = [];
  const genres = [];
  for (const link of xpath(page, '//div[@class="infowrapper"]//a')) {
    const href = link.attrs?.href || "";
    const text = clean(link.text);
    if (href.includes("vendor") && !studio) studio = text;
    if (href.includes("type=play") && text) genres.push({ id: null, name: text });
    if (href.includes("cast")) {
      const model_url = absolute(href, BASE_DETAIL_URL);
      let name = text;
      let image = null;
      try {
        const model_page = await http(ctx, model_url);
        name = text_of(model_page, '//div[@class="pagetitle mb0"]') || name;
        image = absolute(xpath(model_page, '//div[@id="profile"]//img/@src')[0]?.text, origin_of(model_url)) || null;
      } catch { /* fall back to link text, drop image */ }
      cast.push({ id: null, name, character: null, order: order++, profile_path: image });
    }
  }

  const details = text_of(page, '//div[@class="sentence"]');
  let release_date = null;
  for (const dd of xpath(page, '//div[@class="infowrapper"]//dd')) {
    const match = DATE_DD.exec(clean(dd.text));
    if (match) { release_date = `${match[1]}-${match[2]}-${match[3]}`; break; }
  }
  const poster = absolute(xpath(page, '//video/@poster')[0]?.text, origin_of(source));
  const id = code || (/\/product\/([^/?#]+)/.exec(source)?.[1]) || source;
  return item(id, title, source, {
    media_type: "video",
    catalog_number: code || null,
    overview: details || null,
    release_date,
    poster_path: poster || null,
    genres,
    production_companies: studio ? [{ id: null, name: studio, logo_path: null, origin_country: null }] : [],
    credits: { cast, crew: [] },
  });
}

export async function url(ctx) {
  const host = host_of(ctx.url);
  if (!is_my(host) && !is_public(host)) throw new Error("不是受支持的站点");
  const page = await http(ctx, ctx.url);
  if (is_my(host)) return parse_my(ctx, page, ctx.url, "", false, null);
  return parse_public(page, ctx.url);
}

export async function fragment(ctx) {
  const media = extract_media_id(ctx.title || ctx.filename || "");
  if (!media) throw new Error("未在标题中找到 Tokyo Hot 番号");
  const search = await http(ctx, SEARCH_URL + encodeURIComponent(media.code));
  const href = xpath(search, '//a[@class="rm"]/@href')[0]?.text;
  if (!href) throw new Error("未找到匹配的场景");
  const scene_url = absolute(href, BASE_DETAIL_URL);
  const page = await http(ctx, scene_url);
  return parse_my(ctx, page, scene_url, media.code, media.multipart, media.partnum);
}
