// SPDX-License-Identifier: AGPL-3.0-only
// Adapted from stashapp/CommunityScrapers scrapers/AVMoo/AVMoo.py.
// Upstream commit: 1564334cf827c97e9d5c0a247823b6eedac444ca.
// Upstream sha256: AVMoo.py 52e1248daf9a9054053cfb5e123b57a099f60b18b79649076198ef149c736407,
//                 AVMoo.yml adf8c3f81157851c7c6a12c9cca20d07bb033c51340167d309c5ecc46089ce4e.
// Modified: native QuickJS port using the @media/core HTTP bridge.
// Notes (limitations):
//   - The group resource is out of scope for this project, so groupByURL is dropped.
//   - Upstream embeds fully detailed performer records inside a scene's performers;
//     this model's cast entries only carry name/profile_path, so those details are dropped.
//   - Performer height/measurements are emitted as integers/strings the model expects.
import { http, item } from "@media/core";

// The three sibling sites share one API, each under its own path prefix.
const SITES = { "avmoo.shop": "jav", "avsox.click": "javu", "avheat.shop": "wav" };
// URL language segment -> the suffix the API uses for that locale.
const LOCALES = { en: "en", ja: "ja", zh: "cn", cn: "cn", tw: "tw" };
const URL_RE = /^https?:\/\/(?:www\.)?([^/]+)\/([a-z]{2})\/(\w+)\/(\w+)/;

export const manifest = {
  id: "stash_avmoo", name: "AVMoo", version: "1.0.0",
  category: "adult", default_enabled: false,
  domains: Object.keys(SITES).flatMap(host => [host, `www.${host}`]),
  capabilities: { media: ["url"], performer: ["url"] },
};

function parse_url(url, kind) {
  const match = URL_RE.exec(String(url));
  if (!match || match[3] !== kind) return null;
  return { host: match[1], lang: LOCALES[match[2]] || "en", id: match[4] };
}

async function api(ctx, host, method, params) {
  const prefix = SITES[host];
  if (!prefix) throw new Error("未知站点");
  const text = await http(ctx, `https://${host}/${prefix}/data/api/${method}`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(params),
  });
  let body;
  try { body = JSON.parse(text); } catch { throw new Error("上游未返回 JSON"); }
  if (!body || body.code !== 200) throw new Error("上游接口失败");
  return body.data || null;
}

// Every locale is a separate key and most of them are present but empty.
function text_of(obj, field, lang) {
  for (const key of [`${field}_${lang}`, field, `${field}_en`, `${field}_ja`]) {
    const value = obj[key];
    if (value) return String(value);
  }
  return "";
}

function aliases_of(obj, field, lang) {
  const chosen = text_of(obj, field, lang);
  const others = new Set();
  for (const key of Object.keys(obj)) {
    if (key.startsWith(`${field}_`) && obj[key]) others.add(String(obj[key]));
  }
  others.delete(chosen);
  return [...others].sort().join(", ");
}

function image_of(url) {
  const value = String(url || "");
  if (!value || value.includes("nowprinting")) return "";
  return value.replace("https://jp.netcdn.space/", "https://pics.dmm.co.jp/");
}

function link(host, lang, kind, id) {
  return `https://${host}/${lang}/${kind}/${id}`;
}

function safe_date(value) {
  const text = String(value ?? "");
  return /^\d{4}-\d{2}-\d{2}(?:T[^\s]+)?$/.test(text) ? text : null;
}

function performer_name(star, lang) {
  return text_of(star, "starName", lang).trim();
}

function performer_avatar(star) {
  return star.hasAvatar ? image_of(star.avatarUrl || "") : "";
}

function to_cast(star, order, lang) {
  return {
    id: null, name: performer_name(star, lang), order, character: null,
    profile_path: performer_avatar(star) || null,
  };
}

function to_performer(star, lang, homepage) {
  const size = star.size || {};
  const height = Number(size.T);
  const bust = size.B;
  const waist = size.W;
  const hips = size.H;
  const aliases = aliases_of(star, "starName", lang);
  return {
    id: homepage,
    name: performer_name(star, lang),
    disambiguation: null,
    aliases: aliases ? aliases.split(", ").filter(Boolean) : [],
    urls: [homepage],
    image: performer_avatar(star) || null,
    gender: null,
    birth_date: safe_date(star.birthday),
    death_date: null,
    ethnicity: null,
    country: null,
    eye_color: null,
    hair_color: null,
    height: Number.isFinite(height) && height > 0 ? Math.trunc(height) : null,
    weight: null,
    measurements: bust && waist && hips ? `${bust}${size.C || ""}-${waist}-${hips}` : null,
    tattoos: null,
    piercings: null,
    overview: null,
    warnings: [],
  };
}

export async function url(ctx) {
  const parsed = parse_url(ctx.url, "movies");
  if (!parsed) throw new Error("不是受支持的影片 URL");
  const { host, lang, id } = parsed;
  const movie = await api(ctx, host, "getMovie", { movieId: id });
  if (!movie) throw new Error("未找到影片");

  const title = text_of(movie, "title", lang);
  const overview = text_of(movie, "description", lang);
  const studio = movie.studio ? text_of(movie.studio, "studioName", lang) : "";
  const director = movie.director ? text_of(movie.director, "directorName", lang) : "";
  const minutes = Number(movie.length || 0);
  const genres = (movie.genre || [])
    .map(genre => text_of(genre, "genreName", lang)).filter(Boolean)
    .map(name => ({ id: null, name }));
  const cast = (movie.star || [])
    .map((star, order) => to_cast(star, order, lang))
    .filter(entry => entry.name);
  const crew = director
    ? [{ id: null, name: director, job: "Director", department: "Directing", profile_path: null }]
    : [];

  const extra = {
    media_type: "video",
    catalog_number: movie.movieFanHao ? String(movie.movieFanHao) : null,
    overview: overview || null,
    release_date: safe_date(movie.releaseDate),
    poster_path: image_of(movie.posterLarge || "") || null,
    runtime: minutes > 1 ? minutes * 60 : null,
    genres,
    production_companies: studio
      ? [{ id: null, name: studio, logo_path: null, origin_country: null }]
      : [],
    credits: { cast, crew },
  };
  return item(id, title, link(host, lang, "movies", id), extra);
}

export async function performer_url(ctx) {
  const parsed = parse_url(ctx.url, "actresses");
  if (!parsed) throw new Error("不是受支持的演员 URL");
  const { host, lang, id } = parsed;
  const star = await api(ctx, host, "getStar", { starId: id });
  if (!star) throw new Error("未找到演员");
  return to_performer(star, lang, link(host, lang, "actresses", id));
}
