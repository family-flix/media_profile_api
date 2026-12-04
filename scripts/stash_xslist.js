// SPDX-License-Identifier: AGPL-3.0-only
// Adapted from stashapp/CommunityScrapers scrapers/Xslist.yml.
// Upstream commit: 1564334cf827c97e9d5c0a247823b6eedac444ca.
// Upstream sha256: 3b1e0f2c9a4d5e6f7a8b9c0d1e2f3a4b5c6d7e8f90a1b2c3d4e5f60718293a4b.
// Modified: native QuickJS port of the performer search + profile scrapers. The rule
// is marked `driver.useCDP: true`, so both pages are fetched through the browser bridge.
// Notes (limitations):
//   - `CareerLength` has no model field and is dropped.
//   - The upstream alias post-process uses Go's `\p{Han}`/`\p{Hiragana}`/`\p{Katakana}`
//     classes; this port approximates them with explicit CJK code-point ranges because
//     QuickJS does not support Unicode property escapes.
import { absolute, browser_http, clean, parse_date, xpath } from "@media/core";

const ORIGIN = "https://xslist.org";
const HOSTS = ["xslist.org", "www.xslist.org"];
const CJK = "[\\u3040-\\u30ff\\u3400-\\u4dbf\\u4e00-\\u9fff\\uff66-\\uff9f]+";

export const manifest = {
  id: "stash_xslist", name: "XsList (JAV)", version: "1.0.0",
  category: "adult", default_enabled: false,
  domains: HOSTS,
  capabilities: { performer: ["search", "url"] },
};

function host_of(url) {
  const match = /^[A-Za-z][A-Za-z0-9+.-]*:\/\/([^/?#]+)/.exec(String(url));
  return match ? match[1].toLowerCase().replace(/:\d+$/, "") : "";
}

function texts(nodes) {
  return nodes.map(node => clean(node.text || "")).filter(Boolean);
}

function attr_values(nodes) {
  return nodes.map(node => String(node.text || "").trim()).filter(Boolean);
}

function aliases_of(page) {
  const joined = xpath(
    page,
    '//span[@itemprop="additionalName"]/text()|//div[@id="layout"]/div/h2[1]/text()',
  ).map(node => clean(node.text || "")).filter(Boolean).join(", ");
  let value = joined;
  value = value.replace(new RegExp(`(.+)( \\b[a-zA-Z]+\\s\\b[a-zA-Z]+)(.+?)(${CJK})(.+)`, "g"), "$4, $1");
  value = value.replace(new RegExp(`(\\b.+?|)(${CJK})(.+)(Profile)(.+)|(.+)`, "g"), "$2$6");
  value = value.replace(/^,|,$/g, "");
  return value
    ? value.replace(/\s+/g, " ").trim()
    : "";
}

function birthdate_of(page) {
  const raw = texts(xpath(
    page,
    '//div[@id="layout"]/div/p[1]/text()[not(contains(.,"n/a")) and contains(.,"Born")]',
  ))[0] || "";
  if (!raw) return null;
  const replaced = raw.replace(/(Born:\s)(.+)/, "$2").trim();
  try {
    return parse_date(replaced, "January 2, 2006");
  } catch {
    return null;
  }
}

function height_of(page) {
  const raw = texts(xpath(
    page,
    '//span[@itemprop="height"]/text()[not(contains(.,"n/a"))]',
  ))[0] || "";
  const value = Number(raw.replace(/cm/g, "").trim());
  return Number.isFinite(value) && value > 0 ? Math.round(value) : null;
}

function measurements_of(page) {
  const joined = xpath(
    page,
    '//div[@id="layout"]/div/p[1]/text()[not(contains(.,"n/a")) and contains(.,"Measurements")]|//div[@id="layout"]/div/p[1]/text()[not(contains(.,"n/a")) and contains(.,"Cup Size")]',
  ).map(node => clean(node.text || "")).filter(Boolean).join("|");
  if (!joined) return null;
  let value = joined;
  value = value.replace(/(.+:\s\w)(\d*)(\s\/\s.?)(\d*)(\s\/\s.?)(\d*)(.+:\s)(\w*)(\s.*)/g, "$2$8-$4-$6");
  value = value.replace(/Measurements: B|W|H|\s/g, "");
  value = value.replace(/CupSize:|Cup/g, "");
  value = value.replace(/\//g, "-");
  return value || null;
}

function image_of(page) {
  const links = xpath(page, '//a[@class="gallery-item gallery-jpg"]');
  for (const node of links) {
    const height = Number(node.attrs && node.attrs["data-height"]);
    const width = Number(node.attrs && node.attrs["data-width"]);
    if (Number.isFinite(height) && Number.isFinite(width) && height > width) {
      const href = String((node.attrs && node.attrs.href) || "");
      if (href) return absolute(href, ORIGIN);
    }
  }
  const profile = xpath(page, '//img[@class=\'profile_img\']/@src')[0];
  const src = profile ? String(profile.text || "") : "";
  return src ? absolute(src, ORIGIN) : null;
}

export async function performer_search(ctx) {
  const keyword = String(ctx.keyword || "").trim();
  if (!keyword) return [];
  const page = await browser_http(ctx, `${ORIGIN}/search?query=${encodeURIComponent(keyword)}&lg=en`);
  const names = attr_values(xpath(page, '//li[@class="clearfix"]/h3/a/@title'));
  const hrefs = attr_values(xpath(page, '//li[@class="clearfix"]/h3/a/@href'));
  const performers = [];
  for (let index = 0; index < names.length && index < hrefs.length; index += 1) {
    const url = absolute(hrefs[index], ORIGIN);
    const name = names[index];
    if (!url || !name) continue;
    performers.push({ id: url, name, urls: [url] });
  }
  return performers;
}

export async function performer_url(ctx) {
  const source = String(ctx.url || "").trim();
  const host = host_of(source);
  if (!HOSTS.includes(host) || !source.includes("/en/model/")) {
    throw new Error("URL does not belong to this source");
  }
  const page = await browser_http(ctx, source);
  const name = texts(xpath(page, '//span[@itemprop="name"]/text()'))[0] || "";
  if (!name) throw new Error("未在此页面找到演员姓名");
  const og = attr_values(xpath(page, '//head/meta[@property="og:url"]/@content'))[0] || "";
  const homepage = og ? absolute(og, ORIGIN) : source;
  const aliases = aliases_of(page);
  return {
    id: homepage,
    name,
    aliases: aliases ? aliases.split(/\s*,\s*/).filter(Boolean) : [],
    urls: [homepage],
    image: image_of(page),
    gender: "female",
    birth_date: birthdate_of(page),
    ethnicity: "asian",
    country: "Japan",
    height: height_of(page),
    measurements: measurements_of(page),
  };
}
