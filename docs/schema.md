# 统一数据结构

字段语义参考 TMDB 的[电影详情](https://developer.themoviedb.org/reference/movie-details)、[剧集详情](https://developer.themoviedb.org/reference/tv-series-details)、[季详情](https://developer.themoviedb.org/reference/tv-season-details)及[搜索流程](https://developer.themoviedb.org/docs/search-and-query-for-details)。结构定义在 [src/models.rs](../src/models.rs)，脚本输出经过反序列化、校验，再序列化为规范结果。

这是本站多来源契约，不是 TMDB API 的直接替代：`tmdb` 脚本查询 TMDB，其他来源独立获取资料；不自动把其他来源 ID 或分类标签匹配成 TMDB ID，不提供人物搜索、预算、票房等数据。

## 搜索

`GET /search?keyword=...` 的 `data`：

| 字段 | 类型 | 含义 |
| --- | --- | --- |
| `page` | integer | 请求的各来源页码 |
| `results` | MediaSummary[] | 本页合并的结果；未指定来源时按名称匹配度、来源权重排序 |
| `returned_results` | integer | 本页合并数量 |
| `total_results`、`total_pages` | null | 聚合接口未收集可直接合并的完整总量，不以本页长度代替 |
| `sources` | object[] | 各来源的版本、weight、耗时、数量和错误 |
| `script_errors` | object | 脚本加载错误 |

`MediaSummary` 公共字段：

| 字段 | 类型 | 约定 |
| --- | --- | --- |
| `id` | string | 来源记录 ID，可能是长数字、不透明字符串或站内路径；TMDB 使用 movie:数字 / tv:数字 |
| `source` | string | 来源脚本 ID，与 id 一起标识媒体；由 Rust 注入 |
| `media_type` | movie / tv / video / music / book | video 是本站对独立视频的扩展；music 表示专辑，book 表示图书 |
| `adult` | boolean | 成人来源强制为 true；其他来源保留上游 adult 标记，缺失时为 false |
| `homepage` | string | 来源官网 HTTP/HTTPS 完整链接，不含用户名密码 |
| `overview` | string / null | 简介 |
| `poster_path`、`backdrop_path` | string / null | 完整 HTTP/HTTPS 图片 URL，可直接显示，无需拼接 TMDB 图片域名 |
| `original_language` | string / null | 已知时使用 ISO 639-1 小写代码，不根据站点所在地推断 |
| `genre_ids` | integer[] | 仅用于确实已知的 TMDB genre ID；未知为空 |
| `popularity` | number / null | 未取得同等语义的数据时为 null |
| `vote_average` | number / null | 0–10；未知为 null，不用 0 冒充未知评分 |
| `vote_count` | integer / null | 未知为 null |
| `year` | integer / null | 本站扩展；仅知道年份时保留，不补造 01-01 |

各类型补充字段：

| media_type | 名称 | 原名 | 首发日期 | 其他 |
| --- | --- | --- | --- | --- |
| movie | `title: string` | `original_title: string/null` | `release_date: string/null` | `catalog_number` 可选扩展 |
| tv | `name: string` | `original_name: string/null` | `first_air_date: string/null` | `origin_country: string[]`，ISO 3166-1 alpha-2 大写代码 |
| video | `title: string` | `original_title: string/null` | `release_date: string/null` | 本站独立视频扩展 |
| music | `title: string` | `original_title: string/null` | `release_date: string/null` | 专辑；采用与 movie 相同的字段形状 |
| book | `title: string` | `original_title: string/null` | `release_date: string/null` | 图书；采用与 movie 相同的字段形状，出版社放入 `production_companies`，作者放入 `credits.crew` |

不同时输出 title 和 name，也不把当前名称自动填进原名。日期为有效的 `YYYY-MM-DD`；上游 ISO 时间戳使用原日期部分。

movie/video 另有可选扩展 `catalog_number: string/null` 表示来源明确提供的作品编号，缺失为 null；它与 id、TMDB 编号不同，不从标题猜测。

### 实时搜索帧

`GET /ws/search`（别名 `/api/v1/ws/search`）接受与 `/search` 相同的查询参数。参数与来源校验在升级前完成，失败时按普通 HTTP 错误（同 `/search` 的错误 `code`/`msg`）返回，不建立连接。连接建立后，服务端随各来源完成逐条推送 JSON 文本帧，最后推送一帧并主动关闭：

| 帧 `type` | 字段 | 含义 |
| --- | --- | --- |
| `source` | `source`、`version`、`weight`、`elapsed_ms`、`count`、`error`、`results` | 该来源完成时的状态与结果；`error` 非 null 时 `results` 为空数组 |
| `done` | `page`、`returned_results`、`results`、`sources`、`script_errors`、`all_failed` | 全部来源完成后的最终合并结果 |

`done.results` 与同步 `/search` 的 `data.results` 排序一致（指定来源时保留来源原始顺序，否则按名称匹配度、来源权重）；`done.sources`、`done.script_errors` 与 `/search` 结构相同。`all_failed` 为 true 表示没有任何来源成功（对应 HTTP 同步接口的 502）。前端 `source` 帧可边到边渲染，`done` 帧用于定稿与翻页判断。

## 详情

`GET /details?source=...&id=...` 返回 `data: MediaDetails`，包括对应类型的全部摘要字段，并增加：

| 字段 | 类型 | 含义 |
| --- | --- | --- |
| `genres` | `{id: integer/null, name: string}[]` | 上游只提供分类名称时 id 为 null，不编造 TMDB 编号 |
| `credits` | `{cast: Cast[], crew: Crew[]}` | 人物信息，未知列表为空 |
| `production_companies` | Company[] | 片商/制作或发行公司，未知为空列表 |
| `status` | string / null | 上游明确提供的发行状态 |
| `warnings` | string[] | 已取得媒体资料但未取得正片目录等限制 |
| `runtime` | integer / null | 仅 movie/video，单位分钟；需要换算时四舍五入 |
| `number_of_seasons` | integer / null | 仅 tv，只有明确得知整个系列总季数时才填；不计第 0 季特别篇 |
| `number_of_episodes` | integer / null | 仅 tv，只有明确得知整个系列总集数时才填；TMDB 不计第 0 季特别篇 |
| `seasons` | Season[] | 仅 tv，已加载的季/来源专辑，包含分集 |

`Cast`：`id`、`name`、`character`、`order`、`profile_path`；只有姓名为必需值，其他未知为 null。`Crew`：`id`、`name`、`job`、`department`、`profile_path`。人物 ID 为来源字符串 ID；TMDB 来源会保留其真实人物 ID，其他来源不会自动匹配。

`Company`：`id: string/null`、`name: string`、`logo_path: string/null`、`origin_country: string/null`。图片为完整 URL，国家为已知的 ISO 3166-1 alpha-2 大写代码；来源只提供名称时，其余字段保持 null。TMDB 来源保留公司 ID；其他来源不自动匹配 TMDB 公司编号。

`Season`：

| 字段 | 类型 | 含义 |
| --- | --- | --- |
| `id`、`name` | string / null | 来源专辑 ID、名称 |
| `season_number` | integer / null | 明确给出的季号；0 为特别季，未知保持 null |
| `overview`、`air_date`、`poster_path` | string / null | 简介、日期、完整海报 URL |
| `episode_count` | integer / null | 该来源专辑的目录条数，不代表整个系列的总集数 |
| `episodes` | Episode[] | 已取得的分集，保留上游集序 |

`Episode`：`id: string`、`name: string`、`homepage: string`、`episode_number: integer`、`season_number: integer/null`、`overview: string/null`、`air_date: string/null`、`still_path: string/null`、`runtime: integer/null`、`vote_average: number/null`、`vote_count: integer/null`。runtime 为分钟；episode_number 从 1 开始，同季内不重复，season_number 必须与所属季相同。

来源通常只返回一个专辑的分集，因此可能出现一个 season_number 为 null 的季对象。这表示已经取得该专辑目录，但没有认定它是整个系列的“第一季”。未上映且没有目录的作品可返回空 seasons；未取得整个系列总量时不根据已加载条数猜测。

## 演员、图库与图片

演员、图库、图片各自使用独立模型（[src/models.rs](../src/models.rs)），不塞进 movie/video。它们都由 Rust 注入 `source`；成人来源把 `adult` 强制为 true。`id` 为来源字符串 ID，图片字段为完整 HTTP/HTTPS URL，日期为 `YYYY-MM-DD`，缺失值为 null。关联关系用来源 performer ID 保留，不自动匹配到其他来源。

`Performer`（`GET /performer/search` 返回数组，`GET /performer/details` 与 `/performer/details/url`、`POST /performer/fragment` 返回单个对象，并附 `warnings` 与 `works`；`GET /performer/works` 以 `MediaSummary` 数组分页返回同一列表）：

| 字段 | 类型 | 约定 |
| --- | --- | --- |
| `id`、`name` | string | 必填；`name` 为表演者名称 |
| `source`、`adult` | string、boolean | 由 Rust 注入 / 依来源分类 |
| `disambiguation` | string / null | 重名区分说明 |
| `aliases` | string[] | 别名 |
| `urls` | string[] | 来源提供的演员主页链接 |
| `image` | string / null | 头像完整 URL |
| `gender` | string / null | 归一为 `male`/`female`/`transgender_male`/`transgender_female`/`intersex`/`non_binary`/`unknown` |
| `birth_date`、`death_date` | string / null | 出生/逝世日期 |
| `ethnicity`、`country`、`eye_color`、`hair_color`、`measurements`、`tattoos`、`piercings` | string / null | 自由文本资料 |
| `height`、`weight` | integer / null | 厘米 / 千克；未知为 null，不做换算 |
| `overview` | string / null | 简介 |
| `works` | MediaSummary[] | 仅详情入口返回：关联作品的第一页（当前 r18dev 为最新 20 条）；完整分页用 `GET /performer/works` |
| `warnings` | string[] | 已取得资料但受限的说明（仅详情入口） |

`Gallery`（`GET /gallery/details`、`/gallery/details/url`、`POST /gallery/fragment`）：

| 字段 | 类型 | 约定 |
| --- | --- | --- |
| `id` | string | 必填来源 ID |
| `source`、`adult` | string、boolean | 同上 |
| `title`、`overview`、`studio` | string / null | 标题、简介、片商 |
| `homepage`、`image` | string / null | 来源链接、封面完整 URL |
| `date` | string / null | 日期 |
| `rating` | number / null | 0–10；未知为 null |
| `tags` | string[] | 分类标签名 |
| `performer_ids` | string[] | 关联演员的来源 performer ID |
| `performers` | `{id: string/null, name: string/null, image: string/null}[]` | 详情内联关联；至少提供 id 或 name |
| `warnings` | string[] | 已取得资料但受限的说明 |

`Image`（`GET /image/details`、`/image/details/url`、`POST /image/fragment`）字段同 Gallery，另有 `catalog_number: string/null` 表示来源明确提供的作品编号，规则与 media 的 `catalog_number` 相同。

一个资源只有在 manifest 的 `capabilities` 声明并由模块导出对应函数时才可调用；未声明的操作在路由处返回 400，执行期上游失败返回 502，不以空结果代替。

## 迁移

| 旧字段 | 新字段 |
| --- | --- |
| 搜索 `data.list` | `data.results` |
| `type` | `media_type`；短剧按 tv，成人标记独立放 adult |
| `url` | `homepage` |
| `description` | `overview` |
| `cover` | 媒体 poster_path，分集 still_path |
| `actors` | `credits.cast` |
| 详情根对象 `episodes` | `seasons[].episodes` |
| 分集 `title / order / published / duration` | `name / episode_number / air_date / runtime`；原 duration 秒需换算为分钟 |
| `episode_error` | `warnings[]` |

动态脚本的返回格式也必须迁移。缺少 media_type、名称字段用错、日期不合法、重复集号、负数时长等都会作为该来源的执行错误。未定义字段会被丢弃，不再作为任意 JSON 透传；这次字段变更会影响使用旧结果结构的客户端。
