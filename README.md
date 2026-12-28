<h1 align="center">瀑布日程</h1>

<p align="center">
  把待办写成卡片，拖到哪一天，就安排在哪一天。
</p>

<p align="center">
  <a href="https://github.com/Emptysky281/waterfall-schedule/releases/latest"><img alt="最新正式版" src="https://img.shields.io/github/v/release/Emptysky281/waterfall-schedule?label=Release&amp;color=2563eb"></a>
  <a href="https://github.com/Emptysky281/waterfall-schedule/releases/latest"><img alt="累计下载量" src="https://img.shields.io/github/downloads/Emptysky281/waterfall-schedule/total?label=%E7%B4%AF%E8%AE%A1%E4%B8%8B%E8%BD%BD&amp;color=3b82f6"></a>
  <img alt="Windows 10 / 11 x64" src="https://img.shields.io/badge/Windows-10%20%7C%2011%20%C2%B7%20x64-475569">
  <a href="LICENSE"><img alt="MIT 许可证" src="https://img.shields.io/badge/License-MIT-15803d"></a>
</p>

<p align="center">
  <a href="https://github.com/Emptysky281/waterfall-schedule/releases/latest"><strong>下载 Windows 版</strong></a> ·
  <a href="#quick-start">快速上手</a> ·
  <a href="#multi-day">跨天任务与周末</a> ·
  <a href="#shortcuts">操作速查</a> ·
  <a href="#backups">数据与备份</a> ·
  <a href="#build">从源码构建</a>
</p>

瀑布日程是一款离线使用的 Windows 桌面日程工具。日期从左到右排开，每天的卡片从上往下排列。还没定时间的事先放在底部卡片栏，等计划确定了再拖进日历。

**免安装，无需账号**。程序只有一个约 10 MB 的 EXE，日程保存在同一文件夹的 JSON 文件中。

![瀑布日程主界面：上方按日期排列单日和跨天任务，下方是尚未安排的卡片](docs/screenshot.png)

<sub>文中截图均使用演示数据。</sub>

<a name="quick-start"></a>

## 快速上手

