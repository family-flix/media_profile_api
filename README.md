# Media profile API

Rust HTTP 服务，通过可热更新的 JavaScript 脚本并发搜索影视资料、获取详情和分集。运行时内嵌 QuickJS，无需 Node.js、浏览器或数据库。

原 TypeScript 源码暂留作迁移参考，已退出启动链路。旧的分析、榜单、豆瓣、数据库写入及静态资源接口没有迁移；TMDB 通过统一的脚本来源接入；调用方需改用下面的 `search` / `details` 契约。旧 `yarn.lock`、Prisma 和前端构建配置也不用于 Rust 服务。

## 启动

需要 Rust 1.95 或更高版本。在仓库根目录运行：

```sh
cargo run --locked
```

默认监听 `http://127.0.0.1:3201`。生产构建：

```sh
cargo build --release --locked
./target/release/media-profile-api
```

部署时同时保留 `scripts/`，或设置 `SCRIPTS_DIR` 指向可写的脚本目录。脚本不会从其他项目路径加载，不需要检出参考仓库。`npm run dev/build/start` 为 Cargo 命令的快捷入口；`npm test` 同时运行 Rust 和前端测试。

## 前端页面

服务启动后访问 **http://127.0.0.1:3201/**，旧地址 `/profile/home/index` 同样可用。页面布局参考原版的[电影资料](e1.png)和[剧集资料](e2.png)：上方搜索与横排海报，下方展示选中作品的简介、演职员和分集。

前端源码位于 `frontend/`，使用纯 JavaScript ES 模块，无构建工具和第三方运行时依赖：`model.mjs` 管理接口请求、状态、翻页及请求取消，`view.mjs` 渲染页面并绑定交互，`style.css` 负责桌面和手机布局。页面通过同源 `/scripts`、`/search`、`/details` 接口工作，无需另启前端服务或配置跨域。静态资源编译进 Rust 程序，修改前端后需重新运行 `cargo run`；来源脚本仍然热加载。

输入关键词搜索，可选择一个或多个来源，或勾选“包含成人来源”。不选择来源时使用服务默认聚合与排序。点击结果海报获取详情；剧集可切换季并查看分集，来源网站与分集链接在新标签页打开。部分来源失败会保留其他搜索结果并显示可展开的错误原因。查询条件保存在页面 URL，复制链接或刷新可恢复查询。翻页对应各来源的当前页，页面不推测完整页数。

可用 Node.js 20+ 运行前端状态测试：`npm run test:frontend`。`npm test` 运行 Rust 和前端测试。

## 搜索与详情

```sh
# 并发搜索默认的七个普通影视、短剧、资料来源
curl --get 'http://127.0.0.1:3201/search' --data-urlencode 'keyword=三体'

# 指定来源，可用逗号选择多个；page 为各来源的页码
curl --get 'http://127.0.0.1:3201/search' \
  --data-urlencode 'keyword=三体' --data-urlencode 'sources=youku,bilibili,iqiyi' \
  --data-urlencode 'page=1'

# id 原样使用该来源搜索返回的 id
curl --get 'http://127.0.0.1:3201/details' \
  --data-urlencode 'source=hongguo' --data-urlencode 'id=7688352674999176254'

# 查看已安装脚本、版本、域名与加载错误
curl 'http://127.0.0.1:3201/scripts'
```

`/api/v1/search`、`/api/v1/details` 是同一接口的别名。`keyword` 也接受 `q`；搜索来源也接受 `source` / `platform`；详情来源也接受 `platform`。

搜索返回示例（字段值仅用于说明契约）：

```json
{
  "code": 0,
  "msg": "",
  "data": {
    "page": 1,
    "results": [
      { "source": "hongguo", "id": "7688352674999176254", "media_type": "tv", "adult": false, "name": "剧名", "original_name": null, "homepage": "https://hongguoduanju.com/detail?series_id=7688352674999176254", "overview": "剧情简介", "poster_path": null, "backdrop_path": null, "first_air_date": null, "original_language": null, "origin_country": [], "genre_ids": [], "popularity": null, "vote_average": null, "vote_count": null, "year": null }
    ],
    "returned_results": 1,
    "total_results": null,
    "total_pages": null,
    "sources": [
      { "source": "hongguo", "version": "1.1.1", "weight": 0, "elapsed_ms": 123, "count": 1, "error": null }
    ],
    "script_errors": {}
  }
}
```

