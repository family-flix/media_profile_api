// SPDX-License-Identifier: AGPL-3.0-only
// Adapted from stashapp/CommunityScrapers scrapers/MilkyCat/MilkyCat.py.
// Upstream commit: 1564334cf827c97e9d5c0a247823b6eedac444ca.
// Upstream sha256: MilkyCat.py 0bd768dcde0ab97619d0c100513bb3f77fb363dd753f83db26e654cc6b0a4976,
//                 MilkyCat.yml b1d2c1cd200591c38e4ff1d61e0b3bbe34bbf9e00a9dc1b6781f6fcc7ae6b48b.
// Modified: native QuickJS port. Paragraph and jacket probes use the XPath bridge
// and the controlled HEAD request instead of requests + lxml.
// Notes (limitations):
//   - The media model collapses paragraph breaks in `overview`; the store-page
//     layout (one <p class="main_p"> per block) is preserved as single-spaced text.
//   - sceneByQueryFragment's `urls` branch is unreachable here: this service's
//     fragment input carries no URL, so only the filename/title code path is used.
//   - Cover candidates whose href is relative are skipped (the fetch bridge requires
//     an absolute in-domain URL), matching the upstream "first reachable jacket" intent.
import { absolute, clean, http, item, query, xpath } from "@media/core";

const BASE_URL = "https://www.milky-cat.com/movie/indexe.php";
const HOSTS = ["milky-cat.com", "milkycat.com"];
const STUDIO = "Milky-Cat";
const DATE_PARTS = /(\d{4})\.(\d{1,2})\.(\d{1,2})/;
const DURATION_PARTS = /(\d+)\s*min/;
const CODE_PATTERN = /(?<![a-z])([a-z]{2,4})[-_ ]?(\d{2,4})(?!\d)/i;
const STORE_NOTICE = /^(?:We re-encode|Blu-ray size full movie|Over \d+G\b|\d{4}\.[\d.]+ Updated to|\d+ \w+ \d{4} update)/;
const PARAGRAPH_XPATH = "//p[contains(@class, 'main_p')][not(contains(@class, 'd_cn') or contains(@class, 'd_fr'))][not(.//a[contains(@href, '?help') or contains(@href, '?vrfaq') or contains(@href, 'afesta.tv')])]";

export const manifest = {
  id: "stash_milkycat", name: "MilkyCat", version: "1.0.0",
  category: "adult", default_enabled: false,
  domains: HOSTS.flatMap(host => [host, `www.${host}`]),
  capabilities: { media: ["search", "url", "fragment"] },
};

