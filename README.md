# Media profile API

Rust HTTP 服务，通过可热更新的 JavaScript 脚本并发搜索影视资料、获取详情和分集。运行时内嵌 QuickJS，无需 Node.js、浏览器或数据库。

原 TypeScript 源码暂留作迁移参考，已退出启动链路。旧的分析、榜单、数据库写入及静态资源接口没有迁移；TMDB、豆瓣（影视/音乐/图书）通过统一的脚本来源接入；调用方需改用下面的 `search` / `details` 契约。旧 `yarn.lock`、Prisma 和前端构建配置也不用于 Rust 服务。

## 启动

需要 Rust 1.95 或更高版本。所有配置都从**一个 JSON 文件**读取（默认当前目录的 `config.json`，也可用第一个命令行参数指定路径），不再读取环境变量：

```sh
cp config.example.json config.json   # 按需修改
cargo run --locked
```

`config.json` 已被 Git 忽略（可能含令牌/Cookie）。默认监听 `http://127.0.0.1:3201`（`host` 默认 `0.0.0.0`）。示例面向 Docker Compose：本地直接运行时把 `sandbrowser.url` 改为 `http://127.0.0.1:8000`、把 `sql_database_url` 的主机改为 `127.0.0.1:5433`（Compose 的 `r18db` 暴露在该端口），并把 `/data/...` 路径改为本地可写目录。生产构建：

```sh
cargo build --release --locked
./target/release/media-profile-api [config.json]
```

部署时同时保留 `scripts/`，或用 `scripts_dir` 指向可读的脚本目录。脚本不会从其他项目路径加载，不需要检出参考仓库。`npm run dev/build/start` 为 Cargo 命令的快捷入口；`npm test` 同时运行 Rust 和前端测试。

### 使用 Docker Compose 一起启动 sandbrowser

仓库根目录的 `docker-compose.yml` 可同时构建并启动本 API 与兄弟目录 `../../sandbrowser`（browser-go）服务，并自动准备浏览器沙箱：

```sh
cp config.example.json config.json   # API 的全部设置都来自这个文件
docker compose up --build
```

- API 容器不再接收任何 `environment:`，而是把 `./config.json` 以只读方式挂载到 `/app/config.json`；改完 JSON 重启容器即可生效。
- 首次会构建浏览器运行时镜像 `sandbrowser-runtime:local`（`sandbox-runtime` 为一次性构建服务，随后退出），之后复用镜像缓存。
- `sandbrowser` 通过挂载的 `/var/run/docker.sock` 创建沙箱容器，并让它们加入 `media-sandbox-net`；API 通过服务名 `sandbrowser:8000` 访问它。
- sandbox ID 在运行时才生成，因此当 `config.json` 的 `sandbrowser.sandbox` 为空且 `sandbrowser.auto_sandbox` 为 `true` 时，API 启动即创建或复用沙箱，并把 ID 记录到卷内路径（示例为 `/data/sandbrowser_sandbox`，重启后据此 resume）。创建失败只打印告警，不影响其它来源。
- 宿主机端口：API 为 `127.0.0.1:3201`（容器内端口由 `config.json` 的 `port` 决定，默认 3201），sandbrowser 控制台为 `127.0.0.1:8000`，宿主机映射可用 `MEDIA_PORT` / `SANDBROWSER_PORT` 覆盖。sandbrowser 的管理令牌复用 `.env` 的 `SANDBROWSER_TOKEN`（未设置时用开发默认值 `dev-admin-token`，须与 `config.json` 的 `sandbrowser.token` 一致），`VERGE_ENV` 默认 `development`。
- 需要 Docker daemon 能运行与宿主机架构匹配的浏览器运行时镜像；Apple Silicon 上 FlareSolverr 基础镜像通常为 amd64，将通过模拟运行，速度较慢。
- `r18db` 由 `docker/r18db` 构建为 `r18db:local`（官方 `postgres:17.2-bookworm` 加 wget/gzip），数据与 dump 分别持久化在 `r18db-data`、`r18db-dump` 两个命名卷；宿主机端口 `127.0.0.1:5433` 可用 `R18DB_PORT` 覆盖。
- `r18db-sync` 是一次性服务：等待数据库健康后下载 `https://r18.dev/dumps/latest` 并导入 `r18` 库，随后退出。每次 `docker compose up` 都会运行，dump 未更新（`wget -N` 判定）且库已存在时跳过导入；手动刷新执行 `docker compose run --rm r18db-sync` 或 `docker exec -it r18db /setup_db.sh`。首次导入体积较大，可能需要数分钟。
- 使用 Compose 时把 `config.json` 的 `sql_database_url` 指向内置库：`postgres://postgres:postgres@r18db:5432/r18?sslmode=disable`（账号/密码可用 `R18DB_USER`/`R18DB_PASSWORD` 覆盖）。宿主机直接运行 API 时改用 `127.0.0.1:5433`。
- 容器内无法访问宿主机 `localhost`；需要其它数据库或定时预热时，直接在挂载的 `config.json` 里填写容器可达地址（如 macOS 用 `host.docker.internal`，Linux 用 `172.17.0.1` 或 `extra_hosts`），对应字段为 `sql_database_url` 与 `clearance_warm_file`。

### 部署到 NAS（Docker 容器）

`deploy.sh` 会交叉编译 Linux 静态二进制、把 `scripts/` 和二进制上传到 NAS 的 `$NAS_DIR`，在 NAS 上用 Docker 构建 `media-profile-api:local` 镜像并重启容器，最后通过 `GET /health` 检查。`.env` 中配置 `NAS_HOST`、`NAS_PORT`（默认 22）、`NAS_DIR`，可选 `NAS_SSH_KEY`/`NAS_SUDO_PASSWORD`（未设置时交互输入 sudo 密码）。NAS 上需预先放置 `$NAS_DIR/config.json`（容器挂载为 `/app/config.json`，建议 `scripts_dir` 为 `/app/scripts`、`image_cache_dir` 为 `/data/images`）；`$NAS_DIR/build/scripts` 只读挂载到 `/app/scripts`，更新脚本无需重建镜像。NAS 上没有 sandbrowser/PostgreSQL 时把 `sandbrowser.url` 与 `sql_database_url` 留空即可（相关来源不可用，其余 630 个脚本照常加载）。

## 前端页面

服务启动后访问 **http://127.0.0.1:3201/**，旧地址 `/profile/home/index` 同样可用。页面布局参考原版的[电影资料](e1.png)和[剧集资料](e2.png)：上方搜索与横排海报，下方展示选中作品的简介、演职员和分集。

