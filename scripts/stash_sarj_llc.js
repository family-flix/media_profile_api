// SPDX-License-Identifier: AGPL-3.0-only
// Adapted from stashapp/CommunityScrapers scrapers/SARJ-LLC/SARJ-LLC.py.
// Upstream commit: 1564334cf827c97e9d5c0a247823b6eedac444ca.
// Upstream sha256: SARJ-LLC.py ea4176bbf2d9cba54977a7429eaf2be0dc0e3d2da9f7407f2219168c920266ba,
//                 SARJ-LLC.yml 7d5d1e05bdd56682fa14d112a8c00a4fa9cc54e35cb39bf02486be0abdd2e9ef.
// Modified: native QuickJS port of the MetArt Network JSON API, with TMDB-style media,
// gallery and performer output.
// Notes (limitations):
//   - Fragment entry points are not ported: this service's fragment body only carries
//     title/catalog_number/filename/fingerprint, but upstream fragments read `urls`
//     and `date`.
//   - Upstream sets a scene `director` and a gallery `photographer`; this model has no
//     such field, so directors become `credits.crew` (job "Director") and the gallery
//     photographer is dropped.
//   - Upstream nests every studio under "MetArt Network"; production_companies has no
//     parent field, so only the child studio name is kept.
//   - This model has no performer tag list, so upstream's performer tags are dropped.
import { clean, http, item, query } from "@media/core";

const METART_CDN = "https://cdn.metartnetwork.com";
const NETWORK = "MetArt Network";

const SITES = [
  "alsscan.com", "domai.com", "eroticbeauty.com", "errotica-archives.com",
  "eternaldesire.com", "goddessnudes.com", "lovehairy.com", "metart.com",
  "metartx.com", "rylskyart.com", "sexart.com", "straplez.com", "stunning18.com",
  "thelifeerotic.com", "vivthomas.com", "metartnetwork.com",
];

const STUDIOS = {
  "2163551D11D0439686AD9D291C8DFD71": ["ALS Scan", "alsscan.com"],
  "D0E7E33329311E3BB6E0800200C93255": ["Domai", "domai.com"],
  "FDA021004E3411DF98790800200C9A66": ["Erotic Beauty", "eroticbeauty.com"],
  "15A9FFA04E3511DF98790800200C9A66": ["Errotica Archives", "errotica-archives.com"],
  "706DF46B88884F7BB226097952427754": ["Eternal Desire", "eternaldesire.com"],
  "5592E33324211E3FF640800200C93111": ["Goddess Nudes", "goddessnudes.com"],
  "5A68E1D7B6E69E7401226779D559A10A": ["Love Hairy", "lovehairy.com"],
  "E6B595104E3411DF98790800200C9A66": ["MetArt", "metart.com"],
  "5C38C84F55841824817C19987F5447B0": ["MetArt Intimate", "metart.com"],
  "E7DFB70DF31C45B3B5E0BF10D733D349": ["MetArt X", "metartx.com"],
  "D99236C04DD011E1B86C0800200C9A66": ["Rylsky Art", "rylskyart.com"],
  "94DB3D0036FC11E1B86C0800200C9A66": ["SexArt", "sexart.com"],
  "3D345D1E156910B44DB5A80CDD746318": ["Straplez", "straplez.com"],
  "18A2E47EAEFD45F29033A5FCAF1F5B91": ["Stunning 18", "stunning18.com"],
  "FDAFDF209DC311E0AA820800200C9A66": ["The Life Erotic", "thelifeerotic.com"],
  "4F23028982B542FA9C6DAAA747E9B5B3": ["Viv Thomas", "vivthomas.com"],
  "466BA5C62FD1D8C409C5634696D9605C": [NETWORK, "metartnetwork.com"],
};

// These sites never list directors in the crew, so a "Still Photographer" there isn't one.
const DIRECTORS_NOT_IN_CREW = ["SexArt", "ALS Scan"];

export const manifest = {
  id: "stash_sarj_llc", name: "SARJ LLC", version: "1.0.0",
  category: "adult", default_enabled: false,
  domains: SITES.flatMap(domain => [domain, `www.${domain}`]),
  capabilities: { media: ["search", "url"], gallery: ["url"], performer: ["search", "url"] },
};

