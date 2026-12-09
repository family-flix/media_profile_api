// SPDX-License-Identifier: AGPL-3.0-only
// Adapted from stashapp/CommunityScrapers scrapers/javdb.yml and javdb_zh.yml.
// Upstream commit: 1564334cf827c97e9d5c0a247823b6eedac444ca. See THIRD_PARTY_NOTICES.md.
// Modified 2026-12-02: independent QuickJS/CSS search and details with TMDB-style output.
import { http, query, select, field, attribute, absolute, clean, item, date, check_page, cookie_config_schema } from "@media/core";

export const manifest = {
  id: "javdb", name: "JavDB", version: "1.1.0", category: "adult", domains: ["javdb.com"],
  capabilities: { media: ["search", "details", "url"] },
};
export const config_schema = {
  ...cookie_config_schema, properties: {
    ...cookie_config_schema.properties,
    language: { type: "string", title: "资料语言", enum: ["zh", "en"], enumDescriptions: ["中文", "English"], default: "zh" },
  },
};
const origin = "https://javdb.com";

function media_id(value) {
  const path = String(value || "").startsWith(origin + "/") ? value.slice(origin.length) : String(value || "");
  const match = /^\/v\/([A-Za-z0-9]{1,64})\/?(?:\?locale=(?:zh|en))?$/.exec(path);
  if (!match) throw new Error("invalid JavDB ID; use the id returned by search");
  return "/v/" + match[1];
}

async function page(ctx, path, params = {}) {
  const html = await http(ctx, origin + path + "?" + query({ ...params, locale: ctx.config.language }), {
    headers: { Accept: "text/html", Referer: origin + "/" },
  });
  check_page(html);
  if (select(html, 'form[action="/login"], form[action="/users/sign_in"]').length) throw new Error("JavDB requires a valid login Cookie");
  return html;
}

export async function search(ctx) {
  const html = await page(ctx, "/search", { q: ctx.keyword, f: "all", page: ctx.page });
  const cards = select(html, ".movie-list .item");
  if (!cards.length) {
    const empty = field(html, ".empty-message, .empty, .no-results, .notification");
    if (/no (?:results|videos|matching)|nothing found|沒有(?:資料|找到|結果)|没有(?:资料|找到|结果)|無搜尋結果|无搜索结果/i.test(empty)) return [];
    throw new Error("JavDB search markup changed or requires a valid Cookie");
  }
  const seen = new Set();
  return cards.map(card => {
    const id = media_id(absolute(attribute(card, "a.box", "href"), origin));
    const code = field(card, ".video-title strong") || null;
    return item(id, field(card, ".video-title"), origin + id, {
      media_type: "movie", catalog_number: code,
      poster_path: absolute(attribute(card, "img", "data-src") || attribute(card, "img", "src"), origin),
    });
  }).filter(row => !seen.has(row.id) && seen.add(row.id));
}

function information(html, labels) {
  return select(html, ".movie-panel-info .panel-block").find(block => labels.includes(field(block, "strong").replace(/[:：]\s*$/, "")));
}

function value(block) { return field(block, ".value"); }

function names(block) {
  return [...new Set(select(block, ".value a").map(anchor => clean(anchor.text)).filter(Boolean))];
}

function duration(block) {
  const text = value(block);
  if (!text) return null;
  // JavDB renders minutes like "150 分鍾" — it uses 鍾 (U+937E), not the 鐘/钟 the old regex
  // accepted, so parse leniently: accept any of the common glyphs, else fall back to the first
  // integer. A cosmetic unit change must never fail the whole details request.
  const match = /^(\d{1,4})\s*(?:分[钟鐘鍾]?|mins?\.?|minutes?)?$/i.exec(text);
  const leading = match ? Number(match[1]) : Number((/(\d{1,4})/.exec(text) || [])[1]);
  return Number.isFinite(leading) ? leading : null;
}

export async function details(ctx) {
  const id = media_id(ctx.id);
  const html = await page(ctx, id);
  const canonical = attribute(html, 'link[rel="canonical"]', "href");
  if (!canonical || media_id(canonical) !== id) throw new Error("JavDB detail identity does not match the requested ID");
  const name = field(html, ".current-title");
  const code = value(information(html, ["ID", "番號", "番号"])).replace(/\s+/g, "") || null;
  const released = value(information(html, ["Released Date", "日期", "發行日期", "发行日期"]));
  const actors = names(information(html, ["Actor(s)", "Actors", "演員", "演员"]));
  const directors = names(information(html, ["Director", "導演", "导演"]));
  const studios = [...new Set([
    ...names(information(html, ["Maker", "片商", "製作商", "制作商"])),
    ...names(information(html, ["Publisher", "發行", "发行", "發行商", "发行商"])),
  ])];
  const description = clean(attribute(html, 'meta[property="og:description"], meta[name="description"]', "content"));
  return item(id, name, origin + id, {
    media_type: "movie", catalog_number: code,
    original_title: field(html, ".origin-title") || null,
    overview: description && description !== name ? description : null,
    release_date: date(released || null),
    runtime: duration(information(html, ["Duration", "時長", "时长"])),
    poster_path: absolute(attribute(html, "img.video-cover", "src"), origin),
    genres: names(information(html, ["Tags", "類別", "类别"])).map(name => ({ id: null, name })),
    production_companies: studios.map(name => ({ id: null, name, logo_path: null, origin_country: null })),
    credits: {
      cast: actors.map((name, order) => ({ id: null, name, order, character: null, profile_path: null })),
      crew: directors.map(name => ({ id: null, name, job: "Director", department: "Directing", profile_path: null })),
    },
  });
}

// URL details share the same parser; the detail page is identified by a supported URL.
export async function url(ctx) {
  return details({ ...ctx, id: ctx.url });
}