未指定 sources/source/platform 时，全部来源执行完成后按名称匹配度排序：完全匹配 > 前缀匹配 > 包含关键词 > 其他；忽略大小写、空白和标点，同类非完全匹配的标题越短越靠前。匹配度相同再按来源 manifest.weight 降序排列；两者都相同则保留原有顺序。不跨站去重。显式指定来源时保留原有的按来源 ID 合并和各站原始顺序。部分来源失败仍返回 HTTP 200，同时在 `sources[].error` 中报告；全部失败返回 HTTP 502、`code: 1002`，仍保留各来源的错误。合法的空结果算成功；验证页、结构不匹配不会被当作空结果。

搜索和详情使用 [TMDB 风格的统一数据结构](docs/schema.md)，由 Rust 强类型校验。电影使用 `title / original_title / release_date`，剧集使用 `name / original_name / first_air_date`，独立视频为 `media_type: "video"` 扩展。简介为 `overview`，图片为 `poster_path / backdrop_path`，演员为 `credits.cast`。剧集详情内包含 `seasons[].episodes`，分集使用 `name`、`episode_number`、`season_number`、`air_date`、`still_path`、`runtime`（分钟）。

缺失评分、日期、季号等标量返回 `null`；来源 ID 仍为字符串，图片路径为完整 URL。聚合接口尚未汇总可直接合并的全量计数（TMDB 还会过滤人物结果），所以 `total_results / total_pages` 为 `null`，`returned_results` 仅为本页合并数量。优酷未提供目录的提示放入详情 `warnings`，未上映作品可返回空 `seasons`。提供官网资料和链接，不代理视频或解除播放权限。

**字段迁移：**搜索的 `data.list` 已改为 `data.results`；旧 `url / cover / description / type / actors / order / published` 分别改为 `homepage / poster_path / overview / media_type / credits.cast / episode_number / air_date`，旧脚本与调用方需要同步更新。

搜索词长度 1–80 字，`page` 为 1–50。参数错误返回 400，未知详情来源返回 404，无可用脚本返回 503，上游/脚本执行失败返回 502。框架对缺失/无法解码的查询参数、无效 JSON 等提取错误使用其默认错误响应；业务错误使用 `{code,msg,data}`。

## 内置来源

| 分类 | 来源 ID | 详情 ID |
| --- | --- | --- |
| 视频 | `youku` | showId 或搜索返回的优酷页面 URL |
| 视频 | `bilibili` | season_id，兼容 ss 编号和番剧播放 URL；搜索番剧、影视两类 |
| 视频 | `iqiyi` | 数字 albumId 或搜索返回的爱奇艺播放页 URL |
| 视频 | `qq` | coverId |
| 视频 | `mgtv` | collection_id/video_id |
| 短剧 | `hongguo` | series_id |
| 影视资料 | `tmdb` | movie:电影ID 或 tv:剧集ID，例如 movie:550、tv:1399 |
| 成人影视 | `avmoo`、`javbus`、`javlibrary`、`jabletv`、`pornhub`、`xvideos`、`youporn`、`redtube`、`tube8`、`eporner` | 搜索返回的站内路径，含查询参数时须 URL 编码 |
| 社区详情来源 | `javdb`（成人分类） | 搜索返回的 /v/站内ID，也接受对应的 JavDB 完整 URL |

成人来源默认不参与聚合。可以指定 `sources=javbus,eporner`，或传 `include_adult=true` 搜索全部已安装来源。成人来源通过静态页面的影片卡片和 JSON-LD / Open Graph / 页面字段提取资料。

Eporner 和 Pornhub 的网页搜索会用 HTTP 404 表示无匹配。脚本仅在命中各站明确的空搜索页标记时返回空列表，不把推荐卡片当作结果；普通错误路径、无法识别的 404、验证页和详情 404 仍报告来源错误。

### Stash 社区详情脚本

