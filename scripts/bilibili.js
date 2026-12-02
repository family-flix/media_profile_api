import { json, query, item, episode, tv_details, credits, require_array, match_id, absolute, clean } from "@media/core";

export const manifest = { id: "bilibili", name: "哔哩哔哩", version: "1.1.0", category: "video", domains: ["api.bilibili.com"] };
const headers = { Referer: "https://www.bilibili.com/" };

export async function search(ctx) {
  const list = [];
  for (const search_type of ["media_bangumi", "media_ft"]) {
    const payload = await json(ctx, "https://api.bilibili.com/x/web-interface/search/type?" + query({ search_type, keyword: ctx.keyword, page: ctx.page }), { headers });
    if (payload.code !== 0) throw new Error("B站搜索失败: " + (payload.message || payload.code));
    for (const row of require_array(payload.data?.result, "B站搜索列表")) {
      const id = String(row.season_id);
      match_id(id, /^[1-9]\d*$/, "bilibili season ID");
      list.push(item(id, row.title, "https://www.bilibili.com/bangumi/play/ss" + id, {
        poster_path: absolute(row.cover), overview: clean(row.desc), media_type: "tv", first_air_date: row.pubtime ? new Date(row.pubtime * 1000).toISOString() : null,
      }));
    }
  }
  const seen = new Set();
  return list.filter(row => !seen.has(row.id) && seen.add(row.id));
}

export async function details(ctx) {
  const id = match_id(String(ctx.id).replace(/^https:\/\/www\.bilibili\.com\/bangumi\/play\/ss(\d+)(?:[/?#].*)?$/, "$1").replace(/^ss/, ""), /^[1-9]\d*$/, "bilibili season ID");
  const payload = await json(ctx, "https://api.bilibili.com/pgc/view/web/season?season_id=" + id, { headers });
  if (payload.code !== 0 || String(payload.result?.season_id) !== id) throw new Error("B站详情失败: " + (payload.message || "剧集身份不匹配"));
  const data = payload.result;
  const summary = item(id, data.title, "https://www.bilibili.com/bangumi/play/ss" + id, {
    poster_path: absolute(data.cover), overview: clean(data.evaluate), media_type: "tv", first_air_date: data.publish?.pub_time?.replace(" ", "T"),
  });
  const episodes = require_array(data.episodes, "B站分集列表").map((row,index) => episode(String(row.id), row.long_title ? row.title + " " + row.long_title : row.title, "https://www.bilibili.com/bangumi/play/ep" + row.id, { episode_number: index + 1, still_path: absolute(row.cover), runtime: row.duration == null ? null : Math.round(row.duration / 60000) }));
  return tv_details(summary, episodes, { credits: credits(String(data.actors || "").split("\n").map(clean).filter(Boolean)), number_of_episodes: data.total == null ? null : Number(data.total) });
}

export { cookie_config_schema as config_schema } from "@media/core";
