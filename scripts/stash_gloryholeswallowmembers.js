// SPDX-License-Identifier: AGPL-3.0-only
// Adapted from stashapp/CommunityScrapers scrapers/GloryHoleSwallowMembers/GloryHoleSwallowMembers.py
//   and GloryHoleSwallowMembers.yml.
// Upstream commit: 1564334cf827c97e9d5c0a247823b6eedac444ca.
// Upstream sha256: GloryHoleSwallowMembers.py 1afc793b7d05d5d9253528722783e8012718937efc1a565609a28760754446a8,
//                  GloryHoleSwallowMembers.yml e64754f493fcfbe4ed65f3f5b75ddda461520094d100c73ec8a2c0eab1c3b1c5.
// Modified: native QuickJS port using the @media/core XPath bridge.
// Notes (limitations):
//   - Scene pages are members-only. The full `Cookie` header (name=value; ...) is
//     supplied through the shared `cookie` config field and injected by `http()`;
//     `; warn=true` is appended like the upstream scraper.
//   - Upstream, when no cookie is configured, probes a presumed public URL with a
//     no-redirect HEAD request and returns only that URL (or a `Members Only` tag).
//     The sandbox follows same-origin redirects, so that probe cannot be reproduced
//     faithfully; this port requires the member cookie and always returns the full
//     scene metadata.
//   - Consequently the `Members Only` and extra public-URL outputs are not emitted.
import { absolute, clean, cookie_config_schema, http, item, parse_date, xpath } from "@media/core";

export { cookie_config_schema as config_schema };

const HOSTS = [
  "gloryholeswallow.com", "www.gloryholeswallow.com", "members.gloryholeswallow.com",
  "cumpsters.com", "www.cumpsters.com", "members.cumpsters.com",
];
const DAY = 86_400_000;

export const manifest = {
  id: "stash_gloryholeswallowmembers", name: "GloryHoleSwallowMembers", version: "1.0.0",
  category: "adult", default_enabled: false,
  domains: HOSTS,
  capabilities: { media: ["url"] },
};

