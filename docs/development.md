# 開發

## 需要的工具

```sh
rustup target add wasm32-unknown-unknown
cargo install --locked trunk
```

## 在本機跑

```sh
trunk serve --open
```

改了程式會自動重新編譯、重新整理網頁。

## 測試

規則的單元測試（不用瀏覽器）：

```sh
cargo test --lib
```

端對端測試：開瀏覽器實際點過題庫、快速複習、熱力圖、一整局冒險（電腦和手機兩種尺寸）：

```sh
pip install playwright && playwright install chromium
trunk build --release
(cd dist && python3 -m http.server 8790 &)
python3 end2end/test_site.py http://localhost:8790/
```

只跑其中幾項：在網址後面加測試名稱，例如 `test_adventure test_heatmap`。

## 部署

推到 `main` 之後，`.github/workflows/deploy-github-pages.yml` 會自動建置並部署到 GitHub Pages。

第一次要在 GitHub 的 repo 設定 → Pages → Source 選 **GitHub Actions**。

## 改東西要改哪裡

| 想改 | 改這裡 |
|---|---|
| 血量、傷害、計時等數值 | `src/models/adventure/rules.rs` |
| 劇情文字 | `src/models/adventure/story.rs` |
| 題庫格式、產題庫的 prompt | `docs/question-bank-format.md`、`docs/prompts/` |
| 範例題庫 | `public/sample-banks/`，再到 `src/pages/question_bank/prompts.rs` 的 `SAMPLES` 加一行 |
| 樣式 | `style/main.css` |
