"""端對端測試：開瀏覽器實際點過網站。

用法：
    trunk build && (cd dist && python3 -m http.server 8790 &)
    python3 end2end/test_site.py http://localhost:8790/

需要 Python 套件 playwright（pip install playwright && playwright install chromium）。
"""
import sys
from playwright.sync_api import sync_playwright

URL = sys.argv[1] if len(sys.argv) > 1 else "http://localhost:8790/"
CHROME = None
for path in ["/usr/bin/google-chrome", "/usr/bin/chromium"]:
    try:
        open(path).close()
        CHROME = path
        break
    except OSError:
        pass

results = []


def check(name, cond, detail=""):
    results.append((name, bool(cond), detail))
    print(("PASS " if cond else "FAIL ") + name + (f"  ({detail})" if detail and not cond else ""))


def new_page(b, w=1280, h=900):
    pg = b.new_page(viewport={"width": w, "height": h})
    pg.errors = []
    pg.on("pageerror", lambda e: pg.errors.append(str(e)))
    return pg


def load_sample(pg, name="常識題（試玩用）"):
    pg.goto(URL + "#bank")
    pg.wait_for_selector("h1")
    pg.click(f"button:has-text('{name}')")
    pg.wait_for_selector(".tiles")


def test_bank(b):
    pg = new_page(b)
    load_sample(pg)
    check("題庫頁：載入範例題庫後顯示統計", "範例題庫：常識題" in pg.inner_text(".tiles"))
    pg.fill("#bank-text", "{ not json")
    pg.click("button:has-text('檢查並匯入')")
    pg.click("button:has-text('再按一次')")
    check("題庫頁：取代題庫要按兩次、JSON 錯誤會顯示修正請求", "沒有通過格式檢查" in pg.inner_text("main"))
    check("題庫頁：沒有程式錯誤", not pg.errors, pg.errors)
    pg.close()


def test_quick_review(b):
    pg = new_page(b, 390, 800)
    load_sample(pg)
    pg.goto(URL + "#review")
    pg.click("button:has-text('10 題')")
    pg.click("#rv-start")
    answered = 0
    for _ in range(10):
        pg.wait_for_selector(".rvq")
        if pg.query_selector(".rvc"):
            pg.click(".rvc >> nth=0")
        else:
            for inp in pg.query_selector_all(".rvblanks input"):
                inp.fill("1")
        pg.click("#rv-check")
        pg.wait_for_selector(".rvverdict")
        answered += 1
        pg.click("#rv-next")
        if pg.query_selector("h1:has-text('複習完成')"):
            break
    check("快速複習：答完 10 題看到結果", pg.query_selector("h1:has-text('複習完成')") is not None, f"answered {answered}")
    pg.goto(URL + "#records")
    pg.wait_for_selector("h1")
    check("快速複習：作答有記進答題紀錄", "10" in pg.inner_text(".tiles"))
    sw = pg.evaluate("document.documentElement.scrollWidth")
    check("快速複習：手機版沒有橫向捲動", sw <= 392, f"scrollWidth {sw}")
    check("快速複習：沒有程式錯誤", not pg.errors, pg.errors)
    pg.close()


TESTS = [test_bank, test_quick_review]

def test_heatmap(b):
    for w, h in [(1280, 800), (390, 780)]:
        pg = new_page(b, w, h)
        load_sample(pg, "JLPT N5 言語知識＋讀解")
        pg.goto(URL + "#heatmap")
        pg.wait_for_selector(".ring svg")
        sh = pg.evaluate("document.documentElement.scrollHeight")
        check(f"熱力圖（{w}）：整頁不用捲動", sh <= h + 2, f"scrollHeight {sh}")
        pg.hover(".seg.q >> nth=5")
        check(f"熱力圖（{w}）：滑鼠移上去顯示題目", "問法" in pg.inner_text(".hmdetail"))
        pg.click(".seg.kp >> nth=3")
        check(f"熱力圖（{w}）：點一下固定", "已固定" in pg.inner_text(".hmdetail"))
        size1 = pg.evaluate("document.getElementById('ring').style.width")
        pg.click("h1")
        check(f"熱力圖（{w}）：點外面取消固定、大小不變", "已固定" not in pg.inner_text(".hmdetail") and size1 == pg.evaluate("document.getElementById('ring').style.width"))
        pg.click("button:has-text('關係圖')")
        pg.wait_for_selector("#relcv")
        pg.wait_for_timeout(1500)
        px = pg.evaluate("(() => { const c = document.getElementById('relcv').getContext('2d'); const d = c.getImageData(300, 300, 1, 1).data; return d[3]; })()")
        check(f"熱力圖（{w}）：關係圖有畫出漸層", px > 0, px)
        pg.screenshot(path=f"/tmp/e2e_heatmap_{w}.png")
        check(f"熱力圖（{w}）：沒有程式錯誤", not pg.errors, pg.errors)
        pg.close()


TESTS.append(test_heatmap)


if __name__ == "__main__":
    only = sys.argv[2:]
    with sync_playwright() as p:
        b = p.chromium.launch(executable_path=CHROME, args=["--no-sandbox"])
        for t in TESTS:
            if not only or t.__name__ in only:
                t(b)
        b.close()
    failed = [r for r in results if not r[1]]
    print(f"\n{len(results) - len(failed)} / {len(results)} passed")
    sys.exit(1 if failed else 0)
