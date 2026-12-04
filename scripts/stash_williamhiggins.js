// SPDX-License-Identifier: AGPL-3.0-only
// Adapted from stashapp/CommunityScrapers scrapers/Williamhiggins/Williamhiggins.py.
// Upstream commit: 1564334cf827c97e9d5c0a247823b6eedac444ca.
// Modified: native QuickJS port; JSON endpoints plus the model popup regex.
// Note: the studio hierarchy's parent is not part of this service's production
// company model, so only the child studio name is reported.
import { clean, http, item, json, parse_date } from "@media/core";

export const manifest = {
  id: "stash_williamhiggins", name: "William Higgins", version: "1.0.0",
  category: "adult", default_enabled: false,
  domains: [
    "ambushmassage.com", "www.ambushmassage.com",
    "cfnmeu.com", "www.cfnmeu.com",
    "malefeet4u.com", "www.malefeet4u.com",
    "str8hell.com", "www.str8hell.com",
    "swnude.com", "www.swnude.com",
    "williamhiggins.com", "www.williamhiggins.com",
  ],
  capabilities: { media: ["url"] },
};

const NETWORK = "William Higgins";
const STUDIOS = {
  "ambushmassage.com": "Ambush Massage",
  "cfnmeu.com": "CFNM EU",
  "malefeet4u.com": "MaleFeet4U",
  "str8hell.com": "Str8 Hell",
  "swnude.com": "SWNude",
  "williamhiggins.com": NETWORK,
};

async function performers_for(ctx, host, internal_id) {
  const page = await http(ctx, `https://www.${host}/api/set/more-info?id=${internal_id}`);
  const seen = new Map();
  const pattern = /Model Name:<\/span>\s*<a href='(\/model\/[^']+)'[^>]*>([^<]+)<\/a>/g;
  let match;
  while ((match = pattern.exec(page)) !== null) {
    const name = clean(match[2]);
    if (name && !seen.has(name)) seen.set(name, `https://www.${host}${match[1]}`);
  }
  return [...seen].map(([name, url]) => ({ name, urls: [url] }));
}

export async function url(ctx) {
  const source = String(ctx.url || "");
  const match = /https?:\/\/(?:www\.)?([^/]+)\/(?:set\/)?detail\/(\d+)/.exec(source);
  if (!match) throw new Error("无法识别此站点的场景链接");
  const host = match[1];
  const set_id = match[2];
  if (!Object.prototype.hasOwnProperty.call(STUDIOS, host)) throw new Error(`未知站点：${host}`);

  const response = await json(ctx, `https://www.${host}/api/set/data?setid=${set_id}`);
  const data = response && response.data;
  if (!data) throw new Error(`站点未返回场景 ${set_id} 的数据`);

  const category = data.category_name || "";
  const title = category ? `${category.toUpperCase()}: ${data.name}` : data.name;
  const homepage = `https://www.${host}/set/detail/${set_id}`;
  const code = String(data.setid || set_id);
  const extra = {
    media_type: "video",
    catalog_number: code,
    overview: null,
    release_date: data.public_date ? parse_date(data.public_date, "02/01/2006") : null,
    runtime: null,
    poster_path: null,
    genres: category ? [{ id: null, name: category }] : [],
    production_companies: [{ id: null, name: STUDIOS[host], logo_path: null, origin_country: null }],
    credits: { cast: [], crew: [] },
  };
  if (data.info) extra.overview = clean(data.info) || null;
  if (data.main_image) {
    extra.poster_path = data.main_image.startsWith("http") ? data.main_image : `https://www.${host}${data.main_image}`;
  }
  if (data.videoduration_min != null) {
    extra.runtime = Number(data.videoduration_min) * 60 + Number(data.videoduration_sec || 0);
  }
  const cast = await performers_for(ctx, host, data.id);
  extra.credits.cast = cast.map((person, order) => ({
    id: null, name: person.name, order, character: null, profile_path: null,
  }));
  return item(extra.catalog_number, title, homepage, extra);
}
