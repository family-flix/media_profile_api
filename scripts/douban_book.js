// Douban book source. Search uses the subject suggest JSON; details use the
// mobile rexxar JSON API. The suggest feed returns a single screen of results,
// so only the first page yields anything.
import { json, query, clean, item } from "@media/core";

export const manifest = { id: "douban_book", name: "豆瓣读书", version: "1.0.0", category: "video", default_enabled: false, domains: ["book.douban.com", "m.douban.com"] };

const SEARCH_ORIGIN = "https://book.douban.com";
const API_ORIGIN = "https://m.douban.com";
const SUBJECT_HOME = "https://book.douban.com";
const SEARCH_HEADERS = { "User-Agent": "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0 Safari/537.36", Referer: "https://book.douban.com/" };
const API_HEADERS = { "User-Agent": "Mozilla/5.0 (iPhone; CPU iPhone OS 17_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.0 Mobile/15E148 Safari/604.1", Referer: "https://m.douban.com/" };

function list(value) {
  return Array.isArray(value) ? value : [];
}

function year_of(text) {
  const years = String(text).match(/(?:19|20)\d{2}/g);
  return years ? Number(years[years.length - 1]) : null;
}

function first_date(values) {
  for (const value of list(values)) {
    const match = /^(\d{4})-(\d{1,2})-(\d{1,2})/.exec(String(value));
    if (match) return `${match[1]}-${match[2].padStart(2, "0")}-${match[3].padStart(2, "0")}`;
  }
  return null;
}

function score(rating) {
  const value = Number(rating?.value);
  return Number.isFinite(value) && value > 0 ? value : null;
}

function votes(rating) {
  const value = Number(rating?.count);
  return Number.isFinite(value) && value > 0 ? value : null;
}

function summary(row) {
  const id = String(row?.id || "").trim();
  if (!id || row.type !== "b") return null;
  return item(`book:${id}`, row.title, row.url, {
    media_type: "book",
    poster_path: row.pic,
    year: row.year,
  });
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
  const match = /^book:(\d{1,12})$/.exec(String(ctx.id));
  if (!match) throw new Error("豆瓣读书 ID 必须形如 book:<id>，请使用搜索结果中的 ID");
  const id = match[1];
  const data = await json(ctx, `${API_ORIGIN}/rexxar/api/v2/book/${id}`, { headers: API_HEADERS });
  if (!data || typeof data.title !== "string" || !data.title) throw new Error("豆瓣读书详情返回无效数据");
  const rating = data.rating || {};
  return {
    ...item(`book:${id}`, data.title, data.url || `${SUBJECT_HOME}/subject/${id}/`, {
      media_type: "book",
      overview: data.intro,
      poster_path: data.cover_url,
      vote_average: score(rating),
      vote_count: votes(rating),
      release_date: first_date(data.pubdate),
      year: year_of(list(data.pubdate).join(" ") || data.card_subtitle),
    }),
    genres: list(data.genres).map(name => ({ id: null, name: clean(name) })).filter(genre => genre.name),
    credits: {
      cast: [],
      crew: list(data.author).map(name => ({ id: null, name: clean(name), job: "Author", department: "Writing", profile_path: null })).filter(row => row.name),
    },
    production_companies: list(data.press).map(name => ({ id: null, name: clean(name), logo_path: null, origin_country: null })).filter(company => company.name),
    status: null,
    warnings: [],
    runtime: null,
  };
}

export { cookie_config_schema as config_schema } from "@media/core";
