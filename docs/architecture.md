# 資料夾導覽

```
akashic-gaming/
├── README.md
├── docs/               給人看的說明（遊戲規則、題庫格式、產題庫的 prompt）
├── index.html          網頁入口（建置工具 Trunk 從這裡開始）
├── public/             原封不動放上網站的檔案（範例題庫）
├── style/              樣式表
├── end2end/            端對端測試：開瀏覽器實際點過一遍
├── src/
│   ├── main.rs         把 App 掛到網頁上
│   ├── app.rs          App 本體：上方分頁、分頁切換、各頁共用的狀態
│   ├── pages/          一個分頁一個資料夾
│   ├── components/     跨分頁共用的畫面零件
│   ├── models/         資料和規則，不碰畫面
│   └── storage/        存到瀏覽器、從瀏覽器讀回來
└── .github/workflows/  推上去就自動部署到 GitHub Pages
```

## src/models：資料和規則

這一層完全不碰畫面，可以直接在電腦上跑測試（`cargo test`）。

| 資料夾 | 內容 |
|---|---|
| `question_bank/` | 題庫格式（`schema.rs`）、匯入檢查（`validate.rs`）、文字標記（`text_format.rs`）、選項池（`options_pool.rs`）、判定答案（`grading.rs`）、產題庫的 prompt（`prompts.rs`，文字在 `docs/`） |
| `answer_records/` | 作答紀錄（`records.rs`）、出題權重（`weights.rs`）、難度（`difficulty.rs`）、快速複習的順序（`review_order.rs`）、熱力圖的顏色和關係圖（`heatmap.rs`） |
| `adventure/` | 規則參數（`rules.rs`）、劇情文字（`story.rs`）、一局冒險的狀態和流程（`run.rs`）、事件房間（`events.rs`） |
| `random.rs`、`clock.rs` | 亂數和時間。網頁裡用瀏覽器的，測試時用固定種子 |

## src/pages：一個分頁一個資料夾

| 資料夾 | 分頁 |
|---|---|
| `adventure/` | 冒險。`battle.rs` 戰鬥、`overlays.rs` 劇情和暫停、`interlude.rs` 地圖和事件房間、`result.rs` 結算 |
| `quick_review/` | 快速複習 |
| `answer_history/` | 答題紀錄 |
| `review_heatmap/` | 複習熱力圖 |
| `question_bank/` | 題庫（匯入、圖片、待確認答案、prompt、範例） |

冒險頁的動畫很多，畫面是 Rust 直接產生 HTML、所有點擊和按鍵統一交給一個分派器處理（`adventure/mod.rs`）；其他分頁用 Leptos 的元件和 signal。

## src/components：共用零件

| 檔案 | 內容 |
|---|---|
| `rich_text.rs` | 把題庫的文字標記顯示成畫面 |
| `answer_form.rs` | 不限時的作答區（快速複習、古卷守衛共用） |
| `buttons.rs` | 複製按鈕、要按兩次才會執行的危險按鈕 |
| `monsters.rs` | 怪物、精靈、魔法陣的向量圖 |
| `effects/` | 粒子特效、浮字和橫幅、合成音效 |

## 資料怎麼流動

1. `app.rs` 啟動時從瀏覽器讀出題庫和作答紀錄，放進共用狀態 `AppState`
2. 各頁讀 `AppState`、呼叫 `models` 的函式算出要顯示的東西
3. 作答時更新 `AppState` 的紀錄，`app.rs` 會自動存回瀏覽器
