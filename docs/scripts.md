# 编写媒体脚本

新建 `scripts/example.js`，文件名必须与 `manifest.id` 一致。ID 仅允许小写英文字母、数字、下划线、短横线，长度 1–64。每个脚本是独立 ES 模块，只能导入宿主提供的 `@media/core`，不能导入磁盘文件、Node.js 或远程模块。

```js
import { json, query, item, episode, tv_details, require_array } from "@media/core";

export const manifest = {
  id: "example",
  name: "Example",
  version: "1.0.0",
  category: "video",
  weight: 50,
  domains: ["example.com"],
};

export async function search(ctx) {
  const data = await json(ctx, "https://example.com/api/search?" + query({ q: ctx.keyword, page: ctx.page }));
  return require_array(data.items).map(row => item(row.id, row.title, row.url, {
    media_type: "tv",
    poster_path: row.cover || null,
    overview: row.description || null,
  }));
}

export async function details(ctx) {
  if (!/^[a-zA-Z0-9_-]{1,64}$/.test(ctx.id)) throw new Error("invalid media ID");
  const row = await json(ctx, "https://example.com/api/items/" + encodeURIComponent(ctx.id));
  const summary = item(row.id, row.title, row.url, { media_type: "tv", overview: row.description });
  const episodes = require_array(row.episodes).map((row, index) => episode(row.id, row.title, row.url, { episode_number: index + 1 }));
  return tv_details(summary, episodes);
}
```

此示例展示契约，`example.com` 不提供这些媒体 API；实际脚本需使用真实来源和对应响应字段。新增文件后用 `/scripts` 确认加载结果，再用 `/search?keyword=...&sources=example` 和 `/details?source=example&id=...` 验证。

## 声明脚本配置

与 FindRSS 相同，在模块顶层导出 `config_schema`。例如 TMDB：

```js
export const config_schema = {
  type: "object",
  additionalProperties: false,
  required: ["api_key"],
  properties: {
    api_key: {
      type: "string", title: "TMDB API Key", writeOnly: true,
      minLength: 1, maxLength: 256, pattern: "\\S",
    },
    language: {
      type: "string", title: "资料语言", default: "zh-CN",
      pattern: "^[a-z]{2}(?:-[A-Z]{2})?$",
    },
  },
};
```

服务在加载、安装和升级脚本时验证声明，在每次 search/details 执行前合并默认值、验证配置，然后传入 `ctx.config`。必填不代表安装前必须已有配置；未填写时该来源执行失败，其他来源独立执行。错误提示只包含字段路径和规则，不回显实际配置值。

实际值配置在 `config.json` 的 `script_config[来源ID]`；TMDB 也可用顶层 `tmdb_api_key`（会合并进 `script_config.tmdb.api_key`）。`GET /scripts` 的每个来源包含 `config_schema`，管理端可据此生成表单；接口不返回实际配置。`writeOnly` 是敏感输入提示，不是加密存储；不要把真实密钥写进脚本、default 或 examples。当前没有增加表单界面或配置写入 API。

支持 FindRSS 配置表单使用的 JSON Schema 子集：`object/array/string/number/integer/boolean`、`properties`、`required`、布尔 `additionalProperties`、`items`、标量 `enum`、`enumDescriptions`、`default`、`title/description/writeOnly`、`minLength/maxLength/pattern`、`minimum/maximum`、`minItems/maxItems`；`$schema/$id` 仅为元数据，不读取外部资源。不支持 `$ref`、oneOf、anyOf 等组合规则，遇到未支持关键字会拒绝加载。

根类型必须为 object，每个 object 必须声明 properties；数组必须声明 items。默认值和 enum 项本身也会校验。嵌套最多 8 层，配置应用默认值前后均不得超过 32 KiB UTF-8。只为缺失字段填默认值，显式的 false、0 和空数组会保留；嵌套默认值适用于已有对象，或带对象 default 的字段，不会凭空创建没有默认值的可选对象。未导出 schema 的旧脚本只能接收空配置。

普通站点脚本复用核心模块的 Cookie 声明：

```js
export { cookie_config_schema as config_schema } from "@media/core";
```

## 输入和输出

`manifest` 必须包含 `id`、`name`、`version`、`category`、`domains`，可选 `weight` 为整数，默认 50；分类只允许 `video`、`short-drama`、`adult`，域名为精确小写主机名，不能使用通配符或 IP。

可选 `default_enabled`（布尔，默认 `true`）决定来源是否进入未指定来源的聚合搜索。批量导入或尚未验收的来源应显式声明 `default_enabled: false`；显式传入 `sources=...` 时仍可调用它们，便于安装后单独验证。`default_enabled` 只影响聚合范围，不影响脚本加载。

可选 `capabilities` 声明来源真实支持的操作，按资源类型分组：

```js
export const manifest = {
  id: "stash_example", name: "Example", version: "1.0.0",
  category: "adult", domains: ["example.com"], default_enabled: false,
  capabilities: {
    media: ["search", "details", "url", "fragment"],
    performer: ["search", "url"],
  },
};
```

资源类型只允许 `media`、`performer`、`gallery`、`image`。`media` 支持 `search`、`details`、`url`、`fragment`；`performer` 支持 `search`、`details`、`url`、`fragment` 以及 `works`（分页作品列表）；`gallery`、`image` 支持 `details`、`url`、`fragment`。未知资源、未知操作、空列表和重复操作会导致加载失败。未声明 `capabilities` 的旧脚本按 `media: ["search", "details"]` 处理。

| 能力 | 导出函数 | 输入 |
| --- | --- | --- |
| `media.search` | `search(ctx)` | `{keyword, page, include_adult, config}` |
| `media.details` | `details(ctx)` | `{id, config}` |
| `media.url` | `url(ctx)` | `{url, config}` |
| `media.fragment` | `fragment(ctx)` | `{title?, catalog_number?, filename?, fingerprint?, config}` |
| `performer.search` | `performer_search(ctx)` | 同 `search` |
| `performer.details` | `performer_details(ctx)` | 同 `details` |
| `performer.url` | `performer_url(ctx)` | 同 `url` |
| `performer.fragment` | `performer_fragment(ctx)` | 同 `fragment` |
| `performer.works` | `performer_works(ctx)` | `{id, page, config}`，返回媒体摘要数组 |
| `gallery.details` | `gallery_details(ctx)` | 同 `details` |
| `gallery.url` | `gallery_url(ctx)` | 同 `url` |
| `gallery.fragment` | `gallery_fragment(ctx)` | 同 `fragment` |
| `image.details` | `image_details(ctx)` | 同 `details` |
| `image.url` | `image_url(ctx)` | 同 `url` |
| `image.fragment` | `image_fragment(ctx)` | 同 `fragment` |

声明的每项能力都必须在模块中导出对应函数，加载和安装时校验；未声明但导出的函数不会被调用。`media`、`performer`、`gallery`、`image` 四种资源类型的输出已分别按各自模型反序列化、校验和序列化（见 [数据契约](schema.md)）；`gallery`、`image` 没有关键词搜索模型，声明 `search` 会在加载时被拒绝。未支持的操作在调用时返回明确的 unsupported 错误，不返回空列表。聚合搜索只调用声明了 `<resource>.search` 且 `default_enabled` 的来源；`gallery`/`image` 没有聚合搜索入口。显式 `sources` 调用未支持操作的来源会直接报错。

`/details/url?source=<id>&url=<url>` 执行 `media.url`，URL 必须是声明域名上的 HTTPS 绝对地址；`POST /fragment` 接收 `{source, title?, catalog_number?, filename?, fingerprint?}`，至少提供一项，执行 `media.fragment`。非影视资源使用同构路由：`/performer/search`、`/performer/details`、`/performer/details/url`、`POST /performer/fragment`、`/performer/works?source=<id>&id=<演员>&page=<n>`，以及 `/gallery/details`、`/gallery/details/url`、`POST /gallery/fragment`、`/image/details`、`/image/details/url`、`POST /image/fragment`；均提供 `/api/v1/...` 别名，查询参数与请求体同上，URL 入口同样只接受声明域名上的 HTTPS 绝对地址。缺少声明能力时返回 400，执行期上游失败仍返回 502。

