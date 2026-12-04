// SPDX-License-Identifier: AGPL-3.0-only
// Adapted from stashapp/CommunityScrapers scrapers/Redgifs/Redgifs.py.
// Upstream commit: 1564334cf827c97e9d5c0a247823b6eedac444ca.
// Upstream sha256: Redgifs.py 492e3f116e6214e3d38b3c6eb22c3a1ca65626d05d4208af754d71f693cf1d6d,
//                 Redgifs.yml b609b61ecc93379ab74efa2481ec6770537b5a915e6b1123e9c00539955e30f2.
// Modified: native QuickJS port of the anonymous-token JSON API.
// Notes (limitations):
//   - The service's fragment input carries only title/catalog_number/filename/
//     fingerprint, not the `urls`/`files` arrays upstream reads, so ID extraction
//     is adapted to those fields.
//   - Redgifs records carry no title; the gif ID is used as the display title.
//   - The temporary token is fetched once per invocation instead of disk-cached.
import { http, item, json, parse_date } from "@media/core";

export const manifest = {
  id: "stash_redgifs", name: "Redgifs", version: "1.0.0",
  category: "adult", domains: ["redgifs.com", "www.redgifs.com", "api.redgifs.com"],
  default_enabled: false,
  capabilities: { media: ["search", "url", "fragment"], image: ["url", "fragment"] },
};

const AUTH_URL = "https://api.redgifs.com/v2/auth/temporary";
const API_ROOT = "https://api.redgifs.com/v2/gifs";

function redgifs_basename(text) {
  const parts = String(text ?? "").split(/[\\/]/);
  return parts[parts.length - 1] || "";
}

// Upstream accepts redgifs.com/watch/<id> URLs and filenames shaped like
// `Redgifs_<id>` or `Title [id]`.
function redgifs_extract_id(value) {
  const text = String(value ?? "");
  let match = /redgifs\.com\/watch\/(\w+)/.exec(text);
  if (match) return match[1];
  const name = redgifs_basename(text);
  match = /Redgifs_(\w+)/.exec(name) || /\[(\w+)\]/.exec(name);
  return match ? match[1] : null;
}

async function redgifs_token(ctx, cache) {
  if (cache.has("token")) return cache.get("token");
  const body = await json(ctx, AUTH_URL);
  const token = body && typeof body.token === "string" ? body.token : "";
  if (!token) throw new Error("Redgifs 未返回临时令牌");
  cache.set("token", token);
  return token;
}

async function redgifs_fetch(ctx, id, cache) {
  const token = await redgifs_token(ctx, cache);
  const target = `${API_ROOT}/${encodeURIComponent(String(id).toLowerCase())}?users=yes`;
  const response = await http(ctx, target, {
    headers: { Authorization: `Bearer ${token}` },
    include_headers: true, allow_not_found: true,
  });
  if (response.status !== 200) return null;
  try {
    return JSON.parse(response.text);
  } catch {
    throw new Error("Redgifs API 未返回 JSON");
  }
}

// Adapted candidate list: URLs in the provided fields first, then the same
// fields treated as names, then the longest alphabetic words (IDs are three
// words run together).
function redgifs_fragment_ids(input) {
  const ids = [];
  const values = [input.title, input.catalog_number, input.filename]
    .filter(value => typeof value === "string" && value.trim());
  for (const value of values) {
    const id = redgifs_extract_id(value);
    if (id) ids.push(id);
  }
  const names = [];
  if (input.filename) names.push(redgifs_basename(input.filename));
  if (input.title) names.push(input.title);
  if (input.catalog_number) names.push(input.catalog_number);
  for (const name of names) {
    const id = redgifs_extract_id(name);
    if (id) ids.push(id);
  }
  for (const name of names) {
    const words = [...new Set(String(name).match(/[A-Za-z]+/g) || [])];
    words.sort((left, right) => right.length - left.length);
    for (const word of words.slice(0, 3)) ids.push(word);
  }
  return [...new Set(ids.map(id => String(id).toLowerCase()))];
}

async function redgifs_from_input(ctx, input, cache) {
  for (const id of redgifs_fragment_ids(input)) {
    const data = await redgifs_fetch(ctx, id, cache);
    if (data) return data;
  }
  return null;
}

