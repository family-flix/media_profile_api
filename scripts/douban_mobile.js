// Douban mobile (rexxar) source. Both search and details go through the mobile
// JSON API on m.douban.com: the subject search returns poster/rating plus an
// explicit movie-vs-tv type, and details reuse the mobile subject endpoint. The
// desktop pages bounce anonymous clients to an anti-bot interstitial, so the
// mobile hosts are the only reliable surface.
import { json, query, clean, item } from "@media/core";

export const manifest = { id: "douban_mobile", name: "豆瓣（手机）", version: "1.0.0", category: "video", default_enabled: false, domains: ["m.douban.com"] };

const API_ORIGIN = "https://m.douban.com";
const SUBJECT_HOME = "https://movie.douban.com";
const PAGE_SIZE = 20;
const MOBILE_UA = "Mozilla/5.0 (iPhone; CPU iPhone OS 17_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.0 Mobile/15E148 Safari/604.1";
const SEARCH_HEADERS = { "User-Agent": MOBILE_UA, Referer: "https://m.douban.com/movie/", Accept: "application/json" };
const API_HEADERS = { "User-Agent": MOBILE_UA, Referer: "https://m.douban.com/", Accept: "application/json" };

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

function summary(entry) {
  const target = entry?.target || {};
  const id = String(entry?.target_id || target.id || "").trim();
  if (!id) return null;
  const kind = entry?.target_type === "tv" ? "tv" : "movie";
  const rating = target.rating || {};
  return item(`${kind}:${id}`, target.title, `${SUBJECT_HOME}/subject/${id}/`, {
    media_type: kind,
    poster_path: target.cover_url,
    year: target.year,
    vote_average: score(rating),
    vote_count: votes(rating),
  });
}

export async function search(ctx) {
  const page = Math.max(1, Number(ctx.page) || 1);
  const url = `${API_ORIGIN}/rexxar/api/v2/search/subjects?` + query({
    q: ctx.keyword,
    type: "movie",
    count: PAGE_SIZE,
    start: (page - 1) * PAGE_SIZE,
  });
  const data = await json(ctx, url, { headers: SEARCH_HEADERS });
  return list(data?.subjects?.items).map(entry => {
    try {
      return summary(entry);
    } catch {
      return null;
    }
  }).filter(Boolean);
}

export async function details(ctx) {
  const match = /^(movie|tv):(\d{1,12})$/.exec(String(ctx.id));
  if (!match) throw new Error("豆瓣电影 ID 必须形如 movie:<id> 或 tv:<id>，请使用搜索结果中的 ID");
  const [, kind, id] = match;
  const data = await json(ctx, `${API_ORIGIN}/rexxar/api/v2/${kind}/${id}?for_mobile=1`, { headers: API_HEADERS });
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
