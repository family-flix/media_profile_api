// SPDX-License-Identifier: AGPL-3.0-only
// Adapted from stashapp/CommunityScrapers scrapers/AnimeCharactersDatabase/AnimeCharactersDatabase.py
// and AnimeCharactersDatabase.yml.
// Upstream commit: 1564334cf827c97e9d5c0a247823b6eedac444ca.
// Upstream sha256: AnimeCharactersDatabase.py 370f38206dfca6d0fba4bdfd913103996505d235d3d41a83c2116d4e5ddf0996,
//                 AnimeCharactersDatabase.yml a778d4a1ed08e68358e4a038839dd92def79e6250685aa0ce3fd0190d9ad5e10.
// Modified: native QuickJS port. The NOTABOT cookie is derived per request
// (a fresh epoch timestamp) instead of set once; parsing uses the XPath bridge.
// Notes (limitations):
//   - Performer tags have no field in the performer model and are dropped.
//   - The configured tag prefixes/options of the Python script are not exposed.
//   - Search enrich fetches each unmatched result individually, mirroring the
//     upstream rate-limit warning; results are capped at the upstream limit of 15.
import { clean, http, parse_date, query, xpath } from "@media/core";

const BASE = "https://www.animecharactersdatabase.com";
const HOSTS = ["animecharactersdatabase.com", "www.animecharactersdatabase.com"];
const LIMIT = 15;

export const manifest = {
  id: "stash_animecharactersdatabase", name: "AnimeCharactersDatabase", version: "1.0.0",
  category: "adult", default_enabled: false,
  domains: HOSTS,
  capabilities: { performer: ["search", "url"] },
};

function host_of(url) {
  const match = /^[A-Za-z][A-Za-z0-9+.-]*:\/\/([^/?#]+)/.exec(String(url));
  return match ? match[1].toLowerCase().replace(/:\d+$/, "") : "";
}

function require_host(url) {
  if (!HOSTS.includes(host_of(url))) throw new Error("不是受支持的站点");
}

function notabot() {
  return String(Math.floor(Date.now() / 1000));
}

async function get(ctx, url, as_json = false) {
  const text = await http(ctx, url, { headers: { Cookie: `NOTABOT=${notabot()}` } });
  if (!as_json) return text;
  try { return JSON.parse(text); } catch { throw new Error("上游接口未返回 JSON"); }
}

function left_values(page, field) {
  return xpath(page, `//table//th[text()='${field}' or a/text()='${field}']/following-sibling::td/a/text()`)
    .map(node => clean(node.text))
    .filter(Boolean);
}

function right_value(page, field) {
  const nodes = xpath(page, `//table//th[text()='${field}']/following-sibling::td/text()`);
  const last = nodes.length ? nodes[nodes.length - 1] : null;
  return last ? clean(last.text).replace(/Unknown/g, "") : "";
}

function parse_height(value) {
  const text = clean(value).replace(/cm/gi, "");
  return /^\d+$/.test(text) ? Number(text) : null;
}

function sanitize_gender(value) {
  const gender = clean(value).toLowerCase().replace(/[\s-]+/g, "_");
  return ["male", "female", "transgender_male", "transgender_female", "intersex", "non_binary", "unknown"].includes(gender)
    ? gender : null;
}

function birth_date(page) {
  const birthday = left_values(page, "Birthday")[0];
  const birthyear = left_values(page, "Birthyear")[0];
  if (!birthday || !birthyear) return null;
  try {
    return parse_date(`${birthday} ${birthyear}`, "January 2 2006");
  } catch {
    return null;
  }
}

function measurements(page) {
  const bust = left_values(page, "Bust")[0];
  const waist = left_values(page, "Waist")[0];
  const hip = left_values(page, "Hip")[0];
  if (!bust || !waist || !hip) return null;
  // Each value may carry a unit suffix, e.g. "85cm".
  return `${bust.replace(/cm/gi, "").trim()}-${waist.replace(/cm/gi, "").trim()}-${hip.replace(/cm/gi, "").trim()}`;
}

function overview_text(page) {
  const blocks = xpath(page, "//div[@style='padding: 0 15px 15px 15px; text-align: left;']/text()")
    .map(node => clean(node.text))
    .filter(Boolean);
  if (blocks.length) return blocks.join("\n");
  return xpath(page, "//h3[@id='section001_summary']/following-sibling::p[contains(a/@href,'character')]//text()")
    .map(node => clean(node.text))
    .filter(Boolean)
    .join(" ")
    .replace(/ .$/, ".");
}

async function performer_from_url(ctx, url) {
  const page = await get(ctx, url);
  const name = clean((xpath(page, "//h3[@id='section001_summary']/following-sibling::p/a[contains(@href,'character')]/text()")[0] || {}).text || "");
  if (!name) throw new Error("未找到角色姓名");
  const image_node = xpath(page, "//meta[@property='og:image']/@content")[0];
  return {
    id: url,
    name,
    gender: sanitize_gender(right_value(page, "Gender")),
    urls: [url],
    image: image_node ? clean(image_node.text) : null,
    country: clean(left_values(page, "Nationality")[0] || "") || null,
    birth_date: birth_date(page),
    height: parse_height(left_values(page, "Height")[0] || ""),
    measurements: measurements(page),
    eye_color: clean(right_value(page, "Eye Color")) || null,
    hair_color: clean(right_value(page, "Hair Color")) || null,
    overview: clean(overview_text(page)) || null,
  };
}

async function franchise_map(ctx, keyword, results) {
  const quote = query({ character_q: keyword });
  let data = null;
  try {
    data = await get(ctx, `${BASE}/api_series_characters.php?${quote}`, true);
  } catch {
    data = null;
  }
  const search = data && Array.isArray(data.search_results) ? data.search_results : [];
  const names = {};
  for (const result of results) {
    const hit = search.find(entry => String(entry.id) === result.id);
    names[result.id] = hit ? clean(hit.anime_name) : null;
  }
  for (const result of results) {
    if (names[result.id]) continue;
    try {
      const single = await get(ctx, `${BASE}/api_series_characters.php?${query({ character_id: result.id })}`, true);
      names[result.id] = single ? clean(single.origin) : null;
    } catch {
      names[result.id] = null;
    }
  }
  return names;
}

async function search(ctx) {
  const keyword = String(ctx.keyword || "").trim();
  if (!keyword) return [];
  const url = `${BASE}/searchall.php?${query({ in: "characters", sq: keyword })}`;
  let page;
  try {
    page = await get(ctx, url);
  } catch {
    return [];
  }
  const names = xpath(page, "//li/div[@class='tile3top']/a/text()").map(node => clean(node.text));
  const hrefs = xpath(page, "//li/div[@class='tile3top']/a/@href").map(node => clean(node.text));
  const results = [];
  for (let index = 0; index < Math.min(names.length, hrefs.length, LIMIT); index++) {
    const href = hrefs[index];
    if (!href) continue;
    results.push({ id: href.replace(/^.*characters\.php\?id=/, ""), name: names[index], url: `${BASE}/${href.replace(/^\//, "")}` });
  }
  if (!results.length) return [];
  const franchises = await franchise_map(ctx, keyword, results);
  return results.map(result => {
    const franchise = franchises[result.id];
    const name = franchise ? `${result.name} (${franchise})` : result.name;
    return { id: result.url, name, urls: [result.url] };
  });
}

export async function performer_url(ctx) {
  const source = String(ctx.url || "");
  require_host(source);
  return performer_from_url(ctx, source);
}

export async function performer_search(ctx) {
  return search(ctx);
}
