import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import * as yaml from "js-yaml";

// Contract source. Run `npm run generate --prefix tools/openapi` after changes;
// validation checks route coverage and serialized Rust model fields as well.
const root = new URL("../../", import.meta.url);
const ref = name => ({ $ref: `#/components/schemas/${name}` });
const array = items => ({ type: "array", items: typeof items === "string" ? ref(items) : items });
const string = { type: "string" };
const boolean = { type: "boolean" };
const integer = { type: "integer", minimum: 0 };
const number = { type: "number" };
const nullable = schema => ({ ...schema, nullable: true });
const strings = array(string);
const map = { type: "object", additionalProperties: string };
const only_null = { type: "string", nullable: true, enum: [null] };
const object = (properties, required = Object.keys(properties)) => ({ type: "object", properties, ...(required.length ? { required } : {}) });
const combine = (...schemas) => ({ allOf: schemas.map(s => typeof s === "string" ? ref(s) : s) });
const envelope = data => object({ code: { type: "integer", enum: [0] }, msg: string, data });
const schemas = {};

schemas.Common = object({
  id: { ...string, description: "来源记录 ID，作为字符串原样传递；与 source 一起标识记录。" },
  source: string, adult: boolean, homepage: { ...string, format: "uri" },
  overview: nullable(string), poster_path: nullable(string), backdrop_path: nullable(string),
  original_language: nullable(string), genre_ids: array(integer), popularity: nullable(number),
  vote_average: { ...nullable(number), minimum: 0, maximum: 10 }, vote_count: nullable(integer), year: nullable(integer),
});
schemas.MovieSummary = combine("Common", object({
  media_type: { type: "string", enum: ["movie", "video", "music", "book"] },
  title: string, original_title: nullable(string), release_date: nullable({ ...string, format: "date" }), catalog_number: nullable(string),
}));
schemas.TvSummary = combine("Common", object({
  media_type: { type: "string", enum: ["tv"] }, name: string, original_name: nullable(string),
  first_air_date: nullable({ ...string, format: "date" }), origin_country: strings,
}));
schemas.MediaSummary = { oneOf: [ref("MovieSummary"), ref("TvSummary")] };
schemas.Genre = object({ id: nullable(integer), name: string });
schemas.Cast = object({ id: nullable(string), name: string, character: nullable(string), order: nullable(integer), profile_path: nullable(string) });
schemas.Crew = object({ id: nullable(string), name: string, job: nullable(string), department: nullable(string), profile_path: nullable(string) });
schemas.Credits = object({ cast: array("Cast"), crew: array("Crew") });
schemas.ProductionCompany = object({ id: nullable(string), name: string, logo_path: nullable(string), origin_country: nullable(string) });
schemas.DetailFields = object({ genres: array("Genre"), credits: ref("Credits"), production_companies: array("ProductionCompany"), status: nullable(string), warnings: strings });
schemas.MovieDetails = combine("MovieSummary", "DetailFields", object({ runtime: { ...nullable(integer), description: "时长，单位分钟。" } }));
schemas.Episode = object({
  id: string, name: string, homepage: string, episode_number: integer, season_number: nullable(integer),
  overview: nullable(string), air_date: nullable({ ...string, format: "date" }), still_path: nullable(string),
  runtime: nullable(integer), vote_average: nullable(number), vote_count: nullable(integer),
});
schemas.Season = object({
  id: nullable(string), name: nullable(string), season_number: nullable(integer), overview: nullable(string),
  air_date: nullable({ ...string, format: "date" }), poster_path: nullable(string), episode_count: nullable(integer), episodes: array("Episode"),
});
schemas.TvDetails = combine("TvSummary", "DetailFields", object({ number_of_seasons: nullable(integer), number_of_episodes: nullable(integer), seasons: array("Season") }));
schemas.MediaDetails = { oneOf: [ref("MovieDetails"), ref("TvDetails")] };
schemas.PerformerSummary = object({
  id: string, source: string, adult: boolean, name: string, disambiguation: nullable(string), aliases: strings, urls: strings,
  image: nullable(string), gender: nullable(string), birth_date: nullable(string), death_date: nullable(string),
  ethnicity: nullable(string), country: nullable(string), eye_color: nullable(string), hair_color: nullable(string),
  height: nullable(integer), weight: nullable(integer), measurements: nullable(string), tattoos: nullable(string), piercings: nullable(string), overview: nullable(string),
});
schemas.PerformerDetails = combine("PerformerSummary", object({ works: array("MediaSummary"), warnings: strings }));
schemas.PerformerLink = object({ id: nullable(string), name: nullable(string), image: nullable(string) });
const gallery_properties = {
  id: string, source: string, adult: boolean, title: nullable(string), homepage: nullable(string), overview: nullable(string),
  image: nullable(string), date: nullable(string), rating: nullable(number), studio: nullable(string), tags: strings, performer_ids: strings,
};
schemas.GallerySummary = object(gallery_properties);
schemas.ImageSummary = object({ ...gallery_properties, catalog_number: nullable(string) });
for (const resource of ["Gallery", "Image"]) {
  schemas[`${resource}Details`] = combine(`${resource}Summary`, object({ performers: array("PerformerLink"), warnings: strings }));
}
schemas.SourceStatus = object({ source: string, version: string, weight: { type: "integer" }, elapsed_ms: integer, count: integer, error: nullable(string) });
for (const resource of ["Media", "Performer"]) {
  schemas[`${resource}SearchData`] = object({
    page: { ...integer, minimum: 1, maximum: 50 }, returned_results: integer, results: array(`${resource}Summary`),
    total_results: { ...only_null, description: "未收集可合并的完整总量，固定为 null。" }, total_pages: only_null,
    sources: array("SourceStatus"), script_errors: map,
  });
  schemas[`${resource}SearchResponse`] = envelope(ref(`${resource}SearchData`));
  schemas[`${resource}SearchFailed`] = object({ code: { type: "integer", enum: [1002] }, msg: string, data: ref(`${resource}SearchData`) });
}
for (const resource of ["Media", "Performer", "Gallery", "Image"]) {
  schemas[`${resource}DetailsResponse`] = envelope(ref(`${resource}Details`));
}
schemas.PerformerWorksData = object({
  page: { ...integer, minimum: 1, maximum: 50 }, returned_results: integer, results: array("MediaSummary"),
  total_results: only_null, total_pages: only_null, source: string, source_version: string, elapsed_ms: integer,
});
schemas.PerformerWorksResponse = envelope(ref("PerformerWorksData"));
schemas.WsSource = combine("SourceStatus", object({ type: { type: "string", enum: ["source"] }, results: array("MediaSummary") }));
schemas.WsDone = object({
  type: { type: "string", enum: ["done"] }, page: integer, returned_results: integer, results: array("MediaSummary"),
  sources: array("SourceStatus"), script_errors: map, all_failed: boolean,
});
schemas.SearchFrame = { oneOf: [ref("WsSource"), ref("WsDone")] };
const capabilities = Object.fromEntries(["media", "performer", "gallery", "image"].map(resource => [resource, {
  ...strings, minItems: 1, uniqueItems: true,
  items: { type: "string", enum: resource === "performer" ? ["search", "details", "url", "fragment", "works"] : ["media"].includes(resource) ? ["search", "details", "url", "fragment"] : ["details", "url", "fragment"] },
}]));
schemas.Manifest = object({
  id: { ...string, pattern: "^[a-z0-9_-]{1,64}$" }, name: string, version: string,
  category: { type: "string", enum: ["video", "adult", "short-drama"] }, domains: { ...strings, minItems: 1, maxItems: 256 },
  weight: { type: "integer", default: 50 }, default_enabled: { ...boolean, default: true },
  config_schema: { type: "object", additionalProperties: true, description: "脚本声明的配置 JSON Schema，仅声明，无实际密钥值；未声明时省略。" },
  capabilities: { type: "object", properties: capabilities, additionalProperties: false, minProperties: 1 },
}, ["id", "name", "version", "category", "domains", "weight", "default_enabled"]);
schemas.ManifestResponse = envelope(ref("Manifest"));
schemas.ScriptsResponse = envelope(object({ list: array("Manifest"), errors: map }));
schemas.HealthResponse = envelope(object({ site: { type: "string", enum: ["media_profile_api"] }, scripts: integer, errors: map }));
schemas.Error = object({ code: { type: "integer" }, msg: string, data: only_null });
schemas.FragmentBody = object({
  source: { ...string, pattern: "^[a-z0-9_-]{1,64}$" },
  ...Object.fromEntries(["title", "catalog_number", "filename", "fingerprint"].map(key => [key, { ...nullable(string), maxLength: 4096 }])),
}, ["source"]);
schemas.FragmentBody.anyOf = ["title", "catalog_number", "filename", "fingerprint"].map(key => ({ required: [key], properties: { [key]: { type: "string", pattern: "\\S" } } }));
schemas.InstallBody = object({ source: { ...string, minLength: 1, maxLength: 524288, description: "完整 JavaScript ES 模块，文件与 manifest.id 一致；限制按 UTF-8 字节计。" } });
schemas.RemovedResponse = envelope(object({ removed: { type: "boolean", enum: [true] } }));
schemas.ClearanceBody = object({ source: string, url: { ...string, format: "uri", pattern: "^https://" } });
schemas.ClearanceResponse = envelope(object({ source: string, host: string, user_agent: string, cookie_count: integer }));
schemas.BrowserInfoResponse = envelope(object({ backend: { type: "string", enum: ["sandbrowser", "direct"] }, version: nullable(string), target_count: integer }));
schemas.BrowserRestartResponse = envelope({ type: "object", additionalProperties: true, description: "sandbox 原始重启响应；通常包含其 code/message/data 包装。" });

