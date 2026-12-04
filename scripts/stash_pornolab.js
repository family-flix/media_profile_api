// SPDX-License-Identifier: AGPL-3.0-only
// Adapted from stashapp/CommunityScrapers scrapers/PornoLab/pornolab.yml and
// scrapers/PornoLab/pornolab.py.
// Upstream commit: 1564334cf827c97e9d5c0a247823b6eedac444ca.
//   pornolab.yml sha256: 0173efc63956248ab8e26cb25afbf72539207f44335c90ee52e9295bed1c68ce
//   pornolab.py  sha256: 464dbb8a298cf96617e35735b5b81846223b77fff7238427c750a2853060b16a
// Modified: native QuickJS port of the `sceneByURL` operation only.
//  - The Python `sceneByFragment` handler requires a `urls` entry in the
//    fragment payload; this service's fragment input has no URLs, so fragment
//    scraping is not migrated (it would always fail upstream too).
//  - `groupByURL` is a group resource, which this service does not model.
//  - The bs4 sibling walk is reimplemented with scoped XPath
//    (`following-sibling::node()`) plus a JS concat/stop-at-boundary step.
//    Inline elements contribute their string value; boundary detection for
//    nested boundary markers inside inline elements is not reproduced.
//  - Performer aliases / gender and the "Подсайт и сайт" urls have no field on
//    the scene models, so they are dropped.
import { absolute, clean, http, item, xpath } from "@media/core";

export const manifest = {
  id: "stash_pornolab", name: "PornoLab", version: "1.0.0",
  category: "adult",
  domains: ["pornolab.net", "www.pornolab.net"],
  default_enabled: false,
  capabilities: { media: ["url"] },
};

const USER_AGENT = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/125.0.0.0 Safari/537.36";
const TITLE_LABEL = "Название ролика";

function class_token(name) {
  return `contains(concat(" ", normalize-space(@class), " "), " ${name} ")`;
}
const POST_B = `span[${class_token("post-b")}]`;

function host_of(url) {
  const match = /^https?:\/\/([^/]+)/i.exec(String(url || ""));
  return match ? match[1].toLowerCase() : "";
}
function origin_of(url) {
  const match = /^(https?:\/\/[^/]+)/i.exec(String(url || ""));
  return match ? match[1] : "";
}
function class_list(node) {
  return String(node?.attrs?.class || "").split(/\s+/).filter(Boolean);
}

// Concatenate a following-sibling node list the way bs4's get_field_text does:
// seed with the immediate next node, then append following *element* siblings
// until a `post-b` / `post-br` span boundary. Fall back to the 2nd / 3rd node
// when the label ends without a colon (typical `<br>`-separated values).
function extract_from_siblings(siblings, label) {
  let value = siblings.length ? (siblings[0].text ?? "") : "";
  for (const sibling of siblings) {
    if (sibling.kind !== "element") continue;
    if (sibling.name === "span") {
      const classes = class_list(sibling);
      if (classes.includes("post-b") || classes.includes("post-br")) break;
    }
    value += sibling.text ?? "";
  }
  value = String(value).trim();
  if (value.length > 1 && value[0] === ":") return value.slice(1).trim();
  if (value && label.endsWith(":")) return value;
  if (siblings.length >= 2) {
    const second = String(siblings[1].text ?? "").trim();
    if (second && second !== ":") return second;
    if (siblings.length >= 3) {
      const third = String(siblings[2].text ?? "").trim();
      if (third) return third;
    }
  }
  return "";
}

// Resolve the first field labelled by any of `titles`, returning its value.
function field_value(dataHtml, titles) {
  for (const title of titles) {
    const selector = `//${POST_B}[.="${title}" or .="${title}:"]`;
    const labels = xpath(dataHtml, selector);
    if (!labels.length) continue;
    const siblings = xpath(dataHtml, selector + "/following-sibling::node()");
    const value = extract_from_siblings(siblings, labels[0].text);
    if (value) return value;
  }
  return "";
}

function strip_title(raw) {
  return clean(String(raw || "").replace(/\[.*?\]/g, "").replace(/\(.*?\)/g, "").replace(/\/.*/, ""));
}

