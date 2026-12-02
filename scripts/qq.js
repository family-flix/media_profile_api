// Metadata parser adapted from findrss-scripts/rss/vqq.js (MIT; see THIRD_PARTY_NOTICES.md).
import { utils, RSSScript, Result, http, json, query, select, field, attribute, absolute, clean, item, context, from_result, from_feed, require_array, match_id, check_page } from "@media/core";

export const version = "1.1.0";
export const tags = ["剧集", "视频"];

export const manifest = { id: "qq", name: "腾讯视频", version, category: "video", domains: ["pbaccess.video.qq.com"] };

export async function search(ctx) {
  const payload = await json(ctx, "https://pbaccess.video.qq.com/trpc.videosearch.mobile_search.HttpMobileRecall/MbSearchHttp", {
    method: "POST", headers: { "Content-Type": "application/json", Referer: "https://m.v.qq.com/" },
    body: JSON.stringify({ version: "", clientType: 1, filterValue: "firstTabid=150", query: ctx.keyword, pagenum: ctx.page - 1, pagesize: 20, queryFrom: 4, sceneId: 21, platform: "23", isneedQc: true }),
  });
  if (payload.data?.errcode !== 0) throw new Error(payload.data?.errmsg || "腾讯搜索失败");
  return require_array(payload.data.normalList?.itemList, "腾讯搜索列表").map(row => {
    const id = match_id(row.doc?.id, /^[a-zA-Z0-9]{5,32}$/, "qq cover ID");
    return item(id, row.videoInfo?.title, "https://v.qq.com/x/cover/" + id + ".html", { poster_path: absolute(row.videoInfo.imgUrl), year: row.videoInfo.year, media_type: row.videoInfo.typeName === "电影" || row.videoInfo.playSites?.[0]?.uiType === 3 ? "movie" : "tv" });
  });
}
export async function details(ctx) {
  const id = match_id(String(ctx.id).replace(/^https:\/\/v\.qq\.com\/x\/cover\/([a-zA-Z0-9]+)(?:\/[^?#]*)?\.html(?:[?#].*)?$/, "$1"), /^[a-zA-Z0-9]{5,32}$/, "qq cover ID");
  return from_feed(from_result(await new VqqSeriesRSS().fetch(context(ctx, { cover_id: id }))), id);
}

// Protocol reference: wx_channels_download/pkg/scraper/vqq (metadata only).
export class VqqSeriesRSS extends RSSScript {
  context_params(value) {
    if (typeof value !== "string" || !value || value.length > 65536) throw new Error("腾讯分集分页参数无效");
    return Object.fromEntries(value.split("&").map(pair => {
      const index = pair.indexOf("=");
      if (index < 1) throw new Error("腾讯分集分页参数无效");
      return [pair.slice(0, index), decodeURIComponent(pair.slice(index + 1).replace(/\+/g, " "))];
    }));
  }

  async fetch(ctx) {
    try {
      const cover_id = ctx.params.cover_id;
      if (typeof cover_id !== "string" || !/^[a-zA-Z0-9]{5,32}$/.test(cover_id)) return Result.Err("cover_id 必须为腾讯视频剧集 ID", "INVALID_PARAMETER");
      const link = "https://v.qq.com/x/cover/" + cover_id + ".html";
      const pending = [""], queued = new Set([""]), items = new Map(), orders = new Map();
      let intro;
      for (let index = 0; index < pending.length; index++) {
        if (index >= 100) throw new Error("腾讯分集分页超过限制");
        const params = pending[index] ? this.context_params(pending[index]) : {};
        if (params.cid && params.cid !== cover_id) throw new Error("腾讯分页剧集编号不匹配");
        const fetched = await utils.request_json(ctx, "https://pbaccess.video.qq.com/trpc.vector_layout.page_view.PageService/getPage?video_appid=3000010&vversion_name=8.5.96&vversion_platform=2", {
          method: "POST", headers: { Referer: link, "Content-Type": "application/json" },
          body: JSON.stringify({ page_params: { req_from: "web_vsite", new_mark_label_enabled: "1", is_pc_new_detail_page: "0", is_from_web_flyflow: "1", ...params, cid: cover_id, ...(pending[index] ? { page_id: "web_episode_list", page_type: "detail_operation" } : { vid: "" }) }, page_bypass_params: { params: { caller_id: "3000010", platform_id: "2" }, scene: "desk_detail", app_version: "" }, page_context: {} }),
        });
        if (fetched.error) return fetched;
        const payload = fetched.data;
        if (payload?.need_force_login) return Result.Err("腾讯视频要求登录", "UPSTREAM_AUTH_REQUIRED");
        if (payload?.ret !== 0 || !Array.isArray(payload.data?.CardList)) throw new Error("腾讯未返回有效分集资料");
        const groups = payload.data.CardList;
        for (const group of groups.filter(group => group.type === "pc_introduction")) {
          const metadata = { ...group.params };
          for (const child of Object.values(group.children_list || {})) for (const row of child.cards || []) {
            if (row.params?.["report.cid"] && row.params["report.cid"] !== cover_id) throw new Error("腾讯剧集资料与请求不匹配");
            Object.assign(metadata, row.params);
          }
          intro ||= metadata;
        }
        const episode_groups = groups.filter(group => group.type === "pc_web_episode_list");
        if (!episode_groups.length) throw new Error("腾讯缺少正片选集组件");
        let added = 0;
        for (const group of episode_groups) {
          const tabs = group.params?.tabs ? JSON.parse(group.params.tabs) : [];
          if (!Array.isArray(tabs)) throw new Error("腾讯选集标签无效");
          for (const tab of tabs) if (tab.selected && tab.page_context) queued.add(tab.page_context);
          const contexts = tabs.filter(tab => !tab.selected).map(tab => tab.page_context);
          for (const direction of ["next", "front"]) if (String(group.params?.["has_" + direction]) === "true") contexts.push(group.params[direction + "_page_context"]);
          for (const context of contexts) {
            this.context_params(context);
            if (!queued.has(context)) { queued.add(context); pending.push(context); }
          }
          for (const child of Object.values(group.children_list || {})) {
            if (!Array.isArray(child.cards)) throw new Error("腾讯选集列表无效");
            for (const row of child.cards) {
              const params = row?.params;
              if (params?.is_trailer !== "0" || !/^\d+$/.test(params.title) || !(Number(params.duration) > 0)) continue;
              const id = params.vid, order = Number(params.title);
              if (!/^[a-zA-Z0-9]{5,32}$/.test(id || "") || !Number.isInteger(order) || order < 1 || order > 10000 || params.cid && params.cid !== cover_id) throw new Error("腾讯正片编号、集序或所属剧集无效");
              if (orders.has(order) && orders.get(order) !== id || items.has(id) && items.get(id).order !== order) throw new Error("腾讯正片集序冲突");
              if (items.has(id)) continue;
              const image = utils.absolute_url(params.image_url);
              if (image.error) return image;
              const published = utils.timestamp(params.publish_date);
              if (published.error) return published;
              orders.set(order, id); added++;
              items.set(id, { id: "vqq:episode:" + cover_id + ":" + id, order, title: utils.plain_text(params.play_title || params.full_title || params.c_title_output || params.title), link: "https://v.qq.com/x/cover/" + cover_id + "/" + id + ".html", description: utils.plain_text(params.video_subtitle), image: image.data, ...(published.data ? { published: published.data } : {}) });
            }
          }
        }
        if (index > 0 && added === 0) throw new Error("腾讯分集分页未推进，目录可能不完整");
      }
      const rows = [...items.values()].sort((a, b) => a.order - b.order);
      if (!utils.plain_text(intro?.title || intro?.mod_title) || !rows.length && intro.holly_online_time !== "敬请期待" || rows.some((row, index) => row.order !== index + 1)) throw new Error("腾讯缺少剧集名称或正片目录不完整");
      const image = utils.absolute_url(intro.new_pic_vt || intro.cover_image_url);
      if (image.error) return image;
      ctx.log("腾讯视频分集解析完成", { cover_id, count: rows.length });
      return Result.Ok({ id: "vqq:series:" + cover_id, title: utils.plain_text(intro.title || intro.mod_title) + " · 剧集更新", link, description: utils.plain_text(intro.cover_description || intro.introduction || intro.description), image: image.data, language: "zh-cn", items: rows.reverse().map(({ order, ...item }) => item) });
    } catch (error) { return Result.Err(error, error?.code ?? "UPSTREAM_INVALID_RESPONSE"); }
  }
}

export { cookie_config_schema as config_schema } from "@media/core";
