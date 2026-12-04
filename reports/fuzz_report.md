# 不変条件ファジング & カード異常統計レポート

- 実行試合数: **3000** 試合（完走: 2964 試合 / 98.8%、平均ターン: 13.0、所要時間: 121.78秒）
- カバレッジ（通常版 1824 種中）: デッキ投入 **1824** (100.0%) / 実プレイ **1489** (81.6%) / 効果ログ発動 **1572**
- 検出された異常・クラッシュ総数: **36** 件

## 1. 異常種別サマリー

| 異常種別 | 件数 |
| :--- | ---: |
| `FIELD_OVER_5` | 1 |
| `MAX_STEPS_EXCEEDED` | 35 |

## 2. 検出された異常事例（最大50件）

- `[MAX_STEPS_EXCEEDED]` match=394 seed=`5372464601346058842` T12 step=400 (MAIN): exceeded 400 steps at turn=12 phase=MAIN -> `logs/replays/fuzz_max_steps_exceeded_5372464601346058842.jsonl`
- `[MAX_STEPS_EXCEEDED]` match=545 seed=`2042277432895396541` T8 step=400 (MAIN): exceeded 400 steps at turn=8 phase=MAIN -> `logs/replays/fuzz_max_steps_exceeded_2042277432895396541.jsonl`
- `[MAX_STEPS_EXCEEDED]` match=619 seed=`6362689209493272783` T9 step=400 (MAIN): exceeded 400 steps at turn=9 phase=MAIN -> `logs/replays/fuzz_max_steps_exceeded_6362689209493272783.jsonl`
- `[MAX_STEPS_EXCEEDED]` match=639 seed=`3870371768159988339` T12 step=400 (MAIN): exceeded 400 steps at turn=12 phase=MAIN -> `logs/replays/fuzz_max_steps_exceeded_3870371768159988339.jsonl`
- `[MAX_STEPS_EXCEEDED]` match=669 seed=`13778365427046085865` T12 step=400 (MAIN): exceeded 400 steps at turn=12 phase=MAIN -> `logs/replays/fuzz_max_steps_exceeded_13778365427046085865.jsonl`
- `[MAX_STEPS_EXCEEDED]` match=698 seed=`12353198261019542346` T13 step=400 (MAIN): exceeded 400 steps at turn=13 phase=MAIN -> `logs/replays/fuzz_max_steps_exceeded_12353198261019542346.jsonl`
- `[MAX_STEPS_EXCEEDED]` match=732 seed=`12666808264238792212` T6 step=400 (MAIN): exceeded 400 steps at turn=6 phase=MAIN -> `logs/replays/fuzz_max_steps_exceeded_12666808264238792212.jsonl`
- `[FIELD_OVER_5]` match=836 seed=`8450721425826899612` T12 step=116 (MAIN): pid=p2 field.len()=6 > 5 -> `logs/replays/fuzz_field_over_5_8450721425826899612.jsonl`
- `[MAX_STEPS_EXCEEDED]` match=857 seed=`8139124466682565717` T12 step=400 (MAIN): exceeded 400 steps at turn=12 phase=MAIN -> `logs/replays/fuzz_max_steps_exceeded_8139124466682565717.jsonl`
- `[MAX_STEPS_EXCEEDED]` match=902 seed=`4661331372452209670` T13 step=400 (MAIN): exceeded 400 steps at turn=13 phase=MAIN 
- `[MAX_STEPS_EXCEEDED]` match=967 seed=`7843661179612259675` T7 step=400 (MAIN): exceeded 400 steps at turn=7 phase=MAIN 
- `[MAX_STEPS_EXCEEDED]` match=978 seed=`13274504219110586946` T7 step=400 (MAIN): exceeded 400 steps at turn=7 phase=MAIN 
- `[MAX_STEPS_EXCEEDED]` match=1164 seed=`12424010837279170948` T8 step=400 (MAIN): exceeded 400 steps at turn=8 phase=MAIN 
- `[MAX_STEPS_EXCEEDED]` match=1205 seed=`236846613175124193` T10 step=400 (MAIN): exceeded 400 steps at turn=10 phase=MAIN 
- `[MAX_STEPS_EXCEEDED]` match=1280 seed=`16036786202575182600` T8 step=400 (MAIN): exceeded 400 steps at turn=8 phase=MAIN 
- `[MAX_STEPS_EXCEEDED]` match=1482 seed=`3837111361740407706` T8 step=400 (MAIN): exceeded 400 steps at turn=8 phase=MAIN 
- `[MAX_STEPS_EXCEEDED]` match=1485 seed=`1160404371079854041` T15 step=400 (MAIN): exceeded 400 steps at turn=15 phase=MAIN 
- `[MAX_STEPS_EXCEEDED]` match=1605 seed=`4187121235356852657` T8 step=400 (MAIN): exceeded 400 steps at turn=8 phase=MAIN 
- `[MAX_STEPS_EXCEEDED]` match=1661 seed=`6214480574476437065` T16 step=400 (MAIN): exceeded 400 steps at turn=16 phase=MAIN 
- `[MAX_STEPS_EXCEEDED]` match=1774 seed=`12518599629221956494` T6 step=400 (MAIN): exceeded 400 steps at turn=6 phase=MAIN 
- `[MAX_STEPS_EXCEEDED]` match=1796 seed=`14231223065215448412` T5 step=400 (MAIN): exceeded 400 steps at turn=5 phase=MAIN 
- `[MAX_STEPS_EXCEEDED]` match=1838 seed=`4207890824697712846` T12 step=400 (MAIN): exceeded 400 steps at turn=12 phase=MAIN 
- `[MAX_STEPS_EXCEEDED]` match=1843 seed=`15172291830611967287` T9 step=400 (MAIN): exceeded 400 steps at turn=9 phase=MAIN 
- `[MAX_STEPS_EXCEEDED]` match=1923 seed=`4895651390710793159` T9 step=400 (MAIN): exceeded 400 steps at turn=9 phase=MAIN 
- `[MAX_STEPS_EXCEEDED]` match=2024 seed=`3447469435413706768` T10 step=400 (MAIN): exceeded 400 steps at turn=10 phase=MAIN 
- `[MAX_STEPS_EXCEEDED]` match=2052 seed=`18286074061094079068` T9 step=400 (MAIN): exceeded 400 steps at turn=9 phase=MAIN 
- `[MAX_STEPS_EXCEEDED]` match=2154 seed=`9791862851410639546` T10 step=400 (MAIN): exceeded 400 steps at turn=10 phase=MAIN 
- `[MAX_STEPS_EXCEEDED]` match=2208 seed=`7473543824848119592` T6 step=400 (MAIN): exceeded 400 steps at turn=6 phase=MAIN 
- `[MAX_STEPS_EXCEEDED]` match=2287 seed=`13461801076560703907` T9 step=400 (MAIN): exceeded 400 steps at turn=9 phase=MAIN 
- `[MAX_STEPS_EXCEEDED]` match=2397 seed=`13166337789490397865` T8 step=400 (MAIN): exceeded 400 steps at turn=8 phase=MAIN 
- `[MAX_STEPS_EXCEEDED]` match=2488 seed=`8304777790391754272` T10 step=400 (MAIN): exceeded 400 steps at turn=10 phase=MAIN 
- `[MAX_STEPS_EXCEEDED]` match=2543 seed=`8169431045831870115` T13 step=400 (MAIN): exceeded 400 steps at turn=13 phase=MAIN 
- `[MAX_STEPS_EXCEEDED]` match=2615 seed=`17421579689130863755` T17 step=400 (MAIN): exceeded 400 steps at turn=17 phase=MAIN 
- `[MAX_STEPS_EXCEEDED]` match=2770 seed=`4354019576844340546` T10 step=400 (MAIN): exceeded 400 steps at turn=10 phase=MAIN 
- `[MAX_STEPS_EXCEEDED]` match=2816 seed=`12282570801471396104` T12 step=400 (MAIN): exceeded 400 steps at turn=12 phase=MAIN 
- `[MAX_STEPS_EXCEEDED]` match=2922 seed=`3277736384527399354` T8 step=400 (MAIN): exceeded 400 steps at turn=8 phase=MAIN 