const parameters = {
  Keyword: { name: "keyword", in: "query", description: "搜索词，去除首尾空白后 1–80 字，无控制字符。与 q 至少提供一个；两者同时提供会被拒绝。", schema: { type: "string", minLength: 1, maxLength: 80 }, example: "三体" },
  KeywordAlias: { name: "q", in: "query", description: "keyword 的别名，不要同时提供。", schema: string },
  Sources: { name: "sources", in: "query", description: "逗号分隔的来源 ID；省略时聚合默认启用的来源，受成人过滤及 SEARCH_MAX_SOURCES 限制。显式指定时按来源 ID 顺序合并，不按名称评分重排。与 source/platform 不要同时提供。", schema: string },
  SearchSource: { name: "source", in: "query", description: "sources 的别名，可为逗号分隔 ID。", schema: string },
  SearchPlatform: { name: "platform", in: "query", description: "sources 的别名。", schema: string },
  Page: { name: "page", in: "query", schema: { type: "integer", minimum: 1, maximum: 50, default: 1 } },
  IncludeAdult: { name: "include_adult", in: "query", description: "聚合时包含成人来源，并传入来源脚本；显式指定成人来源时可不设置此参数。", schema: { type: "boolean", default: false } },
  Language: { name: "language", in: "query", description: "显示名称语言（BCP-47 风格，默认 en-US），也接受 lang。会传入来源脚本；同时提供日文与英文标题的来源（如 r18dev）按此返回单一结果的名称，原名始终保留在 original_title/original_name。", schema: { type: "string", maxLength: 32, default: "en-US" }, example: "ja-JP" },
  Source: { name: "source", in: "query", description: "来源 ID，与 platform 至少提供一个。", schema: { type: "string", pattern: "^[a-z0-9_-]{1,64}$" } },
  Platform: { name: "platform", in: "query", description: "source 的别名，不要同时提供。", schema: string },
  Id: { name: "id", in: "query", required: true, description: "原样使用搜索结果中的 id；最长 2048 UTF-8 字节。", schema: { type: "string", minLength: 1, maxLength: 2048 } },
  Url: { name: "url", in: "query", required: true, description: "该来源声明的精确域名上的绝对 HTTPS URL，无用户名密码；最长 2048 UTF-8 字节。", schema: { type: "string", format: "uri", pattern: "^https://", maxLength: 2048 } },
  ScriptId: { name: "id", in: "path", required: true, schema: { type: "string", pattern: "^[a-z0-9_-]{1,64}$" } },
  FileId: { name: "file", in: "path", required: true, description: "本地图片缓存文件名（源 URL 的确定性哈希加扩展名）。", schema: { type: "string", pattern: "^[a-f0-9]+\\.[a-z0-9]+$" } },
};
const parameter = name => ({ $ref: `#/components/parameters/${name}` });
const search_parameters = ["Keyword", "KeywordAlias", "Sources", "SearchSource", "SearchPlatform", "Page", "IncludeAdult", "Language"].map(parameter);
const detail_parameters = ["Source", "Platform", "Id"].map(parameter);
const url_parameters = ["Source", "Platform", "Url"].map(parameter);
const response = (description, schema) => ({ description, content: { "application/json": { schema: typeof schema === "string" ? ref(schema) : schema } } });
const error = description => ({ description, content: { "application/json": { schema: ref("Error") }, "text/plain": { schema: string } } });
const errors = codes => Object.fromEntries(codes.map(code => [code, error({ 400: "参数或来源能力不合法；框架查询提取错误可能为纯文本。", 401: "ADMIN_TOKEN 缺失或不匹配。", 404: "来源或脚本不存在。", 413: "请求体超过 1 MiB。", 415: "请求体 Content-Type 必须为 application/json。", 422: "JSON 结构或字段类型错误，框架返回纯文本。", 500: "内部或脚本目录错误。", 502: "上游请求、浏览器或脚本执行失败。", 503: "无匹配来源、聚合预算超限，或管理/浏览器功能未配置。" }[code])]));
const body = name => ({ required: true, content: { "application/json": { schema: ref(name) } } });
const paths = {};
function add(path, method, operation, alias = true) {
  paths[path] ??= {};
  paths[path][method] = { security: [], ...operation };
  if (alias) {
    const alias_path = `/api/v1${path}`;
    paths[alias_path] ??= {};
    paths[alias_path][method] = { ...paths[path][method], operationId: `${operation.operationId}V1`, "x-alias-of": path };
  }
}
add("/health", "get", { operationId: "getHealth", tags: ["服务"], summary: "服务健康与脚本加载状态", responses: { 200: response("成功；errors 非空表示部分脚本加载失败。", "HealthResponse"), ...errors([500]) } }, false);
paths["/api/ping"] = { get: { ...paths["/health"].get, operationId: "ping", "x-alias-of": "/health" } };
add("/scripts", "get", { operationId: "listScripts", tags: ["来源脚本"], summary: "列出来源、能力和配置声明", description: "不返回脚本源码或实际配置密钥。", responses: { 200: response("脚本列表与加载错误。", "ScriptsResponse"), ...errors([500]) } }, false);
for (const [resource, type, label] of [["media", "Media", "媒体"], ["performer", "Performer", "演员"], ["gallery", "Gallery", "图库"], ["image", "Image", "图片"]]) {
  const prefix = resource === "media" ? "" : `/${resource}`;
  if (["media", "performer"].includes(resource)) {
    add(`${prefix}/search`, "get", { operationId: `search${type}`, tags: [label], summary: `聚合搜索${label}`,
      description: "keyword 或 q 必须提供一个。合法空结果算成功；部分来源失败仍返回 200，错误保留在 sources[].error；全部来源失败为 502/code=1002 并保留搜索 data。未指定来源时按名称匹配、权重排序，不跨站去重。总量字段固定为 null。",
      parameters: search_parameters, responses: { 200: response("搜索结果。", `${type}SearchResponse`), ...errors([400, 500, 503]), 502: response("全部来源失败，保留各来源错误。", `${type}SearchFailed`) } });
  }
  for (const [suffix, op, summary, params, request_body] of [
    ["/details", `get${type}Details`, `按 ID 查询${label}详情`, detail_parameters],
    ["/details/url", `get${type}ByUrl`, `按来源链接查询${label}`, url_parameters],
    ["/fragment", `match${type}Fragment`, `按片段匹配${label}`, undefined, body("FragmentBody")],
  ]) {
    add(`${prefix}${suffix}`, request_body ? "post" : "get", {
      operationId: op, tags: [label], summary,
      description: request_body ? "来源必须声明 fragment 能力；title、catalog_number、filename、fingerprint 至少一项去空白后非空，各项最多 4096 字且无控制字符。" : `来源必须声明 ${suffix.endsWith("/url") ? "url" : "details"} 能力。source 或 platform 至少提供一个。`,
      ...(params ? { parameters: params } : { requestBody: request_body }),
      responses: { 200: response("详情。未知标量为 null，未知列表为空数组。", `${type}DetailsResponse`), ...errors(request_body ? [400, 404, 413, 415, 422, 500, 502] : [400, 404, 500, 502]) },
    });
  }
}
add("/performer/works", "get", {
  operationId: "listPerformerWorks", tags: ["演员"], summary: "分页列出演员关联作品",
  description: "来源必须声明 performer.works 能力；source 或 platform 至少提供一个。page 为 1–50，每页条数由来源决定（r18dev 每页 20 条、按发行日期倒序）。",
  parameters: ["Source", "Platform", "Id", "Page"].map(parameter),
  responses: { 200: response("关联作品（媒体摘要）列表。", "PerformerWorksResponse"), ...errors([400, 404, 500, 502]) },
});
add("/images/{file}", "get", {
  operationId: "getCachedImage", tags: ["服务"], summary: "读取详情图片本地缓存",
  description: "配置 image_cache_dir 后，详情接口下载的图片以源 URL 的确定性哈希文件名缓存于此；未配置或文件不存在返回 404。",
  parameters: [parameter("FileId")],
  responses: { 200: { description: "缓存的图片字节，Content-Type 为图片原始类型。", content: { "application/octet-stream": { schema: { type: "string", format: "binary" } } } }, 404: { description: "缓存未启用或文件不存在。" } },
}, false);
add("/ws/search", "get", {
  operationId: "streamMediaSearch", tags: ["实时搜索"], summary: "WebSocket 实时媒体搜索",
  description: "需 WebSocket 客户端，Swagger UI 的 HTTP Execute 无法完成会话。连接参数与 /search 相同，先校验后升级；每个来源完成推送 source 帧（失败时 error 非空、results 为空），最终推送 done 帧并关闭。done.results 排序与同步搜索一致，all_failed 表示全部来源失败。消息结构见 SearchFrame。",
  parameters: search_parameters, responses: { 101: { description: "WebSocket 升级，之后交换 JSON 文本帧。" }, ...errors([400, 500, 503]) },
  "x-protocol": "websocket", "x-messages": { source: ref("WsSource"), done: ref("WsDone") },
});
const admin_security = [{ AdminBearer: [] }];
add("/scripts/{id}", "put", { operationId: "installScript", tags: ["来源脚本"], summary: "安装或覆盖升级脚本", description: "需 ADMIN_TOKEN；未配置时 503。最多 512 KiB UTF-8 源码；语法、导出、manifest 和配置声明校验通过后原子替换，失败保留旧版。不会验证上游在线可用性。", security: admin_security, parameters: [parameter("ScriptId")], requestBody: body("InstallBody"), responses: { 200: response("已安装的 manifest。", "ManifestResponse"), ...errors([400, 401, 413, 415, 422, 500, 503]) } }, false);
add("/scripts/{id}", "delete", { operationId: "removeScript", tags: ["来源脚本"], summary: "删除来源脚本", security: admin_security, parameters: [parameter("ScriptId")], responses: { 200: response("已删除。", "RemovedResponse"), ...errors([400, 401, 404, 500, 503]) } }, false);
add("/admin/clearance", "post", { operationId: "refreshClearance", tags: ["浏览器管理"], summary: "求解并缓存来源的 Cloudflare 凭证", description: "需 ADMIN_TOKEN 和 SANDBROWSER 配置；驱动真实浏览器，最多约 120 秒，独立于脚本预算。HTTPS URL 必须匹配来源域名（支持通配）。凭证用于后续普通 HTTP 请求重放；JAVLibrary 已直接走持久 sandbox 会话。", security: admin_security, requestBody: body("ClearanceBody"), responses: { 200: response("凭证摘要，不返回 Cookie 值。", "ClearanceResponse"), ...errors([400, 401, 404, 413, 415, 422, 500, 502, 503]) } });
add("/admin/browser", "get", { operationId: "getBrowserInfo", tags: ["浏览器管理"], summary: "查询 CDP 浏览器信息", description: "需 ADMIN_TOKEN；连接真实 CDP 端点读取版本及页面数量。", security: admin_security, responses: { 200: response("浏览器信息。", "BrowserInfoResponse"), ...errors([401, 500, 502, 503]) } });
add("/admin/browser/restart", "post", { operationId: "restartBrowser", tags: ["浏览器管理"], summary: "重启 sandbox 浏览器", description: "需 ADMIN_TOKEN；仅 sandbrowser 后端支持，直连 CDP 返回 400。会中断该实例的页面操作。无需 JSON 请求体。", security: admin_security, responses: { 200: response("sandbox 的原始重启结果。", "BrowserRestartResponse"), ...errors([400, 401, 500, 502, 503]) } });