`weight` 属于来源元数据，不属于 ctx.config。未指定来源的聚合搜索先比较名称匹配度，再按来源 weight 降序；内置 TMDB=100、红果=0，其余默认 50。修改后热加载生效，/scripts 会返回权重。

模块顶层只做声明和纯初始化。安装/加载检查期间不可请求网络。`capabilities` 声明的每个操作都必须导出对应函数，可以是普通或 async 函数。顶层、Promise 和函数执行均受时限和内存限制。

| 方法 | 输入 | 输出 |
| --- | --- | --- |
| `search(ctx)` | `{keyword, page, include_adult, config}` | 媒体对象数组 |
| `details(ctx)` | `{id, config}` | 单个媒体对象 |

`config` 是 `SCRIPT_CONFIG[manifest.id]`，不存在时为 `{}`。`cookie` 与 `user_agent` 配置由 `http` / `json` 自动加入 Cookie / User-Agent 请求头；脚本明确提供同名头时以脚本值为准。此外，若运维配置了 `sandbrowser` 并通过 `POST /admin/clearance` 为目标主机缓存了浏览器验证凭证，运行器会在发出请求时自动重放该主机的 Cookie 与 User-Agent（同样不覆盖脚本显式设置的头）。若启动时设置了 `COOKIE_FILE`，运行器也会从该浏览器导出的 Cookie JSON 中按域名/路径匹配并自动注入 Cookie（及文件中的 User-Agent）。凭据只应配置给可信脚本。没有 `fetch`、DOM、URL、定时器、控制台等浏览器全局 API，请使用核心模块。

输出遵循 [TMDB 风格的数据契约](schema.md)，由 `src/models.rs` 的类型进行反序列化、校验和序列化。媒体对象必须包含 `id`、`media_type`、`homepage`，以及电影/视频的 `title` 或剧集的 `name`；分集使用 `name`、`episode_number`、`season_number`、`air_date`、`still_path`、`runtime`。剧集详情的分集放在 `seasons[].episodes`。

`source` 由 Rust 注入；成人来源的 `adult` 强制为 true，其他来源保留脚本返回的布尔值，缺失时默认为 false。未知字段会被移除，不会作为扩展字段透传。ID 使用字符串，图片字段为完整 URL，缺失值为 `null`；不要补造季号、日期、评分或 TMDB ID。只有年份时填扩展字段 `year`。所有搜索返回的 `id` 必须能原样传入同一来源的 `details`。

缺少关键字段、身份不匹配、验证页、分页未完成都应抛出有意义的错误。只有确认上游确实没有搜索结果时才返回 `[]`。不要为缺失的标题、日期、分集或热度编造值。

## 核心工具

| 导出 | 用法 |
| --- | --- |
| `http(ctx,url,options)` | 返回文本；`include_headers:true` 时返回 `{text,headers,status}`，headers 为小写名称的键值对数组，status 为 HTTP 状态码 |
| `json(ctx,url,options)` | HTTP 获取后解析 JSON，失败抛错 |
| `query(object)` | URL 编码查询参数 |
| `select(htmlOrNode,selector)` | CSS 查询，返回 `{html,text,attrs}` 数组；包含匹配的根节点 |
| `field(htmlOrNode,selector)` | 第一个匹配节点的纯文本，未匹配为 `""` |
| `attribute(htmlOrNode,selector,name)` | 第一个匹配节点的属性值，未匹配为 `""` |
| `xpath(htmlOrNode,expression,variables?)` | 受控 XPath 1.0 子集查询，返回 `{kind,name,html,text,attrs}` 数组；标量结果返回单条 `kind:"scalar"` |
| `xpath_text(htmlOrNode,expression,variables?)` | 第一个 XPath 结果的纯文本，未匹配为 `""`；`variables` 将 `$name` 映射到另一条 XPath 表达式（用于 Stash `common` 选择器） |
| `absolute(value,base)` | 解析 HTTP/HTTPS URL，空值返回 `""`，支持 `//` 地址 |
| `clean(value)` | 去标签、常见实体与多余空白 |
| `item(id,name,homepage,extra)` | 创建媒体对象；extra.media_type 为 movie / tv / video / music / book，默认 video；自动选择 title 或 name |
| `episode(id,name,homepage,extra)` | 创建分集；extra 必须提供 episode_number，runtime 为整分钟 |
| `tv_details(summary,episodes,extra)` | 将一个来源专辑的完整分集放入 seasons；未知季号保持 null，已知季号通过 extra.season_number 传入 |
| `credits(names)` | 将姓名列表转换为 credits.cast；未知人物 ID、角色、头像保持 null |
| `date(value)` | 日期或 ISO 时间戳转为 YYYY-MM-DD；无值返回 null，非法格式报错 |
| `require_array(value,label)` | 要求上游值是数组，失败抛错 |
| `match_id(value,regexp,label)` | 匹配 ID；返回第一个捕获组或整个匹配 |
| `check_page(html)` | 识别常见访问验证页 |
| `html_source(options)` | HTML 影片搜索/详情的共同逻辑，配置示例见成人来源脚本 |
| `wasm_run(module,input?,options?)` | 在受限 WASI 沙箱中执行 base64 编码的 WASM 命令模块（默认入口 `_start`），返回 `{stdout,stderr,stdout_len,stderr_len,exit_code,fuel_left}` |
| `base64_encode(value)` / `base64_decode(text)` | UTF-8 字符串、数字数组或 `Uint8Array` 与 base64 互转（QuickJS 无 `TextEncoder`/`atob`） |
| `cookies_for(url)` | 返回 `cookie_file` 中与 URL 域名/路径匹配的 Cookie 字符串（格式同 `Cookie` 头），未配置、无匹配或 URL 非 HTTPS 且不在 `manifest.domains` 内时返回 `null` |
| `OuterBrowser` | sandbox OpenAPI 客户端，操作现有会话，提供导航、求解、内容、截图、输入、诊断及实例查询；见下文 |
| `browser_http(ctx,url,options)` | 与 `http` 同形，但在真实浏览器中渲染取页；`options` 额外支持 `wait_ms`（导航后固定等待）、`wait_for`（等待 CSS 选择器出现）、`cookies`（`Cookie` 头字符串，转为 CDP Cookie）与 `user_agent`（UA override）；未配置浏览器时报错，不回退 `http` |
| `browser_json(ctx,url,options)` | 浏览器取页后解析 JSON |
| `browser_open(url,options)` | 打开页面并返回 `{url,title}`；同样支持 `wait_ms`/`wait_for` |
| `browser_eval(expression,options)` | 在当前页执行 JS，返回求值结果；`await_promise` 可等待 Promise |
| `browser_cookies(urls?)` | 返回浏览器中的 Cookie 列表；可传 URL 数组过滤 |
| `browser_set_cookies(cookies,url?)` | 写入 Cookie |
| `browser_screenshot(options?)` | 截图，返回 base64（`format`、`quality`） |
| `cdp(method,params?,session_id?)` | 发送原始 CDP 调用；破坏性方法（如 `Browser.close`）被拒绝，导航 URL 需通过 `manifest.domains` |

HTTP options 支持 `method`、字符串 `body`、字符串键值 `headers`、`timeout_ms`、`include_headers`。单次默认超时 10 秒且不超过脚本剩余时限。HTTP 非 2xx、网络错误、非法 URL、域名和私网访问均抛错。仅显式设置 `allow_not_found:true` 时允许读取 404 的回包文本及状态，用于识别来源约定的空搜索页；调用者必须检查明确的空结果标记，否则仍报错。403 等其他错误不受该选项影响。不要使用 Host、Content-Length、Connection、Transfer-Encoding、Proxy-Authorization 请求头。