## 3. 極端に勝率が高いカード TOP 30（15試合以上投入）

| 順位 | ID | カード名 | 勝率 | 勝-敗 | プレイ回数 |
| ---: | :--- | :--- | ---: | :---: | ---: |
| 1 | `PR190` | 毛利蘭 | 80.0% | 20-5 | 0 |
| 2 | `B08045` | 宮野厚司 | 73.9% | 17-6 | 0 |
| 3 | `PR252` | 萩原千速 | 73.1% | 19-7 | 0 |
| 4 | `B05004` | 吉田歩美 | 73.1% | 19-7 | 0 |
| 5 | `B04066` | 松田陣平 | 72.0% | 18-7 | 0 |
| 6 | `B09107` | 犯人たちの犯行 | 71.0% | 49-20 | 0 |
| 7 | `PR223` | 佐藤美和子 | 69.2% | 18-8 | 0 |
| 8 | `PR224` | ベルモット | 69.2% | 18-8 | 0 |
| 9 | `D11002` | 横溝重悟 | 68.0% | 17-8 | 0 |
| 10 | `B10063` | 萩原研二 | 66.7% | 18-9 | 0 |
| 11 | `B07092` | ライ | 66.7% | 18-9 | 0 |
| 12 | `B03135` | あばよ…名探偵!! | 66.7% | 46-23 | 0 |
| 13 | `D07001` | シェリー | 66.7% | 18-9 | 0 |
| 14 | `B02071` | 佐藤美和子 | 66.7% | 18-9 | 0 |
| 15 | `B09069` | 横溝重悟 | 65.4% | 17-9 | 0 |
| 16 | `B05085` | 諸伏高明 | 65.4% | 17-9 | 0 |
| 17 | `PR222` | 世良真純 | 64.0% | 16-9 | 0 |
| 18 | `B10019` | プロサッカー選手脅迫事件 | 63.8% | 44-25 | 0 |
| 19 | `PR320` | 警察学校の風呂掃除 | 63.2% | 43-25 | 0 |
| 20 | `B07077` | 揺れる心 | 63.1% | 41-24 | 0 |
| 21 | `B06045` | 峰さやか | 63.0% | 17-10 | 0 |
| 22 | `B11081` | 犯人 | 63.0% | 17-10 | 0 |
| 23 | `B07078` | 目暮みどり | 63.0% | 17-10 | 0 |
| 24 | `B01025` | 服部平次 | 63.0% | 17-10 | 0 |
| 25 | `B10062Sec1` | 松田陣平 | 63.0% | 17-10 | 0 |
| 26 | `PR256` | ジン | 63.0% | 17-10 | 0 |
| 27 | `B02017` | 伊織無我 | 63.0% | 17-10 | 0 |
| 28 | `PR097` | 灰原哀 | 62.7% | 99-59 | 32 |
| 29 | `PR009` | 怪盗キッド | 62.5% | 15-9 | 0 |
| 30 | `B03120` | 楠田陸道 | 62.0% | 98-60 | 25 |

