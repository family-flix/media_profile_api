// Metadata parser adapted from findrss-scripts/rss/youku.js (MIT; see THIRD_PARTY_NOTICES.md).
import { utils, RSSScript, Result, http, json, query, select, field, attribute, absolute, clean, item, context, from_result, from_feed, require_array, match_id, check_page } from "@media/core";

export const version = "1.2.0";
export const tags = ["剧集", "视频"];

export const manifest = { id: "youku", name: "优酷", version, category: "video", domains: ["search.youku.com", "v.youku.com", "acs.youku.com"] };

export async function search(ctx) {
  const html = await http(ctx, "https://search.youku.com/search_video?" + query({ keyword: ctx.keyword, page: ctx.page }));
  check_page(html);
  const cards = select(html, ".h5-show-card-wrapper");
  if (!cards.length && !/没有找到|暂无相关|无搜索结果/.test(clean(html))) throw new Error("优酷搜索结构变化或需要验证");
  return cards.map(card => {
    const href = attribute(card, 'a[data-spm="dplaybutton"]', "href");
    const mobile_id = /^https?:\/\/m\.youku\.com\/alipay_video\/id_([a-zA-Z0-9_-]+)\.html/.exec(href)?.[1];
    const url = mobile_id ? "https://v.youku.com/v_nextstage/id_" + mobile_id + ".html" : absolute(href, "https://v.youku.com");
    if (!url.startsWith("https://v.youku.com/")) return null;
    const cover = /background-image:\s*url\(['"]?([^)'"\s]+)/.exec(card.html)?.[1];
    const feature = field(card, ".show-feature");
    return item(mobile_id || url, field(card, ".show-name"), url, { poster_path: absolute(cover), overview: feature, year: /^\d{4}/.exec(feature)?.[0], media_type: feature.includes("电影") ? "movie" : "tv" });
  }).filter(Boolean);
}

export async function details(ctx) {
  let id = String(ctx.id);
  if (id.startsWith("https://v.youku.com/v_show/")) {
    const html = await http(ctx, id);
    id = /["']showId["']\s*:\s*["']([a-zA-Z0-9_-]+)["']/.exec(html)?.[1];
    if (!id) throw new Error("优酷播放页没有剧集 showId");
  } else if (id.startsWith("https://v.youku.com/")) {
    id = match_id(id, /\/v_nextstage\/id_([a-zA-Z0-9_-]+)\.html(?:[?#]|$)/, "youku show URL");
  }
  const feed = from_result(await new YoukuSeriesRSS().fetch(context(ctx, { show_id: id })));
  return from_feed(feed, id);
}
// Favicon: https://www.youku.com/favicon.ico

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

const user_agent = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

function read_components(root) {
  const stack = [[root, 0]], components = [];
  while (stack.length) {
    const [node, depth] = stack.pop();
    if (!node || typeof node !== "object" || depth > 8) throw new Error("优酷分集结构无效");
    if (node.type === 10001) {
      if (!Array.isArray(node.nodes)) throw new Error("优酷分集结构无效");
      stack.push(...node.nodes.map(child => [child, depth + 1]));
    } else components.push({ ...node.data, type: node.type, more: node.more, itemList: node.nodes?.map(child => ({ ...child.data, type: child.type })) });
  }
  return components;
}

// Catalogue fields follow wx_channels_download/pkg/scraper/youku/series.go.
export class YoukuSeriesRSS extends RSSScript {
  async request(ctx, link, params, cookies) {
    const api = "mtop.youku.columbus.gateway.new.execute", app_key = "24679788";
    const data = JSON.stringify({ ms_codes: "2019030100", params: JSON.stringify(params), system_info: JSON.stringify({
      appPackageKey: "pcweb", appPackageId: "pcweb", appkey: app_key, device: "pc", os: "pc", ver: "1.0.0.0", pid: "", zx: 0, zx_list: "", userAgent: user_agent, disableUserRec: "0",
    }) });
    for (let attempt = 0; attempt < 3; attempt++) {
      const t = String(Date.now()), token = (cookies.get("_m_h5_tk") || "").split("_")[0];
      const query = { jsv: "2.7.5", appKey: app_key, t, sign: md5(token + "&" + t + "&" + app_key + "&" + data), api, v: "1.0", type: "originaljson", dataType: "json", data };
      const fetched = await utils.request_text(ctx, "https://acs.youku.com/h5/" + api + "/1.0/?" + Object.entries(query).map(([key, value]) => key + "=" + encodeURIComponent(value)).join("&"), {
        include_headers: true, headers: { Referer: link, "User-Agent": user_agent, Cookie: [...cookies].map(([name, value]) => name + "=" + value).join("; ") },
      });
      if (fetched.error) return fetched;
      if (!Array.isArray(fetched.data?.headers) || typeof fetched.data.text !== "string") throw new Error("优酷分页需要支持 fetchText include_headers 的运行时");
      for (const [name, value] of fetched.data.headers) {
        const match = name === "set-cookie" && /^(_m_h5_tk(?:_enc)?)=([^;]*)/.exec(value);
        if (match) cookies.set(match[1], match[2]);
      }
      const response = JSON.parse(fetched.data.text);
      if (!Array.isArray(response?.ret) || !response.ret.length || response.ret.some(status => typeof status !== "string")) throw new Error("优酷 MTOP 响应无效");
      if (response.ret.some(status => /^FAIL_SYS_TOKEN_(?:EMPTY|EXPIRED|EXOIRED)::/.test(status))) continue;
      if (response.ret.some(status => !status.startsWith("SUCCESS::"))) throw new Error("优酷分集请求未成功，请检查官网访问状态");
      const response_data = typeof response.data === "string" ? JSON.parse(response.data) : response.data;
      const envelope = response_data?.["2019030100"];
      if (envelope?.success !== true) throw new Error("优酷分集响应无效");
      return Result.Ok(envelope.data);
    }
    throw new Error("优酷 MTOP 令牌刷新失败");
  }

  async fetch(ctx) {
    try {
      const show_id = ctx.params.show_id;
      if (typeof show_id !== "string" || !/^[a-zA-Z0-9_-]{5,100}$/.test(show_id)) return Result.Err("show_id 必须为优酷剧集 ID", "INVALID_PARAMETER");
      const link = "https://v.youku.com/v_nextstage/id_" + show_id + ".html";
      const cookies = new Map();
      const params = { biz: "kuflix_pc_detail", scene: "web_page", componentVersion: "3", ip: "", debug: 0, utdid: "pcweb", platform: "pc", gray: 0, appPackageKey: "pcweb", showId: show_id, nextSession: "" };
      const fetched = await this.request(ctx, link, params, cookies);
      if (fetched.error) return fetched;
      const extra = fetched.data?.data?.extra;
      if (extra?.showId !== show_id || !utils.plain_text(extra.showName)) throw new Error("优酷剧集资料与请求不匹配");
      const media_type = extra.videoCategory === "电影" ? "movie" : "tv";
      const components = read_components(fetched.data);
      const selectors = components.filter(component => component.type === 10013);
      if (!selectors.length) {
        const intro = components.find(component => component.type === 20009)?.itemList?.find(item => item.type === 20010);
        const image = utils.absolute_url(intro?.showImgV || extra.showImgV);
        if (image.error) return image;
        return Result.Ok({ media_type, title: utils.plain_text(extra.showName), link, description: utils.plain_text(intro?.desc || extra.showSubtitle), image: image.data, items: [], episode_error: "官网未提供正片选集组件，可能尚未上映或只有预告" });
      }
      if (selectors.length !== 1 || !Array.isArray(selectors[0].itemList)) throw new Error("优酷缺少可确认的正片选集组件");
      const selector = selectors[0];
      let rows = selector.itemList;
      if (selector.more) {
        const session_text = typeof selector.session === "string" ? selector.session : JSON.stringify(selector.session);
        if (!session_text || session_text.length > 65536) throw new Error("优酷分集分页参数无效");
        const session = JSON.parse(session_text), tabs = selector.stageTabs;
        if (!session || typeof session !== "object" || Array.isArray(session) || !Array.isArray(tabs) || tabs.length < 2 || tabs.length > 100) throw new Error("优酷分页缺少有效选集范围");
        const ranges = new Set(), video_ids = new Set(rows.map(row => row?.action?.value));
        let loaded = 0;
        for (const tab of tabs) {
          const start = Number(tab?.itemStartStage), end = Number(tab?.itemEndStage);
          const range = start + "-" + end;
          if (!Number.isInteger(start) || !Number.isInteger(end) || start < 1 || end < start || end > 5000 || ranges.has(range)) throw new Error("优酷选集范围无效或重复");
          ranges.add(range);
          if (tab.selected === true) continue;
          // 官网按选集范围翻页；仅传返回的 session 会重复首屏。
          const fetched = await this.request(ctx, link, {
            ...params, scene: "component",
            nextSession: JSON.stringify({ ...session, itemStartStage: tab.itemStartStage, itemEndStage: tab.itemEndStage }),
          }, cookies);
          if (fetched.error) return fetched;
          const root = fetched.data;
          if (root?.data?.extra?.showId && root.data.extra.showId !== show_id) throw new Error("优酷分页剧集身份不匹配");
          const selectors = read_components(root).filter(component => component.type === 10013);
          if (selectors.length !== 1 || !Array.isArray(selectors[0].itemList)) throw new Error("优酷分页缺少选集组件");
          const page_rows = selectors[0].itemList;
          if (!page_rows.some(row => row?.episodeInfo?.isZp === true && row.videoType === "正片" && !video_ids.has(row.action?.value))) throw new Error("优酷分集分页未推进");
          rows = rows.concat(page_rows);
          for (const row of page_rows) video_ids.add(row?.action?.value);
          if (rows.length > 10000) throw new Error("优酷分集数量超过限制");
          loaded++;
        }
        if (!loaded) throw new Error("优酷分集分页未推进");
      }
      const items = new Map(), orders = new Map();
      for (const row of rows) {
        if (row?.episodeInfo?.isZp !== true || row.videoType !== "正片") continue;
        const id = row.action?.value, order = Number(row.stage);
        if (!/^X[a-zA-Z0-9=_-]{4,100}$/.test(id || "") || row.action.type !== "JUMP_TO_VIDEO" || row.action.extra?.showId && row.action.extra.showId !== show_id || !Number.isInteger(order) || order < 1 || order > 5000) throw new Error("优酷正片编号、集序或所属剧集无效");
        if (orders.has(order) && orders.get(order) !== id || items.has(id) && items.get(id).order !== order) throw new Error("优酷正片集序冲突");
        if (items.has(id)) continue;
        const image = utils.absolute_url(row.img);
        if (image.error) return image;
        orders.set(order, id);
        items.set(id, { id: "youku:episode:" + show_id + ":" + id, order, title: utils.plain_text(row.title) || extra.showName + " 第" + order + "集", link: "https://v.youku.com/v_show/id_" + id + ".html", description: utils.plain_text(row.subtitle), image: image.data });
      }
      const episodes = [...items.values()].sort((a, b) => a.order - b.order);
      if (!episodes.length || episodes.some((episode, index) => episode.order !== index + 1) || Number(extra.episodeLast) > episodes.length || extra.completed === true && Number(extra.episodeTotal) > episodes.length) throw new Error("优酷正片目录缺集或未加载完整");
      const intro = components.find(component => component.type === 20009)?.itemList?.find(item => item.type === 20010);
      const image = utils.absolute_url(intro?.showImgV || extra.showImgV);
      if (image.error) return image;
      ctx.log("优酷分集解析完成", { show_id, count: episodes.length });
      return Result.Ok({ media_type, id: "youku:series:" + show_id, title: utils.plain_text(extra.showName) + " · 剧集更新", link, description: utils.plain_text(intro?.desc || extra.showSubtitle), image: image.data, language: "zh-cn", items: episodes.reverse().map(({ order, ...item }) => item) });
    } catch (error) { return Result.Err(error, error?.code ?? "UPSTREAM_INVALID_RESPONSE"); }
  }
}

export { cookie_config_schema as config_schema } from "@media/core";