浏览器 helper 需要服务端配置 `CDP_URL`（优先）或 `SANDBROWSER_URL`+`SANDBROWSER_SANDBOX`；未配置时调用会抛出 “browser is not configured”，不会静默回退到 `http()`。每次执行使用独立浏览器上下文，结束时释放，并发来源之间不共享 Cookie。高层 helper 与 `cdp()` 合计每次执行最多 64 次调用；页面 HTML ≤8 MiB、截图 ≤4 MiB、单条 CDP 消息 ≤16 MiB。导航与 `Page.navigate`/`Target.createTarget` 的 URL 必须命中该来源 `manifest.domains`（含 `*.` 通配）且为 HTTPS。**信任边界**：白名单用于防止笔误，但浏览器 DNS 由 Chrome 解析，不受私网 DNS 限制，因此只应安装可信来源的脚本。

`wasm_run` 用纯 Rust 的 wasmi 解释器执行 Wasm，仅提供 WASI preview1 的命令模块模型（`_start`，stdin→stdout）：不挂载文件系统、不开放网络、没有环境继承。模块以 base64 传入（解码后 ≤4 MiB），stdin 默认是 UTF-8 文本，`stdin_base64:true` 时按 base64 解码（≤1 MiB）。`options` 还支持 `entry`（入口导出名，默认 `_start`）、`args`（argv，留空时 argv[0] 为 `wasm`）、`env`（字符串键值）、`memory_limit`（线性内存上限，默认 64 MiB、最大 256 MiB）、`fuel`（执行燃料预算，默认 50,000,000、最大 500,000,000）与 `output`（`utf8`（默认）或 `base64`）。stdout/stderr 各限 4 MiB；超限、耗尽燃料、trap 或越过脚本时限都会抛错，非零 `proc_exit` 以 `exit_code` 返回而不是抛错。每次脚本执行最多调用 32 次 `wasm_run`。

`xpath` / `xpath_text` 只实现 Stash `scrapeXPath` 规则实际用到的 XPath 1.0 子集：child/descendant/descendant-or-self/self/parent/ancestor/ancestor-or-self/following-sibling/preceding-sibling/following/preceding/attribute 轴，`name`/`*`/`text()`/`node()`/`comment()` 节点测试，位置与布尔谓词，`$变量`，以及 `contains`/`starts-with`/`ends-with`/`normalize-space`/`not`/`concat`/`last`/`position`/`count`/`number`/`string`/`string-length`/`translate`/`substring`/`substring-before`/`substring-after` 等函数。表达式、结果节点数和文档节点数都有上限。未支持的轴、函数、修饰符或语法会抛出带说明的错误，不会静默返回空结果；需要超出该子集的解析时，应在脚本中改用 CSS `select` 或显式报错。

`Result`、`RSSScript`、`utils`、`context`、`from_result`、`from_feed` 用于适配参考库的分集解析器，不是整个 FindRSS RSS 运行时；不能直接安装未经改造的 RSS 脚本。`from_feed` 将参考脚本倒序的分集还原为上游集序并放入季结构，将目录错误映射到 `warnings`。`tv_details` 只描述已经加载的来源专辑，不推断整个系列的季数和总集数；这些数量只有上游明确给出时才能提供。业务逻辑和状态由脚本维护；如以后添加 HTML View，只负责渲染，并为每个节点声明有意义的 `data-n`。

## Sandbox HTTP 控制（OuterBrowser）

所有脚本均可 `import { OuterBrowser } from "@media/core"`。构造实例可放在模块顶层，实际调用在导出的处理函数内完成。宿主配置 `SANDBROWSER_URL` 与可选 `SANDBROWSER_TOKEN`；不配置时调用明确报错。`new OuterBrowser()` 使用默认 `SANDBROWSER_SANDBOX`；`new OuterBrowser({hostname, sandbox})` 可以显式指定配置的 API hostname 和实际实例 ID。也可 `new OuterBrowser("http://127.0.0.1:8000")`，沿用默认 ID。hostname 可带 HTTP(S) 协议或为 `host:port`（默认 HTTP），必须与服务端配置一致；管理令牌始终留在宿主。

| 实例方法 | OpenAPI 路径（相对于配置的 hostname） | 返回值 |
| --- | --- | --- |
| `health()` | `GET /healthz` | `{status:"ok"}` |
| `list_sandboxes()` | `GET /sandbox` | 实例数组；响应省略 data 时返回 `[]` |
| `get_sandbox()` | `GET /sandbox/{id}` | 实例信息 |
| `navigate(url, options?)` | `POST /sandbox/{id}/browser/navigate` | `{url,flaresolverr,solution?}`；options 支持整数 `flaresolverr:0\|1`（默认 `1`）、`max_timeout_ms` |
| `solve(url, options?)` | `POST /sandbox/{id}/browser/solve` | `{url,status,user_agent,cookies,request_headers,response_headers,html}` |
| `content(options?)` | `POST /sandbox/{id}/browser/content` | `{url,title,content}`，支持 `target_id` |
| `screenshot(options?)` | `POST /sandbox/{id}/browser/screenshot` | `{type,format,media_type,metadata,data_base64}`；支持 type、format、quality、target_id |
| `actions(actions, options?)` | `POST /sandbox/{id}/browser/actions` | `{ok,executed,screenshot_after,errors}`；`ok:false` 抛错；支持 continue_on_error、screenshot_after |
| `diagnose()` | `GET /sandbox/{id}/browser/diagnose` | 运行时诊断对象 |
| `cdp_ticket(options?)` | `POST /sandbox/{id}/cdp/apply` | CDP 票据、WebSocket URL 等；仅签发票据，支持 mode、ttl_sec |

方法同步返回已解包的 `data`（加 `await` 也可）。HTTP 非 2xx、业务 code 非 0、JSON 非法或缺少数据均抛错。每次脚本执行最多 64 次 sandbox API 调用，请求体 ≤512 KiB，响应 ≤8 MiB，全部受脚本总时限约束。此预算与 fetch / CDP 独立；不会自动重试或回退到其他通道。API hostname 不需要加入 `manifest.domains`，导航目标域名需要声明，支持 HTTP(S) 及自定义端口；`about:blank` 仅限普通导航。

```js
import { OuterBrowser } from "@media/core";
export const manifest = {
  id: "sandbox_example", name: "Sandbox 示例", version: "1", category: "video",
  domains: ["example.com"], capabilities: { media: ["url"] },
};
export function url(ctx) {
  const browser = new OuterBrowser();
  const navigation = browser.navigate(ctx.url); // 默认 flaresolverr: 1
  const title = browser.content().title;
  return { id: ctx.url, media_type: "video", title, homepage: navigation.url };
}
```

上例需要将 `SCRIPT_TIMEOUT_MS` 调高，例如 120000。`navigate()` 默认开启求解，传 `{flaresolverr: 0}` 可关闭；打开 `about:blank` 必须显式传 `0`。求解预算 `max_timeout_ms` 必须为 1000–180000 且比脚本剩余时间少至少 15000 毫秒；未提供时自动按剩余时间计算，上限 120000。普通导航仅表示操作已发送，读取 HTML 时需自行检查是否已加载到业务目标。`actions()` 的坐标采用包含工具栏的原始窗口截图坐标；`screenshot_after` 不返回图像，需要单独截图。

实例复用 sandbox 原有浏览器会话，页面与 Cookie 在脚本结束后仍保留，同一 sandbox 的并发操作需要调用方协调。此封装不会把求解凭证写入 fetch 的缓存。现有 `browser_*` / `cdp()` 则建立隔离上下文，不会自动继承原窗口的求解状态。`cdp_ticket()` 返回的 URL 连接时仍需管理 Bearer 头；现有 CDP bridge 能在宿主自动申请票据和鉴权，无需脚本处理令牌。

## 从 Stash 社区规则生成脚本

`tools/stash_convert.rb` 是构建期工具，把 CommunityScrapers 的声明式规则子集转换为原生 JS 来源。YAML 只在生成时解析，生成的脚本只依赖 `@media/core`，运行阶段不需要 Stash、Python、PowerShell 或 YAML 库。

```sh
ruby tools/stash_convert.rb path/to/10Musume.yml stash_10musume --upstream scrapers/10Musume.yml
```

