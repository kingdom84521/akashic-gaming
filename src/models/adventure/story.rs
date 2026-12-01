//! 劇情文字：阿卡西紀錄。紀錄收藏著你學過的一切，你遺忘的知識會從紀錄上崩落成怪物，答對才能寫回去。

pub const PROLOGUE: [&str; 5] = [
    "傳說在時間的盡頭，有一座收藏一切的圖書館：阿卡西紀錄。",
    "這裡也記著你學過的每一件事。只是你遺忘的部分，正一頁一頁從紀錄上崩落。",
    "崩落的書頁化成了怪物，在書廊之間遊蕩。",
    "你是這份紀錄的讀取者。手上只有一疊空白卡牌，和一本還沒寫下任何字的圖鑑。",
    "說出牠們原本的內容，怪物就會變回文字，回到紀錄裡。",
];

pub struct Stage {
    pub name: &'static str,
    pub line: &'static str,
}

/// 一般關卡，超過五關就從頭輪
pub const STAGES: [Stage; 5] = [
    Stage { name: "第一層・近期記憶之廊", line: "墨跡還沒乾，有東西在翻動書頁……" },
    Stage { name: "第二層・沉睡書庫", line: "這裡的書很久沒人翻了，灰塵底下有眼睛。" },
    Stage { name: "第三層・星辰索引", line: "索引卡在空中亂轉，指向不存在的書架。" },
    Stage { name: "第四層・時間迴廊", line: "同一段路，你好像已經走過兩次。" },
    Stage { name: "第五層・遺忘之海", line: "書頁漂在靜止的水面上，字一個一個沉下去。" },
];

/// 魔王所在的最後一關
pub const FINAL_STAGE: Stage = Stage { name: "最深處・原典之間", line: "所有的崩落都從這裡開始。" };

pub fn stage(i: usize, is_final: bool) -> &'static Stage {
    if is_final { &FINAL_STAGE } else { &STAGES[i % STAGES.len()] }
}

pub fn boss_appears(name: &str) -> String {
    format!("崩落的源頭是「{name}」。牠想把這一頁永遠從紀錄裡抹掉。")
}
pub fn clear(pages: usize) -> String {
    format!("最後一頁歸位，紀錄重新亮起。圖鑑多了 {pages} 頁，這些知識不會再從你的紀錄裡崩落。")
}
pub const DEFEAT: &str = "你被崩落的書頁捲回入口。紀錄還在，圖鑑也還在你手上。";
pub const BOSS_ESCAPED: &str = "源頭退回紀錄最深處。崩落止住了一半，剩下的下次再來。";
pub const HOME_INTRO: &str = "阿卡西紀錄收藏著你學過的一切。被遺忘的知識正在崩落成怪物，答對牠們，把知識寫回紀錄。";

/// 躲進死角
pub const DODGE_TITLE: &str = "躲進死角";
pub const DODGE_TEXT: [&str; 3] = ["你在千鈞一髮之際閃過這一招，", "鑽進倒塌的書架後面，屏住呼吸。", "敵人在書堆間來回搜尋，暫時找不到你。"];
