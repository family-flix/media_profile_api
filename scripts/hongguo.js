// Adapted from findrss-scripts/rss/hongguo.js (MIT; see THIRD_PARTY_NOTICES.md).
import { http, json, query, item, episode, tv_details, require_array, clean, match_id, absolute } from "@media/core";

export const manifest = { id: "hongguo", name: "红果短剧", version: "1.1.1", category: "short-drama", weight: 0, domains: ["hongguoduanju.com"] };
const origin = "https://hongguoduanju.com";
const headers = { Referer: origin + "/", "Accept-Language": "zh-CN,zh;q=0.9" };

export async function search(ctx) {
  const keyword = clean(ctx.keyword).toLowerCase().replace(/\s+/g, "");
  if (!keyword) throw new Error("红果搜索关键词不能为空");
  const payload = await json(ctx, origin + "/api/search/result?" + query({ aid: 8662, query: ctx.keyword, page: ctx.page }), { headers });
  const seen = new Set();
  const results = [];
  // shortcut: 只筛选上游当前页的标题，需按精确命中分页时再增加受限翻页。
  for (const entry of require_array(payload.searchList, "红果搜索列表")) {
    const row = entry.video_data && Object.keys(entry.video_data).length ? entry.video_data : entry;
    const title = clean(row.series_title ?? row.series_name ?? entry.name ?? row.title);
    if (!title.toLowerCase().replace(/\s+/g, "").includes(keyword)) continue;
    const id = String(row.series_id ?? entry.series_id ?? entry.keyword ?? "");
    if (!/^\d{6,30}$/.test(id)) throw new Error("红果搜索结果缺少有效剧集 ID");
    if (seen.has(id)) continue;
    seen.add(id);
    results.push(item(id, title, origin + "/detail?series_id=" + id, { overview: clean(row.series_intro), poster_path: absolute(row.series_cover || row.cover), media_type: "tv" }));
  }
  return results;
}

function router_data(html) {
  const match = /(?:window\.)?_ROUTER_DATA\s*=\s*(\{)/.exec(html);
  if (!match) throw new Error("红果详情缺少 _ROUTER_DATA");
  const start = match.index + match[0].length - 1;
  let depth = 0, quoted = false, escaped = false;
  for (let index = start; index < html.length; index++) {
    const character = html[index];
    if (quoted) {
      if (escaped) escaped = false;
      else if (character === "\\") escaped = true;
      else if (character === '"') quoted = false;
    } else if (character === '"') quoted = true;
    else if (character === "{") depth++;
    else if (character === "}" && --depth === 0) return JSON.parse(html.slice(start, index + 1));
  }
  throw new Error("红果详情 JSON 不完整");
}

export async function details(ctx) {
  const id = match_id(String(ctx.id).replace(/^https:\/\/hongguoduanju\.com\/detail\?series_id=(\d+)$/, "$1"), /^\d{6,30}$/, "hongguo series ID");
  const url = origin + "/detail?series_id=" + id;
  let page, failure;
  for (const target of [origin + "/player/" + id, url]) {
    try {
      const html = await http(ctx, target, { headers });
      page = Object.values(router_data(html).loaderData || {}).find(page => page?.isSuccess !== false && String(page?.seriesDetail?.series_id) === id);
      if (page) break;
    } catch (error) { failure = error; }
  }
  if (!page && failure) throw failure;
  if (!page) throw new Error("红果详情没有匹配的剧集");
  const row = page.seriesDetail;
  const episodes = require_array(row.vid_list, "红果分集列表");
  if (!episodes.length || new Set(episodes.map(String)).size !== episodes.length) throw new Error("红果分集为空或重复");
  const cover = absolute(row.series_cover);
  const summary = item(id, row.series_name, url, { media_type: "tv", overview: clean(row.series_intro), poster_path: cover });
  return tv_details(summary, episodes.map((vid,index) => {
      match_id(String(vid), /^[a-zA-Z0-9_-]{1,100}$/, "hongguo episode ID");
      return episode(String(vid), clean(row.series_name) + " 第" + (index + 1) + "集", origin + "/player/" + id + "/" + vid, { episode_number: index + 1, still_path: cover });
    }), { genres: require_array(row.tags || []).map(name => ({ id: null, name: clean(name) })), number_of_episodes: row.episode_cnt == null ? null : Number(row.episode_cnt) });
}

export { cookie_config_schema as config_schema } from "@media/core";
