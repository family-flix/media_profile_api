// SPDX-License-Identifier: AGPL-3.0-only
// Adapted from stashapp/CommunityScrapers scrapers/Got2Pee/Got2Pee.py.
// Upstream commit: 1564334cf827c97e9d5c0a247823b6eedac444ca.
// Upstream sha256: Got2Pee.py af4d77419c149b6ab464e34f9834222e8367bf580fe353468d7c40f2d09f6cb3,
//                 Got2Pee.yml 8b4df0c7b6bf4cb8845ec183e6a1b28010c07776d1dc43510ddc9973c399bb3b.
// Modified: native QuickJS port using the @media/core XPath bridge.
// Notes (limitations):
//   - Only the scene-by-URL entry point is ported (upstream has no search).
//   - Dates only exist in the "related videos" listing; the upstream absolute XPath is
//     reproduced but the related-page walk is capped at 10 pages to bound work, and any
//     failure (markup drift, request error) simply omits the date without dropping metadata.
//   - The main scene page is fetched once and reused for the date walk (upstream refetches it).
import { clean, http, item, xpath } from "@media/core";

const HOST = "got2pee.com";
const ORIGIN = "https://got2pee.com";
const UA = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/91.0.4472.124 Safari/537.36";
const RELATED_LINKS = "/html/body/div[3]/div/div[2]/div[12]/section/div/div[1]/div/div/div[1]/a/@href";
const RELATED_DATES = "/html/body/div[3]/div/div[2]/div[12]/section/div/div[1]/div/div/div[2]/span[2]/text()";
const MONTHS = {
  jan: "01", feb: "02", mar: "03", apr: "04", may: "05", jun: "06",
  jul: "07", aug: "08", sep: "09", oct: "10", nov: "11", dec: "12",
};

export const manifest = {
  id: "stash_got2pee", name: "Got2Pee", version: "1.0.0",
  category: "adult", default_enabled: false,
  domains: [HOST, `www.${HOST}`],
  capabilities: { media: ["url"] },
};

function host_of(url) {
  const match = /^[A-Za-z][A-Za-z0-9+.-]*:\/\/([^/?#]+)/.exec(String(url));
  return match ? match[1].toLowerCase().replace(/:\d+$/, "").replace(/^www\./, "") : "";
}

function text_at(nodes, index) {
  const node = nodes[index];
  return node ? clean(node.text || "") : "";
}

function format_date(value) {
  const match = /^([A-Za-z]+)\s+(\d{1,2}),\s*(\d{4})$/.exec(clean(value));
  if (!match) return null;
  const month = MONTHS[match[1].slice(0, 3).toLowerCase()];
  if (!month) return null;
  return `${match[3]}-${month}-${match[2].padStart(2, "0")}`;
}

async function get_page(ctx, url) {
  try {
    const response = await http(ctx, url, { headers: { "User-Agent": UA }, include_headers: true, allow_not_found: true });
    return response.status >= 400 ? null : response.text;
  } catch {
    return null;
  }
}

async function scrape_video_date(ctx, page, main_url) {
  try {
    const related = xpath(page, RELATED_LINKS)
      .map(node => absolute_or_empty(node.text)).filter(Boolean);
    for (const url of related.slice(0, 10)) {
      const related_page = await get_page(ctx, url);
      if (!related_page) continue;
      const links = xpath(related_page, RELATED_LINKS).map(node => absolute_or_empty(node.text));
      const dates = xpath(related_page, RELATED_DATES).map(node => clean(node.text));
      for (let index = 0; index < links.length && index < dates.length; index++) {
        if (links[index] === main_url) return dates[index] || null;
      }
    }
    return null;
  } catch {
    return null;
  }
}

function absolute_or_empty(value) {
  const text = String(value || "").trim();
  if (!text) return "";
  if (/^[A-Za-z][A-Za-z0-9+.-]*:/.test(text)) return text;
  return `${ORIGIN}${text.startsWith("/") ? "" : "/"}${text}`;
}

export async function url(ctx) {
  const source = String(ctx.url || "");
  if (host_of(source) !== HOST) throw new Error("不是受支持的站点");

  const page = await get_page(ctx, source);
  if (!page) throw new Error("无法获取页面");

  const title = text_at(xpath(page, "//h1"), 0);
  const raw_image = xpath(page, "//div[@class='video-trailer']//img/@src")[0];
  const image = raw_image ? absolute_or_empty(raw_image.text) : "";
  const details = xpath(page, "//div[@class='movie-description']/text()")
    .map(node => clean(node.text)).filter(Boolean).join(" ");
  const duration = xpath(page, "//div[@class='movie-data']/strong[.='Duration:']/following-sibling::text()[1]")[0];
  const duration_match = /(\d+)'\s*(\d+)''/.exec(clean(duration ? duration.text : ""));
  const runtime = duration_match ? Number(duration_match[1]) * 60 + Number(duration_match[2]) : null;
  const tags = xpath(page, "//span[@class='tags-list']//a/text()")
    .map(node => clean(node.text).replace(/^#+/, "")).filter(Boolean);
  const release_date = format_date(await scrape_video_date(ctx, page, source) || "");

  const extra = {
    media_type: "video",
    overview: details || null,
    release_date,
    poster_path: image || null,
    runtime,
    genres: tags.map(name => ({ id: null, name })),
    production_companies: [{ id: null, name: "Got2Pee", logo_path: null, origin_country: null }],
    credits: { cast: [], crew: [] },
  };
  return item(source, title, source, extra);
}