## 4. 極端に勝率が低いカード TOP 20（15試合以上投入）

| 順位 | ID | カード名 | 勝率 | 勝-敗 | プレイ回数 |
| ---: | :--- | :--- | ---: | :---: | ---: |
| 1 | `PR127` | 安室透 | 26.9% | 7-19 | 0 |
| 2 | `PR007` | 江戸川コナン | 26.9% | 7-19 | 0 |
| 3 | `D09002` | 諸伏高明 | 26.9% | 7-19 | 0 |
| 4 | `PR010` | 赤井秀一 | 30.8% | 8-18 | 0 |
| 5 | `B09001` | 江戸川コナン | 30.8% | 8-18 | 0 |
| 6 | `PR229` | 安室透 | 32.0% | 8-17 | 0 |
| 7 | `B08018` | 服部静華 | 33.3% | 9-18 | 0 |
| 8 | `B05044` | 中森青子 | 33.3% | 9-18 | 0 |
| 9 | `PR075` | 服部平次 | 33.3% | 9-18 | 0 |
| 10 | `B08031` | 工藤有希子 | 33.3% | 9-18 | 0 |
| 11 | `PR124` | 服部平次 | 33.3% | 9-18 | 0 |
| 12 | `B07027` | 小泉紅子 | 33.3% | 9-18 | 0 |
| 13 | `B07027Sec1` | 小泉紅子 | 33.3% | 9-18 | 0 |
| 14 | `PR067` | 探偵の目 | 33.8% | 23-45 | 0 |
| 15 | `PR216` | 江戸川コナン | 34.6% | 9-17 | 0 |
| 16 | `B09068` | 萩原千速 | 34.6% | 9-17 | 0 |
| 17 | `PR253` | 横溝重悟 | 34.6% | 9-17 | 0 |
| 18 | `B07029` | 怪盗キッド | 34.6% | 9-17 | 0 |
| 19 | `B02035Sec1` | 怪盗キッド | 34.6% | 9-17 | 0 |
| 20 | `B06002` | 阿笠博士 | 34.6% | 9-17 | 0 |

## 5. 効果テキストあり & プレイ実績ありだが効果ログ発動 0 回のカード（上位40件）

なし

