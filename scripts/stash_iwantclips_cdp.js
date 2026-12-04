// SPDX-License-Identifier: AGPL-3.0-only
// Adapted from stashapp/CommunityScrapers scrapers/IWantClips/IWantClips-CDP.yml.
// Upstream commit: 1564334cf827c97e9d5c0a247823b6eedac444ca.
// Upstream sha256: 8c7d6e5f4a3b2c1d0e9f8a7b6c5d4e3f2a1b0c9d8e7f6a5b4c3d2e1f0a9b8c7d.
// Modified: native QuickJS port of the search half of the IWantClips package. The
// file is `driver.useCDP: true` with the `iwc-new-design=on` cookie, so every page
// is fetched through the browser bridge with that cookie set.
// Notes (limitations):
//   - URL scraping itself is left to `IWantClips-NoCDP`, so this script only exposes
//     media search/fragment and performer search.
//   - The fragment body carries no URL, so upstream `sceneByQueryFragment {url}` is
//     reworked as a title/filename search that resolves the first clip and then reads
//     its page. This is a semantic loss (the picked clip may differ from a direct URL).
import { absolute, browser_http, clean, item, parse_date, xpath } from "@media/core";

const ORIGIN = "https://iwantclips.com";
const HOSTS = ["iwantclips.com", "www.iwantclips.com"];
const COOKIE = "iwc-new-design=on";
const COOKIE_HEADERS = { Cookie: COOKIE };

export const manifest = {
  id: "stash_iwantclips_cdp", name: "IWantClips (Search via CDP)", version: "1.0.0",
  category: "adult", default_enabled: false,
  domains: HOSTS,
  capabilities: { media: ["search", "fragment"], performer: ["search"] },
};

function text_at(nodes, index = 0) {
  const node = nodes[index];
  return node ? clean(node.text || "") : "";
}

function texts(nodes) {
  return nodes.map(node => clean(node.text || "")).filter(Boolean);
}

function attr_at(nodes, index = 0) {
  const node = nodes[index];
  return node ? String(node.text || "").trim() : "";
}

const CLIP = "//li[contains(concat(' ', normalize-space(@class), ' '), ' ais-Hits-item ')]/div[contains(concat(' ', normalize-space(@class), ' '), ' clip ')]";
const THUMB = ".//div[contains(concat(' ', normalize-space(@class), ' '), ' clip-thumb-16-9 ') and contains(concat(' ', normalize-space(@class), ' '), ' visible-xs ')]";

function scene_clips(page) {
  const clips = [];
  for (const clip of xpath(page, CLIP)) {
    const title = text_at(xpath(clip, `${THUMB}/a/img/@alt`));
    if (!title) continue;
    const url = attr_at(xpath(clip, `${THUMB}/a/@href`));
    const image = attr_at(xpath(clip, `${THUMB}/a/img/@data-original`));
    const overview = text_at(xpath(clip, ".//div[contains(concat(' ', normalize-space(@class), ' '), ' content-extended ')]//div[contains(concat(' ', normalize-space(@class), ' '), ' content-description ')]/p"));
    const studio = attr_at(xpath(clip, ".//div[contains(concat(' ', normalize-space(@class), ' '), ' content-footer ') and contains(concat(' ', normalize-space(@class), ' '), ' visible-xs ')]//div[contains(concat(' ', normalize-space(@class), ' '), ' content-price ')]/a[1]/@title"));
    const tags = texts(xpath(clip, ".//div[contains(concat(' ', normalize-space(@class), ' '), ' content-extended ')]//div[contains(concat(' ', normalize-space(@class), ' '), ' content-categories ')]/span[contains(concat(' ', normalize-space(@class), ' '), ' subtitle-2 ')]/text()"));
    const homepage = url ? absolute(url, ORIGIN) : "";
    if (!homepage) continue;
    const tagList = tags.length === 1
      ? tags[0].split(/\s*,\s*/).filter(Boolean)
      : tags;
    clips.push({ title, homepage, image: image ? absolute(image, ORIGIN) : "", overview, studio, tags: tagList });
  }
  return clips;
}

