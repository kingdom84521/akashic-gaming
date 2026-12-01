# 請 AI 幫你產題庫

網站的題庫頁有兩段現成的 prompt，按「複製 prompt」貼給 ChatGPT、Claude 等 AI，再把你的資料貼在最後面。AI 回傳的 JSON 貼回題庫頁匯入。

| 你手上有的 | 用這段 | 文字在 |
|---|---|---|
| 已經寫好的題目（考古題、題本、練習題），只是格式不對 | 「我已經有題目」 | [prompts/from-existing-questions.md](prompts/from-existing-questions.md) |
| 只有課本、講義、筆記 | 「我只有課本或講義」 | [prompts/from-study-material.md](prompts/from-study-material.md) |

兩段 prompt 都會先問你三件事（用途、延伸幅度、大約幾題），以及單選、多選題每題顯示幾個選項。如果你用 Claude，它會用選項讓你直接點。

## prompt 是怎麼組成的

prompt 裡的 `{{開始前先問}}`、`{{判別軸}}`、`{{題庫格式}}` 會在網站上換成這幾份文件的內容：

- [prompts/ask-first.md](prompts/ask-first.md)：開始前要先問的事
- [prompts/judgment-axes.md](prompts/judgment-axes.md)：判別軸（同一個知識點從哪些角度出題，避免只靠語感猜對）
- [question-bank-format.md](question-bank-format.md)：題庫 JSON 格式

網站和這份文件用的是同一份文字，改這裡就會改到網站上的 prompt。

## 匯入沒過怎麼辦

題庫頁會列出每個錯誤的位置和改法，並整理成一段「修正請求」。把修正請求連同你的 JSON 一起貼回給 AI，請它修正。

## 閱讀題的文章

不要讓 AI 自己寫文章。請它推薦現成的文章（篇名、作者、出處、授權、程度），你確認或提供原文之後再出題。不允許改作的授權（例如 CC BY-NC-ND）要收錄全文、一字不改。

## 範例題庫

`public/sample-banks/` 底下的題庫可以當格式參考，也可以在題庫頁直接載入試玩。
