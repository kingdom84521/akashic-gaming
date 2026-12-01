# 阿卡西圖鑑

匯入自己的題庫，用打怪的方式複習。

傳說在時間的盡頭，有一座收藏一切的圖書館：阿卡西紀錄。你學過的每一件事都記在裡面，遺忘的部分會從紀錄上崩落、化成怪物。答對牠們，把知識寫回紀錄。

**網站：** https://kingdom84521.github.io/akashic-gaming/

## 能做什麼

| 分頁 | 內容 |
|---|---|
| 冒險 | 怪物出題、蓄力計時，答對就攻擊、答錯被打。多選和填充是魔法陣大招，關卡之間有事件房間和閱讀題的古卷守衛 |
| 快速複習 | 沒有計時、沒有怪物，一題一題作答 |
| 答題紀錄 | 每一題答過幾次、最近答得怎樣、最需要複習的題目 |
| 複習熱力圖 | 圓環看每個知識點、每一題複習了多少；關係圖看知識點之間的關係 |
| 題庫 | 匯入 JSON 題庫、請 AI 產題庫的 prompt、範例題庫 |

題庫和作答紀錄都只存在你自己的瀏覽器裡。

## 文件

| 想知道 | 看這份 |
|---|---|
| 遊戲規則（血量、傷害、計時、躲進死角、出題權重） | [docs/game-rules.md](docs/game-rules.md) |
| 題庫 JSON 的格式 | [docs/question-bank-format.md](docs/question-bank-format.md) |
| 怎麼請 AI 幫你產題庫 | [docs/making-question-banks.md](docs/making-question-banks.md) |
| 每個資料夾在做什麼 | [docs/architecture.md](docs/architecture.md) |
| 在自己電腦上跑、測試、部署 | [docs/development.md](docs/development.md) |

## 技術

Rust 寫成、編譯成 WebAssembly 在瀏覽器裡跑，畫面用 [Leptos](https://leptos.dev/)，用 [Trunk](https://trunkrs.dev/) 建置，推到 `main` 後由 GitHub Actions 自動部署到 GitHub Pages。
