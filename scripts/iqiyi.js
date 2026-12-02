// Metadata parser adapted from findrss-scripts/rss/iqiyi.js (MIT; see THIRD_PARTY_NOTICES.md).
import { utils, RSSScript, Result, http, json, query, select, field, attribute, absolute, clean, item, context, from_result, from_feed, require_array, match_id, check_page } from "@media/core";

export const version = "1.1.0";
export const tags = ["剧集", "视频"];

export const manifest = { id: "iqiyi", name: "爱奇艺", version, category: "video", domains: ["so.iqiyi.com", "www.iqiyi.com", "mesh.if.iqiyi.com"] };

export async function search(ctx) {
  const payload = await json(ctx, "https://mesh.if.iqiyi.com/portal/lw/search/homePageV3?" + query({
    key: ctx.keyword, pageNum: ctx.page, pageSize: 20, pcv: "17.121.27123", version: "17.121.27123", userVip: 0, vipType: -1,
  }), { headers: { Referer: "https://so.iqiyi.com/" } });
  if (payload.code != null && Number(payload.code) !== 0) throw new Error("爱奇艺搜索失败");
  return require_array(payload.data?.templates, "爱奇艺搜索模板").map(row => row.albumInfo).filter(row => row?.siteId === "iqiyi").map(row => {
    const id = from_result(utils.identity(row.qipuId));
    match_id(id, /^[1-9]\d{0,19}$/, "iqiyi album ID");
    return item(id, row.title, row.pageUrl, { poster_path: absolute(row.img), overview: clean(row.introduction), year: row.year?.value, media_type: row.channel?.split(",")[0] === "电影" ? "movie" : "tv" });
  });
}

