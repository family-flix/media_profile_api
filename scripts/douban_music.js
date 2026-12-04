// Douban music source. Search uses the site-wide suggest JSON (the music-only
// subject suggest endpoint returns nothing); details use the mobile rexxar JSON
// API. The suggest feed returns a single screen of results, so only the first
// page yields anything.
import { json, query, clean, item } from "@media/core";

export const manifest = { id: "douban_music", name: "豆瓣音乐", version: "1.0.0", category: "video", default_enabled: false, domains: ["www.douban.com", "m.douban.com"] };

const SEARCH_ORIGIN = "https://www.douban.com";
const API_ORIGIN = "https://m.douban.com";
const SUBJECT_HOME = "https://music.douban.com";
const SEARCH_HEADERS = { "User-Agent": "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0 Safari/537.36", Referer: "https://www.douban.com/" };
const API_HEADERS = { "User-Agent": "Mozilla/5.0 (iPhone; CPU iPhone OS 17_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.0 Mobile/15E148 Safari/604.1", Referer: "https://m.douban.com/" };

function list(value) {
  return Array.isArray(value) ? value : [];
}

function first_date(values) {
  for (const value of list(values)) {
    const match = /^(\d{4})-(\d{1,2})-(\d{1,2})/.exec(String(value));
    if (match) return `${match[1]}-${match[2].padStart(2, "0")}-${match[3].padStart(2, "0")}`;
  }
  return null;
}

function year_of(text) {
  const years = String(text).match(/(?:19|20)\d{2}/g);
  return years ? Number(years[years.length - 1]) : null;
}

function score(rating) {
  const value = Number(rating?.value);
  return Number.isFinite(value) && value > 0 ? value : null;
}

function votes(rating) {
  const value = Number(rating?.count);
  return Number.isFinite(value) && value > 0 ? value : null;
}

// Search cards look like "9.5分 / 周杰伦 / 2000" or "暂无评分 / 周杰伦 / 2026".
function card_rating(subtitle) {
  const match = /^([\d.]+)分/.exec(String(subtitle || ""));
  return match ? Number(match[1]) : null;
}

function summary(card) {
  if (card?.type !== "music") return null;
  const match = /^https?:\/\/music\.douban\.com\/subject\/(\d+)/.exec(String(card.url || ""));
  if (!match) return null;
  const subtitle = String(card.card_subtitle || "");
  const rating = card_rating(subtitle);
  return item(`music:${match[1]}`, card.title, card.url, {
    media_type: "music",
    poster_path: card.cover_url,
    overview: card.abstract,
    vote_average: Number.isFinite(rating) && rating > 0 ? rating : null,
    year: year_of(subtitle),
  });
}

export async function search(ctx) {
  if ((ctx.page || 1) > 1) return [];
  const data = await json(ctx, SEARCH_ORIGIN + "/j/search_suggest?" + query({ q: ctx.keyword }), { headers: SEARCH_HEADERS });
  return list(data?.cards).map(card => {
    try {
      return summary(card);
    } catch {
      return null;
    }
  }).filter(Boolean);
}

export async function details(ctx) {
  const match = /^music:(\d{1,12})$/.exec(String(ctx.id));
  if (!match) throw new Error("豆瓣音乐 ID 必须形如 music:<id>，请使用搜索结果中的 ID");
  const id = match[1];
  const data = await json(ctx, `${API_ORIGIN}/rexxar/api/v2/music/${id}`, { headers: API_HEADERS });
  if (!data || typeof data.title !== "string" || !data.title) throw new Error("豆瓣音乐详情返回无效数据");
  const rating = data.rating || {};
  return {
    ...item(`music:${id}`, data.title, data.url || `${SUBJECT_HOME}/subject/${id}/`, {
      media_type: "music",
      overview: data.intro,
      poster_path: data.cover_url,
      vote_average: score(rating),
      vote_count: votes(rating),
      release_date: first_date(data.pubdate),
      year: year_of(first_date(data.pubdate)),
    }),
    genres: list(data.genres).map(name => ({ id: null, name: clean(name) })).filter(genre => genre.name),
    credits: {
      cast: list(data.singer).filter(row => row && row.name).map((row, order) => ({ id: null, name: clean(row.name), character: null, order, profile_path: null })),
      crew: [],
    },
    production_companies: list(data.publisher).map(name => ({ id: null, name: clean(name), logo_path: null, origin_country: null })).filter(company => company.name),
    status: null,
    warnings: [],
    runtime: null,
  };
}

export { cookie_config_schema as config_schema } from "@media/core";
