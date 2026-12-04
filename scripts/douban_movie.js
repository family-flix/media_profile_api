// Douban movie/TV source. Search uses the subject suggest JSON (episode hint
// distinguishes TV from movies); details use the mobile rexxar JSON API because
// the desktop subject pages send anonymous clients to an anti-bot interstitial.
// The suggest feed returns a single screen of results, so only the first page
// yields anything.
import { json, query, clean, item } from "@media/core";

export const manifest = { id: "douban_movie", name: "豆瓣电影", version: "1.0.0", category: "video", default_enabled: false, domains: ["movie.douban.com", "m.douban.com"] };

const SEARCH_ORIGIN = "https://movie.douban.com";
const API_ORIGIN = "https://m.douban.com";
const SUBJECT_HOME = "https://movie.douban.com";
const SEARCH_HEADERS = { "User-Agent": "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0 Safari/537.36", Referer: "https://movie.douban.com/" };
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

function subject_home(url) {
  return String(url || "").replace(/[?&]suggest=[^&]*$/, "");
}

function summary(row) {
  const id = String(row?.id || "").trim();
  if (!id) return null;
  const kind = row.episode ? "tv" : "movie";
  const extra = { media_type: kind, poster_path: row.img, year: row.year };
  if (kind === "tv") extra.original_name = row.sub_title ? clean(row.sub_title) : null;
  else extra.original_title = row.sub_title ? clean(row.sub_title) : null;
  return item(`${kind}:${id}`, row.title, subject_home(row.url), extra);
}

export async function search(ctx) {
  if ((ctx.page || 1) > 1) return [];
  const data = await json(ctx, SEARCH_ORIGIN + "/j/subject_suggest?" + query({ q: ctx.keyword }), { headers: SEARCH_HEADERS });
  return list(data).map(row => {
    try {
      return summary(row);
    } catch {
      return null;
    }
  }).filter(Boolean);
}

export async function details(ctx) {
  const match = /^(movie|tv):(\d{1,12})$/.exec(String(ctx.id));
  if (!match) throw new Error("豆瓣电影 ID 必须形如 movie:<id> 或 tv:<id>，请使用搜索结果中的 ID");
  const [, kind, id] = match;
  const data = await json(ctx, `${API_ORIGIN}/rexxar/api/v2/${kind}/${id}`, { headers: API_HEADERS });
  if (!data || typeof data.title !== "string" || !data.title) throw new Error("豆瓣电影详情返回无效数据");
  const rating = data.rating || {};
  const fields = {
    media_type: kind,
    overview: data.intro,
    poster_path: data.cover_url,
    vote_average: score(rating),
    vote_count: votes(rating),
    year: data.year ? Number(data.year) : year_of(first_date(data.pubdate)),
    ...(kind === "tv"
      ? { original_name: data.original_title || null, first_air_date: first_date(data.pubdate) }
      : { original_title: data.original_title || null, release_date: first_date(data.pubdate) }),
  };
  const result = {
    ...item(`${kind}:${id}`, data.title, data.url || `${SUBJECT_HOME}/subject/${id}/`, fields),
    genres: list(data.genres).map(name => ({ id: null, name: clean(name) })).filter(genre => genre.name),
    credits: {
      cast: list(data.actors).filter(row => row && row.name).map((row, order) => ({ id: null, name: clean(row.name), character: null, order, profile_path: null })),
      crew: list(data.directors).filter(row => row && row.name).map(row => ({ id: null, name: clean(row.name), job: "Director", department: "Directing", profile_path: null })),
    },
    production_companies: [],
    status: null,
    warnings: [],
  };
  if (kind === "tv") return { ...result, seasons: [] };
  const minutes = /(\d+)\s*分钟/.exec(list(data.durations)[0] || "");
  return { ...result, runtime: minutes ? Number(minutes[1]) : null };
}

export { cookie_config_schema as config_schema } from "@media/core";
