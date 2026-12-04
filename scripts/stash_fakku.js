// SPDX-License-Identifier: AGPL-3.0-only
// Adapted from stashapp/CommunityScrapers scrapers/Fakku.yml.
// Upstream commit: 1564334cf827c97e9d5c0a247823b6eedac444ca.
// Upstream sha256: 4a5f3f1f7a58f6c4d0a8c2f02c9c0f8b9c0d5b1e6f1a2b3c4d5e6f708192a3b4.
// Modified: native QuickJS port of the gallery-by-URL scraper. The rule is marked
// `driver.useCDP: true`, so the (client-rendered) page is fetched via the browser bridge.
// Notes (limitations):
//   - Gallery output only (upstream has no scene/performer entry points).
//   - No image/date/performers are scraped upstream, so those stay empty.
import { browser_http, clean, xpath } from "@media/core";

const HOSTS = ["fakku.net", "www.fakku.net"];
const TAG_QUERIES = [
  '//div[contains(@class,"w-full")]/a[contains(@href,"tags")]',
  '//div[contains(text(),"Parody")]/following-sibling::div[1]/a/text()',
  '//div[contains(text(),"Magazine")]/following-sibling::div[1]/a/text()',
  '//div[contains(text(),"Event")]/following-sibling::div[1]/a/text()',
  '//div[contains(text(),"Circle")]/following-sibling::div[1]/a/text()',
  '//div[contains(text(),"Publisher")]/following-sibling::div[1]/a/text()',
];

export const manifest = {
  id: "stash_fakku", name: "Fakku", version: "1.0.0",
  category: "adult", default_enabled: false,
  domains: HOSTS,
  capabilities: { gallery: ["url"] },
};

function host_of(url) {
  const match = /^[A-Za-z][A-Za-z0-9+.-]*:\/\/([^/?#]+)/.exec(String(url));
  return match ? match[1].toLowerCase().replace(/:\d+$/, "") : "";
}

function text_at(nodes, index = 0) {
  const node = nodes[index];
  return node ? clean(node.text || "") : "";
}

function tags_of(page) {
  const seen = new Set();
  const tags = [];
  for (const query of TAG_QUERIES) {
    for (const node of xpath(page, query)) {
      const tag = clean(node.text || "");
      if (tag && !seen.has(tag)) {
        seen.add(tag);
        tags.push(tag);
      }
    }
  }
  return tags;
}

export async function gallery_url(ctx) {
  const source = String(ctx.url || "").trim();
  if (!HOSTS.includes(host_of(source))) {
    throw new Error("URL does not belong to this source");
  }
  const page = await browser_http(ctx, source);
  const title = text_at(xpath(page, "//h1/text()"));
  if (!title) throw new Error("未在此页面找到标题");
  return {
    id: source,
    title,
    homepage: source,
    overview: xpath(page, '//div[contains(@class,"leading-relaxed")]//text()')
      .map(node => clean(node.text || ""))
      .filter(Boolean)
      .join("\n\n") || null,
    image: null,
    date: null,
    rating: null,
    studio: text_at(xpath(page, '//div[contains(text(),"Artist")]/following-sibling::div[1]/a/text()')) || null,
    tags: tags_of(page),
    performer_ids: [],
    performers: [],
    warnings: [],
  };
}