function split_url(url) {
  const match = /^([A-Za-z][A-Za-z0-9+.-]*:\/\/[^/?#]+)(\/[^?#]*)?/.exec(String(url));
  if (!match) throw new Error("invalid URL");
  const path = (match[2] || "").replace(/^\/+|\/+$/g, "");
  return { base: match[1], parts: path ? path.split("/") : [] };
}

async function api(ctx, base, endpoint, params) {
  const url = `${base}/api/${endpoint}?${query(params)}`;
  try {
    return JSON.parse(await http(ctx, url));
  } catch {
    return null;
  }
}

function site_uuid(data) {
  return data.siteUUID || (data.media && data.media.siteUUID) || "";
}

function site_of(data) {
  return STUDIOS[site_uuid(data)] || null;
}

function director_list(data, studio_name) {
  const names = (data.photographers || []).map(p => String(p.name || "").trim()).filter(Boolean);
  if (!DIRECTORS_NOT_IN_CREW.includes(studio_name)) {
    for (const crew of data.crew || []) {
      if (crew.role !== "Still Photographer") continue;
      for (const name of crew.names || []) {
        const value = String(name || "").trim();
        if (value) names.push(value);
      }
    }
  }
  const unique = [];
  for (const name of names) if (!unique.includes(name)) unique.push(name);
  return unique;
}

function headshot(model) {
  if (!model.headshotImagePath) return null;
  return `${METART_CDN}/${model.siteUUID || ""}${model.headshotImagePath}`;
}

function scene_image(data) {
  const uuid = site_uuid(data);
  for (const key of ["splashImagePath", "coverCleanImagePath", "coverImagePath"]) {
    if (data[key]) return `${METART_CDN}/${uuid}${data[key]}`;
  }
  return null;
}

function runtime_seconds(value) {
  const seconds = Number(value);
  return Number.isFinite(seconds) && seconds > 0 ? Math.trunc(seconds) : null;
}

function to_media(data, fallbackUrl) {
  const site = site_of(data);
  const title = String(data.name || "").trim();
  const homepage = site ? `https://www.${site[1]}${data.path || ""}` : fallbackUrl;
  const extra = {
    media_type: "video",
    catalog_number: data.UUID == null ? null : String(data.UUID),
    overview: data.description || data.descriptionSfw || null,
    release_date: data.publishedAt ? String(data.publishedAt).split("T")[0] : null,
    poster_path: scene_image(data),
    runtime: runtime_seconds(data.runtime),
    genres: (data.tags || []).map(name => ({ id: null, name: String(name).trim() })),
    production_companies: site
      ? [{ id: null, name: site[0], logo_path: null, origin_country: null }]
      : [],
    credits: {
      cast: (data.models || []).map((model, order) => ({
        id: null, name: String(model.name || "").trim(), order, character: null,
        profile_path: headshot(model),
      })),
      crew: director_list(data, site ? site[0] : "").map(name => ({
        id: null, name, job: "Director", department: null, profile_path: null,
      })),
    },
  };
  return item(data.UUID == null ? homepage : data.UUID, title, homepage, extra);
}

function to_gallery(data, fallbackUrl) {
  const site = site_of(data);
  const title = data.name == null ? null : String(data.name).trim();
  const homepage = site ? `https://www.${site[1]}${data.path || ""}` : fallbackUrl;
  const overview = clean(data.description || data.descriptionSfw || "");
  return {
    id: String(data.UUID == null ? (homepage || title) : data.UUID),
    title: title || null,
    homepage: homepage || null,
    overview: overview || null,
    image: null,
    date: data.publishedAt ? String(data.publishedAt).split("T")[0] : null,
    studio: site ? site[0] : null,
    tags: (data.tags || []).map(tag => String(tag).trim()),
    performer_ids: [],
    performers: (data.models || []).map(model => ({
      id: null, name: String(model.name || "").trim(), image: headshot(model),
    })),
    warnings: [],
  };
}

function to_performer(model, base) {
  const name = String(model.name || "").trim();
  const urls = model.path ? [`${base}${model.path}`] : [];
  const country = model.country && model.country.name && model.country.name !== "Unknown"
    ? model.country.name : null;
  const height = Math.trunc(Number(model.height));
  const weight = Math.trunc(Number(model.weight));
  return {
    id: urls[0] || name,
    name,
    aliases: [],
    urls,
    image: headshot(model),
    gender: model.gender ? String(model.gender).toUpperCase() : null,
    ethnicity: model.ethnicity || null,
    country,
    eye_color: model.eyes ? capitalize(model.eyes) : null,
    hair_color: model.hair ? capitalize(model.hair) : null,
    height: Number.isFinite(height) && height > 0 ? height : null,
    weight: Number.isFinite(weight) && weight > 0 ? weight : null,
    measurements: model.size && model.size !== "0" ? String(model.size) : null,
    overview: model.biography || null,
  };
}

function capitalize(value) {
  const text = String(value);
  return text.charAt(0).toUpperCase() + text.slice(1);
}

function model_name_from_slug(slug) {
  // angela-white -> Angela White, because the model endpoint looks models up by name.
  return String(slug).split(/[_-]+/).filter(Boolean)
    .map(word => capitalize(word.toLowerCase())).join(" ");
}

async function search_items(ctx, phrase, item_type) {
  const page_size = 30;
  const items = new Map();
  for (let page = 1; page <= 50; page++) {
    const response = await api(ctx, "https://metartnetwork.com", "search-results", {
      searchPhrase: phrase, pageSize: page_size, sortBy: "relevance", page,
    });
    if (!response) break;
    const rows = response.items || [];
    for (const result of rows) {
      const entry = result.item;
      if (result.type === item_type && entry && entry.path && !items.has(entry.path)) {
        items.set(entry.path, entry);
      }
    }
    if (page * page_size > (response.total || 0) || rows.length === 0) break;
  }
  return [...items.values()];
}

function media_summary(row) {
  const site = site_of(row);
  const homepage = `https://www.metartnetwork.com${row.path || ""}`;
  const extra = {
    media_type: "video",
    catalog_number: null,
    overview: null,
    release_date: row.publishedAt ? String(row.publishedAt).split("T")[0] : null,
    poster_path: site && row.thumbnailCoverPath
      ? `https://www.${site[1]}${row.thumbnailCoverPath}` : null,
    genres: [],
    production_companies: [],
    credits: {
      cast: (row.models || []).map((model, order) => ({
        id: null, name: String(model.name || "").trim(), order, character: null,
        profile_path: null,
      })),
      crew: [],
    },
  };
  return item(row.path || row.name, row.name, homepage, extra);
}

function release_parts(url) {
  const { base, parts } = split_url(url);
  const name = parts[parts.length - 1];
  const date = parts[parts.length - 2];
  if (!name || !date) throw new Error("URL is missing a release date or name");
  return { base, name, date };
}

export async function url(ctx) {
  const source = String(ctx.url || "");
  const { base, name, date } = release_parts(source);
  const data = await api(ctx, base, "movie", { name, date });
  if (!data) throw new Error("未找到影片");
  return to_media(data, source);
}

export async function search(ctx) {
  const keyword = String(ctx.keyword || "").trim();
  if (!keyword) return [];
  const rows = await search_items(ctx, keyword, "MOVIE");
  const scenes = [];
  for (const row of rows) {
    try {
      scenes.push(media_summary(row));
    } catch {
      // Skip rows the media model cannot represent.
    }
  }
  return scenes;
}

export async function gallery_url(ctx) {
  const source = String(ctx.url || "");
  const { base, name, date } = release_parts(source);
  // Movie URLs still have a gallery of their own.
  let data = await api(ctx, base, "gallery", { name, date });
  if (!data) data = await api(ctx, base, "movie", { name, date });
  if (!data) throw new Error("未找到图库");
  return to_gallery(data, source);
}

export async function performer_url(ctx) {
  const source = String(ctx.url || "");
  const { base, parts } = split_url(source);
  const slug = parts[parts.length - 1];
  if (!slug) throw new Error("URL is missing a model slug");
  const data = await api(ctx, base, "model", {
    name: model_name_from_slug(slug), order: "DATE", direction: "DESC",
  });
  if (!data) throw new Error("未找到演员");
  return to_performer(data, base);
}

export async function performer_search(ctx) {
  const keyword = String(ctx.keyword || "").trim();
  if (!keyword) return [];
  const rows = await search_items(ctx, keyword, "model");
  return rows.map(row => {
    const url = `https://www.metartnetwork.com${row.path || ""}`;
    return { id: url, name: String(row.name || "").trim(), urls: [url] };
  });
}
