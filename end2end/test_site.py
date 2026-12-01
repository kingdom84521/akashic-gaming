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


def skip_overlays(pg, until, timeout=30):
    """一直點掉劇情、章節卡、教學提示，直到 until（CSS 選擇器）出現"""
    for _ in range(timeout * 4):
        if pg.query_selector(until):
            return True
        if pg.query_selector("#coach button"):
            pg.click("#coach button")
        elif pg.query_selector(".story:not(.out)"):
            pg.click(".story:not(.out)")
        pg.wait_for_timeout(250)
    return False


def answer_something(pg):
    """隨便作答一題（不一定對）"""
    if pg.query_selector(".card[data-key]:not([disabled])"):
        pg.click(".card[data-key]:not(.burned) >> nth=0", timeout=3000)
        pg.click(".card[data-key]:not(.burned) >> nth=0", timeout=3000)
    elif pg.query_selector(".rune input:not([disabled])"):
        for inp in pg.query_selector_all(".rune input"):
            inp.fill("1")
        pg.keyboard.press("Enter")
    elif pg.query_selector(".spell:not([disabled]):not(.used):not(.burned)"):
        pg.click(".spell:not(.used):not(.burned) >> nth=0", timeout=3000)
        pg.click("#core", timeout=3000)
        pg.click("#core", timeout=3000)


def test_adventure(b):
    for w, h in [(1280, 800), (390, 780)]:
        pg = new_page(b, w, h)
        load_sample(pg)
        pg.goto(URL + "#play")
        pg.wait_for_selector("#btn-start")
        # 序章期間不能露出血條，也不能看到開始畫面
        pg.evaluate("""() => { window.__leak = []; const t0 = performance.now();
          const f = () => { const dock = document.querySelector('.dock'), st = [...document.querySelectorAll('.story')];
            const cover = st.reduce((m, s) => Math.max(m, +getComputedStyle(s).opacity), 0);
            const visible = dock && +getComputedStyle(dock).opacity > 0.05;
            if (visible && cover < 0.95 && performance.now() - t0 < 1500) window.__leak.push(cover);
            if (document.querySelector('.title') && cover > 0.05 && performance.now() - t0 > 600) window.__leak.push('home');
            if (performance.now() - t0 < 6000) requestAnimationFrame(f); }; requestAnimationFrame(f); }""")
        pg.click("#btn-start")
        ok = skip_overlays(pg, ".gauge")
        check(f"冒險（{w}）：序章、章節卡之後進入戰鬥", ok)
        check(f"冒險（{w}）：開場不會閃出血條或開始畫面", not pg.evaluate("window.__leak.length"), pg.evaluate("window.__leak.slice(0,3)"))
        sw = pg.evaluate("document.documentElement.scrollWidth")
        check(f"冒險（{w}）：沒有橫向捲動", sw <= w + 2, sw)
        # 躲進死角：答題中暫停 → 選單 → 回來換招
        q1 = pg.inner_text("#castpanel .q")
        pg.keyboard.press("p")
        pg.wait_for_timeout(300)
        menu = pg.inner_text("#pausemenu") if pg.query_selector("#pausemenu") else ""
        check(f"冒險（{w}）：答題中暫停是「躲進死角」並蓋住題目", "躲進死角" in menu, menu[:40])
        pg.screenshot(path=f"/tmp/e2e_dodge_{w}.png")
        pg.keyboard.press("p")
        pg.wait_for_timeout(600)
        q2 = pg.inner_text("#castpanel .q")
        check(f"冒險（{w}）：回到戰場後換了一招", q1 != q2, f"{q1[:20]} / {q2[:20]}")
        check(f"冒險（{w}）：躲過一次，剩下 2 次", pg.inner_text("#btn-pause b") == "2", pg.inner_text("#btn-pause b"))
        pg.screenshot(path=f"/tmp/e2e_battle_{w}.png")
        # 一直作答到結算
        end = False
        for _ in range(400):
            if pg.query_selector(".result"):
                end = True
                break
            if pg.query_selector(".interlude .door"):
                pg.click(".interlude .door >> nth=0")
                pg.wait_for_timeout(400)
                for sel in ["[data-act=relic]", "[data-act=potion]", "[data-act=buy]:not([disabled])", "[data-act=wish]:not([disabled])"]:
                    if pg.query_selector(sel):
                        pg.click(sel + " >> nth=0")
                        pg.wait_for_timeout(300)
                        break
                while pg.query_selector(".rvc:not([disabled])") or pg.query_selector(".rvblanks input:not([disabled])") or pg.query_selector("[data-act=gnext]"):
                    if pg.query_selector("[data-act=gnext]"):
                        pg.click("[data-act=gnext]")
                    elif pg.query_selector(".rvc:not([disabled])"):
                        pg.click(".rvc >> nth=0")
                        pg.click("[data-act=gcheck]")
                    else:
                        for inp in pg.query_selector_all(".rvblanks input"):
                            inp.fill("a")
                        pg.click("[data-act=gcheck]")
                    pg.wait_for_timeout(200)
                if pg.query_selector("[data-act=next-stage]"):
                    pg.click("[data-act=next-stage]")
                continue
            if pg.query_selector("#coach button"):
                pg.click("#coach button")
            elif pg.query_selector(".story:not(.out)"):
                pg.click(".story:not(.out)")
            else:
                try:
                    answer_something(pg)
                except Exception:
                    pass
            pg.wait_for_timeout(300)
        check(f"冒險（{w}）：一路打到結算", end)
        if end:
            pg.screenshot(path=f"/tmp/e2e_result_{w}.png")
            check(f"冒險（{w}）：結算有列出答錯的題目", "這一輪答錯的題目" in pg.inner_text(".result"))
        check(f"冒險（{w}）：沒有程式錯誤", not pg.errors, pg.errors[:3])
        pg.close()


TESTS.append(test_adventure)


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
