// Metadata parser adapted from findrss-scripts/rss/mgtv.js (MIT; see THIRD_PARTY_NOTICES.md).
import { utils, RSSScript, Result, http, json, query, select, field, attribute, absolute, clean, item, context, from_result, from_feed, require_array, match_id, check_page } from "@media/core";

export const version = "1.1.0";
export const tags = ["剧集", "视频"];

export const manifest = { id: "mgtv", name: "芒果TV", version, category: "video", domains: ["mobileso.bz.mgtv.com", "pcweb.api.mgtv.com"] };

export async function search(ctx) {
  const payload = await json(ctx, "https://mobileso.bz.mgtv.com/msite/search/v2?" + query({ q: ctx.keyword, page: ctx.page }));
  if (payload.code != null && ![0, 200].includes(Number(payload.code))) throw new Error("芒果搜索失败");
  return require_array(payload.data?.contents, "芒果搜索 contents").filter(row => row.type === "media").flatMap(row => require_array(row.data)).filter(row => /^\/?(?:https?:\/\/(?:m|www)\.mgtv\.com\/)?[bh]\//.test(row.url)).map(row => {
    const url = absolute(row.url, "https://www.mgtv.com");
    const ids = /\/[bh]\/(\d+)\/(\d+)\.html/.exec(url);
    if (!ids) throw new Error("芒果播放页 ID 无效");
    const overview = clean(Array.isArray(row.desc) ? row.desc.join(" ") : row.desc);
    return item(ids[1] + "/" + ids[2], row.title, url, { poster_path: absolute(row.img), overview, media_type: overview.includes("电影") ? "movie" : "tv" });
  });
}
export async function details(ctx) {
  const match = /^(?:https?:\/\/(?:m|www)\.mgtv\.com\/[bh]\/)?([1-9]\d{0,19})\/([1-9]\d{0,19})(?:\.html(?:[?#].*)?)?$/.exec(ctx.id);
  if (!match) throw new Error("芒果 ID 必须为 collection_id/video_id");
  const feed = from_result(await new MgtvSeriesRSS().fetch(context(ctx, { collection_id: match[1], video_id: match[2] })));
  return from_feed(feed, match[1] + "/" + match[2]);
}

export class MgtvSeriesRSS extends RSSScript {
  async fetch(ctx) {
    try {
      const { collection_id, video_id } = ctx.params;
      if (![collection_id, video_id].every(id => typeof id === "string" && /^[1-9]\d{0,19}$/.test(id))) return Result.Err("collection_id 和 video_id 必须为官网播放页中的数字 ID", "INVALID_PARAMETER");
      const link = "https://www.mgtv.com/b/" + collection_id + "/" + video_id + ".html";
      const items = [], seen = new Set(), listed = new Set();
      let info, total_pages, count;
      for (let page = 1; page <= 100; page++) {
        const fetched = await utils.request_json(ctx, "https://pcweb.api.mgtv.com/episode/list?video_id=" + video_id + "&page=" + page + "&size=50", { headers: { Referer: link } });
        if (fetched.error) return fetched;
        const data = fetched.data?.data;
        if (String(fetched.data?.code) !== "200" || !Array.isArray(data?.list) || !utils.plain_text(data.info?.title)) throw new Error("芒果TV未返回有效分集目录");
        const pages = Number(data.total_page), current_count = Number(data.count);
        if (!Number.isInteger(pages) || pages < 1 || pages > 100 || Number(data.current_page) !== page || !Number.isInteger(current_count) || current_count < 0 || current_count > 5000) throw new Error("芒果TV分集分页信息无效");
        if (page === 1) { info = data.info; total_pages = pages; count = current_count; }
        if (pages !== total_pages || current_count !== count || data.info.title !== info.title) throw new Error("芒果TV分页期间剧集资料发生变化");
        let added = 0;
        for (const row of data.list) {
          if (row?.video_id != null) listed.add(String(row.video_id));
          if (String(row?.isIntact) !== "1" || String(row.isnew) === "2") continue;
          const identity = utils.identity(row.video_id);
          if (identity.error) return identity;
          const id = identity.data;
          if (!/^[1-9]\d{0,19}$/.test(id) || String(row.clip_id) !== collection_id || row.url !== "/b/" + collection_id + "/" + id + ".html") throw new Error("芒果TV分集所属专辑或链接不匹配");
          if (seen.has(id)) continue;
          seen.add(id); added++;
          const image = utils.absolute_url(row.img);
          if (image.error) return image;
          // ts is the catalogue upload time; it may precede the displayed release date.
          const published = utils.timestamp(row.t4);
          if (published.error) return published;
          items.push({ id: "mgtv:episode:" + collection_id + ":" + id, title: utils.plain_text(row.t3 || row.t2 || row.t4) || info.title + " 第" + row.t1 + "集", link: "https://www.mgtv.com" + row.url, description: utils.plain_text(row.t2), image: image.data, ...(published.data ? { published: published.data } : {}) });
        }
        if (page < total_pages && added === 0) throw new Error("芒果TV分集分页未推进");
        if (page === total_pages) break;
      }
      if (!items.length || listed.size < count) throw new Error("芒果TV正片目录为空或未加载完整");
      ctx.log("芒果TV分集解析完成", { collection_id, count: items.length });
      return Result.Ok({ id: "mgtv:series:" + collection_id, title: utils.plain_text(info.title) + " · 剧集更新", link, description: utils.plain_text(info.desc), language: "zh-cn", items: items.reverse() });
    } catch (error) { return Result.Err(error, error?.code ?? "UPSTREAM_INVALID_RESPONSE"); }
  }
}

export { cookie_config_schema as config_schema } from "@media/core";