function host_of(url) {
  const match = /^[A-Za-z][A-Za-z0-9+.-]*:\/\/([^/?#]+)/.exec(String(url));
  return match ? match[1].toLowerCase().replace(/:\d+$/, "") : "";
}

function studio_of(source) {
  const host = host_of(source);
  if (host.includes("cumpsters")) return "Cumpsters";
  if (host.includes("gloryholeswallow")) return "Gloryhole Swallow";
  if (host.includes("spytug")) return "SpyTug";
  if (host.includes("cumclinic")) return "CumClinic";
  return null;
}

// "March 1, 2026" -> "2026-03-01" (upstream accepts an optional abbreviation period).
function month_day_year(text) {
  const match = /([A-Za-z]+)\.?\s*(\d{1,2}),\s*(\d{4})/.exec(String(text || ""));
  if (!match) return null;
  try {
    return parse_date(`${match[1].slice(0, 3)} ${match[2]}, ${match[3]}`, "January 2, 2006");
  } catch {
    return null;
  }
}

function days_between(earlier, later) {
  return (Date.parse(`${later}T00:00:00Z`) - Date.parse(`${earlier}T00:00:00Z`)) / DAY;
}

function title_of(html) {
  const meta = xpath(html, "//meta[@property='og:title']/@content")[0];
  const meta_title = meta ? clean(meta.text) : "";
  if (meta_title) return meta_title;
  const heading = xpath(html, "//div[@class='objectInfo']/h1")[0];
  return heading ? clean(heading.text) : "";
}

// Some scenes were reorganized with new dates; when the earliest user comment predates
// the nominal release by more than four days, use the comment date as an estimate.
function release_info(html) {
  let release = "";
  const released = xpath(html, "//div[@class='objectInfo']//p[contains(., 'Released')]/span")[0];
  if (released) {
    const parsed = month_day_year(clean(released.text));
    if (parsed) release = parsed;
  }
  let comment = "";
  const dates = xpath(html, "//div[@class='comment' and not(@class='reply')]//div[@class='date']");
  if (dates.length) {
    const parsed = month_day_year(clean(dates[dates.length - 1].text));
    if (parsed) comment = parsed;
  }
  let estimate = false;
  if (comment) {
    if (!release) {
      release = comment;
      estimate = true;
    } else if (days_between(comment, release) > 4) {
      release = comment;
      estimate = true;
    }
  }
  return { date: release || null, estimate };
}

function details_of(html) {
  const parts = xpath(html, "//div[@class='objectInfo']/div[@class='content']/p")
    .map(node => clean(node.text))
    .filter(Boolean);
  return parts.length ? parts.join("\n\n") : null;
}

function tags_of(html, is_vip, estimate) {
  const tags = [];
  for (const link of xpath(html, "//div[@class='objectInfo']//p[contains(text(),'Tags')]//a")) {
    const name = clean(link.text);
    if (name) tags.push({ id: null, name });
  }
  if (is_vip) tags.push({ id: null, name: "Bonus Scenes" });
  if (estimate) tags.push({ id: null, name: "Estimated Date" });
  return tags;
}

// The scene image lives in an inline `useimage = "..."` script; map the members path to
// the public path (which needs no cookie) and resolve against the page `<base>`.
function image_of(html, source) {
  for (const node of xpath(html, "//script[contains(text(), 'useimage')]/text()")) {
    const match = /useimage\s*=\s*"(.*?)"/.exec(String(node.text));
    if (!match) continue;
    const raw = match[1].trim();
    if (!raw) continue;
    const public_path = source.includes("gloryholeswallow") || source.includes("cumclinic")
      ? raw.replace(/\/members\//g, "/tour/")
      : raw.replace(/\/members\//g, "/");
    const base_node = xpath(html, "//base/@href")[0];
    const base = base_node ? clean(base_node.text) : source;
    return absolute(public_path, base) || null;
  }
  return null;
}

function common_prefix(values) {
  if (!values.length) return "";
  let prefix = values[0];
  for (const value of values.slice(1)) {
    let index = 0;
    while (index < prefix.length && index < value.length && prefix[index] === value[index]) index++;
    prefix = prefix.slice(0, index);
  }
  return prefix;
}

// "studio code" from the longest common prefix of the download filenames.
function filename_stem(html) {
  const links = xpath(html, "//a[contains(@title, 'select save as to download')]/@href")
    .map(node => clean(node.text))
    .filter(Boolean);
  const basenames = links
    .map(link => link.split("?")[0].split("/").pop() || "")
    .filter(Boolean);
  let stem = common_prefix(basenames);
  if (stem.endsWith(".mp4")) stem = stem.slice(0, -4);
  if (stem.endsWith("_")) stem = stem.slice(0, -1);
  return stem;
}

export async function url(ctx) {
  const source = String(ctx.url || "");
  if (!HOSTS.includes(host_of(source))) throw new Error("不是受支持的站点");
  const raw_cookie = ctx.config && ctx.config.cookie ? String(ctx.config.cookie) : "";
  if (!raw_cookie) throw new Error("需要配置 GloryHoleSwallowMembers 站点 Cookie");
  const cookie = /(?:^|;\s*)warn=/.test(raw_cookie) ? raw_cookie : `${raw_cookie}; warn=true`;

  const html = await http(ctx, source, { headers: { Cookie: cookie } });

  const title = title_of(html);
  if (!title) throw new Error("未在此页面找到场景标题");
  const canonical_node = xpath(html, "//link[@rel='canonical']/@href")[0];
  const scene_url = canonical_node ? clean(canonical_node.text) || source : source;

  const is_vip = /\bVIP\d?\b/.test(title);
  const release = release_info(html);
  const code = filename_stem(html);
  const studio = studio_of(source);

  const extra = {
    media_type: "video",
    catalog_number: code || null,
    overview: details_of(html),
    release_date: release.date,
    poster_path: image_of(html, source),
    runtime: null,
    genres: tags_of(html, is_vip, release.estimate),
    production_companies: studio
      ? [{ id: null, name: studio, logo_path: null, origin_country: null }]
      : [],
    credits: { cast: [], crew: [] },
  };
  return item(code || scene_url, title, scene_url, extra);
}
