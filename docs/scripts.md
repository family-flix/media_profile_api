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

实际值仍配置在 `SCRIPT_CONFIG[来源ID]`；TMDB 也可用 `.env` 的 `TMDB_API_KEY`。`GET /scripts` 的每个来源包含 `config_schema`，管理端可据此生成表单；接口不返回实际配置。`writeOnly` 是敏感输入提示，不是加密存储；不要把真实密钥写进脚本、default 或 examples。当前没有增加表单界面或配置写入 API。

支持 FindRSS 配置表单使用的 JSON Schema 子集：`object/array/string/number/integer/boolean`、`properties`、`required`、布尔 `additionalProperties`、`items`、标量 `enum`、`enumDescriptions`、`default`、`title/description/writeOnly`、`minLength/maxLength/pattern`、`minimum/maximum`、`minItems/maxItems`；`$schema/$id` 仅为元数据，不读取外部资源。不支持 `$ref`、oneOf、anyOf 等组合规则，遇到未支持关键字会拒绝加载。

根类型必须为 object，每个 object 必须声明 properties；数组必须声明 items。默认值和 enum 项本身也会校验。嵌套最多 8 层，配置应用默认值前后均不得超过 32 KiB UTF-8。只为缺失字段填默认值，显式的 false、0 和空数组会保留；嵌套默认值适用于已有对象，或带对象 default 的字段，不会凭空创建没有默认值的可选对象。未导出 schema 的旧脚本只能接收空配置。

普通站点脚本复用核心模块的 Cookie 声明：

```js
export { cookie_config_schema as config_schema } from "@media/core";
```

## 输入和输出

`manifest` 必须包含 `id`、`name`、`version`、`category`、`domains`，可选 `weight` 为整数，默认 50；分类只允许 `video`、`short-drama`、`adult`，域名为精确小写主机名，不能使用通配符或 IP。

`weight` 属于来源元数据，不属于 ctx.config。未指定来源的聚合搜索先比较名称匹配度，再按来源 weight 降序；内置 TMDB=100、红果=0，其余默认 50。修改后热加载生效，/scripts 会返回权重。

模块顶层只做声明和纯初始化。安装/加载检查期间不可请求网络。`search` 和 `details` 必须同时导出，可以是普通或 async 函数。顶层、Promise 和函数执行均受时限和内存限制。

| 方法 | 输入 | 输出 |
| --- | --- | --- |
| `search(ctx)` | `{keyword, page, include_adult, config}` | 媒体对象数组 |
| `details(ctx)` | `{id, config}` | 单个媒体对象 |

`config` 是 `SCRIPT_CONFIG[manifest.id]`，不存在时为 `{}`。`cookie` 配置由 `http` / `json` 自动加入 Cookie 请求头；脚本明确提供 Cookie 头时以脚本值为准。凭据只应配置给可信脚本。没有 `fetch`、DOM、URL、定时器、控制台等浏览器全局 API，请使用核心模块。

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
| `absolute(value,base)` | 解析 HTTP/HTTPS URL，空值返回 `""`，支持 `//` 地址 |
| `clean(value)` | 去标签、常见实体与多余空白 |
| `item(id,name,homepage,extra)` | 创建媒体对象；extra.media_type 为 movie / tv / video，默认 video；自动选择 title 或 name |
| `episode(id,name,homepage,extra)` | 创建分集；extra 必须提供 episode_number，runtime 为整分钟 |
| `tv_details(summary,episodes,extra)` | 将一个来源专辑的完整分集放入 seasons；未知季号保持 null，已知季号通过 extra.season_number 传入 |
| `credits(names)` | 将姓名列表转换为 credits.cast；未知人物 ID、角色、头像保持 null |
| `date(value)` | 日期或 ISO 时间戳转为 YYYY-MM-DD；无值返回 null，非法格式报错 |
| `require_array(value,label)` | 要求上游值是数组，失败抛错 |
| `match_id(value,regexp,label)` | 匹配 ID；返回第一个捕获组或整个匹配 |
| `check_page(html)` | 识别常见访问验证页 |
| `html_source(options)` | HTML 影片搜索/详情的共同逻辑，配置示例见成人来源脚本 |

HTTP options 支持 `method`、字符串 `body`、字符串键值 `headers`、`timeout_ms`、`include_headers`。单次默认超时 10 秒且不超过脚本剩余时限。HTTP 非 2xx、网络错误、非法 URL、域名和私网访问均抛错。仅显式设置 `allow_not_found:true` 时允许读取 404 的回包文本及状态，用于识别来源约定的空搜索页；调用者必须检查明确的空结果标记，否则仍报错。403 等其他错误不受该选项影响。不要使用 Host、Content-Length、Connection、Transfer-Encoding、Proxy-Authorization 请求头。

`Result`、`RSSScript`、`utils`、`context`、`from_result`、`from_feed` 用于适配参考库的分集解析器，不是整个 FindRSS RSS 运行时；不能直接安装未经改造的 RSS 脚本。`from_feed` 将参考脚本倒序的分集还原为上游集序并放入季结构，将目录错误映射到 `warnings`。`tv_details` 只描述已经加载的来源专辑，不推断整个系列的季数和总集数；这些数量只有上游明确给出时才能提供。业务逻辑和状态由脚本维护；如以后添加 HTML View，只负责渲染，并为每个节点声明有意义的 `data-n`。

## 更新语义

每次请求扫描目录，对比源码缓存模块元数据，变更后重新检查；执行时重新建立独立沙箱，不共享 Cookie、全局变量或模块状态。一次聚合请求持有脚本源码快照，进行中的请求不受后续升级和删除影响。

PUT 成功表示语法、导出与元数据校验通过，执行能否适配上游还需真实调用验证；版本字符串由脚本维护，PUT 不实施版本排序、自动下载或自动更新。相同路径的文件替换即升级，删除即卸载。