- 生成 ID 必须以 `stash_` 开头；默认写入 `scripts/<id>.js`，`--output`、`--upstream`、`--commit`、`--version` 可覆盖。
- 当前支持 `scrapeJson`（单个共享 `jsonScrapers.<name>.scene`）与 `scrapeXPath`（单个共享 `xPathScrapers.<name>.scene` 及其 `common` 变量），入口支持 `sceneByURL`/`sceneByFragment` 各至多一项。`scrapeXPath` 同时转换 `sceneByURL` 与 `sceneByFragment`：`queryURL` 缺省为 `{url}`/`{filename}`，支持 `{title}`/`{filename}` 等占位符与 `queryURLReplace`；生成脚本导出 `url` 与 `fragment` 入口，`accept` 校验只对 `url` 生效。
- 字段支持 `Title`、`Details`、`Date`、`ProductionDate`、`Image`、`Code`、`URL`、`URLs`、`Performers`、`Tags`、`Studio`、`Director`（写入 `credits.crew`），以及 `selector`/`fixed`/`concat`/`split` 与 `replace`/`parseDate`/`map`/`subtractDays`/`javascript`/`subScraper` 后处理。`javascript` 片段在生成时收集为 `JS_STEPS` 函数数组；`subScraper` 在字段链中异步请求上一步重写出的 URL，再用同一组 `common` 变量取值并递归应用其 `post`。两者都走既有域名与 HTTPS 校验，`replace` 重写出的静态目标主机由转换器补入 `manifest.domains`。
- GJSON 覆盖实际用到的路径、数组下标、多路 `[a,b]`、`#` 长度与 `#.field` 投影、`#(cond)`（首个匹配）与 `#(cond)#`（全部匹配）、对象简写/`{key:path}` 构造及 `|` 过滤器管道，并支持 `@flatten`/`@reverse`/`@values`/`@tostr` 修饰符。对象结果按 Stash 语义序列化为 JSON 文本，便于 `javascript` 后处理执行 `JSON.parse`；数组保持为数组。未知修饰符或表达式会抛错，不静默返回空。`jsonScrapers.<name>.common` 的 `$变量` 在生成时展开为对应 JSON 路径。
- `scrapeXPath` 通过 `@media/core` 的 `xpath` / `xpath_text` 执行受控 XPath 子集；`common` 的 `$变量` 按 Stash 语义在求值前做文本替换，因此 `//div[...]/$value` 可把相对片段（如 `following-sibling::div[...]`）拼成位置步；未支持的轴、函数或语法会在执行期抛错。
- `scrapeXPath` 的字段值按 Stash 语义收集全部匹配节点的文本，`concat`/`split`/`postProcess` 依次应用；`fixed` 直接取值。
- 生成结果声明 `category: "adult"`、`default_enabled: false`，能力取实际生成的 `url`/`fragment`。
- 文件头记录上游路径、提交与 YAML 的 sha256；手工修改会在下次生成时被覆盖。

`scrapeJson` 首批为 `stash_10musume.js`、`stash_1pondo.js`（只声明 `media.url`/`media.fragment`）。已转换 493 份符合当前子集的规则：单 scraper 及多 scraper（同一操作多个 `sceneByURL`/`sceneByFragment` 条目或不同 `scraper`）、仅 `common`/`scene`、字段与后处理均受支持，覆盖 `sceneByURL` 与 `sceneByFragment`，其中 `scrapeXPath` 444 份（438 份纯 XPath、6 份混合 `scrapeXPath+scrapeJson`）、纯 `scrapeJson` 49 份；全部脚本中多 scraper 分派 65 份、`subScraper` 23 份、`javascript` 67 份。`subtractDays`、`javascript`、`subScraper` 均已接入，本批扩展 GJSON 子集后补齐 26 份 JSON 规则（23 份纯 JSON、3 份混合），并把 YAML 中以裸 Go 布局书写的 `parseDate`（如 `2006-01-02T15:04:05`）保留为字面量，修复此前被解释为时间戳的日期布局。多 scraper 来源按操作生成分派表：`const SCENES` 记录每个 scraper 的字段与 `common` 变量，`const OPERATIONS` 记录每个操作的分支（`scraper`、`queryURL` 模板、`queryURLReplace`、`accept`），运行时按 `accept` 片段取首个匹配分支，混合 `scrapeXPath`/`scrapeJson` 场景按各自 `action` 选择读取与请求方式。可转换来源逐份生成 `scripts/stash_*.js`，均声明 `default_enabled: false`，能力取实际生成的 `url`/`fragment`。首批 6 个（`stash_strapon_dreamer`、`stash_thefullenglish`、`stash_harmonyvision`、`stash_kinkyfamily`、`stash_watchmygf`、`stash_boundhoneys`）、`stash_frankfurtsexstories`（map/Director）、`stash_dlsite`（片段查询、`2006年1月2日` 日期布局、日文标签）、`stash_nebulacms`（两个 URL 分派到不同 scraper）、`stash_firstanalquest`（`subScraper` 二次请求搜索页补全日期）、`stash_sheer`（内联 `javascript` 归一日期）、`stash_pornbox`（`#(...)`/`#.field`/`@flatten` 与多路路径）与 `stash_bondagekitties`（`$terms` 展开、`#(cond)#` 过滤）有逐站合成夹具，其余由 `src/runner/tests/stash_batch.rs` 统一校验选择器求值（含 `post[].subScraper` 递归）、外来 URL/片段与空文档处理。`parse_date` 支持本批规则使用的 Go 布局子集（含 ISO 时间戳与 `unix`），`subtract_days` 处理 `subtractDays`，由 `src/runtime/core.test.mjs` 覆盖。转换器暂不支持单位换算，也不转换演员/图库/图片资源；场景 `Groups` 字段（group 资源，本项目不建模）在生成时直接丢弃，不再阻断该规则的场景转换。本批扩展后新增 17 份规则（AdultEmpireCash/DorcelClub/DorcelVision/FreeOnesCommunity/Gasm/GapeAndFist/GayNetwork/GirlsAndStuds/GirlsRimming/HotMovies/LethalPass/LucasEntertainment/TesteDeFudelidade/TitanMen/TreasureIslandMedia/VRLatina/Sexuria），其中 DorcelClub、GirlsRimming、LethalPass 有逐站合成夹具（group 分组忽略、`$details` 变量替换、`$source` 片商与日期布局）。涉及未支持语义或 GJSON 子集不支持的查询的规则不会生成占位脚本。C-37 批次修复了三个转换器系统性缺陷并据此解锁此前被排除的规则：其一，把 Go/Python 命名分组 `(?P<name>...)` 自动改写为 JS `(?<name>...)`，并把替换串中的 `$name`/`${name}` 改写为 `$<name>`；其二，把 Go 内联标志 `(?i)`/`(?s)`/`(?im...)` 提取为 `flags`，`core.replace` 与生成脚本按 `new RegExp(regex, "gu"+flags)` 应用（`flags` 中剔除 `[gu]`）；其三，修复上游 `span[...]text()` 缺 `/` 的 XPath 拼写。据此新转换 31 份纯 `scrapeXPath` 规则：AmateurAllure/ARX/Bang/BluMedia/CarnalPlus/FuckPassVR/Grooby/JoyBear/JulesJordan/MatureNL/Nubiles/OnlyTarts/OopsFamily/POVR/PinkoClub/PuffyNetwork/RawFuckClub/RimTeens/SexMex/TGirlNetwork/TeenDreams/TeenMegaWorld/TheBattleForEarth/TheNude/VRBangers/VirtualTaboo/Data18/Hanime/XSinsVR/JavHD/XConfessions；此前已生成但因命名分组/内联标志/无效 XPath 而失效的 37 份规则（如 AvE、Badoink、CorbinFisher、ENF_CMNF、FamilyTherapyXXX、FC2DB、Hustler、IAFD、JavBus、XHamster、XVideos 等）随转换器修正一并重新生成。`src/runner/tests/stash_declarative_batch4.rs` 为 Bang/VRBangers/PinkoClub/OnlyTarts/ThirdRockEnt/JavHD/XConfessions 逐站夹具，`src/runtime/core.test.mjs` 新增 `replace` 对内联标志（`s`/`i`）与命名分组（`(?<domain>)`/`$<domain>`）的覆盖。另有 6 份规则（AdultEmpire、GayAdultEmpire、LordAardvark、Private、StripzVR、HStream）仅转换其场景部分：AdultEmpire/GayAdultEmpire/LordAardvark/Private/HStream 为 `scrapeXPath`，StripzVR 为 `scrapeJson`，LordAardvark/HStream 另含 `fragment`；这些规则同时持有的演员/图库/group 入口不在本批范围（工具仍只转换 `scene` 节点）。同一批修正了转换器把 `queryURLReplace` 内联 `new RegExp(rule.regex, "u")` 写成非全局标志的问题，改为 `"gu"` 以对齐 Go `regexp.ReplaceAllString` 的全局替换语义（HStream 文件名多空格归一、`0+(\d)` 去前导零等依赖此语义）。