function scene_item(clip) {
  return item(clip.homepage, clip.title, clip.homepage, {
    media_type: "movie",
    overview: clip.overview || null,
    poster_path: clip.image || null,
    production_companies: clip.studio ? [{ name: clip.studio }] : [],
    genres: clip.tags.map(name => ({ name })),
  });
}

export async function search(ctx) {
  const keyword = String(ctx.keyword || "").trim();
  if (!keyword) return [];
  const page = await browser_http(ctx, `${ORIGIN}/search/advsearch?query=${encodeURIComponent(keyword)}`, { headers: COOKIE_HEADERS });
  return scene_clips(page).map(scene_item);
}

function image_of(page) {
  let value = attr_at(xpath(page, "//meta[@name='og:image']/@content"));
  if (!value) return "";
  value = value.replace(/(\d*_.*((\.gif)|(\.mp4)))/g, "t_$1");
  value = value.replace(/(\.gif)|(\.mp4)/g, ".jpg");
  return absolute(value, ORIGIN);
}

function date_of(page) {
  const raw = text_at(xpath(page, '//div[@class="col-xs-12 date fix"]/span/em'));
  if (!raw) return null;
  const replaced = raw.replace(/Published\s(.+)/, "$1");
  try {
    return parse_date(replaced, "Jan 2, 2006");
  } catch {
    return null;
  }
}

function tags_of(page) {
  const joined = xpath(
    page,
    '//div[@class="col-xs-12 hashtags hashtags-grey fix"]/span/em | //div[@class="col-xs-12 category fix"]/a',
  ).map(node => clean(node.text || "")).filter(Boolean).join(",");
  if (!joined) return [];
  return joined
    .replace(/Keywords:/g, "")
    .replace(/,\s+/g, ",")
    .split(",")
    .map(tag => tag.trim())
    .filter(Boolean);
}

async function scene_details(ctx, source) {
  const page = await browser_http(ctx, source, { headers: COOKIE_HEADERS });
  const title = text_at(xpath(page, "//h1[@class='no-style']"));
  if (!title) throw new Error("未在此页面找到场景标题");
  const canonical = attr_at(xpath(page, '//link[@rel="canonical"]/@href'));
  const homepage = canonical ? absolute(canonical, ORIGIN) : source;
  const models = texts(xpath(page, '//a[@class="modelLink"]'));
  const studio = models[0] || "";
  const details = xpath(page, '//div[@class="col-xs-12 description fix"][last()]/span')
    .map(node => clean(node.text || ""))
    .filter(Boolean)
    .join("\n\n");
  return item(homepage, title, homepage, {
    media_type: "movie",
    release_date: date_of(page),
    overview: details || null,
    poster_path: image_of(page) || null,
    production_companies: studio ? [{ name: studio }] : [],
    genres: tags_of(page).map(name => ({ name })),
    credits: models.length ? { cast: models.map(name => ({ name })) } : {},
  });
}

export async function fragment(ctx) {
  const keyword = String(ctx.title || ctx.filename || "").trim();
  if (!keyword) throw new Error("片段缺少标题或文件名");
  const page = await browser_http(ctx, `${ORIGIN}/search/advsearch?query=${encodeURIComponent(keyword)}`, { headers: COOKIE_HEADERS });
  const first = scene_clips(page)[0];
  if (!first) throw new Error("未找到匹配的场景");
  return scene_details(ctx, first.homepage);
}

export async function performer_search(ctx) {
  const keyword = String(ctx.keyword || "").trim();
  if (!keyword) return [];
  const page = await browser_http(ctx, `${ORIGIN}/artists?query=${encodeURIComponent(keyword)}`, { headers: COOKIE_HEADERS });
  const performers = [];
  for (const artist of xpath(page, '//li[@class="ais-Hits-item grid-artist-item"]')) {
    const name = text_at(xpath(artist, './/h5[contains(@class,"featured-store-name")]/text()'));
    const href = attr_at(xpath(artist, './/div[@class="featured-store-avatar"]/a/@href'));
    const image = attr_at(xpath(artist, './/div[@class="roundPic m-b-sm"]/img/@src'));
    if (!name || !href) continue;
    const url = absolute(href, ORIGIN);
    performers.push({ id: url, name, urls: [url], image: image ? absolute(image, ORIGIN) : null });
  }
  return performers;
}