前端源码位于 `frontend/`，使用纯 JavaScript ES 模块，无构建工具和第三方运行时依赖：`model.mjs` 管理接口请求、状态、翻页及请求取消，`view.mjs` 渲染页面并绑定交互，`style.css` 负责桌面和手机布局。页面通过同源 `/scripts`、`/search`、`/details` 接口工作，无需另启前端服务或配置跨域。静态资源编译进 Rust 程序，修改前端后需重新运行 `cargo run`；来源脚本仍然热加载。

输入关键词搜索，可选择一个或多个来源，或勾选“包含成人来源”。不选择来源时使用服务默认聚合与排序。来源菜单内置搜索框，可按名称筛选来源列表。搜索提供**实时推送**（WebSocket）与**同步**（HTTP）两种方式，默认实时推送：来源完成即把该来源结果推送到页面，减少等待；两段式按钮可切换，地址栏以 `mode=sync` 记住同步选择，无 WebSocket 环境自动回退同步。搜索完成后，结果上方会按来源显示筛选条（含各来源结果数），点选即可只看某几个来源的当前页结果，无需重新搜索；“全部”或再次点选已选来源即可恢复。在来源菜单中勾选或取消来源也会即时刷新已显示的结果（按来源收窄），同样不会重新发起搜索。点击结果海报获取详情；剧集可切换季并查看分集，来源网站与分集链接在新标签页打开。部分来源失败会保留其他搜索结果并显示可展开的错误原因。查询条件保存在页面 URL，复制链接或刷新可恢复查询。翻页对应各来源的当前页，页面不推测完整页数。

可用 Node.js 20+ 运行前端状态测试：`npm run test:frontend`。`npm test` 运行 Rust 和前端测试。

## OpenAPI 与 Swagger UI

服务启动后可访问：

