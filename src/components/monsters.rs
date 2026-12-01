//! 怪物的向量圖：住在阿卡西紀錄裡的知識怪物，依知識點 id 決定種類和配色。
//! 每一種的眼睛都放在中間偏上（約 50,46），弱點特效會疊在那裡。這裡的圖是字串，戰鬥畫面直接放進 innerHTML。

const LEATHER: [&str; 6] = ["#6b2a22", "#2f4a3a", "#2c3a5a", "#5a3d22", "#4a2f52", "#3d4a52"];
const INK: &str = "#1b1f2e";
const PAPER: &str = "#f1e8d6";
const RED: &str = "#d0432a";

/// (種類, 說明, 圖)。圖裡的 {C} 是主色、{A} 是描邊色、{C2} 是第二主色、{EYE:x,y,rx,ry[,slit]} 是一隻眼睛
const CREATURES: &[(&str, &str, &str)] = &[
    ("grimoire", "會咬人的魔導書：封面像上顎一樣開合", r##"<path d="M14 56 Q50 44 86 56 L86 78 Q50 68 14 78Z" fill="{C}" stroke="{A}" stroke-width="2"/>
<path d="M18 57 Q50 47 82 57 L82 62 Q50 52 18 62Z" fill="#f1e8d6"/>
<path d="M22 58 l3 5 3-5 3 5 3-5 3 5 3-5 3 5 3-5 3 5 3-5 3 5 3-5 3 5 3-5 3 5 3-5 3 5 3-5 3 5" fill="none" stroke="#f1e8d6" stroke-width="1.4" stroke-linejoin="round"/>
<path d="M50 46 L50 72" stroke="{A}" stroke-width="1" opacity=".5"/>
<g class="cr-jaw"><path d="M14 52 Q50 22 86 52 L86 46 Q50 14 14 46Z" fill="{C}" stroke="{A}" stroke-width="2"/>
<path d="M18 50 Q50 24 82 50" fill="none" stroke="#d9c9a3" stroke-width="1.2" opacity=".6"/>
<path d="M20 50 l3-5 3 5 3-5 3 5 3-5 3 5 3-5 3 5 3-5 3 5 3-5 3 5 3-5 3 5 3-5 3 5 3-5 3 5 3-5 3 5" fill="none" stroke="#f1e8d6" stroke-width="1.4" stroke-linejoin="round"/>
{EYE:50,36,9,6.5,acc,true}</g>
<rect x="44" y="70" width="12" height="7" rx="1.5" fill="{A}" opacity=".85"/>"##),
    ("wraith", "墨水幽靈：往下滴的墨團，兩隻發亮的眼睛", r##"<path class="cr-drip" d="M50 12 C74 12 84 32 82 54 C81 68 84 76 80 86 C76 80 72 88 66 83 C62 90 56 84 52 91 C48 84 42 90 38 84 C32 88 28 80 22 86 C18 76 19 68 18 54 C16 32 26 12 50 12Z" fill="#1b1f2e" stroke="{A}" stroke-width="1.8"/>
<path d="M30 30 C36 22 44 19 52 19" fill="none" stroke="{C}" stroke-width="3" stroke-linecap="round" opacity=".7"/>
{EYE:39,46,7,5.5,acc}{EYE:61,46,7,5.5,acc}
<path d="M38 62 l4 4 4-4 4 4 4-4 4 4 4-4" fill="none" stroke="#f1e8d6" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/>
<path d="M78 18 L66 40" stroke="#d9c9a3" stroke-width="2.4" stroke-linecap="round"/><path d="M78 18 C88 14 90 24 82 30 C78 26 76 22 78 18Z" fill="#f1e8d6" stroke="{A}" stroke-width="1"/>"##),
    ("candle", "燭火精：蠟燭身體，火焰是臉", r##"<ellipse cx="50" cy="86" rx="26" ry="6" fill="{C}" stroke="{A}" stroke-width="1.8"/>
<path d="M36 50 L36 84 Q50 89 64 84 L64 50Z" fill="#f1e8d6" stroke="{A}" stroke-width="1.8"/>
<path d="M36 52 Q38 62 40 58 Q42 70 44 56 L44 52Z M56 52 Q58 66 60 58 Q62 64 64 54 L64 52Z" fill="#d9c9a3"/>
<path d="M50 50 L50 44" stroke="#1b1f2e" stroke-width="2"/>
<g class="cr-flame"><path d="M50 8 C60 20 70 30 66 42 C63 50 56 54 50 54 C44 54 37 50 34 42 C30 30 40 22 50 8Z" fill="#f4a63a" stroke="{A}" stroke-width="1.4"/>
<path d="M50 22 C56 30 60 36 58 42 C56 48 53 50 50 50 C47 50 44 48 42 42 C40 36 44 30 50 22Z" fill="#ffd25a"/>
{EYE:44,40,4,4.5,acc}{EYE:56,40,4,4.5,acc}<path d="M46 47 Q50 50 54 47" fill="none" stroke="#1b1f2e" stroke-width="1.4" stroke-linecap="round"/></g>"##),
    ("inkwell", "墨水瓶怪：瓶口探出一隻眼睛，插著羽毛筆", r##"<path d="M24 60 C24 46 36 40 50 40 C64 40 76 46 76 60 L76 80 Q50 90 24 80Z" fill="{C}" stroke="{A}" stroke-width="2"/>
<path d="M30 62 C30 52 38 48 46 47" fill="none" stroke="#fff" stroke-width="2" stroke-linecap="round" opacity=".25"/>
<rect x="38" y="32" width="24" height="10" rx="2" fill="{C}" stroke="{A}" stroke-width="2"/>
<path d="M38 34 C30 38 26 46 28 54 M62 34 C70 38 74 46 72 54" fill="none" stroke="#1b1f2e" stroke-width="3" stroke-linecap="round" class="cr-drip"/>
{EYE:50,46,11,8,acc,true}
<path d="M64 30 L84 6" stroke="#d9c9a3" stroke-width="2.4" stroke-linecap="round"/>
<path d="M84 6 C96 4 94 18 82 22 C78 16 78 10 84 6Z" fill="#f1e8d6" stroke="{A}" stroke-width="1"/>
<path d="M32 72 Q50 78 68 72" fill="none" stroke="#f1e8d6" stroke-width="1.2" opacity=".5"/>"##),
    ("moth", "書頁蛾：翅膀是寫滿字的書頁", r##"<g class="cr-wing"><path d="M48 44 C30 18 8 18 8 34 C8 50 26 56 48 52Z" fill="#d9c9a3" stroke="{A}" stroke-width="1.6"/>
<path d="M48 52 C28 56 14 66 20 78 C28 86 42 72 48 58Z" fill="#f1e8d6" stroke="{A}" stroke-width="1.6"/>
<path d="M16 32 h22 M14 37 h26 M16 42 h24 M26 66 h14 M24 71 h12" stroke="{C}" stroke-width="1.2" opacity=".7"/></g>
<g class="cr-wing r"><path d="M52 44 C70 18 92 18 92 34 C92 50 74 56 52 52Z" fill="#d9c9a3" stroke="{A}" stroke-width="1.6"/>
<path d="M52 52 C72 56 86 66 80 78 C72 86 58 72 52 58Z" fill="#f1e8d6" stroke="{A}" stroke-width="1.6"/>
<path d="M62 32 h22 M60 37 h26 M62 42 h24 M60 66 h14 M64 71 h12" stroke="{C}" stroke-width="1.2" opacity=".7"/></g>
<ellipse cx="50" cy="56" rx="7" ry="22" fill="{C}" stroke="{A}" stroke-width="1.8"/>
<path d="M46 34 C40 22 34 18 30 16 M54 34 C60 22 66 18 70 16" fill="none" stroke="{A}" stroke-width="1.6" stroke-linecap="round"/>
{EYE:50,46,6,6,acc}"##),
    ("worm", "書蟲：從一疊書裡鑽出來", r##"<rect x="16" y="74" width="68" height="12" rx="2" fill="{C}" stroke="{A}" stroke-width="1.6"/>
<rect x="22" y="64" width="58" height="11" rx="2" fill="{C2}" stroke="{A}" stroke-width="1.6"/>
<path d="M18 78 h64 M24 68 h54" stroke="#d9c9a3" stroke-width="1" opacity=".5"/>
<g class="cr-sway"><circle cx="52" cy="62" r="9" fill="#c9b78f" stroke="{A}" stroke-width="1.6"/>
<circle cx="56" cy="52" r="10" fill="#d9c9a3" stroke="{A}" stroke-width="1.6"/>
<circle cx="54" cy="40" r="11" fill="#e6d8b4" stroke="{A}" stroke-width="1.6"/>
<circle cx="50" cy="28" r="13" fill="#f1e8d6" stroke="{A}" stroke-width="1.8"/>
{EYE:50,27,7,6,acc}
<path d="M42 38 L38 44 M58 38 L62 44" stroke="{A}" stroke-width="2" stroke-linecap="round"/>
<path d="M40 18 C36 10 32 8 28 8 M60 18 C64 10 68 8 72 8" fill="none" stroke="{A}" stroke-width="1.6" stroke-linecap="round"/></g>"##),
    ("hourglass", "沙漏守衛：上半的沙裡有一隻眼睛", r##"<rect x="22" y="10" width="56" height="7" rx="2" fill="{C}" stroke="{A}" stroke-width="1.8"/>
<rect x="22" y="83" width="56" height="7" rx="2" fill="{C}" stroke="{A}" stroke-width="1.8"/>
<path d="M26 17 L26 22 M74 17 L74 22 M26 78 L26 83 M74 78 L74 83" stroke="{A}" stroke-width="2"/>
<path d="M30 17 C30 36 46 44 46 50 C46 56 30 64 30 83 L70 83 C70 64 54 56 54 50 C54 44 70 36 70 17Z" fill="rgba(200,220,255,.12)" stroke="#f1e8d6" stroke-width="1.6"/>
<path d="M33 26 C36 38 46 44 47 48 L53 48 C54 44 64 38 67 26Z" fill="#d4ad52" opacity=".85"/>
<path d="M50 50 L50 74" stroke="#d4ad52" stroke-width="1.4" class="cr-sand"/>
<path d="M34 82 C38 72 46 70 50 70 C54 70 62 72 66 82Z" fill="#d4ad52" opacity=".85"/>
{EYE:50,36,8,6,acc,true}"##),
    ("shelf", "書櫃擬態怪：書架上的書是牙齒，縫隙裡有眼睛", r##"<rect x="14" y="14" width="72" height="76" rx="3" fill="{C}" stroke="{A}" stroke-width="2"/>
<rect x="20" y="20" width="60" height="26" fill="#120f0c"/><rect x="20" y="58" width="60" height="26" fill="#120f0c"/>
<path d="M14 52 h72" stroke="{A}" stroke-width="2"/>
{EYE:36,33,6,4.5,acc,true}{EYE:64,33,6,4.5,acc,true}
<g class="cr-jaw"><path d="M22 46 L22 38 L27 38 L27 46 M29 46 L29 36 L33 36 L33 46 M44 46 L44 39 L49 39 L49 46 M51 46 L51 35 L56 35 L56 46 M70 46 L70 38 L75 38 L75 46" fill="#d9c9a3" stroke="#1b1f2e" stroke-width=".8"/></g>
<path d="M22 58 L22 68 L27 68 L27 58Z M30 58 L30 72 L35 72 L35 58Z M38 58 L38 66 L43 66 L43 58Z M57 58 L57 70 L62 70 L62 58Z M66 58 L66 67 L71 67 L71 58Z M73 58 L73 73 L78 73 L78 58Z" fill="#f1e8d6" stroke="#1b1f2e" stroke-width=".8"/>
<path d="M18 90 l-2 6 M82 90 l2 6" stroke="{A}" stroke-width="3" stroke-linecap="round"/>"##),
    ("crow", "羽毛筆鴉：身體是一束羽毛筆", r##"<g class="cr-wing"><path d="M44 52 C30 40 14 42 6 56 C18 54 22 60 16 66 C28 62 36 64 44 62Z" fill="#1b1f2e" stroke="{A}" stroke-width="1.4"/></g>
<g class="cr-wing r"><path d="M56 52 C70 40 86 42 94 56 C82 54 78 60 84 66 C72 62 64 64 56 62Z" fill="#1b1f2e" stroke="{A}" stroke-width="1.4"/></g>
<path d="M50 30 C64 30 68 44 66 58 C64 72 58 80 50 84 C42 80 36 72 34 58 C32 44 36 30 50 30Z" fill="#232838" stroke="{A}" stroke-width="1.8"/>
<path d="M42 84 L38 94 M50 86 L50 96 M58 84 L62 94" stroke="#d9c9a3" stroke-width="2.2" stroke-linecap="round"/>
<path d="M44 62 L50 76 L56 62" fill="none" stroke="{C}" stroke-width="1.4" opacity=".8"/>
<path d="M46 52 L50 60 L54 52Z" fill="#d4ad52" stroke="#1b1f2e" stroke-width=".8"/>
{EYE:42,44,5,5,acc}{EYE:58,44,5,5,acc}
<path d="M44 30 L40 18 M50 29 L50 14 M56 30 L60 18" stroke="#f1e8d6" stroke-width="2" stroke-linecap="round"/>"##),
    ("scroll", "卷軸蛇：攤開的卷軸彎成蛇身", r##"<g class="cr-sway"><path d="M24 88 C10 76 16 58 34 60 C52 62 58 50 50 40 C44 32 50 20 62 18" fill="none" stroke="#d9c9a3" stroke-width="13" stroke-linecap="round"/>
<path d="M24 88 C10 76 16 58 34 60 C52 62 58 50 50 40 C44 32 50 20 62 18" fill="none" stroke="{A}" stroke-width="1" stroke-dasharray="5 4" opacity=".6"/>
<ellipse cx="66" cy="20" rx="14" ry="11" fill="#f1e8d6" stroke="{A}" stroke-width="1.8"/>
{EYE:64,18,5.5,4.5,acc,true}
<path d="M76 24 l6 4 -6 2" fill="none" stroke="#d0432a" stroke-width="1.4"/>
<rect x="16" y="84" width="16" height="7" rx="3" fill="{C}" stroke="{A}" stroke-width="1.4"/></g>"##),
    ("lantern", "提燈靈：圖書館的提燈，燈罩裡是一隻眼睛", r##"<path d="M50 4 C42 4 40 12 46 14 M50 4 C58 4 60 12 54 14" fill="none" stroke="{A}" stroke-width="1.8"/>
<path d="M36 16 L64 16 L60 24 L40 24Z" fill="{C}" stroke="{A}" stroke-width="1.8"/>
<path d="M40 24 L32 70 L68 70 L60 24Z" fill="rgba(255,210,90,.28)" stroke="{A}" stroke-width="1.8"/>
<path d="M50 24 L50 70 M41 24 L36 70 M59 24 L64 70" stroke="{C}" stroke-width="2"/>
<circle cx="50" cy="46" r="13" fill="rgba(255,210,90,.35)" class="cr-flame"/>
{EYE:50,46,8,7,acc,true}
<path d="M28 70 L72 70 L66 80 L34 80Z" fill="{C}" stroke="{A}" stroke-width="1.8"/>
<path d="M38 80 L34 92 M62 80 L66 92" stroke="{A}" stroke-width="2.4" stroke-linecap="round"/>"##),
    ("bat", "樂譜蝠：翅膀是五線譜", r##"<g class="cr-wing"><path d="M46 46 C34 30 18 26 4 32 C10 38 10 46 6 52 C14 50 18 56 16 62 C24 56 32 58 36 64 C38 56 42 52 46 54Z" fill="#f1e8d6" stroke="{A}" stroke-width="1.4"/>
<path d="M12 38 C24 36 34 40 42 46 M10 44 C22 42 32 46 40 52 M12 50 C22 48 30 52 38 58" fill="none" stroke="{C}" stroke-width=".9"/>
<circle cx="22" cy="42" r="2" fill="#1b1f2e"/><path d="M24 42 v-7" stroke="#1b1f2e" stroke-width="1"/></g>
<g class="cr-wing r"><path d="M54 46 C66 30 82 26 96 32 C90 38 90 46 94 52 C86 50 82 56 84 62 C76 56 68 58 64 64 C62 56 58 52 54 54Z" fill="#f1e8d6" stroke="{A}" stroke-width="1.4"/>
<path d="M88 38 C76 36 66 40 58 46 M90 44 C78 42 68 46 60 52 M88 50 C78 48 70 52 62 58" fill="none" stroke="{C}" stroke-width=".9"/>
<circle cx="76" cy="48" r="2" fill="#1b1f2e"/><path d="M78 48 v-7" stroke="#1b1f2e" stroke-width="1"/></g>
<ellipse cx="50" cy="52" rx="10" ry="16" fill="#1b1f2e" stroke="{A}" stroke-width="1.8"/>
<path d="M42 38 L40 28 L47 36 M58 38 L60 28 L53 36" fill="#1b1f2e" stroke="{A}" stroke-width="1.4" stroke-linejoin="round"/>
{EYE:50,46,6,5,acc,true}
<path d="M46 58 l2 4 2-4 2 4 2-4" fill="none" stroke="#f1e8d6" stroke-width="1.2"/>"##),
    ("globe", "地球儀甲蟲：地球儀是背殼", r##"<path d="M30 70 L18 82 M36 74 L30 90 M64 74 L70 90 M70 70 L82 82 M32 60 L16 62 M68 60 L84 62" stroke="{A}" stroke-width="2.4" stroke-linecap="round"/>
<path d="M22 50 C22 26 78 26 78 50 C78 66 66 76 50 76 C34 76 22 66 22 50Z" fill="#2c5a6a" stroke="{A}" stroke-width="2"/>
<path d="M30 42 C36 38 40 44 46 40 C48 46 40 50 36 48 Z M56 36 C62 34 70 38 70 44 C64 46 60 42 56 44Z M54 58 C60 56 64 62 60 66 C56 66 54 62 54 58Z" fill="#7a9a5a" opacity=".85"/>
<path d="M22 50 C40 56 60 56 78 50 M50 28 C44 40 44 64 50 76" fill="none" stroke="#d9c9a3" stroke-width="1" opacity=".55"/>
<path d="M50 76 L50 24" stroke="{A}" stroke-width="1.4"/>
<path d="M34 24 C34 18 66 18 66 24" fill="none" stroke="{C}" stroke-width="3"/>
{EYE:50,46,8,6.5,acc,true}
<path d="M42 24 L36 12 M58 24 L64 12" stroke="{A}" stroke-width="1.6" stroke-linecap="round"/>"##),
    ("telescope", "望遠鏡章魚：鏡筒是頭，觸手是黃銅管線", r##"<g class="cr-sway"><path d="M30 62 C20 70 22 84 12 90 M40 66 C36 78 40 88 32 96 M60 66 C64 78 60 88 68 96 M70 62 C80 70 78 84 88 90" fill="none" stroke="#b08a3a" stroke-width="4" stroke-linecap="round"/></g>
<path d="M28 38 L72 38 L68 66 L32 66Z" fill="#8a6a2c" stroke="{A}" stroke-width="1.8"/>
<rect x="24" y="30" width="52" height="10" rx="2" fill="#b08a3a" stroke="{A}" stroke-width="1.6"/>
<path d="M32 50 h36 M33 58 h34" stroke="#5a431c" stroke-width="1.2"/>
<circle cx="50" cy="46" r="15" fill="#1b2a3a" stroke="#b08a3a" stroke-width="3"/>
{EYE:50,46,10,9,acc,true}
<path d="M40 30 L36 14 L64 14 L60 30" fill="{C}" stroke="{A}" stroke-width="1.6"/>
<circle cx="50" cy="14" r="5" fill="#9fd4ff" stroke="{A}" stroke-width="1.2" opacity=".85"/>"##),
    ("key", "鑰匙魔像：圖書館的大鑰匙，鑰匙柄是臉", r##"<path d="M44 62 L44 94 L56 94 L56 62Z" fill="#b08a3a" stroke="{A}" stroke-width="1.8"/>
<path d="M56 76 L66 76 L66 82 L56 82 M56 86 L70 86 L70 92 L56 92" fill="#b08a3a" stroke="{A}" stroke-width="1.6"/>
<circle cx="50" cy="40" r="26" fill="#b08a3a" stroke="{A}" stroke-width="2"/>
<circle cx="50" cy="40" r="17" fill="{C}" stroke="#5a431c" stroke-width="2"/>
<path d="M26 30 L16 24 M74 30 L84 24 M28 52 L18 60 M72 52 L82 60" stroke="#b08a3a" stroke-width="3.4" stroke-linecap="round" class="cr-drip"/>
{EYE:50,42,8,6,acc,true}
<path d="M42 52 h16" stroke="#f1e8d6" stroke-width="1.6" stroke-linecap="round"/>"##),
];

const BOSS: &str = r##"<g class="cr-boss">
<path d="M34 8 L38 24 M50 4 L50 22 M66 8 L62 24" stroke="#d0432a" stroke-width="3" stroke-linecap="round"/>
<path d="M30 6 L34 20 L38 6Z M46 2 L50 18 L54 2Z M62 6 L66 20 L70 6Z" fill="#d0432a"/>
<rect x="16" y="20" width="68" height="74" rx="4" fill="{C}" stroke="{A}" stroke-width="2.6"/>
<rect x="80" y="22" width="6" height="70" fill="#f1e8d6" stroke="{A}" stroke-width="1"/>
<rect x="22" y="26" width="56" height="62" rx="2" fill="none" stroke="#d9c9a3" stroke-width="1" opacity=".6"/>
<path d="M12 34 L88 80 M88 34 L12 80" stroke="#8a8f9e" stroke-width="3.4" stroke-dasharray="5 3" stroke-linecap="round"/>
<circle cx="50" cy="57" r="6" fill="#8a8f9e" stroke="#1b1f2e" stroke-width="1.4"/>
{EYE:50,46,12,8.5,acc,true}{EYE:31,70,6,4.5,acc,true}{EYE:69,70,6,4.5,acc,true}
<path d="M40 84 l4-6 4 6 4-6 4 6 4-6" fill="none" stroke="#f1e8d6" stroke-width="1.6" stroke-linejoin="round"/></g>"##;

const SPIRIT: &str = r##"<svg class="creature" viewBox="0 0 100 100" aria-hidden="true">
<g class="cr-wing"><path d="M44 50 C26 30 10 34 12 48 C14 60 32 60 44 56Z" fill="rgba(159,240,208,.35)" stroke="#9ff0d0" stroke-width="1.4"/></g>
<g class="cr-wing r"><path d="M56 50 C74 30 90 34 88 48 C86 60 68 60 56 56Z" fill="rgba(159,240,208,.35)" stroke="#9ff0d0" stroke-width="1.4"/></g>
<path d="M50 14 C58 30 70 42 70 58 C70 72 61 82 50 82 C39 82 30 72 30 58 C30 42 42 30 50 14Z" fill="#3aa881" stroke="#d9fff0" stroke-width="2"/>
<path d="M40 46 C40 38 44 32 48 28" fill="none" stroke="#fff" stroke-width="2.4" stroke-linecap="round" opacity=".55"/>
<path d="M42 56 Q44 53 46 56 M54 56 Q56 53 58 56" fill="none" stroke="#0e3b2c" stroke-width="2" stroke-linecap="round"/>
<path d="M46 64 Q50 67 54 64" fill="none" stroke="#0e3b2c" stroke-width="1.6" stroke-linecap="round"/>
<circle cx="22" cy="24" r="1.6" fill="#d9fff0"/><circle cx="80" cy="20" r="1.2" fill="#d9fff0"/><circle cx="76" cy="78" r="1.4" fill="#d9fff0"/></svg>"##;

fn fmt(x: f64) -> String {
    let s = format!("{:.4}", x);
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s.is_empty() || s == "-0" { "0".into() } else { s.to_string() }
}

fn eye(args: &str, acc: &str) -> String {
    let p: Vec<&str> = args.split(',').map(str::trim).collect();
    let n = |i: usize| p[i].parse::<f64>().unwrap_or(0.0);
    let (x, y, rx, ry) = (n(0), n(1), n(2), n(3));
    let slit = p.get(5).is_some_and(|s| *s == "true");
    let m = rx.min(ry);
    let pupil = if slit {
        format!(r###"<ellipse cx="{}" cy="{}" rx="{}" ry="{}" fill="{INK}"/>"###, fmt(x), fmt(y), fmt(m * 0.16), fmt(m * 0.55))
    } else {
        format!(r###"<circle cx="{}" cy="{}" r="{}" fill="{INK}"/>"###, fmt(x), fmt(y), fmt(m * 0.26))
    };
    format!(
        r###"<g class="cr-eye"><ellipse cx="{}" cy="{}" rx="{}" ry="{}" fill="{PAPER}" stroke="{acc}" stroke-width="1.6"/><circle cx="{}" cy="{}" r="{}" fill="{RED}"/>{pupil}<circle cx="{}" cy="{}" r="{}" fill="#fff" opacity=".85"/></g>"###,
        fmt(x), fmt(y), fmt(rx), fmt(ry), fmt(x), fmt(y), fmt(m * 0.62), fmt(x - rx * 0.28), fmt(y - ry * 0.3), fmt(m * 0.14)
    )
}

fn fill(t: &str, c: &str, acc: &str, c2: &str) -> String {
    let mut out = String::new();
    let mut rest = t.replace("{C}", c).replace("{A}", acc).replace("{C2}", c2);
    while let Some(i) = rest.find("{EYE:") {
        out.push_str(&rest[..i]);
        let end = rest[i..].find('}').unwrap() + i;
        out.push_str(&eye(&rest[i + 5..end], acc));
        rest = rest[end + 1..].to_string();
    }
    out.push_str(&rest);
    out
}

/// FNV-1a，讓同一個知識點每次都是同一隻怪物
fn hash(s: &str) -> u32 {
    let mut h: u32 = 2166136261;
    for c in s.chars() {
        h ^= c as u32;
        h = h.wrapping_mul(16777619);
    }
    h
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Normal,
    Elite,
    Boss,
}

/// 一隻怪物的 SVG
pub fn sigil(id: &str, kind: Kind) -> String {
    let h = hash(id);
    let acc = match kind {
        Kind::Boss => RED,
        Kind::Elite => "#d4ad52",
        Kind::Normal => "#b9b2a0",
    };
    let ci = (h >> 4) as usize % LEATHER.len();
    let (c, c2) = (LEATHER[ci], LEATHER[(ci + 2) % LEATHER.len()]);
    let body = if kind == Kind::Boss { fill(BOSS, c, acc, c2) } else { fill(CREATURES[h as usize % CREATURES.len()].2, c, acc, c2) };
    let crown = if kind == Kind::Elite { r###"<path d="M40 6 L44 12 L50 4 L56 12 L60 6 L58 14 L42 14Z" fill="#d4ad52" stroke="#8a6a1c" stroke-width=".8"/>"### } else { "" };
    format!(r###"<svg class="creature" viewBox="0 0 100 100" aria-hidden="true">{body}{crown}</svg>"###)
}

/// 泉之精靈（不是怪物，不會攻擊）
pub fn spirit() -> String {
    format!(r###"<svg class="creature" viewBox="0 0 100 100" aria-hidden="true">{}</svg>"###, SPIRIT.trim_start_matches(r###"<svg class="creature" viewBox="0 0 100 100" aria-hidden="true">"###).trim_end_matches("</svg>"))
}

/// 魔法陣的圖（外圈的盧恩字母純裝飾）
pub fn magic_circle() -> String {
    let glyphs: Vec<char> = "ᚠᚢᚦᚨᚱᚲᚷᚹᚺᚾᛁᛃᛇᛈᛉᛊ".chars().collect();
    let mut t = String::new();
    for (i, g) in glyphs.iter().enumerate() {
        let a = i as f64 / 16.0 * std::f64::consts::TAU;
        let (x, y) = (50.0 + 40.0 * a.cos(), 50.0 + 40.0 * a.sin());
        t.push_str(&format!(r###"<text x="{x}" y="{y}" font-size="6" fill="#ffd25a" font-family="'Noto Sans Runic', serif" text-anchor="middle" dominant-baseline="middle" transform="rotate({} {x} {y})">{g}</text>"###, a * 57.3 + 90.0));
    }
    let star: Vec<String> = (0..5)
        .map(|i| {
            let a = i as f64 * 2.0 * std::f64::consts::TAU / 5.0 - std::f64::consts::FRAC_PI_2;
            format!("{},{}", 50.0 + 34.0 * a.cos(), 50.0 + 34.0 * a.sin())
        })
        .collect();
    format!(
        r###"<svg viewBox="0 0 100 100"><circle cx="50" cy="50" r="47" fill="none" stroke="#ffd25a" stroke-width=".8" opacity=".9"/><circle cx="50" cy="50" r="44.5" fill="none" stroke="#ffd25a" stroke-width=".4" opacity=".6"/><circle cx="50" cy="50" r="35.5" fill="none" stroke="#ffd25a" stroke-width=".6" opacity=".8"/>{t}<g class="inner"><polygon points="{}" fill="none" stroke="#ffd25a" stroke-width=".7" opacity=".7"/><circle cx="50" cy="50" r="22" fill="none" stroke="#9fd4ff" stroke-width=".5" stroke-dasharray="2 2"/></g></svg>"###,
        star.join(" ")
    )
}
