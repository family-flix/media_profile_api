import { json, query, item, episode, require_array } from "@media/core";

export const manifest = { id: "tmdb", name: "TMDB", version: "1.0.1", category: "video", weight: 100, domains: ["api.themoviedb.org"] };
export const config_schema = {
  type: "object", additionalProperties: false, required: ["api_key"], properties: {
    api_key: { type: "string", title: "TMDB API Key", description: "TMDB v3 API Key，可通过 TMDB_API_KEY 配置", writeOnly: true, minLength: 1, maxLength: 256, pattern: "\\S" },
    language: { type: "string", title: "资料语言", description: "TMDB 语言代码，例如 zh-CN 或 en-US", default: "zh-CN", pattern: "^[a-z]{2}(?:-[A-Z]{2})?$", maxLength: 5 },
  },
};
const website = "https://www.themoviedb.org";

function id(value) {
  if (!["number", "string"].includes(typeof value)) throw new Error("TMDB returned an invalid ID type");
  const text = String(value);
  if (!/^[1-9]\d{0,15}$/.test(text) || !Number.isSafeInteger(Number(text))) throw new Error("TMDB returned an invalid ID");
  return text;
}

function image(path) {
  if (path == null || path === "") return null;
  if (typeof path !== "string" || !/^\/[A-Za-z0-9_.-]+$/.test(path)) throw new Error("TMDB returned an invalid image path");
  return "https://image.tmdb.org/t/p/original" + path;
}

async function request(ctx, path, params = {}) {
  const api_key = ctx.config?.api_key;
  if (typeof api_key !== "string" || !api_key.trim()) throw new Error("TMDB requires TMDB_API_KEY or SCRIPT_CONFIG.tmdb.api_key");
  const language = ctx.config?.language ?? "zh-CN";
  if (typeof language !== "string" || !/^[a-z]{2}(?:-[A-Z]{2})?$/.test(language)) throw new Error("invalid TMDB language");
  const data = await json(ctx, "https://api.themoviedb.org/3/" + path + "?" + query({ language, ...params, api_key }), { headers: { Accept: "application/json" } });
  if (!data || typeof data !== "object" || Array.isArray(data) || data.success === false) throw new Error("TMDB returned an invalid response or API error");
  return data;
}

function summary(row, media_type) {
  const native_id = id(row.id);
  return item(media_type + ":" + native_id, media_type === "tv" ? row.name || row.original_name : row.title || row.original_title, website + "/" + media_type + "/" + native_id, {
    media_type, adult: row.adult ?? false, overview: row.overview,
    poster_path: image(row.poster_path), backdrop_path: image(row.backdrop_path),
    original_language: row.original_language || null,
    genre_ids: row.genre_ids ?? require_array(row.genres, "TMDB genres").map(genre => Number(id(genre.id))),
    popularity: row.popularity ?? null, vote_average: row.vote_count === 0 ? null : row.vote_average ?? null, vote_count: row.vote_count ?? null,
    ...(media_type === "tv" ? { original_name: row.original_name || null, first_air_date: row.first_air_date, origin_country: row.origin_country ?? [] } : { original_title: row.original_title || null, release_date: row.release_date }),
  });
}

export async function search(ctx) {
  const payload = await request(ctx, "search/multi", { query: ctx.keyword, page: ctx.page, include_adult: ctx.include_adult === true });
  if (payload.page !== ctx.page) throw new Error("TMDB search page does not match the requested page");
  const seen = new Set();
  return require_array(payload.results, "TMDB search results")
    .filter(row => ["movie", "tv"].includes(row.media_type) && (ctx.include_adult === true || row.adult !== true))
    .map(row => summary(row, row.media_type))
    .filter(row => !seen.has(row.id) && seen.add(row.id));
}

function credits(data) {
  return {
    cast: require_array(data?.cast, "TMDB cast").map(row => ({ id: id(row.id), name: row.name, character: row.character || null, order: row.order ?? null, profile_path: image(row.profile_path) })),
    crew: require_array(data?.crew, "TMDB crew").map(row => ({ id: id(row.id), name: row.name, job: row.job || null, department: row.department || null, profile_path: image(row.profile_path) })),
  };
}

export async function details(ctx) {
  const match = /^(movie|tv):([1-9]\d{0,15})$/.exec(String(ctx.id));
  if (!match) throw new Error("TMDB id must be movie:<id> or tv:<id>; use the ID returned by search");
  const [, media_type, native_id] = match;
  id(native_id);
  const data = await request(ctx, media_type + "/" + native_id, { append_to_response: "credits" });
  if (id(data.id) !== native_id) throw new Error("TMDB details ID does not match the requested media");
  const result = { ...summary(data, media_type), genres: require_array(data.genres, "TMDB genres").map(row => ({ id: Number(id(row.id)), name: row.name })), credits: credits(data.credits), status: data.status || null, warnings: [] };
  result.production_companies = require_array(data.production_companies ?? [], "TMDB production companies").map(row => ({ id: id(row.id), name: row.name, logo_path: image(row.logo_path), origin_country: row.origin_country || null }));
  if (media_type === "movie") return { ...result, runtime: data.runtime ?? null };

  const metadata = require_array(data.seasons, "TMDB seasons");
  if (metadata.length > 127) throw new Error("TMDB series exceeds the runtime's 128-request limit");
  const seasons = [], seen = new Set();
  let episode_count = 0;
  for (const meta of metadata) {
    const number = meta.season_number;
    if (!Number.isInteger(number) || number < 0 || seen.has(number)) throw new Error("TMDB returned an invalid or duplicate season number");
    seen.add(number);
    const season = await request(ctx, "tv/" + native_id + "/season/" + number);
    if (season.season_number !== number || id(season.id) !== id(meta.id)) throw new Error("TMDB season identity does not match its series catalogue");
    const rows = require_array(season.episodes, "TMDB episodes");
    if (meta.episode_count !== rows.length) throw new Error("TMDB season catalogue is incomplete or changed during the request");
    episode_count += rows.length;
    if (episode_count > 10000) throw new Error("TMDB series exceeds the 10000-episode limit");
    const episodes = rows.map(row => {
      if (row.season_number !== number || !Number.isInteger(row.episode_number) || row.episode_number < 1) throw new Error("TMDB episode does not belong to the requested season");
      return episode(id(row.id), row.name, website + "/tv/" + native_id + "/season/" + number + "/episode/" + row.episode_number, {
        season_number: number, episode_number: row.episode_number, overview: row.overview, air_date: row.air_date,
        still_path: image(row.still_path), runtime: row.runtime ?? null,
        vote_average: row.vote_count === 0 ? null : row.vote_average ?? null, vote_count: row.vote_count ?? null,
      });
    });
    episodes.sort((a,b) => a.episode_number - b.episode_number);
    seasons.push({ id: id(season.id), name: season.name || null, season_number: number, overview: season.overview || null, air_date: season.air_date || null, poster_path: image(season.poster_path), episode_count: meta.episode_count, episodes });
  }
  seasons.sort((a,b) => a.season_number - b.season_number);
  return { ...result, number_of_seasons: data.number_of_seasons ?? null, number_of_episodes: data.number_of_episodes ?? null, seasons };
}