export async function details(ctx) {
  let id = String(ctx.id);
  if (/^https:\/\/www\.iqiyi\.com\/[av]_[a-z0-9]+\.html(?:[?#].*)?$/.test(id)) {
    const html = await http(ctx, id);
    id = /["']albumId["']\s*:\s*["']?(\d+)/.exec(html)?.[1] || /albumId\s*:\s*["']?(\d+)/.exec(html)?.[1];
    if (!id) throw new Error("爱奇艺播放页缺少数字专辑 ID");
  }
  const feed = from_result(await new IqiyiSeriesRSS().fetch(context(ctx, { album_id: id })));
  return from_feed(feed, id);
}

// Protocol reference: wx_channels_download/pkg/scraper/iqiyi (metadata only).
function md5(value) {
  const bytes = Array.from(unescape(encodeURIComponent(value)), char => char.charCodeAt(0));
  const length = bytes.length;
  bytes.push(128);
  while (bytes.length % 64 !== 56) bytes.push(0);
  for (let i = 0; i < 8; i++) bytes.push(Math.floor(length * 8 / 2 ** (8 * i)) & 255);
  const state = [0x67452301, 0xefcdab89, 0x98badcfe, 0x10325476];
  const shifts = [[7, 12, 17, 22], [5, 9, 14, 20], [4, 11, 16, 23], [6, 10, 15, 21]];
  for (let offset = 0; offset < bytes.length; offset += 64) {
    const words = Array.from({ length: 16 }, (_, i) => bytes[offset + i * 4] | bytes[offset + i * 4 + 1] << 8 | bytes[offset + i * 4 + 2] << 16 | bytes[offset + i * 4 + 3] << 24);
    let [a, b, c, d] = state;
    for (let i = 0; i < 64; i++) {
      const group = i >> 4;
      const f = group === 0 ? (b & c) | (~b & d) : group === 1 ? (d & b) | (~d & c) : group === 2 ? b ^ c ^ d : c ^ (b | ~d);
      const index = group === 0 ? i : group === 1 ? (5 * i + 1) % 16 : group === 2 ? (3 * i + 5) % 16 : 7 * i % 16;
      const sum = (a + f + Math.floor(Math.abs(Math.sin(i + 1)) * 2 ** 32) + words[index]) | 0;
      const shift = shifts[group][i % 4];
      [a, b, c, d] = [d, (b + ((sum << shift) | (sum >>> (32 - shift)))) | 0, b, c];
    }
    for (const [i, word] of [a, b, c, d].entries()) state[i] = (state[i] + word) | 0;
  }
  return state.flatMap(word => [0, 8, 16, 24].map(shift => ((word >>> shift) & 255).toString(16).padStart(2, "0"))).join("");
}

function page_url(id, type = "v") {
  return "https://www.iqiyi.com/" + type + "_" + (BigInt(id) ^ 0x75706971676cn).toString(36) + ".html";
}

export class IqiyiSeriesRSS extends RSSScript {
  async request(ctx, path, values) {
    const signature = Object.keys(values).sort().map(key => key + "=" + values[key]).join("&") + "&secret_key=howcuteitis";
    values.sign = md5(signature).toUpperCase();
    return utils.request_json(ctx, "https://mesh.if.iqiyi.com/" + path + "?" + Object.entries(values).map(([key, value]) => key + "=" + encodeURIComponent(value)).join("&"), {
      headers: { Referer: "https://www.iqiyi.com/" },
    });
  }

  rows(value, album_id, depth = 0) {
    if (depth > 8 || !value || typeof value !== "object") throw new Error("爱奇艺分集列表结构无效");
    if (Array.isArray(value)) return value.flatMap(row => row?.qipu_id != null ? [row] : this.rows(row, album_id, depth + 1));
    if (value.videos !== undefined) {
      if (value.entity_id && String(value.entity_id) !== album_id || typeof value.videos === "string") return [];
      return this.rows(value.videos, album_id, depth + 1);
    }
    if (value.feature_paged) return Object.values(value.feature_paged).flatMap(page => this.rows(page, album_id, depth + 1));
    return value.data ? this.rows(value.data, album_id, depth + 1) : [];
  }

  async fetch(ctx) {
    try {
      const album_id = ctx.params.album_id;
      if (typeof album_id !== "string" || !/^[1-9]\d{0,19}$/.test(album_id)) return Result.Err("album_id 必须为爱奇艺数字专辑 ID", "INVALID_PARAMETER");
      const device_id = "findrss" + md5(album_id).slice(0, 25);
      let entity_id = album_id, base, rows;
      for (let attempt = 0; attempt < 2; attempt++) {
        const fetched = await this.request(ctx, "tvg/v2/lw/base_info", {
          entity_id, device_id, auth_cookie: "", pcv: "13.062.22175", app_version: "13.062.22175",
          ext: "", app_mode: "standard", scale: "125", timestamp: String(Date.now()), src: "pca_tvg", os: "", conduit_id: "",
        });
        if (fetched.error) return fetched;
        const payload = fetched.data;
        base = payload?.data?.base_data;
        if (payload?.status_code != null && String(payload.status_code) !== "0" || String(base?.qipu_id) !== album_id || !utils.plain_text(base?.title)) throw new Error("爱奇艺未返回匹配的剧集资料，可能已下架或需要登录");
        const blocks = payload.data.template?.tabs?.[0]?.blocks;
        const selector = blocks?.find((block, index) => block.bk_id === "selector_bk" || block.bk_type === "album_episodes" || index === 2 && !block.bk_id && !block.bk_type);
        rows = selector?.data ? this.rows(selector.data, album_id) : [];
        if (rows.length || attempt === 1) break;
        const resolved = await this.request(ctx, "tvg/entity_play_url", { entityId: album_id, appVersion: "13.062.22175", deviceId: device_id, timestamp: String(Math.floor(Date.now() / 1000)) });
        if (resolved.error) return resolved;
        const target = resolved.data?.data;
        if (!["episode", "album_episode"].includes(target?.resolve_type) || !/^[1-9]\d{0,19}$/.test(String(target?.episode_id))) throw new Error("爱奇艺专辑没有提供正片入口");
        entity_id = String(target.episode_id);
      }
      const items = [], seen = new Map(), orders = new Map();
      for (const row of rows) {
        if (row.content_type != null && String(row.content_type) !== "1") continue;
        const identity = utils.identity(row.qipu_id);
        if (identity.error) return identity;
        const id = identity.data, order = Number(row.album_order);
        if (!/^[1-9]\d{0,19}$/.test(id) || !Number.isInteger(order) || order < 1 || order > 5000) throw new Error("爱奇艺正片编号或集序无效");
        if (seen.has(id) && seen.get(id) !== order || orders.has(order) && orders.get(order) !== id) throw new Error("爱奇艺正片集序冲突");
        if (seen.has(id)) continue;
        seen.set(id, order); orders.set(order, id);
        if (row.page_url && row.page_url.replace(/^https?:\/\/(?:www|m)\.iqiyi\.com/, "https://www.iqiyi.com").split(/[?#]/)[0] !== page_url(id)) throw new Error("爱奇艺分集链接与编号不匹配");
        items.push({ id: "iqiyi:episode:" + album_id + ":" + id, title: utils.plain_text(row.title) || base.title + " 第" + order + "集", link: page_url(id), description: utils.plain_text(row.subtitle), order });
      }
      items.sort((a, b) => a.order - b.order);
      if (!items.length || items.some((item, index) => item.order !== index + 1) || base.update_info?.album_finish === true && Number(base.total_episode) > items.length) throw new Error("爱奇艺正片目录缺集或未加载完整");
      const image = utils.absolute_url(base.image_url);
      if (image.error) return image;
      ctx.log("爱奇艺分集解析完成", { album_id, count: items.length });
      return Result.Ok({ id: "iqiyi:series:" + album_id, title: utils.plain_text(base.title) + " · 剧集更新", link: page_url(album_id, "a"), description: utils.plain_text(base.desc), language: "zh-cn", image: image.data, items: items.reverse().map(({ order, ...item }) => item) });
    } catch (error) { return Result.Err(error, error?.code ?? "UPSTREAM_INVALID_RESPONSE"); }
  }
}

export { cookie_config_schema as config_schema } from "@media/core";
