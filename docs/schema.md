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
| `media_type` | movie / tv / video | video 是本站对独立视频的扩展 |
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

不同时输出 title 和 name，也不把当前名称自动填进原名。日期为有效的 `YYYY-MM-DD`；上游 ISO 时间戳使用原日期部分。

movie/video 另有可选扩展 `catalog_number: string/null` 表示来源明确提供的作品编号，缺失为 null；它与 id、TMDB 编号不同，不从标题猜测。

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