## AyloAPI 共享客户端生成

`tools/stash_aylo.mjs` 是构建期工具，为使用上游 `scrapers/AyloAPI/scrape.py` 的 35 个站点生成 `scripts/stash_*.js`。运行阶段只依赖 `@media/core` 的 `aylo` 客户端，不需要 Python 或上游库。

```sh
node tools/stash_aylo.mjs            # 默认从 /tmp/cs/scrapers 读取哈希
UPSTREAM=/path/to/scrapers node tools/stash_aylo.mjs
```

- 生成器集中声明每个站点的 ID、名称、上游路径、输入/令牌主机、搜索域名标号、图库/演员能力，以及站点后处理（片商改名、域名替换、路径改写、结果过滤、专属 URL）。生成脚本只含 `manifest`、站点专用 helper、`CONFIG` 与按能力导出的 `search`/`fragment`/`url`（演员/图库同理）。
- `@media/core` 的 `aylo` 客户端负责令牌发现（`set-cookie` 或页面 `jwt`）、`site-api.project1service.com` 查询、搜索相似度与媒体/演员/图库模型映射；`manifest.domains` 同时包含输入主机的裸域与 `www` 形式、令牌主机和 `site-api.project1service.com`。
- 全部生成脚本 `default_enabled: false`；能力取上游实际入口，`media` 一律 `search`/`fragment`/`url`，不声明 `media.details`（Aylo 无按 ID 查询）。group（影片/剧集）不迁移（本项目无 group 资源），基于 HEAD 重定向的旧链接规范化也不迁移（运行器不暴露重定向后的最终 URL）。
- 文件头记录上游路径、提交与源文件 sha256；重新生成会覆盖手工修改。

## Altwolia 共享客户端生成

`tools/stash_altwolia.mjs` 是构建期工具，为使用上游 `scrapers/Altwolia/scrape.py` 的 34 个站点（以及 `VirtualRealPorn` 网络的 `vrp` 客户端）生成 `scripts/stash_*.js`。运行阶段只依赖 `@media/core` 的 `altwolia`/`vrp` 客户端，不需要 Python 或上游库。

```bash
node tools/stash_altwolia.mjs            # 默认从 /tmp/cs/scrapers 读取哈希
UPSTREAM=/path/to/scrapers node tools/stash_altwolia.mjs
```

- 生成器集中声明每个站点的 ID、名称、上游路径、Algolia 站点标号、媒体/图库/演员能力、retired 子站名单，以及站点后处理（片商改名/父级、伙伴频道 studio、URL 构造与改写、`append_scene_number`、retired 站点补自有 URL）。生成脚本只含 `manifest`、站点专用 helper、`CONFIG` 与按能力导出的 `search`/`fragment`/`url`（演员/图库同理）。
- `@media/core` 的 `altwolia` 客户端从站点首页 `window.env` 解析 Algolia app/key，查询 `all_scenes`/`all_photosets`/`all_actors_latest_desc` 索引并做相似度匹配；`vrp` 客户端按网络各站点的 `vrn_<site>_videos`/`_models` 索引扇出查询（首页改用 `data-algolia-app-id`/`data-algolia-search-key` 属性）。`manifest.domains` 含站点 `.com` 与 `www.` 形式及 `*.algolia.net` 通配。
- 全部生成脚本 `default_enabled: false`；能力取上游实际入口（部分站点仅有媒体 `url`，或图库仅 `url`）。group/movie 不迁移（本项目无 group 资源）；`has_own_site` 的 HEAD 重定向判定改为 `config.retired` 显式名单；需要跨站补全（发行日期、own-site 演员链接）的支路不再执行。
- 文件头记录上游路径、提交与源文件 sha256；重新生成会覆盖手工修改。

## FAKNetwork 共享客户端生成

`tools/stash_faknetworks.mjs` 是构建期工具，为使用上游 `scrapers/FAKNetwork/scrape.py` 的 5 个站点（FaKings、MadLifes、Nigged、PepePorn、PornerMates）生成 `scripts/stash_*.js`。运行阶段只依赖 `@media/core` 的 `faknetworks` 客户端，不需要 Python。

```bash
node tools/stash_faknetworks.mjs            # 默认从 /tmp/cs/scrapers 读取静态表与哈希
UPSTREAM=/path/to/scrapers node tools/stash_faknetworks.mjs
```

- 生成器用 `python3` 的 `ast` 解析上游 `sites.py`，读取 `slug_index`/`studio_map` 静态表（不导入模块，避免拉起 py_common），仅为每个产品嵌入它引用到的切片，生成脚本只含 `manifest`、`CONFIG`（`site`/`slugIndex`/`studioMap`）与 `search`/`fragment`/`url`。
- `@media/core` 的 `faknetworks` 客户端负责 `api.faknetworks.com` 的详情/搜索/标签表查询、封面候选 HEAD 探测、字段映射与 `serie` 片商解析；`manifest.domains` 含 `<product>.com`/`www.` 形式、`api.faknetworks.com`、`almacen-faknetworks.b-cdn.net`、`player.faknetworks.com`。
- 全部生成脚本 `default_enabled: false`；能力 `media: search/fragment/url`。改名旧 slug 的恢复依赖读取重定向 `Location`，运行器不暴露最终 URL，故不迁移（旧链接返回“未找到”）。
- 文件头记录上游路径、提交、`.yml` 与 `sites.py` 的 sha256；重新生成会覆盖手工修改。

## 手写独立脚本（阶段 3-C）

无共享库的单站点命令式规则逐一手写为 `scripts/stash_<id>.js`，只导入 `@media/core`，不使用构建期生成器：