新增 `scripts/javdb.js`，将 Stash CommunityScrapers 的 JavDB 中英文规则改编为当前运行器可直接执行的纯 JS 来源，无需安装或运行 Stash。使用现有 `/search?...&sources=javdb` 搜索，再将返回的 id 原样交给 `/details?source=javdb&id=...`；也可以在前端来源菜单选择 JavDB 后查询和点击海报查看详情。它属于成人分类，默认聚合不启用。

搜索返回标题、封面、站内 ID、作品编号 `catalog_number`。详情补充发行日期、时长（分钟）、原名、演员 `credits.cast`、导演 `credits.crew`、分类 `genres` 和片商/发行方 `production_companies`。来源分类没有 TMDB 编号时保持 id=null，不伪造评分或剧集季数；canonical URL 与请求 ID 不匹配会报错。前端已展示编号、片商与导演。

脚本声明可选 `cookie` 和 `language`（zh/en，默认 zh），例如 `SCRIPT_CONFIG={"javdb":{"language":"zh","cookie":"填写自己的有效 Cookie"}}`。实际配置仍通过环境变量或 `.env` 读取，修改配置后需重启服务；脚本内容可热更新。验证页、登录页和 403 会明确失败，该脚本不处理浏览器验证。

该脚本基于上游 AGPL-3.0 规则改编，完整许可证、参考提交及修改记录见 [第三方声明](THIRD_PARTY_NOTICES.md)。本次先适配 JavDB；Stash 社区的其他站点和 Python/YAML 刮削器需要逐一转换和验证。

红果上游会混入关联推荐，脚本只保留标题包含关键词的条目（忽略大小写和空白），仅简介相关的推荐不会算命中。筛选范围为上游当前页；没有标题命中时返回空列表，不额外遍历其他页。

在线可用性取决于站点接口、网络地域、Cookie 与验证状态。当前没有浏览器验证后端；参考库中需要浏览器才能访问的来源，在验证页会明确失败。离线夹具覆盖解析和生命周期，不代表全部来源已通过线上巡检。

## 使用 TMDB

```sh
curl --get 'http://127.0.0.1:3201/search' --data-urlencode 'keyword=Fight Club' --data-urlencode 'sources=tmdb'
curl --get 'http://127.0.0.1:3201/details' --data-urlencode 'source=tmdb' --data-urlencode 'id=movie:550'
curl --get 'http://127.0.0.1:3201/details' --data-urlencode 'source=tmdb' --data-urlencode 'id=tv:1399'
```

TMDB 搜索同时查询电影和剧集，过滤人物，并参与默认聚合搜索。ID 加上 `movie:` / `tv:` 前缀以区分不同类型中相同的数字 ID；详情必须原样使用搜索返回的 ID。详情包括分类、评分、演职员和原始语言，剧集逐季读取全部分集（含第 0 季特别篇）。图片统一转换为完整 URL。

默认向 TMDB 请求 `include_adult=false`，传 `include_adult=true` 时允许成人结果，并保留上游 adult 标记。特别篇不计入 number_of_episodes 的常规分集校验。单次详情仍受全服务时限、128 次 HTTP 和 10000 集上限约束；季数超过 127 会明确失败，较长剧集可能需要增加 SCRIPT_TIMEOUT_MS，不返回伪装完整的部分目录。

来源权重在脚本的 `manifest.weight` 中声明，为整数；未声明默认 `50`。内置 TMDB 为 `100`、红果为 `0`，其余来源默认 `50`。修改脚本后会热加载新权重；`/scripts` 和搜索 `data.sources[].weight` 可查看当前值。权重用于匹配度相同的结果，不能让无关标题超过名称精确命中的结果。

## 添加、升级和移除脚本

直接将遵循[脚本契约](docs/scripts.md)的 `<id>.js` 放进 `SCRIPTS_DIR`；替换或移除文件后，下一请求自动生效，无需重启。手工更新建议先写临时文件再 `mv`，避免请求读到半个文件。无效文件显示在 `/scripts` 的 `errors`，不影响其他来源；手工覆盖为无效文件后该来源会停止可用。

管理 API 默认关闭。启用时设置仅供管理员使用的令牌：

