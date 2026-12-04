// Adapted from findrss-scripts/rss/hongguo.js (MIT; see THIRD_PARTY_NOTICES.md).
// 分集读取参照 jackotom/hongguo-drama 的 parseEpisodeListHtml：从官网当前播放/详情页
// loaderData 取 vid_list，并用 episode_cnt、accessible_episode_cnt 标注目录完整度。
import { http, json, query, item, episode, tv_details, require_array, clean, match_id, absolute } from "@media/core";

export const manifest = { id: "hongguo", name: "红果短剧", version: "1.2.0", category: "short-drama", weight: 0, domains: ["hongguoduanju.com"] };
const origin = "https://hongguoduanju.com";
const headers = { Referer: origin + "/", "Accept-Language": "zh-CN,zh;q=0.9" };
const SERIES_ID = /^\d{6,30}$/;
// 官网当前把分集 ID 混淆成 v1_ 之类的令牌，旧数据仍是纯数字，两种都要接受。
const EPISODE_ID = /^(?:\d{1,30}|v\d+_[A-Za-z0-9_-]{8,128})$/;

// 接口里的图片链接常被转义成 \u002F、\/ 或 &amp;，还原后才能交给 absolute()。
function plain_url(value) {
  return String(value || "").replace(/\\u002F/gi, "/").replace(/\\\//g, "/").replace(/\\u0026/gi, "&").replace(/&amp;/g, "&");
}

function to_count(value) {
  const number = Number(value);
  return Number.isInteger(number) && number >= 0 ? number : null;
}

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
    if (!SERIES_ID.test(id)) throw new Error("红果搜索结果缺少有效剧集 ID");
    if (seen.has(id)) continue;
    seen.add(id);
    results.push(item(id, title, origin + "/detail?series_id=" + id, { overview: clean(row.series_intro), poster_path: absolute(plain_url(row.series_cover || row.cover)), media_type: "tv" }));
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

// 优先读当前播放/详情对象；推荐列表里也可能带 seriesDetail，不能误取。
function current_page(router, id) {
  const loader = router.loaderData || {};
  for (const key of ["player_(series_id)/page", "player_(series_id)/(vid)/page", "detail_page"]) {
    const page = loader[key];
    if (page && page.isSuccess !== false && page.seriesDetail && String(page.seriesDetail.series_id) === id) return page;
  }
  return Object.values(loader).find(page => page && page.isSuccess !== false && page.seriesDetail && String(page.seriesDetail.series_id) === id) || null;
}

export async function details(ctx) {
  const id = match_id(String(ctx.id).replace(/^https:\/\/hongguoduanju\.com\/detail\?series_id=(\d+)$/, "$1"), SERIES_ID, "hongguo series ID");
  const url = origin + "/detail?series_id=" + id;
  let page, failure;
  for (const target of [origin + "/player/" + id, url]) {
    try {
      page = current_page(router_data(await http(ctx, target, { headers })), id);
      if (page) break;
    } catch (error) { failure = error; }
  }
  if (!page && failure) throw failure;
  if (!page) throw new Error("红果详情没有匹配的剧集");
  const row = page.seriesDetail;
  const vids = require_array(row.vid_list, "红果分集列表").map(String);
  if (!vids.length) throw new Error("红果分集为空");
  if (new Set(vids).size !== vids.length) throw new Error("红果分集重复");
  for (const vid of vids) match_id(vid, EPISODE_ID, "hongguo episode ID");
  // episode_cnt / series_episode_info 表示全剧集数；vid_list 只是官网公开的部分。
  const total = to_count(row.episode_cnt) ?? to_count(row.series_episode_info && (row.series_episode_info.episode_cnt ?? row.series_episode_info.episode_total_cnt));
  const accessible = to_count(row.accessible_episode_cnt);
  const cover = absolute(plain_url(row.series_cover));
  const title = clean(row.series_name);
  const summary = item(id, title, url, { media_type: "tv", overview: clean(row.series_intro), poster_path: cover });
  const warnings = [];
  if (total != null && vids.length < total) {
    const reachable = accessible != null && accessible < vids.length ? accessible : vids.length;
    warnings.push("官网仅公开前 " + reachable + " 集（全剧共 " + total + " 集），完整分集需在红果短剧 App 查看");
  }
  return tv_details(summary, vids.map((vid, index) => episode(vid, title + " 第" + (index + 1) + "集", origin + "/player/" + id + "/" + vid, { episode_number: index + 1, still_path: cover })), {
    genres: require_array(row.tags || []).map(name => ({ id: null, name: clean(name) })),
    number_of_episodes: total,
    warnings,
  });
}

export { cookie_config_schema as config_schema } from "@media/core";
