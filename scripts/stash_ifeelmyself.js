// SPDX-License-Identifier: AGPL-3.0-only
// Adapted from stashapp/CommunityScrapers scrapers/IFeelMyself/IFeelMyself.yml and
// scrapers/IFeelMyself/IFeelMyself.py.
// Upstream commit: 1564334cf827c97e9d5c0a247823b6eedac444ca.
//   IFeelMyself.yml sha256: 78202b3f1fccd91efb41996c3c094d311a6c78fc416db20129aad7078996d314
//   IFeelMyself.py  sha256: b5d81ca1210f90ce9a715eba3cf057dd22c40842c85f1a27a616ae72b3d459c7
// Modified: native QuickJS port. Combines the declarative `sceneByURL`/`sceneByName`/
// `sceneByQueryFragment`/`performerByName` XPath scrapers with the Python
// `sceneByFragment` file-id lookup into one module:
//  - `media.fragment` ports the Python file-name branch (`f16642-15` style ids);
//    the fragment `urls`/`files` inputs are unavailable here, so title/filename
//    are used instead (documented).
//  - `sceneByQueryFragment` (a declarative alias of `sceneByURL`) cannot see a URL
//    in the fragment payload, so only the file-id path is wired to `media.fragment`.
//  - The cover→flash_player queryURL rewrite is applied inside `media.url`.
//  - Scene/performer `urls` lists collapse to the single `homepage`/bio `id`; the
//    scene bio URL on a cast entry has no model field and is dropped. The
//    Windows-1252↔UTF-8 title fix is reproduced verbatim.
import { absolute, clean, http, item, parse_date, xpath } from "@media/core";

export const manifest = {
  id: "stash_ifeelmyself", name: "I Feel Myself", version: "1.0.0",
  category: "adult",
  domains: ["ifeelmyself.com", "www.ifeelmyself.com"],
  default_enabled: false,
  capabilities: { media: ["search", "url", "fragment"], performer: ["search"] },
};

const ORIGIN = "https://ifeelmyself.com";
const BASE = "https://ifeelmyself.com/public/main.php";
const SEARCH_PAGES = 30;
const UA = "stash-scraper/1.0";

// Artist id + per-artist video index, e.g. /23922/f16642-15vg.jpg
const FILE_ID = /(?<![a-z\d])([fm]\d{3,5})-(\d+)/i;
const COVER = /\/(\d+)\/([fm]\d+)-\d+/i;
const COVER_URL = /^.*\/(\d+)\/([fFmM]\d+)-\d+[a-z]*\.jpg.*$/;

function host_of(url) {
  const match = /^https?:\/\/([^/]+)/i.exec(String(url || ""));
  return match ? match[1].toLowerCase() : "";
}

function fetch_page(ctx, url) {
  return http(ctx, url, { headers: { "User-Agent": UA }, allow_not_found: true });
}

// The site is served as ISO-8859-1 but the bytes are Windows-1252 (some titles
// UTF-8). Reproduce the upstream `utf8AsCp1252` JavaScript postprocess.
function utf8_as_cp1252(value) {
  const high = [
    0x20ac, 0, 0x201a, 0x0192, 0x201e, 0x2026, 0x2020, 0x2021,
    0x02c6, 0x2030, 0x0160, 0x2039, 0x0152, 0, 0x017d, 0,
    0, 0x2018, 0x2019, 0x201c, 0x201d, 0x2022, 0x2013, 0x2014,
    0x02dc, 0x2122, 0x0161, 0x203a, 0x0153, 0, 0x017e, 0x0178,
  ];
  let bytes = "";
  for (const ch of String(value)) {
    const code = ch.charCodeAt(0);
    const byte = code < 0x100 ? code : 0x80 + high.indexOf(code);
    if (byte < 0x80 && code >= 0x100) return value;
    bytes += "%" + byte.toString(16).padStart(2, "0");
  }
  try { return decodeURIComponent(bytes); } catch { return value; }
}

function text_of(node, expr) {
  const found = xpath(node, expr)[0];
  const value = found ? String(found.text || "").trim() : "";
  return value || "";
}

function covers_of(table) {
  return xpath(table, './/img[contains(@src, "bcdn.ifeelmyself.com")]/@src | .//video/@poster')
    .map(node => String(node.text || ""));
}

function ids_of(table) {
  const covers = covers_of(table);
  if (covers.length) {
    const match = COVER.exec(covers[0]);
    if (match) return [match[1], match[2]];
  }
  const player = xpath(table, './/div[starts-with(@id, "player__")]/@id')[0];
  if (player) {
    const value = String(player.text || "").replace(/^player__/, "");
    const dash = value.indexOf("-");
    if (dash > 0) return [value.slice(0, dash), value.slice(dash + 1)];
  }
  return null;
}

function scene_url(ids) {
  return `${BASE}?page=flash_player&out=bkg&media_id=${ids[0]}&artist_id=${ids[1]}`;
}

function safe_date(raw) {
  const value = String(raw || "").trim();
  if (!value) return null;
  try { return parse_date(value, "02 Jan 2006"); } catch { return null; }
}

function tags_of(table) {
  return xpath(table, './/span[@class="tags-list-item-tag"]')
    .map(node => clean(node.text)).filter(Boolean).map(name => ({ id: null, name }));
}

