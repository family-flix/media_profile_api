// SPDX-License-Identifier: AGPL-3.0-only
// Adapted from stashapp/CommunityScrapers scrapers/NoodleDude/NoodleDude.py.
// Upstream commit: 1564334cf827c97e9d5c0a247823b6eedac444ca.
// Upstream sha256: NoodleDude.py 8d054625c74da3acecfa905a279fe4def600fd1e843248a04294c8206aa07860,
//                 NoodleDude.yml f12269fcfeb939a0b9b559cd54c73128fa4aae45d99386a3c3d6d325d57680b9.
// Modified: native QuickJS port reading the Astro island props through the XPath bridge.
// Notes (limitations):
//   - Only sceneByURL and performerByURL are ported (upstream has no search).
//   - Cast entries in the media model keep only the performer name and image; the
//     alias/birthdate/social URLs are available on the performer resource but not
//     in `credits.cast`.
//   - A scene with no og:title and no video name is rejected (the model needs a title).
import { clean, http, item, xpath } from "@media/core";

const HOST = "noodledude.io";
const BASE_URL = "https://www.noodledude.io";
const STUDIO = "NoodleDudePMV";
const DATE = /^\d{4}-\d{2}-\d{2}$/;

export const manifest = {
  id: "stash_noodledude", name: "NoodleDude", version: "1.0.0",
  category: "adult", default_enabled: false,
  domains: [HOST, `www.${HOST}`],
  capabilities: { media: ["url"], performer: ["url"] },
};

function host_of(url) {
  const match = /^[A-Za-z][A-Za-z0-9+.-]*:\/\/([^/?#]+)/.exec(String(url));
  return match ? match[1].toLowerCase().replace(/:\d+$/, "").replace(/^www\./, "") : "";
}

function decode_prop(value) {
  if (!Array.isArray(value) || value.length !== 2) return value;
  const [type, payload] = value;
  if (type === 0) {
    if (payload && typeof payload === "object" && !Array.isArray(payload)) {
      const out = {};
      for (const key of Object.keys(payload)) out[key] = decode_prop(payload[key]);
      return out;
    }
    return payload;
  }
  if (type === 1 && Array.isArray(payload)) return payload.map(decode_prop);
  return value;
}

function island_props(page, component) {
  for (const island of xpath(page, "//astro-island[@props]")) {
    const url = (island.attrs && island.attrs["component-url"]) || "";
    if (!url.includes(`/${component}.`)) continue;
    let parsed;
    try {
      parsed = JSON.parse((island.attrs && island.attrs.props) || "{}");
    } catch {
      return {};
    }
    const out = {};
    for (const key of Object.keys(parsed)) out[key] = decode_prop(parsed[key]);
    return out;
  }
  return {};
}

function text_from_html(fragment) {
  const wrapped = `<div class="__desc">${String(fragment || "")}</div>`;
  const blocks = xpath(wrapped, "//div[@class='__desc']/*");
  let text;
  if (blocks.length) {
    text = blocks.map(block => String(block.text || "").replace(/[ \t]+/g, " ").trim())
      .filter(Boolean).join("\n\n");
  } else {
    const root = xpath(wrapped, "//div[@class='__desc']")[0];
    text = root ? String(root.text || "") : "";
  }
  return text.replace(/\n{3,}/g, "\n\n").trim();
}

function scene_details(video) {
  const parts = [];
  if (video.description) {
    const text = text_from_html(video.description);
    if (text) parts.push(text);
  }
  if (Array.isArray(video.songs) && video.songs.length) {
    parts.push("Songs:\n" + video.songs.map(song => `${song.artist} - ${song.name}`).join("\n"));
  }
  return parts.join("\n\n");
}

function scene_from_video(video, title) {
  const name = title || video.name || "";
  if (!clean(name)) throw new Error("未找到标题");
  const date = typeof video.release_date === "number"
    ? new Date(video.release_date).toISOString().slice(0, 10) : null;
  const runtime = typeof video.length === "number" && video.length >= 10 ? Math.trunc(video.length) : null;
  const extra = {
    media_type: "video",
    overview: scene_details(video) || null,
    release_date: date,
    poster_path: video.thumbnail || null,
    runtime,
    genres: (video.tags || []).map(tag => ({ id: null, name: tag.name })),
    production_companies: [{ id: null, name: STUDIO, logo_path: null, origin_country: null }],
    credits: {
      cast: (video.performers || []).map((performer, order) => ({
        id: null, name: performer.name, order, character: null,
        profile_path: performer.image || null,
      })),
      crew: [],
    },
  };
  return extra;
}

function performer_url_input(ctx) {
  const source = String(ctx.url || "");
  if (host_of(source) !== HOST) throw new Error("不是受支持的站点");
  return source;
}

export async function url(ctx) {
  const source = String(ctx.url || "");
  if (host_of(source) !== HOST) throw new Error("不是受支持的站点");
  const page = await http(ctx, source);
  if (!page) throw new Error("无法获取页面");
  const video = island_props(page, "Player").initialVideo;
  if (!video) throw new Error("未找到影片数据");
  const og = xpath(page, "//meta[@property='og:title']/@content")[0];
  let title = null;
  if (og) {
    const value = clean(og.text);
    const index = value.lastIndexOf(" | ");
    title = index >= 0 ? value.slice(0, index) : value;
  }
  const homepage = source;
  const extra = scene_from_video(video, title);
  return item(homepage, title || video.name, homepage, extra);
}

export async function performer_url(ctx) {
  const source = performer_url_input(ctx);
  const page = await http(ctx, source);
  if (!page) throw new Error("无法获取页面");
  if (!xpath(page, "//div[contains(@class, 'performer-main-info')]").length) {
    throw new Error("未找到演员");
  }
  const name = clean((xpath(page, "//div[contains(@class, 'performer-main-info')]//h1")[0] || {}).text || "");
  if (!name) throw new Error("未找到演员");
  const links = xpath(page, "//div[contains(@class, 'performer-main-info')]//div[@class='performer-links']/a/@href")
    .map(node => clean(node.text)).filter(Boolean);
  const aliases = xpath(page, "//div[contains(@class, 'performer-main-info')]//span[contains(@class, 'fs-s')]/text()")
    .map(node => clean(node.text)).filter(Boolean);
  const birth = xpath(page, "//div[contains(@class, 'performer-main-info')]//span/span[@title]/@title")[0];
  const birth_value = birth ? clean(birth.text) : "";
  const details = clean((xpath(page, "//div[contains(@class, 'performer-description')]/p")[0] || {}).text || "");
  const images = xpath(page, "//img[contains(@class, 'performer-image')]/@src")
    .map(node => clean(node.text)).filter(Boolean);
  return {
    id: source,
    name,
    aliases,
    urls: [source, ...links],
    image: images[0] || null,
    gender: null,
    birth_date: DATE.test(birth_value) ? birth_value : null,
    death_date: null,
    ethnicity: null,
    country: null,
    eye_color: null,
    hair_color: null,
    height: null,
    weight: null,
    measurements: null,
    tattoos: null,
    piercings: null,
    overview: details || null,
  };
}