- `stash_fetishkitsch.js`：从 Next.js `__NEXT_DATA__` 取 `props.pageProps.post`，下划线转空格，`shootCode`/`videoLength`/`videoThumbnail` 映射，`publishDate` 按 `Jan 2, 2006` 转日期。`production_date` 无模型字段，丢弃。
- `stash_williamhiggins.js`：`/api/set/data` + `/api/set/more-info` 弹窗正则取演员（按名去重），六站点白名单，`DD/MM/YYYY` 日期、分钟+秒求时长、相对封面补域名；片商只保留子站名（无 parent 字段）。
- `stash_redgifs.js`：匿名令牌 API。`/v2/auth/temporary` 取令牌后带 `Authorization: Bearer` 查 `/v2/gifs/{id}?users=yes`；`createDate`→日期、`duration`→秒、`urls.poster`→封面、`user.name`→片商、`socialUrl*`/`username`→演员。媒体搜索/链接/片段 + 图片链接/片段；片段 ID 从 `title`/`catalog_number`/`filename` 提取（本服务片段输入无 `urls`/`files`），无标题时以 GIF ID 作显示标题。
- `stash_militaryclassified.js`：`#BodyContainer` 首个 `<h4>` 取 slug，`ClassicSearch.pl?search=` 搜索页补全标题（单演员带编号、多演员 `&` 连接）；`MovieBlurb .Right` 日期、`HOW IT WENT DOWN` 同级 `<p>` 简介、`<video poster>` 封面；演员由 slug 解析，导演入 `credits.crew`（封面保留原始 URL，不转 base64）。
- `stash_vnagirls.js`：覆盖 32 个 VNA 站点。`customcontent` 的 `<h1>` 标题、`customhcolor2` 简介（剔除嵌套 `<h3>/<h4>`）、`date-and-covers .date` 日期、首个 `<h3>`/`<h4>` 演员与标签；封面优先 `sd3.php?show=file` 内联图，否则由 `trailer_<id>` 拼缩略图；站点根域映射片商（上游父级因无 parent 字段丢弃）。
- `stash_sarj_llc.js`：MetArt Network JSON API，同时接管声明式 `SARJ-LLC-JSON.yml` 的图库/演员入口。URL 末两段解析日期与名称后查 `/api/movie|gallery?name=..&date=..`（图库未命中回退电影）；场景/演员搜索走 `/api/search-results` 分页按 `type` 去重；演员 URL 由 slug 还原姓名查 `/api/model`；`siteUUID` 映射片商与站点域，封面/头像前缀 `cdn.metartnetwork.com`。导演入 `credits.crew`，图库摄影师与演员标签因无字段丢弃。
- `stash_modelcentroapi.js`：99 个 ModelCentro 站点的 `/sapi/` JSON API。从首页（回退场景页）的 `_fox_init` 提取反转 `ah` 与 `aet` 密钥；`/scene/<id>` 走 `content.load`，`/product/<id>` 走 `Store.getProductList` 并回退 `listedAt` 作日期；演员经 `model.getModelContent` 并补站点 `fixed_performers`，标签为 `alias` 加 `default_tags`（`rexringoxxx.xxx` 整串拆分），片商经 `studio_map`。
- `stash_fundorado.js`：49 个 Fundorado 站点的视频云 JSON API。URL 取站点与视频 ID 后查 `api.fundorado.com/api/videodetail/<id>`；片商按 `labels` 命中 `LABEL_STUDIOS`、否则 `OWN_SITES`，未命中且有 `studio_id` 时查 `/api/meta/studiobyids` 兜底；`collection_id=2` 或 `LABEL_SITES` 命中时改写规范站点；`publication_date` 加 2 小时后取 UTC 日期，封面相对路径补 `s01.uni73d.net`；批量迁移旧视频仅有年份时不输出日期。
- `stash_amamultimedia.js`：40 个 AMA 站点的 release JSON API。URL 末段 slug 后 `GET https://<host>/api/releases/<slug>` 带 `x-site` 头；`site.slug`/`sponsor.cachedSlug` 经层级表映射片商（父网络无字段丢弃），规范 URL 按 slug→站点前缀表生成（跨站归并）；`releasedAt` 取日期、封面取首个带路径的 `posterUrl`/`thumbUrl`/`thumbUrls[]` 并去查询串、标签下划线转空格。
- `stash_auntjudys.js`：2 个 AuntJudys 站点的 HTML 场景页。取 `title_bar_hilite` 标题、`update_date` 的 `MM/DD/YYYY` 补零、`update_description` 简介、`update_models` 演员、`update_tags` 标签；片商按主机分 `Aunt Judy's`/`Aunt Judy's XXX`；从首个模型链接（至多 50 跳、可沿 `pagenav` 翻页）匹配含场景链接的 `div`，取 `@data-setid` 编号与 `img@src0_4x`（`-4x`→`-full`）封面，发现失败时吞掉并保留场景元数据。
- `stash_avmoo.js`：3 个同源站点（`avmoo.shop`/`avsox.click`/`avheat.shop`）的 JSON API。`POST /<prefix>/data/api/{getMovie|getStar}` 带 JSON body；场景映射标题/番号/日期/时长/片商/导演/标签/演员海报，演员映射别名/生日/身高/三围/头像；多语言键回退、`jp.netcdn.space`→`pics.dmm.co.jp` 图片改写、`nowprinting` 丢弃。
- `stash_got2pee.js`：`got2pee.com` HTML 场景页。`//h1` 标题、`video-trailer` 封面（相对补站点根）、`movie-description` 简介、`Duration:` 文本按 `分' 秒''` 求时长、`tags-list` 去 `#` 标签、片商 `Got2Pee`；日期仅存在于“相关视频”列表，重放固定绝对 XPath 遍历相关页至多 10 跳、命中主场景 URL 取日期，失败仅省略日期。
- `stash_realjamvr.js`：`realjamvr.com`/`porncornvr.com` 综合脚本。合并 Python `sceneByName`（表单 `POST /search/` 取 `scenes[]`）与声明式 `sceneByURL`/`galleryByURL`/`performerByURL`：ld+json `VideoObject` 取日期与演员、`//title` 取片商、`collapse-content` 简介、`#video-player//@poster` 封面、标签时间标记改写 `Virtual Reality`、地址对经 `(.+)\|.+\?next=(.+)` 得规范 URL；演员档案取性别/生日/国家/身高/体重/头发眼色/纹身穿孔与封面。
- `stash_peterskingdom.js`：8 个 WordPress 站点场景页。正则取 `wp-json/wp/v2/videos/<id>` 后 `_embed=1` 取影片、`/wp-json` 取站点名；映射标题/日期/简介/封面/分类标签；演员由 `Starring`/`jet-listing-dynamic-terms__link`/`single-video__cast-list-item` 链接文本组成，空文本回退 `data-balloon`。
- `stash_noodledude.js`：`noodledude.io` Astro 站点。解码 `astro-island` 的 `[type,value]` props 取 `initialVideo`，场景映射标题/日期/时长/简介+曲目/封面/标签/演员；演员页映射名字/链接/别名/生日/简介/头像。
- `stash_milkycat.js`：`milky-cat.com`/`milkycat.com` 商店页。查询串取编号规范到 `indexe.php?<id>`，`product_2` 双列表格映射番号/日期/时长/标签，`main_p` 段落排除中文/法文与商店通告并还原 `<br>` 换行，封面用受控 `HEAD` 探测候选；搜索取 `title_link`，片段按标题/文件名编号搜索唯一命中。
- `stash_babepedia.js`：`babepedia.com` 演员传记表。`h1#babename` 姓名、`h2#aka` 别名、`Born:`/`Died` 行解析日期、旗帜 ISO 国家码、肤色/眼色/发色枚举映射、身高/体重/三围、纹身穿孔、`biotext` 简介、社交链接与首个画廊图；搜索走 `ajax-search.php` 并过滤伪行。
- `stash_fit18.js`：`fit18.com`/`thicc18.com` 双站点。Fit18 影片/演员走 `GET /api/<endpoint>?options=<json>`（`filters.slug.$eq`），映射富文本简介、最大 JPEG 封面、标签、演员及演员别名/三围/头像（身高缺失回退 `Height:` 正则）；Thicc18 影片走带 `argonath-api-key` 的 GraphQL `FindVideo`，演员走 `div.card.info` 声明式页面。
- `stash_animecharactersdatabase.js`：`animecharactersdatabase.com` 角色档案。每次请求派生 `NOTABOT` Cookie；左/右表格解析国籍/生日/三围/身高/性别/眼色/发色，summary 段落为简介、`og:image` 为头像；搜索走 `searchall.php` 并经 `character_q` 补作品名（缺失项逐条 `character_id` 回退）。
- `stash_kbproductions.js`：约 107 个网络站点的 Next.js 页面。正则取 `__NEXT_DATA__` 的 `props.pageProps`，支持 `content`/`video` 双结构与 `#related` 片段；场景映射标题/日期/简介/时长/封面/标签/演员头像/片商名（`studio_map` 映射），演员映射键名小写 + `fields` 对合并后的姓名/头像/简介/生日/三围/眼色/种族/发色/身高/体重/国家（`guess_nationality`）/社交链接；`tour_url` 改写巡回子域，`NO_SITE_OF_THEIR_OWN` 子品牌用页面主机，`fix_url` 收尾改写遗留域名。内嵌上游 `studio_map`/`NO_SITE_OF_THEIR_OWN`/`tour_domain`/`US_states`/`demonyms` 常量表。
- `stash_analvids.js`：`analvids.com`/`pissvids.com`/`bustyworld.com` 三站点声明式 XPath。`//title` 去站点后缀作标题，`bi-calendar3` 日期、`text-mob-more` 简介（排除 `dots` span）、`watch__title` 演员、`genres-list` 片商/标签（bustyworld 固定 `DDF Busty`）、`video/@data-poster` 封面；演员页取 `//h1`/`/models/sex/<x>/`（归一性别枚举）/`nationality`/`link[rel=canonical]`/`model__left img`。`media.fragment` 把上游 `sceneByFragment` 解析器接入：标题/文件名取 `AB123` 番号 → `api/autocomplete/search?q=` → 首条 `scene` 项 URL → 复用场景规则返回完整记录。
- `stash_milfvr.js`：MilfVR 家族 4 站点（`milfvr.com`/`wankzvr.com`/`tranzvr.com`/`brasilvr.com`）。`sceneByName` → `media.search`（首页取 `csrfst` Cookie 复制为 `x-csrf-token` + `Cookie` 头，查 `suggest.json?group=yes&q=`，仅 `icon == "movie"`）；`sceneByQueryFragment` → `media.url`（`detail__header h1` 标题、规范 URL、`2 January, 2006` 日期、`detail__txt|more__body` 简介、标签/演员、`og:image` 封面 6 条改写、规范主机映射片商）。
- `stash_realitylovers.js`：RealityLovers 网络 4 站点（`realitylovers.com`/`playgirlstories.com`/`tsvirtuallovers.com`/`wearecrazy.com`），`engine.<domain>/content/` JSON API，静态 `agreedToDisclaimer=true` Cookie 改为请求头。`sceneByURL`/`sceneByName`/`sceneByQueryFragment` → `media.url`/`media.search`/`media.fragment`：`videoDetail`/`search` 端点，标题去 `VR` 后缀、片商按域映射（Play Girl Stories 额外改写双站点 URL）、标签加 `Virtual Reality`（VOYEUR 视角再加 `Non-POV`/`Voyeur`）、封面取 srcset 首项并改写文件名；`performerByURL` → `performer.url`（`actor` 端点，`tsvirtuallovers` 性别 `transgender_female`，三围/身高/体重/出生/国家/社交链接/头像）。
- `stash_premiumbukkake.js`：`premiumbukkake.com` 游览/成员/免费三站点。`sceneByURL` → `media.url`：从任一 URL 推导 tour/members/free 三条链接（`-(first|second)-camera` 从免费页剥离）；tour 页取 `section tour` 的标题/简介/`slide_avatar` 封面（`PB_\d+` 番号、`0.jpg` 封面）、`slide_info_row` 的 `Posted` 日期/`Categories` 标签/`Pornstars` 演员；免费站 `application/ld+json` 补齐简介/日期/封面/演员/标签（宽松解析）；无标题抛错。
- `stash_nastyclub.js`：Nasty Club 网络（`nastyclub.com` 枢纽与 `bangvan.com`/`cuckold.xxx`/`homemade.xxx`/`mature.club`/`pickup.club` 五个频道）。抓取 `https://<domain>/api/feed` 的 CSV 源（`id/link/title/description/tags/performers/duration/date/image/extra`），按频道 feed 中的 `id` 反查场景所属频道（优先输入主机）；`sceneByURL` → `media.url`（feed 无命中时回退页面 `tab-title`/`up_description`/`video#video-player @poster`/`up_starring a`）；`sceneByName` → `media.search`（按标题相似度排序、子串或相似度 > 0.5、至多 10 条）；`sceneByQueryFragment`/`sceneByFragment` → `media.fragment`（仅按标题，相似度 ≥ 0.9）。`difflib.SequenceMatcher.ratio()` 以 Ratcliff/Obershelp 比率重实现。
- `stash_marsmedia.js`：Mars Media 网络 11 站点（`barebackcumpigs`/`barebackthathole`/`bearfilms`/`breedmeraw`/`bringmeaboy`/`bulldogpit`/`hairyandraw`/`hardbritlads`/`southernstrokes`/`touchthatboy`/`twinksinshorts`）。共享 `nats.mygaycash.com/tour_api.php/content/*` JSON API，按 `x-nats-cms-area-id` 区分站点（`x-nats-entity-decode`/`x-nats-natscode` 固定头）。`content/page` 发现 `/videos`、`/models` 区块与 `/scene/:slug` 路由，`content/config` 取 CDN，`content/sets`（`cms_set_ids`/`content_type`/`slug`/`text_search`）与 `content/data-values`（`name`/`slug`）检索。`sceneByURL`/`sceneByName`/`sceneByQueryFragment` → `media.url`/`media.search`/`media.fragment`（旧式 `updates/trailers` 链接去站点前缀后按标题搜索；片段仅按标题精确匹配）；`galleryByURL` → `gallery.url`；`performerByURL`/`performerByName` → `performer.url`/`performer.search`。片商属网络时追加 `Mars Media` 父级公司；最宽缩略图拼 `cdn + fileuri + ?signature`。
- `stash_bellesaplus.js`：`bellesa.co`/`bellesaplus.co` 的 REST 视频 API（`https://www.bellesa.co/api/rest/v1/videos/<id>`，取 `value` 或根对象）。仅接受 `access.plus == 1` 且 `access.bellesa != 1`、`content_provider[0].handle` 属 6 个 Bellesa 原创系列的场景，免费与转载片商报错。`sceneByURL` → `media.url`：`posted_on`（unix 秒）→ UTC 日期、`duration`→时长、`description`→简介、`image`→海报、`performers`→演员，片商名 + `Bellesa` 父级双公司；标签经 32 条替换与 14 条过滤并剔除片商/演员名。高级视频的 HTTP 402 仍含正文，沙箱 `allow_not_found` 额外放行 402。
- `stash_cathyscraving.js`：`cathyscraving.com` 会员站点场景页，Cookie 经共享 `cookie_config_schema` 注入。`sceneByURL` → `media.url`：标题来自 `/iframe-<n>.html` 子页的 `scene` + `title` 两个 `span`（「: 」拼接）；发布日期仅在场景索引表（`Added -` 的 `<b>`，`01-02-2006`；仅 `When -` 月度日期丢弃）；演员取 `/girls+guys/` 链接并经 28 条 `PERFORMER_NAMES` 映射全名；标签取 `keywords` 区 `categories` 链接；番号取标题前缀 `Scene <n>:`，片商固定 `Cathy's Craving`。
- `stash_exploitedteens.js`：`exploitedteens.com` 会员站点场景页，整段 `Cookie` 头经共享 `cookie_config_schema` 注入并要求含 `setup1_PSLOGIN` 与 `eteens`。`sceneByURL` → `media.url`：标题取 `video-details` 的 `<h1>`、简介取 `post-entry` 文本、演员按 `&` 拆分并去 `Returns`；日期仅见于会员搜索结果（按标题查 `?s=` 后匹配 `article.type-video` 的 `.date`，`January 2, 2006`）；标签含 `talent-value` 年龄（→「N Year Old Woman」）与 `a[rel=tag]` 经 `TAG_MAP` 重命名并追加 `Members Only`；封面取 `video-js` 的 `poster`、番号取首个 `source` 文件名主干，片商固定 `Exploited Teens`。
- `stash_gloryholeswallowmembers.js`：`gloryholeswallow.com`/`cumpsters.com` 会员站点场景页，整段 `Cookie` 头经共享 `cookie_config_schema` 注入并追加 `; warn=true`。`sceneByURL` → `media.url`：标题取 `og:title`（回退 `objectInfo h1`）、`VIP\d?` 追加 `Bonus Scenes`；日期取 `Released` 的 `<span>`，更早评论日期（>4 天）或缺发布日时改用并标 `Estimated Date`；简介取 `objectInfo/content` 段落、标签取 `Tags` 链接；封面取内联 `useimage` 的 `/members/`→`/tour/`（或 `/`）改写并按 `<base>` 绝对化、番号取下载文件名公共前缀；片商按域映射。
- `stash_tokyohot.js`：`tokyo-hot.com`（公开声明式）与 `my.tokyo-hot.com`（会员 Python 结构）双站点。`media.url` 按主机分派：公开页取 `pagetitle h2` 标题、`sentence` 简介、`infowrapper>dl.info` 的 `dd[$tagexists+5]` 日期、`dd[1]/a` 演员、`li.package a[1]` 封面；`my.` 页取 `pagetitle`/`sentence`/`infowrapper//dd` 日期/`vendor` 片商/`type=play` 标签/`cast` 演员（逐页补名并取 `#profile img` 头像为 `profile_path`）/`video @poster` 封面。`media.fragment` 将标题小写并把空白转 `_`，以 4 条正则（多段 N 附 `Part` 号，单段 N/K/KB）提番号 → `product/?q=<code>` 搜索首个 `a.rm` → 复用 `my.` 页解析；标题为 `番号 - [Part N - ]页面标题`。封面与演员头像不作 base64 内嵌，保留原始 URL。
- `stash_pornolab.js`：`pornolab.net` 论坛帖（`div.post-user-message`）场景页。字段以 `<span class="post-b">标签[:]</span>` 为锚点，对 `following-sibling::node()` 复刻 bs4 `get_field_text`（紧邻节点种子 + 追加元素兄弟至 `post-b`/`post-br` 边界，去前导 `:`，无冒号时回退第 2/3 兄弟）。标题取 `Название ролика`（去 `[...]`/`(...)`/`/...`，回退 `post-align>span`、首个 `<span>`、`h1.maintitle`）、片商 `Студия`、番号 `Студийный код фильма`、导演 `Режиссер`、标签 `Жанр`、演员 `В ролях`/`Имя актрисы`（`[,&]` 按括号感知切分并去 `(...)` 别名，姓名→`credits.cast`）；简介以 `startsWith "Описание"` 的标签为界收集文本；封面 `var.postImg@title`。解析前先移除 `div.sp-wrap`/`span.post-hr` 片段的子串。
- `stash_ifeelmyself.js`：`ifeelmyself.com` 站点，合并声明式 `sceneByURL`/`sceneByName`/`sceneByQueryFragment`/`performerByName` 与 Python `sceneByFragment` 文件号检索。`media.url`：命中封面 URL（`/<media_id>/<fm...>.jpg`）时改写为 `flash_player` 播放页再抓 `table.ppss-scene`；标题取 `entryHeading a[1]`、演员 `a[2]`（`_`→空格）、日期取 `blog-title-right`/`entryDatestamp`（`02 Jan 2006`）、简介 `blog_wide_new_text`/`entryBlurb`、标签 `span.tags-list-item-tag`；媒体/艺人 id 由封面路径 `/(\d+)/([fm]\d+)-\d+/` 或 `div#player__*` 解析，据此合成播放页 `id`；片商固定 `I Feel Myself`。标题/简介复刻 `utf8AsCp1252`（Windows-1252 字节重解 UTF-8）。`media.search` 按 `data-scene-id` 去重并跳过 `img.blog-photo-preview` 行。`media.fragment` 从标题/文件名匹配 `[fm]\d{3,5}-\d+` 文件号，按艺人 id 分页（`offset` 每次 +10，上限 300）在搜索结果中依据封面尾部 `/<fN>-<n>.jpg` 找回场景。`performer.search` 取 `entryHeading a[2]` 姓名去重，性别按 `artist_id=f/m` 前缀判定，头像 `bcdn.../artists/<id>.jpg`。上游 `urls`/`files` 片段输入不可用，故只按标题/文件名检索（已记录）。
- `stash_fantiajp.js`：`fantia.jp` 帖子页，`requests.Session` 的 Cookie 保存以读取首页 `set-cookie` 头并经 `Cookie` 头重放复刻（外加首页 `meta[csrf-token]` 的 `X-CSRF-Token` 与 `X-Requested-With`）。`media.url` 取 `/posts/<id>` → `api/v1/posts/<id>` 的 `post`：标题 `title`、简介 `comment`、封面 `thumb_micro`（去 `micro_`）、日期 `posted_at`（RFC 1123 固定字段正则取日历日期）、标签 `tags`、演员 `fanclub.creator_name`（头像 `fanclub.user.image.large`，`/images/fallback/` 默认图丢弃）；片商 `fanclub.name`，父级 `Fantia` 因模型无字段丢弃。`gallery.url` 复用同一帖子数据映射图库（标题/简介/封面/日期/片商字符串/标签/演员链接）。无搜索/片段入口（上游未声明）。
- `stash_aebn.js`：`aebn.com`/`gay.aebn.com`/`straight.aebn.com`/`mansurfer.tv` 站点，合并声明式 `performerByURL` 与 Python `sceneByURL`。上游 `requests.Session` 的静态 `ageGated=true` Cookie 改为显式 `Cookie` 头。`sceneByURL` → `media.url`：`movie_page_url` 归一化（`/movies/` 去片段；ManSurfer `?movieId=&genreId=` 按题材分发到 `https://<genre>.aebn.com/<genre>/movies/<id>`），电影页解析标题/简介/时长/类别/封面/演员/导演/片商（去尾逗号），`#scene-N`（按 id）与 `#rl_N`（按序号）片段解析章节标题（缺失时「电影名, 章节名」）/时长/演员/标签（章节标签 + 电影类别）/封面（去查询串取全分辨率）。`performer.url` 取演员页姓名/性别（`TS`→`transgender_female`，其余按模型枚举清洗）/别名/`link[rel=canonical]` 与 Twitter URL/生日（`Month D, YYYY`）/身高体重（取括号内 cm/kg）/种族（`White`→`Caucasian`）/眼睛/头发/简介/头像（`//`→`https://` 去查询串）。`groupByURL`（group 资源）、`production_date` 子请求（无模型字段）、Cast 上的演员 URL 与片段 `groups` 未迁移。