function redgifs_date(timestamp) {
  if (timestamp == null) return null;
  return parse_date(String(timestamp), "unix");
}

function redgifs_performers(user) {
  const performers = [];
  const name = user && user.name;
  if (name) {
    const urls = [];
    for (const [key, value] of Object.entries(user || {})) {
      if (key.startsWith("socialUrl") && value) urls.push(String(value));
    }
    const performer = { name: String(name) };
    if (urls.length) performer.urls = urls;
    performers.push(performer);
  }
  const username = user && user.username;
  if (username && username !== name) performers.push({ name: String(username) });
  return performers;
}

function redgifs_watch_url(gif) {
  if (!gif || gif.id == null || !String(gif.id).trim()) {
    throw new Error("Redgifs 数据缺少片段 ID");
  }
  return `https://www.redgifs.com/watch/${gif.id}`;
}

function redgifs_to_media(data) {
  const gif = (data && data.gif) || {};
  const user = (data && data.user) || {};
  const homepage = redgifs_watch_url(gif);
  const extra = {
    media_type: "video",
    catalog_number: null,
    overview: gif.description || null,
    release_date: redgifs_date(gif.createDate),
    poster_path: (gif.urls && gif.urls.poster) || null,
    runtime: gif.duration != null ? Math.round(Number(gif.duration)) : null,
    genres: (gif.tags || []).map(name => ({ id: null, name: String(name) })),
    production_companies: user.name
      ? [{ id: null, name: String(user.name), logo_path: null, origin_country: null }]
      : [],
    credits: {
      cast: redgifs_performers(user).map((performer, order) => ({
        id: null, name: performer.name, order, character: null, profile_path: null,
      })),
      crew: [],
    },
  };
  // Redgifs records have no title; fall back to the gif ID for display.
  return item(homepage, String(gif.id), homepage, extra);
}

function redgifs_to_image(data) {
  const gif = (data && data.gif) || {};
  const user = (data && data.user) || {};
  const homepage = redgifs_watch_url(gif);
  return {
    id: String(gif.id),
    title: String(gif.id),
    catalog_number: null,
    homepage,
    overview: gif.description || null,
    image: (gif.urls && gif.urls.poster) || null,
    date: redgifs_date(gif.createDate),
    rating: null,
    studio: user.name ? String(user.name) : null,
    tags: (gif.tags || []).map(name => String(name)),
    performer_ids: [],
    performers: redgifs_performers(user).map(performer => ({
      id: null, name: performer.name, image: null,
    })),
    warnings: [],
  };
}

export async function search(ctx) {
  const keyword = String(ctx.keyword ?? "").trim();
  if (!keyword) throw new Error("搜索关键词不能为空");
  const cache = new Map();
  // Searching only works by ID or watch URL.
  const id = redgifs_extract_id(keyword) || keyword;
  const data = await redgifs_fetch(ctx, id, cache);
  return data ? [redgifs_to_media(data)] : [];
}

export async function url(ctx) {
  const identifier = redgifs_extract_id(String(ctx.url || ""));
  if (!identifier) throw new Error("无法从此链接解析 Redgifs ID");
  const data = await redgifs_fetch(ctx, identifier, new Map());
  if (!data) throw new Error("未找到匹配的 Redgifs 片段");
  return redgifs_to_media(data);
}

export async function fragment(ctx) {
  const data = await redgifs_from_input(ctx, ctx, new Map());
  if (!data) throw new Error("无法从片段信息中找到 Redgifs ID");
  return redgifs_to_media(data);
}

export async function image_url(ctx) {
  const identifier = redgifs_extract_id(String(ctx.url || ""));
  if (!identifier) throw new Error("无法从此链接解析 Redgifs ID");
  const data = await redgifs_fetch(ctx, identifier, new Map());
  if (!data) throw new Error("未找到匹配的 Redgifs 片段");
  return redgifs_to_image(data);
}

export async function image_fragment(ctx) {
  const data = await redgifs_from_input(ctx, ctx, new Map());
  if (!data) throw new Error("无法从片段信息中找到 Redgifs ID");
  return redgifs_to_image(data);
}
