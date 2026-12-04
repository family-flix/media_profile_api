// SPDX-License-Identifier: AGPL-3.0-only
// Adapted from stashapp/CommunityScrapers scrapers/PremiumBukkake/PremiumBukkake.py and PremiumBukkake.yml.
// Upstream commit: 1564334cf827c97e9d5c0a247823b6eedac444ca.
// Upstream sha256: PremiumBukkake.py 053516d029e76db6ba5522a9e26c7460b70c809d77564caa5aaa9142903cf307,
//                 PremiumBukkake.yml b083765b4d6b73922816be242ff9df4a0b24ed82090260f3ea3252afcb64a320.
// Modified: native QuickJS port of the tour-page scraper plus the free-site
// JSON-LD fallback. Any of the tour/members/free scene URLs is accepted and the
// three sibling URLs are derived from it.
// Notes (limitations):
//   - The tour `Pornstars:` performers are reduced to cast names; the upstream
//     per-performer bio fetch (height/measurements/details/images) has no field
//     in the scene media model, so those pages are not fetched.
//   - A paywalled/missing tour page is tolerated; if the free JSON-LD also lacks a
//     title the scene cannot be represented and an error is raised.
import { absolute, clean, http, item, parse_date, xpath, xpath_text } from "@media/core";

const BASE = "https://premiumbukkake.com";
const HOSTS = ["premiumbukkake.com", "www.premiumbukkake.com", "members.premiumbukkake.com", "free.premiumbukkake.com"];
const UA = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/127.0.0.0 Safari/537.36";

export const manifest = {
  id: "stash_premiumbukkake", name: "PremiumBukkake", version: "1.0.0",
  category: "adult", default_enabled: false,
  domains: HOSTS,
  capabilities: { media: ["url"] },
};

function host_of(url) {
  const match = /^[A-Za-z][A-Za-z0-9+.-]*:\/\/([^/?#]+)/.exec(String(url));
  return match ? match[1].toLowerCase().replace(/:\d+$/, "") : "";
}

function safe_date(value) {
  if (value == null) return null;
  const match = /^(\d{4}-\d{2}-\d{2})/.exec(String(value));
  return match ? match[1] : null;
}

function parse_posted(value) {
  try {
    return parse_date(value, "January 2, 2006");
  } catch {
    return null;
  }
}

function clean_description(description) {
  return String(description)
    .split("\n")
    .map(line => clean(line))
    .join("\n")
    .trim();
}

function site_urls(url) {
  const text = String(url);
  const match = text.includes("members.premiumbukkake.com")
    ? /\/([^/]+)_vids\.html/.exec(text)
    : /\/([^/]+)\.html/.exec(text);
  if (!match) return null;
  const page = match[1];
  const free_page = page.replace(/-(first|second)-camera/gi, "");
  return [
    `${BASE}/tour2/updates/${page}.html`,
    `https://members.premiumbukkake.com/scenes/${page}_vids.html`,
    `https://free.premiumbukkake.com/updates/${free_page}.html`,
  ];
}

function fetch_page(ctx, url) {
  return http(ctx, url, { include_headers: true, allow_not_found: true, headers: { "User-Agent": UA } })
    .then(response => (response && response.status === 200 ? response.text : null))
    .catch(() => null);
}

function info_row(section, label) {
  for (const row of xpath(section, './/div[@class="slide_info_row"]')) {
    if (clean(row.text || "").includes(label)) return row;
  }
  return null;
}

function parse_json_lenient(text) {
  try {
    return JSON.parse(text);
  } catch {
    try {
      return JSON.parse(String(text).replace(/[\u0000-\u001F\u007F]/g, " "));
    } catch {
      return null;
    }
  }
}

async function free_scene(ctx, free_url) {
  const page = await fetch_page(ctx, free_url);
  if (!page) return null;
  const scripts = xpath(page, '//script[@type="application/ld+json"]/text()');
  if (!scripts.length) return null;
  const parsed = parse_json_lenient(scripts[0].text || "");
  return parsed && typeof parsed === "object" && !Array.isArray(parsed) ? parsed : null;
}

async function scene_from_url(ctx, url) {
  const urls = site_urls(url);
  if (!urls) throw new Error("无法从链接识别场景");
  const [tour_url, members_url, free_url] = urls;
  const scene = { urls: [tour_url, members_url] };

  const page = await fetch_page(ctx, tour_url);
  if (page) {
    const sections = xpath(page, '//div[@class="section tour"]');
    if (sections.length) {
      const section = sections[0];
      const title = xpath_text(section, './/h2[contains(@class,"slide_title")]');
      if (title) scene.title = title;
      const details = xpath_text(section, './/p[contains(@class,"slide_text")]');
      if (details) scene.details = details;
      const avatar = xpath_text(section, './/div[contains(@class,"slide_avatar")]//img/@data-src');
      if (avatar) {
        const folder = avatar.slice(0, avatar.lastIndexOf("/"));
        scene.image = absolute(`${folder}/0.jpg`, BASE);
        const code = /PB_\d+/.exec(folder);
        if (code) scene.code = code[0];
      }
      const posted = info_row(section, "Posted");
      if (posted) {
        const date = parse_posted(clean(posted.text).replace(/^Posted /, ""));
        if (date) scene.date = date;
      }
      const categories = info_row(section, "Categories:");
      if (categories) {
        const tags = xpath(categories, ".//a").map(anchor => clean(anchor.text)).filter(Boolean);
        if (tags.length) scene.tags = tags;
      }
      const pornstars = info_row(section, "Pornstars:");
      if (pornstars) {
        const performers = xpath(pornstars, ".//a").map(anchor => clean(anchor.text)).filter(Boolean);
        if (performers.length) scene.performers = performers;
      }
    }
  }

  const ld = await free_scene(ctx, free_url);
  if (ld) {
    scene.urls.push(free_url);
    const description = ld.description;
    if (typeof description === "string" && description) scene.details = clean_description(description);
    if (!scene.date && ld.uploadDate) {
      const date = safe_date(ld.uploadDate);
      if (date) scene.date = date;
    }
    if (!scene.image && ld.thumbnailUrl) scene.image = absolute(String(ld.thumbnailUrl), BASE);
    const actor = typeof ld.actor === "string" ? ld.actor : "";
    const parts = actor.split(",").map(name => name.trim());
    const scene_type = parts.length ? parts.pop() : "";
    const names = parts.filter(Boolean);
    if ((!scene.performers || !scene.performers.length) && names.length) scene.performers = names;
    if ((!scene.tags || !scene.tags.length) && scene_type) scene.tags = [scene_type];
  }

  if (!scene.title) throw new Error("未找到标题");

  const homepage = scene.urls[0];
  return item(scene.code || homepage, scene.title, homepage, {
    media_type: "video",
    catalog_number: scene.code || null,
    overview: scene.details || null,
    release_date: scene.date || null,
    poster_path: scene.image || null,
    genres: (scene.tags || []).map(name => ({ id: null, name })),
    production_companies: [{ id: null, name: "Premium Bukkake", logo_path: null, origin_country: null }],
    credits: {
      cast: (scene.performers || []).map((name, order) => ({ id: null, name, character: null, order, profile_path: null })),
      crew: [],
    },
  });
}

export async function url(ctx) {
  const source = String(ctx.url || "");
  if (!HOSTS.includes(host_of(source))) throw new Error("不是受支持的站点");
  return scene_from_url(ctx, source);
}