function get_title(pageHtml, dataHtml) {
  const fielded = field_value(dataHtml, [TITLE_LABEL]);
  if (fielded) {
    const title = strip_title(fielded);
    if (title) return title;
  }
  const aligns = xpath(dataHtml, `//div[${class_token("post-align")}]`);
  if (aligns.length) {
    const span = xpath(aligns[0], ".//span")[0];
    if (span) {
      const title = strip_title(String(span.text).split("\n")[0]);
      if (title) return title;
    }
  } else {
    const span = xpath(dataHtml, ".//span")[0];
    if (span) {
      const title = clean(String(span.text).replace(/\[.*?\]/g, "").replace(/\(.*?\)/g, ""));
      if (title) return title;
    }
  }
  const header = xpath(pageHtml, `//h1[${class_token("maintitle")}]`)[0];
  if (header) {
    const title = strip_title(header.text);
    if (title) return title;
  }
  return "";
}

function get_details(dataHtml) {
  const selector = `//${POST_B}[starts-with(., "Описание")]`;
  if (!xpath(dataHtml, selector).length) return "";
  let details = "";
  for (const node of xpath(dataHtml, selector + "/following-sibling::node()")) {
    if (node.kind === "element") {
      if (node.name === "span") {
        const classes = class_list(node);
        if (classes.includes("post-b") || classes.includes("post-br")) break;
      }
      details += node.text ?? "";
    } else if (node.kind === "text") {
      if (String(node.text).startsWith("Описание")) continue;
      details += node.text ?? "";
    }
  }
  details = clean(details);
  if (details.startsWith(":")) details = details.slice(1).trim();
  return details;
}

function get_image(dataHtml) {
  const node = xpath(dataHtml, `.//var[${class_token("postImg")}]`)[0];
  return node ? String(node.attrs?.title || "") : "";
}

function split_performers(text) {
  return String(text).split(/[,&](?=[^()]*(?:\(|$))/).map(part => part.trim()).filter(Boolean);
}

function performers_of(dataHtml) {
  const in_roles = field_value(dataHtml, ["В ролях"]);
  const actress = in_roles ? "" : field_value(dataHtml, ["Имя актрисы"]);
  const source = in_roles || actress;
  if (!source) return [];
  return split_performers(source)
    .map(part => part.replace(/\(.*?\)/g, "").trim())
    .filter(Boolean)
    .map((name, order) => ({ id: null, name, character: null, order, profile_path: null }));
}

function get_tags(dataHtml) {
  const tags = field_value(dataHtml, ["Жанр"]);
  if (!tags) return [];
  return tags.split(",").map(tag => tag.trim()).filter(Boolean).map(name => ({ id: null, name }));
}

export async function url(ctx) {
  if (host_of(ctx.url) !== "pornolab.net" && host_of(ctx.url) !== "www.pornolab.net") {
    throw new Error("不是受支持的站点");
  }
  const page = await http(ctx, ctx.url, { headers: { "User-Agent": USER_AGENT } });
  const dataNode = xpath(page, `//div[${class_token("post-user-message")}]`)[0];
  if (!dataNode) throw new Error("此页面不是有效的 PornoLab 帖子页面");

  // Remove spoilers and horizontal rules, matching the upstream parse.
  let dataHtml = dataNode.html || "";
  for (const spoiler of xpath(dataHtml, `//div[${class_token("sp-wrap")}]`)) {
    if (spoiler.html) dataHtml = dataHtml.replace(spoiler.html, "");
  }
  for (const rule of xpath(dataHtml, `//span[${class_token("post-hr")}]`)) {
    if (rule.html) dataHtml = dataHtml.replace(rule.html, "");
  }

  const title = get_title(page, dataHtml);
  if (!title) throw new Error("未在此页面找到场景标题");

  const studio = field_value(dataHtml, ["Студия"]);
  const code = field_value(dataHtml, ["Студийный код фильма"]);
  const director = field_value(dataHtml, ["Режиссер"]);
  const details = get_details(dataHtml);
  const tags = get_tags(dataHtml);
  const cast = performers_of(dataHtml);
  const poster = absolute(get_image(dataHtml), origin_of(ctx.url));
  const crew = director
    ? [{ id: null, name: director, job: "Director", department: "Directing", profile_path: null }]
    : [];

  return item(code || ctx.url, title, ctx.url, {
    media_type: "video",
    catalog_number: code || null,
    overview: details || null,
    poster_path: poster || null,
    genres: tags,
    production_companies: studio ? [{ id: null, name: studio, logo_path: null, origin_country: null }] : [],
    credits: { cast, crew },
  });
}