- [Swagger UI](http://127.0.0.1:3201/docs/)：查看并调试 HTTP 接口。
- [OpenAPI JSON](http://127.0.0.1:3201/openapi.json)：OpenAPI 3.0.3 规范。
- [OpenAPI YAML](http://127.0.0.1:3201/openapi.yaml)：同一规范的 YAML 导出。

文档覆盖全部业务接口与 `/api/v1` 别名，包含参数、媒体/演员/图库/图片模型、搜索部分失败与全部失败回包，以及 WebSocket 搜索的帧格式。普通接口无需鉴权；管理接口需在 **Authorize** 中只填本项目 `config.json` 中 `admin_token` 的值，不加 `Bearer` 前缀。令牌仅保留在当前页面内存。Swagger UI 的 **Execute** 会发送真实请求；WebSocket 接口需使用专用客户端。

JSON、YAML 和 Swagger UI 资源均随 Rust 二进制内嵌，不依赖 CDN 或运行时 Node 服务。反向代理访问时使用当前服务同源地址。此处是媒体服务（3201）的文档，sandbox/browser-go（8000）的 OpenAPI 独立提供。

规范源为 [tools/openapi/generate.mjs](tools/openapi/generate.mjs)，生成文件为 [docs/openapi.json](docs/openapi.json) 和 [docs/openapi.yaml](docs/openapi.yaml)。修改路由或模型后生成并校验：

```sh
npm ci --prefix tools/openapi --ignore-scripts
npm run generate --prefix tools/openapi
npm run validate --prefix tools/openapi
npm test --prefix tools/openapi
```

校验器检查标准规范、JSON/YAML 一致性、43 个业务操作的路由覆盖、别名一致性、管理鉴权声明及 Rust 模型序列化字段。生成后的文件提交进仓库；正常 `cargo build` 不需要 Node。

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

`/api/search`、`/api/v1/search` 是 `/search` 的别名；`/api/details`、`/api/v1/details` 是 `/details` 的别名，均使用 GET。参数和响应保持一致：`keyword` 也接受 `q`；搜索来源也接受 `source` / `platform`；详情来源也接受 `platform`。搜索还接受 `language`（别名 `lang`，BCP-47 风格，默认 `en-US`）：同时提供日文与英文标题的来源（目前为 `r18dev`）按它选择结果的显示名称，例如 `language=ja-JP` 返回日文名。

**实时搜索（WebSocket）：** `GET /ws/search`（别名 `/api/v1/ws/search`）接受与 `/search` 完全相同的查询参数（`keyword`、`page`、`sources`、`include_adult`、`language`），在升级前完成参数与来源校验，校验失败按普通 HTTP 错误返回。连接建立后，每个来源完成即推送一条 JSON 文本帧 `{"type":"source", source, version, weight, elapsed_ms, count, error, results}`；全部完成后推送一条 `{"type":"done", page, returned_results, results, sources, script_errors, all_failed}` 并关闭连接。`done.results` 的排序规则、`sources` 与 `script_errors` 结构与同步 `/search` 一致。示例：`curl --no-buffer --header 'Connection: Upgrade' --header 'Upgrade: websocket' --header 'Sec-WebSocket-Key: ...' --header 'Sec-WebSocket-Version: 13' 'http://127.0.0.1:3201/ws/search?keyword=三体'`。

**URL 详情与片段匹配：** 声明了 `media.url` 的来源可用 `GET /details/url?source=<id>&url=<url>`，URL 必须是该来源声明域名上的 HTTPS 地址；JavDB 已支持。声明了 `media.fragment` 的来源可用 `POST /fragment`，JSON 为 `{source, title?, catalog_number?, filename?, fingerprint?}`，至少提供一项。未声明能力的来源调用这两个入口会返回 400，不会伪造搜索结果。可用能力见 `/scripts` 返回的 `capabilities`。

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
      { "source": "hongguo", "version": "1.2.0", "weight": 0, "elapsed_ms": 123, "count": 1, "error": null }
    ],
    "script_errors": {}
  }
}
```

未指定 sources/source/platform 时，全部来源执行完成后按名称匹配度排序：完全匹配 > 前缀匹配 > 包含关键词 > 其他；忽略大小写、空白和标点，同类非完全匹配的标题越短越靠前。匹配度相同再按来源 manifest.weight 降序排列；两者都相同则保留原有顺序。不跨站去重。显式指定来源时保留原有的按来源 ID 合并和各站原始顺序。部分来源失败仍返回 HTTP 200，同时在 `sources[].error` 中报告；全部失败返回 HTTP 502、`code: 1002`，仍保留各来源的错误。合法的空结果算成功；验证页、结构不匹配不会被当作空结果。

搜索和详情使用 [TMDB 风格的统一数据结构](docs/schema.md)，由 Rust 强类型校验。电影使用 `title / original_title / release_date`，剧集使用 `name / original_name / first_air_date`，独立视频为 `media_type: "video"` 扩展。简介为 `overview`，图片为 `poster_path / backdrop_path`，演员为 `credits.cast`。剧集详情内包含 `seasons[].episodes`，分集使用 `name`、`episode_number`、`season_number`、`air_date`、`still_path`、`runtime`（分钟）。

缺失评分、日期、季号等标量返回 `null`；来源 ID 仍为字符串，图片路径默认是完整 URL（启用本地图片缓存后，详情接口会把图片下载到本地并改写为同源路径，见下文“本地图片缓存”）。聚合接口尚未汇总可直接合并的全量计数（TMDB 还会过滤人物结果），所以 `total_results / total_pages` 为 `null`，`returned_results` 仅为本页合并数量。优酷未提供目录的提示放入详情 `warnings`，未上映作品可返回空 `seasons`。提供官网资料和链接，不代理视频或解除播放权限。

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
| 影视资料 | `douban_movie` | movie:电影ID 或 tv:剧集ID，例如 movie:3541415、tv:2373195；搜索电影与电视剧 |
| 影视资料 | `douban_mobile` | movie:电影ID 或 tv:剧集ID，例如 movie:1292052、tv:34874646；手机端接口，搜索电影与电视剧并按页返回 |
| 音乐 | `douban_music` | music:条目ID，例如 music:27077263；搜索专辑 |
| 书籍 | `douban_book` | book:条目ID，例如 book:1084336；搜索图书 |
| 成人影视 | `avmoo`、`javbus`、`javlibrary`、`jabletv`、`pornhub`、`xvideos`、`youporn`、`redtube`、`tube8`、`eporner` | 搜索返回的站内路径，含查询参数时须 URL 编码 |
| 社区详情来源 | `javdb`（成人分类） | 搜索返回的 /v/站内ID，也接受对应的 JavDB 完整 URL |
| 社区 URL/片段来源 | `stash_10musume`、`stash_1pondo`（成人分类） | 仅支持 `GET /details/url` 与 `POST /fragment`，不提供搜索 |
| 成人影视（数据库） | `r18dev`（成人分类） | 搜索返回的 content_id；也接受 r18.dev 详情 URL 或 JAV 番号（如 `ABP-123`），需 `sql_database_url` 并导入 r18.dev dump（Docker Compose 已内置 `r18db`/`r18db-sync`） |

豆瓣四个来源声明 `default_enabled: false`，默认不参与聚合；需显式传入 `sources=douban_movie`、`sources=douban_mobile`、`sources=douban_music` 或 `sources=douban_book` 调用。`douban_movie`/`douban_music`/`douban_book` 走匿名建议接口，只有首页；`douban_mobile` 走手机端搜索接口，按 `page` 以 20 条分页。

成人来源默认不参与聚合。可以指定 `sources=javbus,eporner`，或传 `include_adult=true` 搜索全部已安装来源。成人来源通过静态页面的影片卡片和 JSON-LD / Open Graph / 页面字段提取资料。

`r18dev` 不访问在线接口：它通过受控的只读 `__sql` 宿主桥接查询本地 PostgreSQL 中导入的 r18.dev 每周 CC0 dump，支持关键词搜索、按 content_id/番号获取详情，以及 `details/url` 与 `fragment`（番号映射）。需设置 `sql_database_url` 并先导入 dump（Docker Compose 已内置 `r18db` 与导入 dump 的 `r18db-sync`，见[上文](#使用-docker-compose-一起启动-sandbrowser)；手动导入见[验证日志](docs/validation.md)）；未配置时该来源会报告“SQL bridge is not configured”。dump 中同一作品常同时存在 `digital`（含英文名）与 `mono`/`rental`（仅日文名）两行，`dvd_id` 相同但 `content_id` 不同；搜索按 `dvd_id` 合并为**单条结果**，`title` 按 `language`（默认 `en-US`）取英文名、`language=ja-JP` 取日文名，`original_title` 始终保留真正的日文原名。运行时长为 dump 的 `runtime_mins`（分钟）换算成秒（缺失时为 `null`）；封面优先取 `digital` 行的 `pics.dmm.co.jp` `pl` 大图（方向因片而异，`backdrop_path` 留空）。该来源还声明演员能力：`performer.search`（`GET /performer/search?sources=r18dev&keyword=<姓名>`）按姓名搜索 `derived_actress`；`performer.details`（`GET /performer/details?source=r18dev&id=<演员ID或姓名>`）返回演员资料并内联第一页关联作品 `works`（最新 20 条，前端演员详情页会渲染为“关联作品”卡片列表），`performer.url` 可从 `https://r18.dev/videos/vod/movies/list/?id=<id>&type=actress` 解析；`performer.works`（`GET /performer/works?source=r18dev&id=<演员ID或姓名>&page=<n>`）分页列出该演员全部作品（每页 20 条、按发行日期倒序）。id 取自 `performer.search` 返回的演员 ID。

Eporner 和 Pornhub 的网页搜索会用 HTTP 404 表示无匹配。脚本仅在命中各站明确的空搜索页标记时返回空列表，不把推荐卡片当作结果；普通错误路径、无法识别的 404、验证页和详情 404 仍报告来源错误。

### Stash 社区详情脚本

新增 `scripts/javdb.js`，将 Stash CommunityScrapers 的 JavDB 中英文规则改编为当前运行器可直接执行的纯 JS 来源，无需安装或运行 Stash。使用现有 `/search?...&sources=javdb` 搜索，再将返回的 id 原样交给 `/details?source=javdb&id=...`；也可以在前端来源菜单选择 JavDB 后查询和点击海报查看详情。它还声明了 `media.url`，可把合法的 JavDB 详情页 URL 交给 `GET /details/url?source=javdb&url=...`。它属于成人分类，默认聚合不启用。

搜索返回标题、封面、站内 ID、作品编号 `catalog_number`。详情补充发行日期、时长（分钟）、原名、演员 `credits.cast`、导演 `credits.crew`、分类 `genres` 和片商/发行方 `production_companies`。来源分类没有 TMDB 编号时保持 id=null，不伪造评分或剧集季数；canonical URL 与请求 ID 不匹配会报错。前端已展示编号、片商与导演。