function host_of(url) {
  const match = /^[A-Za-z][A-Za-z0-9+.-]*:\/\/([^/?#]+)/.exec(String(url));
  return match ? match[1].toLowerCase().replace(/:\d+$/, "").replace(/^www\./, "") : "";
}

function require_host(url) {
  if (!HOSTS.includes(host_of(url))) throw new Error("不是受支持的站点");
}

function text_at(nodes, index) {
  const node = nodes[index];
  return node ? clean(node.text || "") : "";
}

// <br> is the only break a browser renders; source newlines are indentation.
function text_with_breaks(node) {
  const html = String((node && node.html) || "").replace(/<br\b[^>]*>/gi, "\ue000");
  return clean(html).replace(/ ?\ue000 ?/g, "\n").trim();
}

function pad(value) {
  return String(value).padStart(2, "0");
}

function movie_id_of(url) {
  const text = String(url);
  const query_index = text.indexOf("?");
  if (query_index < 0) return "";
  let rest = text.slice(query_index + 1);
  const hash_index = rest.indexOf("#");
  if (hash_index >= 0) rest = rest.slice(0, hash_index);
  return rest.replace(/^\/+/, "");
}

function product_table(page) {
  const labels = xpath(page, "//div[@class='product_2']//tr[count(td)=2]/td[1]");
  const values = xpath(page, "//div[@class='product_2']//tr[count(td)=2]/td[2]");
  const table = {};
  const count = Math.min(labels.length, values.length);
  for (let index = 0; index < count; index++) {
    const label = clean(labels[index].text).replace(/：$/, "");
    if (label) table[label] = clean(values[index].text);
  }
  return table;
}

function scene_details(page) {
  const blocks = xpath(page, PARAGRAPH_XPATH)
    .map(node => text_with_breaks(node))
    .filter(text => text && !STORE_NOTICE.test(text));
  return blocks.join("\n\n");
}

async function head_ok(ctx, url) {
  if (!url) return false;
  try {
    const res = await http(ctx, url, { method: "HEAD", include_headers: true, allow_not_found: true });
    return res && typeof res.status === "number" && res.status >= 200 && res.status < 400;
  } catch {
    return false;
  }
}

async function cover(ctx, page, movie_id) {
  const candidates = [];
  for (const node of xpath(page, "//a[@class='jacket']/@href")) candidates.push(clean(node.text));
  candidates.push(absolute(`parts/package/${movie_id}f.jpg`, BASE_URL));
  for (const node of xpath(page, "//a[@class='jacket']/img/@src")) candidates.push(clean(node.text));
  const seen = new Set();
  for (const url of candidates) {
    if (!url || seen.has(url)) continue;
    seen.add(url);
    if (await head_ok(ctx, url)) return url;
  }
  return null;
}

async function scene_from_url(ctx, url) {
  const movie_id = movie_id_of(url);
  if (!movie_id) throw new Error("未找到影片编号");
  const canonical = `${BASE_URL}?${movie_id}`;
  const page = await http(ctx, canonical);
  const title = text_at(xpath(page, "//p[@class='title_p']"), 0);
  if (!title) throw new Error("未找到标题");
  const table = product_table(page);
  let release_date = null;
  const update = DATE_PARTS.exec(table["update"] || "");
  if (update) release_date = `${update[1]}-${pad(update[2])}-${pad(update[3])}`;
  let runtime = null;
  const duration = DURATION_PARTS.exec(table["total time"] || "");
  if (duration) runtime = Number(duration[1]) * 60;
  const category = table["category"] || "";
  const extra = {
    media_type: "video",
    catalog_number: table["title No"] || null,
    overview: scene_details(page) || null,
    release_date,
    runtime,
    poster_path: await cover(ctx, page, movie_id),
    genres: category ? [{ id: null, name: category }] : [],
    production_companies: [{ id: null, name: STUDIO, logo_path: null, origin_country: null }],
    credits: { cast: [], crew: [] },
  };
  return item(canonical, title, canonical, extra);
}

async function search_results(ctx, keyword) {
  const page = await http(ctx, `${BASE_URL}?${query({ q: keyword })}`);
  const results = [];
  for (const link of xpath(page, "//div[@class='MCtitle']/a[@class='title_link']")) {
    const name = xpath(link, ".//p[@class='title_name']")[0];
    if (!name) continue;
    const href = (link.attrs && link.attrs.href) || "";
    if (!href) continue;
    const image = xpath(link, ".//img/@src")[0];
    results.push({
      title: text_with_breaks(name).replace(/\n/g, " "),
      url: absolute(href, BASE_URL),
      image: image ? clean(image.text) : "",
    });
  }
  return results;
}

function code_in(text) {
  const match = CODE_PATTERN.exec(String(text || ""));
  return match ? `${match[1]}-${match[2]}`.toUpperCase() : null;
}

function filename_stem(name) {
  const base = String(name || "").split(/[\\/]/).pop();
  const dot = base.lastIndexOf(".");
  return dot > 0 ? base.slice(0, dot) : base;
}

export async function search(ctx) {
  const keyword = String(ctx.keyword || "").trim();
  if (!keyword) return [];
  let results;
  try {
    results = await search_results(ctx, keyword);
  } catch {
    return [];
  }
  const summaries = [];
  for (const result of results) {
    try {
      summaries.push(item(result.url, result.title, result.url, {
        media_type: "video",
        overview: null,
        release_date: null,
        poster_path: result.image ? absolute(result.image, BASE_URL) : null,
        genres: [],
        production_companies: [{ id: null, name: STUDIO, logo_path: null, origin_country: null }],
        credits: { cast: [], crew: [] },
      }));
    } catch {
      // Skip rows the media model cannot represent.
    }
  }
  return summaries;
}

export async function url(ctx) {
  const source = String(ctx.url || "");
  require_host(source);
  return scene_from_url(ctx, source);
}

export async function fragment(ctx) {
  const sources = [ctx.title || "", filename_stem(ctx.filename || "")];
  let code = null;
  for (const source of sources) {
    code = code_in(source);
    if (code) break;
  }
  if (!code) throw new Error("未在标题或文件名中找到影片编号");
  const results = await search_results(ctx, code);
  if (results.length !== 1) throw new Error("未找到唯一匹配的影片");
  return scene_from_url(ctx, results[0].url);
}