for (const [path, operation_id] of [["/search", "searchMediaApi"], ["/details", "getMediaDetailsApi"]]) {
  paths[`/api${path}`] = { get: { ...paths[path].get, operationId: operation_id, "x-alias-of": path } };
}

const version = /\[package\][\s\S]*?\nversion\s*=\s*"([^"]+)"/.exec(readFileSync(new URL("Cargo.toml", root), "utf8"))[1];
const api = {
  openapi: "3.0.3",
  info: { title: "Media Profile API", version, description: "多来源媒体资料聚合 API。普通接口无需鉴权，管理接口使用 ADMIN_TOKEN Bearer；未配置管理令牌时管理功能返回 503。成功响应为 {code:0,msg,data}；业务错误为 {code,msg,data:null}，全部来源搜索失败例外为 code=1002 并保留搜索 data。框架提取错误可能为纯文本（400/413/415/422）。这是端口 3201 的媒体服务文档，外部 sandbox/browser-go 的端口 8000 API 独立提供文档。" },
  servers: [{ url: "/", description: "当前部署，同源请求" }],
  tags: ["服务", "媒体", "演员", "图库", "图片", "实时搜索", "来源脚本", "浏览器管理"].map(name => ({ name })),
  paths,
  components: { securitySchemes: { AdminBearer: { type: "http", scheme: "bearer", description: "填写本项目 ADMIN_TOKEN，省略 Bearer 前缀。与 sandbox 管理令牌独立。" } }, parameters, schemas },
};
const artifacts = [
  ["docs/openapi.json", JSON.stringify(api, null, 2) + "\n"],
  ["docs/openapi.yaml", yaml.dump(api, { noRefs: true, lineWidth: 120, sortKeys: false })],
];
for (const [path, content] of artifacts) {
  const target = new URL(path, root);
  if (process.argv.includes("--check")) {
    if (readFileSync(target, "utf8") !== content) throw new Error(`${path} is stale; run npm run generate --prefix tools/openapi`);
  } else {
    writeFileSync(target, content);
    console.log(fileURLToPath(target));
  }
}