```sh
ADMIN_TOKEN='replace-with-a-long-random-token' cargo run --locked
```

另一个终端安装或覆盖升级本仓库的优酷脚本：

```sh
export ADMIN_TOKEN='replace-with-a-long-random-token'
python3 -c 'import json,pathlib; print(json.dumps({"source":pathlib.Path("scripts/youku.js").read_text()}))' \
  | curl -X PUT 'http://127.0.0.1:3201/scripts/youku' \
      -H "Authorization: Bearer $ADMIN_TOKEN" -H 'Content-Type: application/json' --data-binary @-
```

`DELETE /scripts/youku` 使用相同鉴权。PUT 校验 ES 模块、`manifest` 和两个函数导出后原子替换文件，失败保留旧版本；无需递增版本号，也允许显式安装旧版本。GET `/scripts` 不需要管理令牌，不返回脚本配置或 Cookie。管理接口仅供可信管理员安装代码，来源脚本允许请求其声明的公开域名。

## 配置

每个脚本可导出 FindRSS 风格的 `config_schema`，声明必填项、默认值、类型、枚举、范围、格式及 `writeOnly` 敏感字段。声明随 `/scripts` 返回，实际值只传入该来源的 `ctx.config`。服务会在执行前补默认值并校验。TMDB 声明必填 api_key 和默认 zh-CN 的 language，其余内置站点声明可选 Cookie。详见[脚本配置声明](docs/scripts.md#声明脚本配置)。

启动时自动读取当前目录的 `.env`，进程环境变量优先。`.env` 已被 Git 忽略；可参考 [.env.example](.env.example)。`TMDB_API_KEY` 会映射到 `SCRIPT_CONFIG.tmdb.api_key`，仅提供给 ID 为 `tmdb` 的脚本，且覆盖其中已有的 api_key。内置 `tmdb` 脚本使用该配置；未配置密钥时该来源会报告错误，其他来源仍独立执行。默认语言为 `zh-CN`，可通过 `SCRIPT_CONFIG` 的 `{"tmdb":{"language":"en-US"}}` 修改。

| 环境变量 | 默认值 | 用途 |
| --- | --- | --- |
| `HOST` | `127.0.0.1` | 监听地址，对外提供服务时显式设置 |
| `PORT` | `3201` | HTTP 端口 |
| `SCRIPTS_DIR` | `scripts` | 脚本目录，相对当前工作目录 |
| `SCRIPT_TIMEOUT_MS` | `15000` | 每次执行总时限，100–120000 毫秒；并发队列另等待至多相同时长 |
| `MAX_CONCURRENCY` | `8` | 全服务最多同时执行的脚本数，1–64 |
| `ADMIN_TOKEN` | 未设置 | 脚本写入/删除的 Bearer 令牌；未设置时禁用写接口 |
| `SCRIPT_CONFIG` | `{}` | 按来源 ID 保存的 JSON 配置，例如 `{"bilibili":{"cookie":"..."}}`；不要将真实凭据提交进仓库 |
| `TMDB_API_KEY` | 未设置 | TMDB v3 API Key，映射到 tmdb 脚本的 config.api_key |

每次执行使用独立 QuickJS 上下文，64 MiB JS 内存、512 KiB 栈，最多 128 次 HTTP 请求；单请求响应/最终 JSON 上限 8 MiB，单脚本 512 KiB，搜索最多 500 条、详情最多 10000 集。HTTP 仅支持 GET/POST/HEAD 和脚本声明的精确 HTTPS 域名，禁止私网 DNS 结果、非 443 端口和跨域重定向；最多跟随 5 次同源 GET/HEAD 重定向。默认不使用系统代理，响应需为 UTF-8。

## 验证

```sh
cargo test --locked
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
```

测试覆盖 18 个脚本的模块契约、搜索/详情回包、分集校验、超时、域名/IP 限制、管理鉴权、失败升级保留旧版、文件热更新与移除、并发聚合和部分失败。本次在线验证结果与限制见[验证记录](docs/validation.md)。

运行机制参考 `/Users/mayfair/Documents/other/findrss` 的独立上下文与宿主能力模式；适配脚本来源及许可证见 [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)。