function to_scene(table, source_url) {
  const heading = './/*[contains(@class, "entryHeading")]';
  const title_node = xpath(table, `${heading}/a[1]`)[0];
  const title = title_node ? utf8_as_cp1252(String(title_node.text || "").trim()) : "";
  const date = safe_date(text_of(table, './/*[@class="blog-title-right" or @class="entryDatestamp"]'));
  const details_node = xpath(table, './/td[@class="blog_wide_new_text" or @class="entryBlurb"]')[0];
  const details = details_node ? utf8_as_cp1252(clean(details_node.text)) : null;
  const covers = covers_of(table);
  const image = covers.length ? absolute(covers[0], ORIGIN) : null;
  const ids = ids_of(table);
  const player = ids ? scene_url(ids) : null;
  const performer = text_of(table, `${heading}/a[2]`).replace(/_/g, " ");
  const cast = performer ? [{ id: null, name: performer, character: null, order: 0, profile_path: null }] : [];
  const id = player || image || source_url;
  return item(id, title, source_url || player || image, {
    media_type: "video",
    release_date: date,
    overview: details,
    poster_path: image,
    genres: tags_of(table),
    production_companies: [{ id: null, name: "I Feel Myself", logo_path: null, origin_country: null }],
    credits: { cast, crew: [] },
  });
}

function summary_of(table) {
  const heading = './/*[contains(@class, "entryHeading")]';
  const title_node = xpath(table, `${heading}/a[1]`)[0];
  const title = title_node ? utf8_as_cp1252(String(title_node.text || "").trim()) : "";
  if (!title) return null;
  const covers = covers_of(table);
  const image = covers.length ? absolute(covers[0], ORIGIN) : null;
  const ids = ids_of(table);
  const player = ids ? scene_url(ids) : null;
  const id = player || image;
  if (!id) return null;
  return item(id, title, id, {
    media_type: "video",
    release_date: safe_date(text_of(table, './/*[@class="blog-title-right" or @class="entryDatestamp"]')),
    poster_path: image,
  });
}

export async function url(ctx) {
  const host = host_of(ctx.url);
  if (host !== "ifeelmyself.com" && host !== "www.ifeelmyself.com") {
    throw new Error("不是受支持的站点");
  }
  let target = ctx.url;
  const cover = COVER_URL.exec(ctx.url);
  if (cover) target = `${BASE}?page=flash_player&out=bkg&media_id=${cover[1]}&artist_id=${cover[2]}`;
  const page = await fetch_page(ctx, target);
  const tables = xpath(page, '//table[contains(@class, "ppss-scene")]');
  if (!tables.length) throw new Error("未在此页面找到场景");
  return to_scene(tables[0], ctx.url);
}

export async function search(ctx) {
  const keyword = String(ctx.keyword || "").trim();
  if (!keyword) return [];
  const page = await fetch_page(ctx, `${BASE}?page=quick_search&view_by=news&keyword=${encodeURIComponent(keyword)}`);
  const tables = xpath(page, '//table[contains(@class, "ppss-scene")]');
  const results = [];
  const seen = new Set();
  for (const table of tables) {
    const scene_id = table.attrs?.["data-scene-id"];
    if (scene_id && seen.has(scene_id)) continue;
    if (xpath(table, './/img[@class="blog-photo-preview"]').length) continue;
    if (scene_id) seen.add(scene_id);
    const summary = summary_of(table);
    if (summary) results.push(summary);
  }
  return results;
}

async function scene_from_file_id(ctx, artist_id, index) {
  const cover = new RegExp(`/${artist_id.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")}-${index}[a-z]*\\.jpg$`, "i");
  for (let offset = 0; offset < SEARCH_PAGES * 10; offset += 10) {
    const page = await fetch_page(ctx, `${BASE}?page=quick_search&view_by=news&keyword=${encodeURIComponent(artist_id)}&offset=${offset}`);
    const tables = xpath(page, '//table[contains(@class, "ppss-scene")]');
    if (!tables.length) break;
    for (const table of tables) {
      if (covers_of(table).some(src => cover.test(src))) return to_scene(table, scene_url(ids_of(table)));
    }
  }
  return null;
}

export async function fragment(ctx) {
  for (const name of [ctx.filename, ctx.title]) {
    if (!name) continue;
    const match = FILE_ID.exec(String(name));
    if (!match) continue;
    const artist_id = match[1].toLowerCase();
    const scene = await scene_from_file_id(ctx, artist_id, match[2]);
    if (scene) return scene;
    break;
  }
  throw new Error("未在标题或文件名中找到 I Feel Myself 番号");
}

export async function performer_search(ctx) {
  const keyword = String(ctx.keyword || "").trim();
  if (!keyword) return [];
  const page = await fetch_page(ctx, `${BASE}?page=quick_search&view_by=news&keyword=${encodeURIComponent(keyword)}`);
  const anchors = xpath(page, '//*[contains(@class, "entryHeading")]/a[2]');
  const results = [];
  const seen = new Set();
  for (const anchor of anchors) {
    const href = String(anchor.attrs?.href || "");
    if (!href || seen.has(href)) continue;
    seen.add(href);
    const name = String(anchor.text || "").trim().replace(/_/g, " ");
    if (!name) continue;
    const bio = `${ORIGIN}${href}`;
    const artist = /artist_id=([fm]\d+)/i.exec(href);
    const single = /artist_id=([fm])\d+/i.exec(href);
    results.push({
      id: bio,
      name,
      urls: [bio],
      image: artist ? `https://bcdn.ifeelmyself.com/artists/${artist[1]}.jpg` : null,
      gender: single ? (/[f]/i.test(single[1]) ? "female" : "male") : null,
    });
  }
  return results;
}
