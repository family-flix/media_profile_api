// SPDX-License-Identifier: AGPL-3.0-only
// Adapted from stashapp/CommunityScrapers scrapers/DMM/DMM-doujin.yml.
// Upstream commit: 1564334cf827c97e9d5c0a247823b6eedac444ca.
// Upstream sha256: 7ec1ec54c7fd4d5d4c2b6d74f5fbf4ec0b1f5d2a1f3b0f7b3e2c8cbbe1a1f6dd.
// Modified: native QuickJS port of the gallery-by-URL scraper. The rule is marked
// `driver.useCDP: true` (sleep 5), so the page is fetched through the browser bridge.
// The page is a partner (FANZA/DMM) doujin store detail page and is rendered client
// side, which is why a plain HTTP fetch is not enough.
// Notes (limitations):
//   - Gallery output only (upstream has no scene/performer/gallery-search entry).
//   - The page carries a single cover image at best; the gallery model expects a
//     gallery image, but upstream does not scrape one (image stays null).
//   - `parseDate: 2006-1-2` is supported by the shared date helper; the rule needs
//     the un-padded month/day layout.
import { browser_http, clean, parse_date, xpath } from "@media/core";

const SITES = ["dmm.co.jp", "www.dmm.co.jp"];
const ACCEPT = ["dmm.co.jp/dc/doujin/-/detail/", "dmm.co.jp/digital/doujin/-/detail/"];
const CIRCLE = '//div[contains(concat(" ", normalize-space(@class), " "), " circleInfo ")]';

export const manifest = {
  id: "stash_dmm_doujin", name: "DMM", version: "1.0.0",
  category: "adult", default_enabled: false,
  domains: SITES,
  capabilities: { gallery: ["url"] },
};

function text_at(nodes, index = 0) {
  const node = nodes[index];
  return node ? clean(node.text || "") : "";
}

function texts(nodes) {
  return nodes.map(node => clean(node.text || "")).filter(Boolean);
}

function title_of(page) {
  const meta = text_at(xpath(page, '//meta[@property="og:title"]/@content'));
  const title = meta || text_at(xpath(page, "//h1[1]//text()"));
  return title
    .replace(/\s*[-|｜]\s*(FANZA.*|DMM.*)$/, "")
    .replace(/^\s+|\s+$/g, "");
}

function details_of(page) {
  const meta = text_at(xpath(page, '//meta[@property="og:description"]/@content'));
  if (meta) return meta;
  return text_at(xpath(page, '//p[contains(@class,"summary")][1]//text()'))
    || text_at(xpath(page, '//div[contains(@class,"summary")][1]//text()'));
}

function date_of(page) {
  const raw = text_at(xpath(
    page,
    '//*[self::td or self::th or self::dt][contains(normalize-space(.), "発売日") or contains(normalize-space(.), "配信開始日") or contains(normalize-space(.), "販売日")]/following-sibling::*[1]//text()',
  ));
  let match = /(\d{4})年(\d{1,2})月(\d{1,2})日/.exec(raw)
    || /(\d{4})\/(\d{1,2})\/(\d{1,2})/.exec(raw)
    || /(\d{4})-(\d{1,2})-(\d{1,2})/.exec(raw);
  if (!match) return null;
  const normalized = `${match[1]}-${match[2]}-${match[3]}`;
  try {
    return parse_date(normalized, "2006-1-2");
  } catch {
    return null;
  }
}

function studio_of(page) {
  const anchor = text_at(xpath(page, `${CIRCLE}//a[normalize-space()][1]/text()`));
  if (anchor) return anchor;
  return text_at(xpath(page, `${CIRCLE}//*[self::span or self::p or self::li or self::dd][normalize-space()]`));
}

function performers_of(page) {
  return texts(xpath(
    page,
    '//*[self::td or self::th or self::dt][contains(normalize-space(.), "出演者") or contains(normalize-space(.), "作者") or contains(normalize-space(.), "著者") or contains(normalize-space(.), "作家")]/following-sibling::*[1]//a[normalize-space()]',
  ));
}

function tags_of(page) {
  return texts(xpath(
    page,
    '//*[self::td or self::th or self::dt][contains(normalize-space(.), "ジャンル")]/following-sibling::*[1]//a[normalize-space()]',
  ));
}

export async function gallery_url(ctx) {
  const source = String(ctx.url || "").trim();
  if (!source || !ACCEPT.some(fragment => source.includes(fragment))) {
    throw new Error("URL does not belong to this source");
  }
  const page = await browser_http(ctx, source, { wait_ms: 5000 });
  const title = title_of(page);
  if (!title) throw new Error("未在此页面找到标题");
  return {
    id: source,
    title,
    homepage: source,
    overview: details_of(page) || null,
    image: null,
    date: date_of(page),
    rating: null,
    studio: studio_of(page) || null,
    tags: tags_of(page),
    performer_ids: [],
    performers: performers_of(page).map(name => ({ id: null, name, image: null })),
    warnings: [],
  };
}