脚本声明可选 `cookie` 和 `language`（zh/en，默认 zh），例如在 `config.json` 的 `script_config` 中写 `{"javdb":{"language":"zh","cookie":"填写自己的有效 Cookie"}}`。修改配置后需重启服务；脚本内容可热更新。验证页、登录页和 403 会明确失败，该脚本不处理浏览器验证。

该脚本基于上游 AGPL-3.0 规则改编，完整许可证、参考提交及修改记录见 [第三方声明](THIRD_PARTY_NOTICES.md)。构建期工具 `tools/stash_convert.rb` 可把声明式 `scrapeJson`/`scrapeXPath` 子集转换为原生 JS：已生成 493 个 Stash 社区来源（444 个 `scrapeXPath`，其中 6 个为混合 `scrapeXPath+scrapeJson`，含 65 个多 scraper 分派、23 个 `subScraper` 与 67 个 `javascript` 后处理脚本；49 个纯 `scrapeJson`），覆盖 URL 与片段查询。运行时提供受控 XPath 1.0 子集（`xpath`/`xpath_text`）、GJSON 筛选/投影/修饰符、Go 时间布局解析、`subtractDays` 与异步 `subScraper`/`javascript` 后处理；剩余的单位换算、演员/图库/图片资源与 Python/PowerShell、特殊驱动规则仍需逐一接入和验证（场景 `Groups` 字段在生成时直接丢弃），详见[脚本说明](docs/scripts.md#从-stash-社区规则生成脚本)。

使用上游共享 `AyloAPI` 客户端的 35 个站点（Babes、Brazzers、Mofos 等）由 `tools/stash_aylo.mjs` 生成，共享逻辑实现于 `@media/core` 的 `aylo` 客户端（令牌发现、`site-api.project1service.com` 查询、场景/演员/图库映射），支持影视搜索/片段/链接与演员、图库入口。已知限制：本项目无 group 资源，`groupByURL` 不迁移；基于 HEAD 重定向的旧链接规范化与 Aylo 的按 ID 媒体详情不迁移。详见[计划 §4.3](docs/stash-community-migration-plan.md)。

使用上游共享 `Altwolia` Algolia 客户端的 34 个站点（Evil Angel、Wicked、Adult Time、VirtualRealPorn 等）由 `tools/stash_altwolia.mjs` 生成，共享逻辑实现于 `@media/core` 的 `altwolia`/`vrp` 客户端（首页令牌解析、`all_scenes`/`all_photosets`/`all_actors_latest_desc` 索引查询、场景号拼接与站点后处理），支持影视/图库/演员入口。已知限制：本项目无 group 资源，`movieByURL`/`groupByURL` 不迁移；`has_own_site` 的 HEAD 重定向判定改为显式 `retired` 名单，跨站补全（发行日期、own-site 演员链接）不再执行。详见[计划 §4.4](docs/stash-community-migration-plan.md)。

使用上游共享 `FAKNetwork` 客户端的 5 个站点（FaKings、MadLifes、Nigged、PepePorn、PornerMates）由 `tools/stash_faknetworks.mjs` 生成，共享逻辑实现于 `@media/core` 的 `faknetworks` 客户端（`api.faknetworks.com` 详情/搜索/标签表、封面候选 HEAD 探测、`serie` 片商解析），支持影视搜索/片段/链接。已知限制：改名旧 slug 的恢复依赖读取重定向 `Location`，运行器不暴露最终 URL，故不迁移。详见[计划 §4.5](docs/stash-community-migration-plan.md)。

阶段 3-C 还手写迁移了三十五只无共享库的独立脚本：`stash_fetishkitsch.js`（Next.js `__NEXT_DATA__` 解析）与 `stash_williamhiggins.js`（`/api/set/data` + 演员弹窗正则）、`stash_militaryclassified.js`（slug 搜索补全标题）、`stash_vnagirls.js`（32 个 VNA 站点 HTML 场景）、`stash_modelcentroapi.js`（99 个 ModelCentro 站点 `/sapi/` JSON API，含商店产品与站点白名单演员/标签）、`stash_fundorado.js`（49 个 Fundorado 站点视频云 JSON API，含 label/站点片商映射与阿姆斯特丹日期换算）、`stash_amamultimedia.js`（40 个 AMA 站点 release JSON API，含站点层级与跨站规范 URL）、`stash_auntjudys.js`（2 个 AuntJudys 站点 HTML 场景，含模型画廊编号与 `-full` 封面发现）、`stash_got2pee.js`（`got2pee.com` HTML 场景，日期取自相关视频列表的绝对 XPath 遍历）、`stash_peterskingdom.js`（8 个 WordPress 站点 REST 场景，含 Elementor/Bricks 演员与 tooltip 回退），均只声明 `media: url`；`stash_avmoo.js`（3 个同源站点 JSON API）声明 `media: url` 与 `performer: url`（场景番号/导演/演员，演员别名/生日/三围/头像）；`stash_noodledude.js`（`noodledude.io` Astro island props）声明 `media: url` 与 `performer: url`（场景标题/日期/时长/简介/曲目/演员，演员别名/生日/链接/简介/头像）；`stash_milkycat.js`（`milky-cat.com`/`milkycat.com` 商店页，`product_2` 双列表格映射番号/日期/时长/标签、`main_p` 段落过滤与 `<br>` 还原、受控 `HEAD` 封面探测）声明 `media: search/url/fragment`；`stash_babepedia.js`（`babepedia.com` 演员传记表，日期/旗帜国家码/枚举映射/社交链接）声明 `performer: search/url`；`stash_fit18.js`（`fit18.com`/`thicc18.com` 双站点，Fit18 `filters.slug` JSON API 与 Thicc18 GraphQL `FindVideo`/声明式演员页）声明 `media: url` 与 `performer: url`；`stash_animecharactersdatabase.js`（`animecharactersdatabase.com` 角色档案，派生 `NOTABOT` Cookie、左右表格解析与作品名补全搜索）声明 `performer: search/url`；`stash_kbproductions.js`（约 107 个网络站点 Next.js `__NEXT_DATA__`，`content`/`video` 双结构与 `#related` 片段、`studio_map`/`tour_domain`/`demonyms` 内嵌常量）声明 `media: url` 与 `performer: url`；`stash_analvids.js`（`analvids.com`/`pissvids.com`/`bustyworld.com` 声明式场景/演员 XPath，`media.fragment` 接入上游 autocomplete 番号解析）声明 `media: url/fragment` 与 `performer: url`；`stash_milfvr.js`（MilfVR 家族 4 站点，`sceneByName` 的 `csrfst` Cookie 转发与 `suggest.json` 查询映射为 `media.search`、`sceneByQueryFragment` 页面 XPath 映射为 `media.url`）声明 `media: search/url`；`stash_realitylovers.js`（RealityLovers 网络 4 站点 `engine.<domain>/content/` JSON API，静态免责 Cookie 改请求头，场景 URL/搜索/片段与演员映射）声明 `media: search/url/fragment` + `performer: url`；`stash_premiumbukkake.js`（`premiumbukkake.com` 游览/成员/免费三站点，tour 页 XPath 场景抓取 + 免费站 JSON-LD 补齐，`-(first|second)-camera` 免费链接剥离）声明 `media: url`；`stash_nastyclub.js`（Nasty Club 网络 `nastyclub.com` 枢纽与 5 个频道，`/api/feed` CSV 源按频道反查场景，页面回退与 `difflib` 相似度搜索/片段）声明 `media: search/url/fragment`；`stash_marsmedia.js`（Mars Media 网络 11 站点共享 `nats.mygaycash.com` 游览 JSON API，按 `x-nats-cms-area-id` 区分站点，`content/page`/`config`/`sets`/`data-values` 发现场景/图库/演员，旧式 `updates` 链接去前缀后按标题回退搜索，片商追加 `Mars Media` 父级）声明 `media: search/url/fragment` + `gallery: url` + `performer: search/url`；`stash_bellesaplus.js`（`bellesa.co`/`bellesaplus.co` REST 视频 API，仅接受 Bellesa 原创系列，高级视频的 HTTP 402 正文仍含元数据，标签替换/过滤与双公司片商）声明 `media: url`；`stash_cathyscraving.js`（`cathyscraving.com` 会员站点场景页，共享 `cookie_config_schema` 注入 Cookie，标题取自 `/iframe-<n>.html`、日期取自 `Added -` 索引表、演员页名经 28 条映射补全，月度日期与 data-URI 封面省略）声明 `media: url`；`stash_exploitedteens.js`（`exploitedteens.com` 会员站点场景页，整段 Cookie 头经共享 `cookie_config_schema` 注入并校验 `setup1_PSLOGIN`/`eteens`，标题/简介/演员与搜索结果页日期解析，年龄标签与 `Members Only`）声明 `media: url`；`stash_gloryholeswallowmembers.js`（`gloryholeswallow.com`/`cumpsters.com` 会员站点场景页，Cookie 头追加 `warn=true`，`VIP`/`Estimated Date` 标签与评论日期修正、`/tour/` 封面改写、下载文件名公共前缀番号）声明 `media: url`；`stash_tokyohot.js`（`tokyo-hot.com` 公开声明式页与 `my.tokyo-hot.com` 会员页双结构，`media.fragment` 由标题番号搜索 `product/?q=` 后复用 `my.` 页解析，演员逐页补名与头像，封面不作 base64 内嵌）声明 `media: url/fragment`；`stash_pornolab.js`（`pornolab.net` 论坛帖 `div.post-user-message`，以 `span.post-b` 标签锚点复刻 bs4 兄弟节点字段遍历，标题/片商/番号/导演/标签/演员与 `startsWith "Описание"` 简介，先剥离 `sp-wrap`/`post-hr` 片段）声明 `media: url`；`stash_ifeelmyself.js`（`ifeelmyself.com` 声明式 `sceneByURL`/`sceneByName`/`sceneByQueryFragment`/`performerByName` 与 Python `sceneByFragment` 文件号检索合并，封面 URL 改写为 `flash_player` 播放页、`utf8AsCp1252` Windows-1252 标题修复、按 `data-scene-id` 去重搜索、片段按艺人 id 分页依据封面尾部找回场景、演员搜索按 `f/m` 前缀判性别）声明 `media: search/url/fragment` 与 `performer: search`；`stash_fantiajp.js`（`fantia.jp` 帖子页，`requests.Session` Cookie 以首页 `set-cookie` 头重放复刻、`csrf-token` 头注入，`api/v1/posts/<id>` JSON 映射场景与图库，`thumb_micro` 封面、RFC 1123 发布日期、演员头像与片商）声明 `media: url` + `gallery: url`；`stash_aebn.js`（`aebn.com`/`gay.`/`straight.` 与 `mansurfer.tv`，合并声明式 `performerByURL` 与 Python `sceneByURL`，静态 `ageGated` Cookie 改请求头，`movie_page_url` 归一化含 ManSurfer 题材分发、电影页与 `#scene-N`/`#rl_N` 章节解析，演员性别/种族映射与身高体重括注解析）声明 `media: url` + `performer: url`；`stash_redgifs.js`（匿名令牌 JSON API）声明 `media: search/url/fragment` 与 `image: url/fragment`，片段 ID 适配本服务输入字段、无标题时以 GIF ID 显示；`stash_sarj_llc.js`（MetArt Network JSON API，同时接管 `SARJ-LLC-JSON.yml`）声明 `media: search/url` + `gallery: url` + `performer: search/url`；`stash_realjamvr.js`（`realjamvr.com`/`porncornvr.com`，合并 Python `sceneByName` 与声明式场景/图库/演员 XPath）声明 `media: search/url` + `gallery: url` + `performer: url`。详见[计划 §4.6–§4.38](docs/stash-community-migration-plan.md)。

全量迁移的范围、实施阶段与验收标准见 [Stash 社区刮削器迁移计划](docs/stash-community-migration-plan.md)，逐项基线见 [社区规则清单](docs/stash-community-inventory.json)，剩余命令式脚本的依赖与分批见 [命令式脚本迁移审计](docs/stash-script-audit.md)。计划覆盖全部类型；清单中的规则数量不代表已实现的 JS 来源数量。

红果上游会混入关联推荐，脚本只保留标题包含关键词的条目（忽略大小写和空白），仅简介相关的推荐不会算命中。筛选范围为上游当前页；没有标题命中时返回空列表，不额外遍历其他页。详情从官网当前播放/详情页读取 `vid_list`，并以 `episode_cnt`（全剧集数）与 `accessible_episode_cnt`（官网公开集数）标注完整度：官网只公开前若干集预览时，脚本返回可访问的分集并把 `number_of_episodes` 设为全剧集数、在 `warnings` 说明余下分集需在红果短剧 App 查看，不伪造完整目录。

在线可用性取决于站点接口、网络地域、Cookie 与验证状态。`javlibrary` 的搜索和详情使用 `OuterBrowser` 在 sandbox 原会话中导航求解，再通过 sandbox 内容接口读取渲染后的 DOM（browser-go 优先用 CDP 取内容）；需要配置 `sandbrowser.url`、`sandbrowser.token`、`sandbrowser.sandbox`，并设置 `script_timeout_ms` 为 `120000`。脚本不会再通过普通 HTTP 重放 Cookie；未配置或浏览器求解失败时报告实际错误。其他来源的 HTTP Cookie 复用见[浏览器验证](#浏览器验证cloudflare)。离线夹具覆盖解析和生命周期，不代表全部来源已通过线上巡检。

## 使用 TMDB

```sh
curl --get 'http://127.0.0.1:3201/search' --data-urlencode 'keyword=Fight Club' --data-urlencode 'sources=tmdb'
curl --get 'http://127.0.0.1:3201/details' --data-urlencode 'source=tmdb' --data-urlencode 'id=movie:550'
curl --get 'http://127.0.0.1:3201/details' --data-urlencode 'source=tmdb' --data-urlencode 'id=tv:1399'
```

TMDB 搜索同时查询电影和剧集，过滤人物，并参与默认聚合搜索。ID 加上 `movie:` / `tv:` 前缀以区分不同类型中相同的数字 ID；详情必须原样使用搜索返回的 ID。详情包括分类、评分、演职员和原始语言，剧集逐季读取全部分集（含第 0 季特别篇）。图片统一转换为完整 URL。

默认向 TMDB 请求 `include_adult=false`，传 `include_adult=true` 时允许成人结果，并保留上游 adult 标记。特别篇不计入 number_of_episodes 的常规分集校验。单次详情仍受全服务时限、128 次 HTTP 和 10000 集上限约束；季数超过 127 会明确失败，较长剧集可能需要增加 `script_timeout_ms`，不返回伪装完整的部分目录。

来源权重在脚本的 `manifest.weight` 中声明，为整数；未声明默认 `50`。内置 TMDB 为 `100`、红果为 `0`，其余来源默认 `50`。修改脚本后会热加载新权重；`/scripts` 和搜索 `data.sources[].weight` 可查看当前值。权重用于匹配度相同的结果，不能让无关标题超过名称精确命中的结果。

## 添加、升级和移除脚本

直接将遵循[脚本契约](docs/scripts.md)的 `<id>.js` 放进 `scripts_dir` 指向的目录（默认 `scripts`）；替换或移除文件后，下一请求自动生效，无需重启。手工更新建议先写临时文件再 `mv`，避免请求读到半个文件。无效文件显示在 `/scripts` 的 `errors`，不影响其他来源；手工覆盖为无效文件后该来源会停止可用。

管理 API 默认关闭。启用时在 `config.json` 中设置 `admin_token`（仅供管理员使用）：

```json
"admin_token": "replace-with-a-long-random-token"
```

然后照常 `cargo run --locked`。另一个终端安装或覆盖升级本仓库的优酷脚本（把 `TOKEN` 换成同一个值）：

```sh
TOKEN='replace-with-a-long-random-token'
python3 -c 'import json,pathlib; print(json.dumps({"source":pathlib.Path("scripts/youku.js").read_text()}))' \
  | curl -X PUT 'http://127.0.0.1:3201/scripts/youku' \
      -H "Authorization: Bearer $TOKEN" -H 'Content-Type: application/json' --data-binary @-
```

`DELETE /scripts/youku` 使用相同鉴权。PUT 校验 ES 模块、`manifest` 和两个函数导出后原子替换文件，失败保留旧版本；无需递增版本号，也允许显式安装旧版本。GET `/scripts` 不需要管理令牌，不返回脚本配置或 Cookie。管理接口仅供可信管理员安装代码，来源脚本允许请求其声明的公开域名。

## 配置

每个脚本可导出 FindRSS 风格的 `config_schema`，声明必填项、默认值、类型、枚举、范围、格式及 `writeOnly` 敏感字段。声明随 `/scripts` 返回，实际值只传入该来源的 `ctx.config`。服务会在执行前补默认值并校验。TMDB 声明必填 api_key 和默认 zh-CN 的 language，其余内置站点声明可选 Cookie。详见[脚本配置声明](docs/scripts.md#声明脚本配置)。

启动时读取一个 JSON 文件：默认当前目录的 `config.json`，也可用命令行第一个参数指定路径；缺失的键使用下表默认值。该文件可整体只读挂载进容器。`tmdb_api_key` 会合并到 `script_config.tmdb.api_key`（覆盖已有值），仅提供给 ID 为 `tmdb` 的脚本；未配置密钥时该来源会报告错误，其他来源仍独立执行。默认语言为 `zh-CN`，可通过 `script_config` 的 `{"tmdb":{"language":"en-US"}}` 修改。参考 [config.example.json](config.example.json)。

```json
{
  "host": "0.0.0.0",
  "port": 3201,
  "script_timeout_ms": 120000,
  "search_timeout_ms": 10000,
  "max_concurrency": 8,
  "search_max_sources": 100,
  "scripts_dir": "scripts",
  "admin_token": "",
  "tmdb_api_key": "",
  "script_config": {},
  "sandbrowser": {
    "url": "http://127.0.0.1:8000",
    "token": "",
    "sandbox": "",
    "auto_sandbox": false,
    "sandbox_file": ".local/sandbrowser_sandbox"
  },
  "cdp": { "url": "", "token": "" },
  "cookie_file": "",
  "sql_database_url": "",
  "image_cache_dir": "",
  "clearance_warm_file": ""
}
```

| JSON 字段 | 默认值 | 用途 |
| --- | --- | --- |
| `host` | `0.0.0.0` | 监听地址，对外提供服务时显式设置 |
| `port` | `3201` | HTTP 端口 |
| `scripts_dir` | `scripts` | 脚本目录，相对当前工作目录 |
| `script_timeout_ms` | `15000` | 每次执行总时限，100–120000 毫秒；并发队列另等待至多相同时长 |
| `search_timeout_ms` | `10000` | 聚合搜索中**每个来源**的时限，100–120000 毫秒，运行时钳制到不超过 `script_timeout_ms`。聚合搜索需等待所有来源返回，因此单个卡住的来源（如 Cloudflare 求解失败）会把整次 `/api/search` 拖到该值时即被截断并记为该来源错误；details/url 等单来源查询仍用 `script_timeout_ms`。若体验仍慢可下调，例如 3000–5000 |
| `max_concurrency` | `8` | 全服务最多同时执行的脚本数，1–64 |
| `search_max_sources` | `100` | 未指定来源的聚合搜索最多并发调用的来源数，1–1024；超过时返回 503，需显式指定 sources 或调高预算 |
| `admin_token` | 未设置 | 脚本写入/删除的 Bearer 令牌；为空时禁用写接口 |
| `script_config` | `{}` | 按来源 ID 保存的配置对象，例如 `{"bilibili":{"cookie":"..."}}`；不要将真实凭据提交进仓库 |
| `tmdb_api_key` | 未设置 | TMDB v3 API Key，合并为 tmdb 脚本的 `script_config.tmdb.api_key` |
| `cookie_file` | 未设置 | 浏览器导出的 Cookie JSON 文件路径；按域名/路径匹配后自动注入请求头，并通过 `cookies_for()` 暴露给脚本 |
| `sandbrowser.url` | 未设置 | sandbox API 地址（如 `http://127.0.0.1:8000`），用于所有脚本的 `OuterBrowser`；与 `sandbrowser.sandbox` 同时设置后也用于 Cloudflare 验证与 CDP 渲染 |
| `sandbrowser.token` | 未设置 | sandbox 管理令牌（Bearer），由宿主调用管理 API / CDP 时发送，不传给脚本 |
| `sandbrowser.sandbox` | 未设置 | 默认 sandbox ID；`OuterBrowser` 实例可指定其他 ID |
| `sandbrowser.auto_sandbox` | `false` | Docker Compose 用：为 `true` 且 `sandbrowser.sandbox` 为空时，启动自动创建/复用沙箱 |
| `sandbrowser.sandbox_file` | `.local/sandbrowser_sandbox` | 自动创建时保存 sandbox ID 的文件，重启后据此 resume |
| `cdp.url` | 未设置 | 直连 CDP WebSocket 地址（`ws://`/`wss://`），优先于 `sandbrowser.*`；仅用于渲染，不提供 Cloudflare solve |
| `cdp.token` | 未设置 | 直连 CDP 时附加的 Bearer 令牌（可选） |
| `clearance_warm_file` | 未设置 | 定时预热 Cloudflare 的 JSON 配置路径；需同时启用 `sandbrowser.*`，见[定时预热 Cloudflare](#定时预热-cloudflare) |
| `sql_database_url` | 未设置 | 只读 PostgreSQL 连接串（dump 来源如 r18dev）。Compose 内置库用 `postgres://postgres:postgres@r18db:5432/r18?sslmode=disable`，宿主机直连用 `127.0.0.1:5433`；见上文 Compose 说明 |
| `image_cache_dir` | 未设置 | 详情图片本地缓存目录；设置后详情接口下载图片并改写为同源 `/images/{file}`，见[本地图片缓存](#本地图片缓存) |

### 本地图片缓存

设置 `image_cache_dir`（例如 `.local/images`）后，`/details`、`/details/url`、`/fragment` 以及演员/图库/图片详情接口会把响应中的图片字段（`poster_path`、`backdrop_path`、`credits.*.profile_path`、`production_companies[].logo_path`、`seasons[].poster_path`、`seasons[].episodes[].still_path`、演员/图库/图片的 `image`）下载到该目录，并把字段改写为同源相对路径 `/images/{file}`，由服务通过 `GET /images/{file}` 返回。适合封面所在 CDN 拒绝外链或访问受限的场景。

- 文件名是源 URL 的确定性哈希，同一 URL 只下载一次；已有缓存直接复用。
- 下载尽力而为：失败时保留原始远程 URL，不会让详情请求失败；单张上限 20 MiB，每响应最多缓存 24 张。
- 仅在详情类接口触发；搜索/作品列表返回的海报仍是远程 URL，避免一次搜索触发大量下载。
- 仅当请求该服务的主机可访问图片时才暴露相对路径；非浏览器调用方需自行拼接服务地址。

### 浏览器验证（Cloudflare）

被 Cloudflare 拦截的来源可通过外部 [`sandbrowser`](../../sandbrowser) 服务在真实浏览器中完成挑战。在 `config.json` 中设置 `sandbrowser.url`、`sandbrowser.token` 与 `sandbrowser.sandbox`（并设置 `admin_token` 以启用管理接口），然后按来源和目标页触发一次 solve：

```sh
curl -X POST 'http://127.0.0.1:3201/admin/clearance' \
  -H "Authorization: Bearer $TOKEN" -H 'Content-Type: application/json' \
  -d '{"source":"javlibrary","url":"https://www.javlibrary.com/cn/"}'
```

`sandbrowser` 返回的 Cookie 与 User-Agent 按目标主机缓存，之后的脚本请求会自动重放这两个头（`cf_clearance` 与 User-Agent 绑定，必须成对使用）；脚本已显式设置的 `Cookie`/`User-Agent` 不会被覆盖。目标 URL 必须是 HTTPS，且主机名需在该来源 `manifest.domains` 中声明，否则拒绝。凭证仅驻留内存，进程重启或 `cf_clearance` 过期（通常约 30 分钟）后需重新调用该接口；solve 最长约 120 秒，独立于 `script_timeout_ms`，故不应在搜索请求内触发。也可手动把 `cookie` 与 `user_agent` 写入 `script_config`（见[脚本配置声明](docs/scripts.md#声明脚本配置)），此时 `http()` 会注入这两个头。

### 定时预热 Cloudflare

`cf_clearance` 约 30 分钟后过期，过期后下一次搜索会重新触发一次较慢的 solve。设置 `clearance_warm_file` 指向一个 JSON 配置，即可在后台按固定周期对**显式列出**的来源地址自动求解并刷新缓存：

```json
{
  "interval_secs": 1800,
  "targets": [
    { "source": "javlibrary", "url": "https://www.javlibrary.com/cn/" }
  ]
}
```

- `interval_secs` 可选，默认 1800，范围 1–86400；`targets` 必须非空。
- 每个 `url` 必须是 HTTPS，且主机名在该 `source` 的 `manifest.domains` 中声明，否则启动时该目标会被拒绝（只针对显式配置的 `source`+`url` 预热，不会自行发现地址）。
- 服务启动后立即预热一轮，之后按 `interval_secs` 重复；每轮重新按最新脚本快照校验，因此热更新脚本会被尊重。单个目标求解失败只打印告警并跳过，不影响其余目标或服务本身。
- 该功能依赖 `SANDBROWSER_*`（clearance 未启用时会跳过预热）；配置文件读取/解析失败时只告警并禁用预热，不阻断服务启动。任务是进程内后台任务，随进程退出结束。

### Cookie 文件

设置 `cookie_file` 指向浏览器导出的 Cookie JSON（形如 `{"url":"...","cookies":[{"name","value","domain","path","expires","secure",...}],"headers":{"Cookie":"...","User-Agent":"..."}}`）。服务启动时读取一次，按目标 URL 的主机后缀与路径匹配 Cookie，命中后像 `sandbrowser` 凭证一样自动注入 `Cookie` 头（若存在 `User-Agent` 也一并注入），脚本显式设置的请求头优先。脚本还可调用 `@media/core` 的 `cookies_for(url)` 取得匹配的 Cookie 字符串自行拼接（同样受 `manifest.domains` 限制，非 HTTPS 或未声明域名返回 null）。该文件通常包含 `cf_clearance` 等敏感值，默认放在已被 Git 忽略的 `.local/` 目录；修改后需重启服务。

### Sandbox 页面导航（OuterBrowser）

所有脚本都可从 `@media/core` 导入 `OuterBrowser`，通过 sandbox OpenAPI 操作现有浏览器会话。配置 `sandbrowser.url`、可选 `sandbrowser.token` 和默认 `sandbrowser.sandbox` 后：

```js
import { OuterBrowser } from "@media/core";

const browser = new OuterBrowser(); // 使用服务端 hostname 和默认 sandbox ID
// 也可显式传入配置的 hostname 与实例 ID：
// new OuterBrowser({ hostname: "http://127.0.0.1:8000", sandbox: "sb_example" });
browser.navigate("https://example.com/"); // 默认 flaresolverr: 1
const page = browser.content(); // { url, title, content }，content 是渲染后的 HTML
```

此通道直接使用 HTTP `browser/navigate`、`browser/content` 等接口，与上游 `http()` / `json()` 请求及 CDP helper 分别计数；不会自动向 fetch 注入求解结果。Cookie、页面与登录状态留在 sandbox 中，脚本结束后保留；同一 sandbox 的并发导航可能互相影响，需要由调用方串行使用或选择不同实例。导航仅支持声明域名的 HTTP(S) URL（可指定端口），普通导航还支持 `about:blank`。普通导航返回不代表加载完成，需通过 `content()` 检查页面状态。

`navigate(url)` 默认使用 `flaresolverr: 1` 在原会话内求解挑战；显式传 `{flaresolverr: 0}` 可关闭求解，打开 `about:blank` 时也需传 `0`。`solve(url)` 提供直接求解。调用受 `script_timeout_ms` 约束，并为 HTTP 返回预留 15 秒；默认 15 秒脚本预算不足以求解，需调高，例如 `script_timeout_ms: 120000`，未指定的 `max_timeout_ms` 将按剩余预算缩短。截图、输入、诊断及实例查询等方法见[脚本开发说明](docs/scripts.md#sandbox-http-控制outerbrowser)。服务接口文档位于 sandbox hostname 下的 `/docs/`、`/openapi.json` 和 `/openapi.yaml`。

### 浏览器渲染（CDP）

需要 JavaScript 渲染、或必须保留会话状态的页面无法用 `__fetch` 取到可用 HTML，脚本可通过 `@media/core` 的 `browser_http` / `browser_json` 走真实浏览器。浏览器有两种来源：设置 `cdp.url`（可选 `cdp.token`）直连 CDP WebSocket；或复用上面的 `sandbrowser.url`+`sandbrowser.sandbox`，服务先 `POST /sandbox/{id}/cdp/apply` 取得一次性 CDP 票据再连接。`cdp.url` 优先。每次脚本执行都会新建一个独立浏览器上下文，执行结束时关闭该上下文，因此并发来源之间不会共享 Cookie 或 localStorage。

浏览器调用同样计入每次执行上限：高层 helper 与原始 `cdp()` 合计最多 64 次，单条 CDP 消息上限 16 MiB，页面 HTML 上限 8 MiB、截图上限 4 MiB；连接与读取均受 `script_timeout_ms` 约束。顶层导航 URL 与 `__fetch` 一样必须命中来源 `manifest.domains`（含 `*.` 通配），且仅允许 HTTPS。**信任边界**：域名白名单用于防止笔误，但浏览器内的 DNS 由 Chrome 解析，不受 `__fetch` 的私网 DNS 限制；管理员应只安装可信来源的脚本。管理接口：`GET /admin/browser` 返回 `{backend, version, target_count}`（未配置时 503），`POST /admin/browser/restart` 让 sandbrowser 重启浏览器（直连模式返回 400）。

每次执行使用独立 QuickJS 上下文，64 MiB JS 内存、512 KiB 栈，最多 128 次 HTTP 请求；单请求响应/最终 JSON 上限 8 MiB，单脚本 512 KiB，搜索最多 500 条、详情最多 10000 集。HTTP 仅支持 GET/POST/HEAD 和脚本声明的精确 HTTPS 域名，禁止私网 DNS 结果、非 443 端口和跨域重定向；最多跟随 5 次同源 GET/HEAD 重定向。默认不使用系统代理，响应需为 UTF-8。脚本还可通过 `@media/core` 的 `wasm_run` 调用 WASM：纯 Rust wasmi 解释器执行 WASI preview1 命令模块（`_start`，stdin→stdout），不挂载文件系统、不开放网络，模块 ≤4 MiB、线性内存默认 64 MiB（≤256 MiB）、燃料预算默认 5,000 万（≤5 亿）、stdout/stderr 各 ≤4 MiB，每次执行最多 32 次调用；`base64_encode`/`base64_decode` 负责在 QuickJS 与字节数据之间转换。

## 验证

```sh
cargo test --locked
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
```

测试覆盖 20 个脚本的模块契约、搜索/详情回包、分集校验、超时、域名/IP 限制、管理鉴权、失败升级保留旧版、文件热更新与移除、并发聚合和部分失败。本次在线验证结果与限制见[验证记录](docs/validation.md)。

运行机制参考 `/Users/mayfair/Documents/other/findrss` 的独立上下文与宿主能力模式；适配脚本来源及许可证见 [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)。