三十五脚本能力均 `default_enabled: false`，输入主机写入 `manifest.domains`；FetishKitsch/Williamhiggins/MilitaryClassified/VNAGirls/ModelCentroAPI/Fundorado/AMAMultimedia/AuntJudys/Got2Pee/PetersKingdom/PremiumBukkake/BellesaPlus/CathysCraving/ExploitedTeens/GloryHoleSwallowMembers/PornoLab 为 `media: ["url"]`，Tokyohot 为 `media: ["url", "fragment"]`（公开页声明式 + `my.` 页片段番号解析），MilkyCat 为 `media: ["search", "url", "fragment"]`，Babepedia 为 `performer: ["search", "url"]`，AnimeCharactersDatabase 为 `performer: ["search", "url"]`，Fit18 为 `media: ["url"]` + `performer: ["url"]`，KB Productions 为 `media: ["url"]` + `performer: ["url"]`，AnalVids 为 `media: ["url", "fragment"]` + `performer: ["url"]`，MilfVR 为 `media: ["search", "url"]`，IFeelMyself 为 `media: search/url/fragment` + `performer: ["search"]`，FantiaJp 为 `media: ["url"]` + `gallery: ["url"]`，AEBN 为 `media: ["url"]` + `performer: ["url"]`，RealityLovers 为 `media: search/url/fragment` + `performer: ["url"]`，NastyClub 为 `media: search/url/fragment`，MarsMedia 为 `media: search/url/fragment` + `gallery: ["url"]` + `performer: search/url`，Redgifs 为 `media: search/url/fragment` + `image: url/fragment`，SARJ-LLC 为 `media: search/url` + `gallery: url` + `performer: search/url`，AVMoo 为 `media: ["url"]` + `performer: ["url"]`，NoodleDude 为 `media: ["url"]` + `performer: ["url"]`，RealJamVR 为 `media: search/url` + `gallery: ["url"]` + `performer: ["url"]`。缺失数据抛错而非返回空结果（搜索无匹配例外，返回空列表）。

## 更新语义

每次请求扫描目录，对比源码缓存模块元数据，变更后重新检查；执行时重新建立独立沙箱，不共享 Cookie、全局变量或模块状态。一次聚合请求持有脚本源码快照，进行中的请求不受后续升级和删除影响。

PUT 成功表示语法、导出与元数据校验通过，执行能否适配上游还需真实调用验证；版本字符串由脚本维护，PUT 不实施版本排序、自动下载或自动更新。相同路径的文件替换即升级，删除即卸载。
