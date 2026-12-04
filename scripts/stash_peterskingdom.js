// SPDX-License-Identifier: AGPL-3.0-only
// Adapted from stashapp/CommunityScrapers scrapers/PetersKingdom/PetersKingdom.py.
// Upstream commit: 1564334cf827c97e9d5c0a247823b6eedac444ca.
// Upstream sha256: PetersKingdom.py 26d313a36ecbd93c3dd17798f5b687dc8f12efd6c0b422cc0de31050ec3e9133,
//                 PetersKingdom.yml 74758baa2f229c0c375d2614dbcf8c37e75bcaef6f1ae7a2d3130c96799f7914.
// Modified: native QuickJS port. The WordPress REST payload and the Elementor/Bricks
// performer markup are read through the XPath bridge.
// Notes (limitations):
//   - Only sceneByURL is ported (upstream has no search).
//   - The studio parent name is dropped: the media model's production company has no
//     parent field.
//   - Bricks pages keep the performer name in the cast list item's `data-balloon`
//     tooltip; that value is paired with the empty-text anchors in document order.
import { absolute, clean, http, item, json, xpath } from "@media/core";

const HOSTS = [
  "dirtycinema.com", "milfuckd.com", "mypovfam.com", "passionsonly.com",
  "pervertedpov.com", "peterskingdom.com", "rawwhitemeat.com", "slutsaroundtown.com",
];
const TAG_TAXONOMIES = ["video-category", "video-categories"];
const PERFORMERS = "//span[contains(., 'Starring')]/a"
  + " | //a[contains(@href, 'performers') and @class='jet-listing-dynamic-terms__link']"
  + " | //li[contains(@class, 'single-video__cast-list-item')]//a[contains(@href, '/performers/')]";
const PERFORMER_TOOLTIPS = "//li[contains(@class, 'single-video__cast-list-item')]//a[contains(@href, '/performers/') and not(normalize-space(.))]/ancestor::li[1]/@data-balloon";

export const manifest = {
  id: "stash_peterskingdom", name: "PetersKingdom", version: "1.0.0",
  category: "adult", default_enabled: false,
  domains: HOSTS.flatMap(host => [host, `www.${host}`]),
  capabilities: { media: ["url"] },
};

function host_of(url) {
  const match = /^[A-Za-z][A-Za-z0-9+.-]*:\/\/([^/?#]+)/.exec(String(url));
  return match ? match[1].toLowerCase().replace(/:\d+$/, "") : "";
}

function bare_host(url) {
  return host_of(url).replace(/^www\./, "");
}

function origin_of(url) {
  const match = /^([A-Za-z][A-Za-z0-9+.-]*:\/\/[^/?#]+)/.exec(String(url));
  return match ? match[1] : "";
}

function performers(page) {
  const anchors = xpath(page, PERFORMERS).map(node => clean(node.text));
  const tooltips = xpath(page, PERFORMER_TOOLTIPS).map(node => clean(node.text));
  const names = [];
  let next = 0;
  for (const text of anchors) {
    if (text) names.push(text);
    else if (next < tooltips.length && tooltips[next]) names.push(tooltips[next++]);
  }
  return names;
}

function tags_of(video) {
  const groups = video && video._embedded && video._embedded["wp:term"];
  if (!Array.isArray(groups)) return [];
  const tags = [];
  for (const terms of groups) {
    if (!Array.isArray(terms)) continue;
    for (const term of terms) {
      if (term && TAG_TAXONOMIES.includes(term.taxonomy)) {
        const name = clean(term.name || "");
        if (name) tags.push(name);
      }
    }
  }
  return tags;
}

function featured_image(video) {
  const media = video && video._embedded && video._embedded["wp:featuredmedia"];
  const first = Array.isArray(media) ? media[0] : null;
  return first && first.source_url ? String(first.source_url) : null;
}

export async function url(ctx) {
  const source = String(ctx.url || "");
  if (!HOSTS.includes(bare_host(source))) throw new Error("不是受支持的站点");

  const page = await http(ctx, source);
  if (!page) throw new Error("无法获取页面");
  const match = /type="application\/json" href="(.+?\/wp-json\/wp\/v2\/videos\/\d+)"/.exec(page);
  if (!match) throw new Error("页面不含 WordPress 接口地址");
  const api_url = absolute(match[1], origin_of(source));
  if (!api_url) throw new Error("无法解析接口地址");
  const host = host_of(api_url);

  const video = await json(ctx, `${api_url}?_embed=1`);
  if (!video || !video.title) throw new Error("接口未返回影片");
  const site = await json(ctx, `https://${host}/wp-json`);

  const title = clean(video.title.rendered || "");
  if (!title) throw new Error("未找到标题");
  const homepage = video.link || source;
  const date = video.date ? String(video.date).split("T")[0] : null;
  const studio = site && site.name ? clean(site.name) : "";
  const extra = {
    media_type: "video",
    overview: clean(video.content && video.content.rendered || "") || null,
    release_date: date,
    poster_path: featured_image(video),
    genres: tags_of(video).map(name => ({ id: null, name })),
    production_companies: studio ? [{ id: null, name: studio, logo_path: null, origin_country: null }] : [],
    credits: {
      cast: performers(page).map((name, order) => ({
        id: null, name, order, character: null, profile_path: null,
      })),
      crew: [],
    },
  };
  return item(homepage, title, homepage, extra);
}