1. 打开 [最新正式版](https://github.com/Emptysky281/waterfall-schedule/releases/latest)，在 **Assets** 中下载 `waterfall-schedule-*-windows-x64.zip`。不要选 `Source code`，那是源码包。
2. 解压到固定且可写的文件夹，例如 `D:\Tools\瀑布日程`，双击 `waterfall_schedule.exe`。程序未签名，首次启动时 Windows 可能提示安全警告。
3. 在底部卡片栏输入标题，按 `Enter` 新建卡片。拖到某一天即可安排；如果日期已经确定，直接点当天标题旁的 `+`。
4. 双击卡片补充详情，右键标记完成。计划有变？拖到另一列改期，或拖回卡片栏保留待办。

**从旧版升级**：关闭程序，备份 `schedule_data.json`，然后只替换原目录中的 `waterfall_schedule.exe`。这样可以沿用现有日程、备份和窗口布局。

> 本文对应 `main` 分支。自动补空、跨天任务折叠和周末工作规则从 `v0.1.4` 开始支持。若下载的是 `v0.1.3`，可以隐藏周末，但不能单独设置周末工作规则。

## 日常安排

| 想做什么 | 怎么操作 |
| --- | --- |
| 浏览一段时间 | 在顶部选起始日期和显示天数（1–62 天）。点「今天」回到当前日期，或按周翻页。 |
| 区分轻重缓急 | 双击卡片设置 `P1`–`P5`，`P1` 最高。颜色可选 10 种预设色，也可以自定义。 |
| 标记特殊日期 | 右键日期标题或列内空白处，给当天加底色和顶部色带。点「备注」写下当天的提醒。 |
| 一起调整多件事 | 在空白处拖出选框，或按住 `Ctrl` 逐张点选，再一起拖动、复制、标记完成或删除。 |
| 处理逾期任务 | 未完成且已过结束日期的卡片会显示红框。点「逾期 N 张 → 移到今天」可批量改期，误操作可撤销。 |
| 找回一条安排 | 按 `Ctrl+F` 搜标题、详情、备注或日期，例如 `12月3日`、`周三`、`2026-12-03`。点击结果直接打开。 |
| 写周报 | 在「导出」中复制本周或当前日期范围的 Markdown，也可以把当前范围保存为 `.md`。导出保留完成状态、优先级和跨天信息。 |

新卡片按创建位置自动上色：今天黄色、明天棕色、后天及以后蓝色、过去灰色、卡片栏紫色。可在「设置」里修改默认颜色。已有卡片在改期或复制时保留原色。

<a name="multi-day"></a>

## 跨天任务与周末

拖动卡片的**右边缘**，可以拉长或缩短任务。也可以双击卡片，直接填写「跨度」（1–62 个自然日）。卡片右侧显示计入统计的天数，悬停可查看起止日期。

![跨天排布示例：单日任务填入空位，密集日期下方显示“另有 3 项跨天任务”](docs/multi-day.png)

图中的「文档修订」从周四到下周一，跨了 **5 个自然日**。如果周末休息，计入统计的只有周四、周五和周一，所以卡片显示 **3 天**。周五的「提交周报」可以放在它上方，不必排到所有跨天任务之后。

- **排布**：跨天任务重叠时自动分层。单日卡片按原有顺序填入放得下的空位；空间不足时，点击「另有 N 项跨天任务」查看和编辑折叠的任务。
- **显示**：在「设置 → 日历视图」取消勾选「显示周末」，周五和下周一会直接相邻。隐藏的日期仍可搜索和导出，点开搜索结果会临时显示对应日期。
- **统计**：勾选「周末不工作」后，跨天任务默认跳过周六、周日，不计入这两天的完成进度。这不会改变起止日期、逾期时间，也不影响专门安排在周末的单日任务。

双击卡片可为某一项任务单独指定规则。仍以**周四到下周一**为例：

| 卡片的周末规则 | 计入统计的日期 | 天数 |
| --- | --- | ---: |
| 跟随全局（默认） | 取决于「周末不工作」是否勾选 | 3 或 5 |
| 周末休息 | 周四、周五、周一 | 3 |
| 周六工作 | 周四、周五、周六、周一 | 4 |
| 周末工作 | 周四到周一，每天都算 | 5 |

<a name="shortcuts"></a>

## 操作速查

| 操作 | 效果 |
| --- | --- |
| 单击 / 双击卡片 | 选中 / 打开编辑窗口 |
| 拖动卡片 | 安排日期、改期或调整同一天内的顺序 |
| 拖动卡片右边缘 | 调整跨天跨度，拉回第一天恢复单日任务 |
| 拖到「上一周」或「下一周」上方停留 | 拖动过程中自动翻周 |
| `Ctrl` + 单击 / `Ctrl` + 框选 | 切换某张卡片的选中状态 / 追加选择 |
| `Ctrl` + 拖动 | 在目标位置创建一张**未完成**的副本，适合重复安排 |
| `Ctrl+C` | 在原卡片旁复制，**保留完成状态**；可以连续复制 |
| `Del` | 删除选中的卡片 |
| `Ctrl+Z` / `Ctrl+Y` | 撤销 / 重做，保留最近 100 步，连续输入会合并 |
| 滚轮 / `Shift` + 滚轮 | 默认横向浏览日期；鼠标停在较长的卡片列表上时，上下滚动该列。按住 `Shift` 始终横向浏览 |
| `Ctrl+F` → `Enter` | 搜索并打开第一条结果 |
| `Esc` | 视当前操作取消拖动、关闭编辑、清空搜索或取消选中 |

<a name="backups"></a>

## 数据与备份

通过 **导出 → 打开数据文件夹** 可以找到当前使用的文件。日程跟着 EXE 所在的目录走；再次打开同一目录下的程序会切回已有窗口。

| 文件或目录 | 用途 |
| --- | --- |
| `schedule_data.json` | 卡片、每日备注、日期颜色和日历设置，使用明文 JSON 保存 |
| `window_state.ron` | 窗口位置、大小和面板布局 |
| `backup/` | 每天首次保存前备份已有数据文件，保留最近 30 份 |
| `export/` | 手动导出的 Markdown 文件 |

修改后约 0.8 秒自动保存，窗口失去焦点或关闭时也会尝试保存。程序先写临时文件，再替换原文件。遇到无法解析的 JSON，会尝试将原文件保留为 `schedule_data.broken-*.json`。

<details>
<summary><strong>换电脑、升级后看不到日程，或需要恢复备份？</strong></summary>

- **升级后日程为空**：先检查打开的是不是新目录里的 EXE。关闭程序，回到原目录，只替换 EXE 后重新启动。
- **换电脑**：关闭程序，把整个文件夹复制到新电脑。若需要开机自启，在新电脑的「设置」中重新勾选「开机自动启动」。
- **恢复备份**：关闭程序，把当前 `schedule_data.json` 另存一份。从 `backup/` 中挑选所需日期的备份，**复制**到 EXE 旁并命名为 `schedule_data.json`，再启动程序核对内容。

</details>

<details>
<summary>查看数据格式示例</summary>

```json
{
  "next_id": 2,
  "settings": { "show_weekends": false, "weekends_off": true },
  "pool": [
    { "id": 1, "title": "买生日礼物", "color": "#e91e63", "priority": 2 }
  ],
  "days": {
    "2026-12-24": {
      "cards": [
        { "id": 2, "title": "文档修订", "span": 5, "weekend_work": "off" }
      ],
      "note": "确认初稿"
    }
  }
}
```

`span` 是自然日跨度。省略 `weekend_work` 表示跟随全局；`off`、`saturday`、`both` 分别对应周末休息、周六工作、周末工作。

</details>

<a name="build"></a>

## 从源码构建

面向 Windows 10 / 11 x64。使用 [Rust](https://rustup.rs/) 的 MSVC 工具链，按当前 `Cargo.lock` 构建需要 **Rust 1.95 或更高版本**。下载预编译版无需安装 Rust。

```powershell
git clone https://github.com/Emptysky281/waterfall-schedule.git
cd waterfall-schedule
cargo build --release --locked
```

> **不要把 `target/release` 当成日常数据目录。** 请把 `target/release/waterfall_schedule.exe` 复制到固定文件夹再使用。`cargo clean` 会删除 `target` 下的所有构建产物和放在那里的日程数据。

<details>
<summary>测试、技术栈与源码导航</summary>

```powershell
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
```

界面使用 [eframe / egui](https://github.com/emilk/egui) 和 Glow 渲染，日期处理使用 `jiff`，数据读写使用 `serde_json`。`egui_kittest` 在无窗口环境中模拟鼠标和键盘，覆盖拖拽、搜索、框选、跨天布局和周末统计等操作。

| 模块 | 主要职责 |
| --- | --- |
| [main.rs](src/main.rs) · [theme.rs](src/theme.rs) · [widgets.rs](src/widgets.rs) | 启动、字体、主题和卡片组件 |
| [model.rs](src/model.rs) · [dates.rs](src/dates.rs) | 卡片与日期模型、跨天分层、周末统计 |
| [app/](src/app/) · [界面测试](src/app/tests.rs) | 应用状态、日期列、卡片栏、编辑器、搜索和设置 |
| [storage.rs](src/storage.rs) · [history.rs](src/history.rs) · [export.rs](src/export.rs) | 保存与备份、撤销与重做、Markdown 导出 |
| [autostart.rs](src/autostart.rs) · [single_instance.rs](src/single_instance.rs) · [window_fix.rs](src/window_fix.rs) | Windows 自启、单实例和窗口关闭处理 |

</details>

## 许可证

[MIT](LICENSE) · [Emptysky281](https://github.com/Emptysky281)
