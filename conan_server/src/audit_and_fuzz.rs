use crate::agent::{CpuDifficulty, RandomAgent};
use crate::catalog::CardCatalog;
use crate::effects::{
    card_effective_level, extract_clauses, extract_leading_bracket_tags, parse_clause_cost,
    parse_effect_steps, parse_event_mode_choice, strip_leading_tags, strip_parens, TriggerKind,
};
use crate::engine::MatchEngine;
use crate::models::{
    CardDefinition, CardInstance, CardOrientation, CardType, CasePhase, DeckCardItem,
    DeckDefinition, MatchPhase,
};
use rand::rngs::StdRng;
use rand::seq::SliceRandom;
use rand::SeedableRng;
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};

// ─── 1. 静的効果監査 ──────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize)]
pub struct StaticAuditSummary {
    pub total_definitions: usize,
    pub audited_definitions: usize,
    pub excluded_parallel: usize,
    pub missing_clause_count: usize,
    pub empty_plan_count: usize,
    pub unsupported_condition_count: usize,
    pub unsupported_cost_count: usize,
    pub unknown_tag_count: usize,
    pub unknown_keyword_count: usize,
    pub report_path: String,
}

fn is_known_bracket_tag(tag: &str) -> bool {
    if matches!(
        tag,
        "登場時"
            | "宣言"
            | "カットイン"
            | "ヒラメキ"
            | "現場リムーブ時"
            | "変装時"
            | "変装"
            | "ターン終了時"
            | "アクション終了時"
            | "解決編"
            | "事件編"
            | "事件解決"
            | "アシスト"
            | "スリープ"
            | "自分ターン中"
            | "相手ターン中"
            | "ターン1"
            | "ターン1回"
            | "先攻1ターン目"
    ) {
        return true;
    }
    if tag.starts_with("FILE")
        || tag.starts_with("絆")
        || tag.starts_with("パートナー")
        || tag.starts_with("事件")
        || tag.ends_with("枚以上")
    {
        return true;
    }
    false
}

fn is_known_keyword_token(kw: &str) -> bool {
    kw == "突撃"
        || kw == "迅速"
        || kw == "ミスリード"
        || kw == "ブレット"
        || kw == "ガード不可"
        || kw.starts_with("突撃［")
        || kw.starts_with("特徴［")
        || kw.starts_with("カード名［")
        || kw.starts_with("コスト")
        || kw == "リムーブエリアに移す"
        || kw == "デッキの下に移す"
        || kw == "パートナーエリアに移す"
        || kw.contains("スリープさせる")
}

fn is_known_cond_phrase(cond: &str) -> bool {
    let c = cond.trim();
    if c.is_empty() {
        return true;
    }
    let known_substrings = [
        "自分の事件が解決編",
        "解決編",
        "この能力や効果",
        "能力や効果によって使用されていた",
        "痕跡［発見済み］",
        "痕跡［未発見］",
        "カードを手札に加えた",
        "キャラを手札に加えた",
        "セットした",
        "枚登場した",
        "登場させた",
        "枚以上リムーブされた",
        "キャラが登場していない",
        "FILEエリアにあるカードが",
        "と入れ替わった",
        "をスリープさせた",
        "以外の色を持たない",
        "このキャラにカードがセットされている",
        "裏向きでセットされているカードが合わせて",
        "このキャラがAP",
        "自分の証拠の数が相手の証拠の数以下",
        "相手の証拠が自分の証拠より",
        "自分の現場にいるキャラが相手の現場にいるキャラより少ない",
        "相手の現場にキャラがいない",
        "自分の現場にキャラが1枚もいない",
        "自分の現場にキャラがいない",
        "自分の現場にキャラが",
        "自分の現場にスタン状態のキャラがいる",
        "リムーブエリアに",
        "自分の現場",
        "自分の証拠が",
        "このキャラがスリープ状態",
        "このキャラがアクティブ状態",
        "能力によって登場した",
        "能力や効果によって登場した",
        "コンタクトによってリムーブされていた",
        "このターン中、自分の現場",
        "相手は",
    ];
    known_substrings.iter().any(|k| c.contains(k))
}

fn extract_condition_clauses(text: &str) -> Vec<String> {
    let clean = strip_parens(text);
    let mut out = Vec::new();
    for line in clean.lines().map(str::trim).filter(|l| !l.is_empty()) {
        for sent in line.split('。').map(str::trim).filter(|s| !s.is_empty()) {
            let body = strip_leading_tags(sent);
            if let Some(idx) = body.find("場合に使用できる") {
                let cond = body[..idx]
                    .trim_start_matches("このイベントは、")
                    .trim_start_matches("このイベントは")
                    .trim();
                if !cond.is_empty() {
                    out.push(cond.to_string());
                }
                continue;
            }
            if let Some(idx) = body.find("場合、") {
                let cond = body[..idx].trim();
                if !cond.is_empty() {
                    out.push(cond.to_string());
                }
            }
            if let Some(idx) = body.find("なら、") {
                let cond = body[..idx].trim();
                if !cond.is_empty() {
                    out.push(cond.to_string());
                }
            }
        }
    }
    out
}

fn extract_bracket_tokens<'a>(text: &'a str, open: char, close: char) -> Vec<&'a str> {
    let mut res = Vec::new();
    let mut rest = text;
    while let Some(s) = rest.find(open) {
        let after = &rest[s + open.len_utf8()..];
        if let Some(e) = after.find(close) {
            res.push(&after[..e]);
            rest = &after[e + close.len_utf8()..];
        } else {
            break;
        }
    }
    res
}

/// data/dummy/cards.json 全体を静的監査し、Markdown レポートを出力する
pub fn run_static_card_audit(catalog: &CardCatalog, out_path: &str) -> StaticAuditSummary {
    let trigger_checks: &[(&str, TriggerKind)] = &[
        ("【登場時】", TriggerKind::OnPlay),
        ("【宣言】", TriggerKind::Declare),
        ("【カットイン】", TriggerKind::Cutin),
        ("【ヒラメキ】", TriggerKind::Hirameki),
        ("【現場リムーブ時】", TriggerKind::OnRemove),
        ("【変装時】", TriggerKind::OnDisguise),
        ("ターン終了時", TriggerKind::OnTurnEnd),
        ("【変装】", TriggerKind::DisguiseCond),
        ("アクションしたとき", TriggerKind::OnAction),
        ("コンタクトしたとき", TriggerKind::OnContact),
        ("コンタクトによってリムーブ", TriggerKind::OnContactWin),
        ("証拠を得たとき", TriggerKind::OnEvidenceGain),
        ("ネクストヒント", TriggerKind::OnHintUse),
        ("自分の現場に登場したとき", TriggerKind::OnAllyPlay),
        ("セットされたとき", TriggerKind::OnCardSet),
    ];

    let mut defs: Vec<&CardDefinition> = catalog.definitions.values().collect();
    defs.sort_by(|a, b| a.definition_id.cmp(&b.definition_id));
    let total_definitions = defs.len();
    let mut excluded_parallel = 0usize;
    let mut audited_definitions = 0usize;

    let mut missing_clauses: BTreeMap<String, Vec<(String, String, String)>> = BTreeMap::new();
    let mut empty_plans: BTreeMap<String, Vec<(String, String, String)>> = BTreeMap::new();
    let mut unsupported_conds: Vec<(String, String, String)> = Vec::new();
    let mut unsupported_costs: Vec<(String, String, String)> = Vec::new();
    let mut unknown_tags: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut unknown_kws: BTreeMap<String, Vec<String>> = BTreeMap::new();

    let high_risk_phrases = [
        "代わりに",
        "無効",
        "コピー",
        "このゲーム中",
        "次の相手ターン",
        "入れ替",
    ];
    let mut high_risk_counts: BTreeMap<&str, Vec<(String, String)>> = BTreeMap::new();

    for def in defs {
        if def.definition_id.ends_with('P') {
            excluded_parallel += 1;
            continue;
        }
        audited_definitions += 1;
        if def.description.trim().is_empty() {
            continue;
        }

        let name = def
            .names
            .first()
            .cloned()
            .unwrap_or_else(|| def.definition_id.clone());
        let clean_desc = strip_parens(&def.description);

        // 1. トリガー句抽出 & 空プランチェック
        for (kw, kind) in trigger_checks {
            if !clean_desc.contains(kw) {
                continue;
            }
            let has_outside_quote = def.description.lines().any(|line| {
                let l = strip_parens(line.trim());
                !l.starts_with('「') && !l.starts_with('・') && l.contains(kw)
            });
            if !has_outside_quote {
                continue;
            }

            let clauses = extract_clauses(&def.description, *kind, def.card_type);
            if clauses.is_empty() {
                missing_clauses
                    .entry((*kw).to_string())
                    .or_default()
                    .push((
                        def.definition_id.clone(),
                        name.clone(),
                        def.description.replace('\n', " / "),
                    ));
                continue;
            }

            for clause in clauses {
                if *kind == TriggerKind::DisguiseCond {
                    continue;
                }
                let plan = parse_effect_steps(&clause, None, def.card_type);
                let is_mode_event = def.card_type == CardType::EVENT
                    && parse_event_mode_choice(&def.description).is_some();
                let is_empty_plan = plan.immediate_before.is_empty()
                    && plan.target_step.is_none()
                    && plan.deck_search.is_none()
                    && plan.post_target_ops.is_empty()
                    && plan.extra_clauses.is_empty()
                    && !is_mode_event;

                let is_passive_or_cutin_stat = clause.contains("AP＋")
                    || clause.contains("AP+")
                    || clause.contains("AP－")
                    || clause.contains("AP-")
                    || clause.contains("LP＋")
                    || clause.contains("LP+");

                if is_empty_plan && !is_passive_or_cutin_stat {
                    empty_plans
                        .entry((*kw).to_string())
                        .or_default()
                        .push((def.definition_id.clone(), name.clone(), clause.clone()));
                }

                // 4. コスト句の未対応チェック
                let c_clean = strip_parens(&clause);
                if let Some((prefix, _)) = c_clean.split_once('：') {
                    let cost_text = strip_leading_tags(prefix).trim();
                    if !cost_text.is_empty() {
                        let parsed_cost = parse_clause_cost(&clause);
                        let has_any = parsed_cost.requires_sleep
                            || parsed_cost.requires_stun
                            || parsed_cost.hand_remove > 0
                            || parsed_cost.field_sleep > 0
                            || parsed_cost.evidence_remove > 0
                            || parsed_cost.evidence_flip_up > 0
                            || parsed_cost.file_remove > 0
                            || parsed_cost.deck_mill > 0
                            || parsed_cost.sacrifice_self
                            || parsed_cost.self_to_deck_bottom
                            || parsed_cost.self_to_partner_area;
                        if !has_any {
                            unsupported_costs.push((
                                def.definition_id.clone(),
                                name.clone(),
                                format!("{}：...", prefix.trim()),
                            ));
                        }
                    }
                }
            }
        }

        // イベントのメイン句（トリガーなし）の空プランチェック
        if def.card_type == CardType::EVENT {
            let clauses = extract_clauses(&def.description, TriggerKind::OnPlay, CardType::EVENT);
            let is_mode = parse_event_mode_choice(&def.description).is_some();
            if !is_mode {
                for clause in clauses {
                    let plan = parse_effect_steps(&clause, None, CardType::EVENT);
                    let is_empty = plan.immediate_before.is_empty()
                        && plan.target_step.is_none()
                        && plan.deck_search.is_none()
                        && plan.post_target_ops.is_empty()
                        && plan.extra_clauses.is_empty();
                    if is_empty {
                        empty_plans
                            .entry("EVENT(メイン効果)".to_string())
                            .or_default()
                            .push((def.definition_id.clone(), name.clone(), clause));
                    }
                }
            }
        }

        // 3. 未対応の条件文チェック
        for cond in extract_condition_clauses(&def.description) {
            if !is_known_cond_phrase(&cond) {
                unsupported_conds.push((def.definition_id.clone(), name.clone(), cond));
            }
        }

        // 5. 未知タグ & キーワード
        for tag in extract_bracket_tokens(&clean_desc, '【', '】') {
            if !is_known_bracket_tag(tag) {
                unknown_tags
                    .entry(tag.to_string())
                    .or_default()
                    .push(format!("{}({})", name, def.definition_id));
            }
        }
        for kw in extract_bracket_tokens(&clean_desc, '〚', '〛') {
            if !is_known_keyword_token(kw) {
                unknown_kws
                    .entry(kw.to_string())
                    .or_default()
                    .push(format!("{}({})", name, def.definition_id));
            }
        }

        for hr in &high_risk_phrases {
            if clean_desc.contains(hr) {
                high_risk_counts
                    .entry(*hr)
                    .or_default()
                    .push((def.definition_id.clone(), name.clone()));
            }
        }
    }

    let missing_clause_count: usize = missing_clauses.values().map(|v| v.len()).sum();
    let empty_plan_count: usize = empty_plans.values().map(|v| v.len()).sum();
    let unsupported_condition_count = unsupported_conds.len();
    let unsupported_cost_count = unsupported_costs.len();
    let unknown_tag_count = unknown_tags.len();
    let unknown_keyword_count = unknown_kws.len();

    // Markdown レポート生成
    let mut md = String::new();
    md.push_str("# カード効果 静的監査レポート (`data/dummy/cards.json`)\n\n");
    md.push_str(&format!(
        "- 総定義数: **{}** 件（通常版監査対象: **{}** 件 / パラレル `*P` 除外: {} 件）\n\n",
        total_definitions, audited_definitions, excluded_parallel
    ));
    md.push_str("## 1. 監査サマリー\n\n");
    md.push_str("| 監査カテゴリ | 検出件数 | 説明 |\n");
    md.push_str("| :--- | ---: | :--- |\n");
    md.push_str(&format!(
        "| トリガー句抽出空振り (`extract_clauses` 空) | {} | トリガーキーワードがあるのに句を抽出できていない |\n",
        missing_clause_count
    ));
    md.push_str(&format!(
        "| 空の実行プラン (`parse_effect_steps` 空) | {} | 句はあるが実行オペレーションが0件（未実装・特殊テキスト疑い） |\n",
        empty_plan_count
    ));
    md.push_str(&format!(
        "| 未対応の条件文 (`eval_cond_phrase` 未一致) | {} | `〜場合、` 条件が既知パターンに合致せず素通りする疑い |\n",
        unsupported_condition_count
    ));
    md.push_str(&format!(
        "| 未対応のコスト句 (`parse_clause_cost` 空) | {} | `：` 左側のコスト記述が 0/false 扱いになっている疑い |\n",
        unsupported_cost_count
    ));
    md.push_str(&format!(
        "| 未知の `【...】` タグ種別 | {} | タグチェック関数に未登録の `【...】` |\n",
        unknown_tag_count
    ));
    md.push_str(&format!(
        "| 未知の `〚...〛` キーワード種別 | {} | キーワード一覧外の `〚...〛` |\n\n",
        unknown_keyword_count
    ));

    md.push_str("## 2. 高リスク特殊表現の分布\n\n");
    md.push_str("| 表現 | 該当カード数 | 代表カード |\n");
    md.push_str("| :--- | ---: | :--- |\n");
    for (kw, cards) in &high_risk_counts {
        let sample: Vec<String> = cards
            .iter()
            .take(5)
            .map(|(id, nm)| format!("`{}` {}", id, nm))
            .collect();
        md.push_str(&format!("| `{}` | {} | {} |\n", kw, cards.len(), sample.join(", ")));
    }
    md.push('\n');

    md.push_str("## 3. トリガー句抽出空振り一覧\n\n");
    if missing_clauses.is_empty() {
        md.push_str("なし\n\n");
    } else {
        for (kw, list) in &missing_clauses {
            md.push_str(&format!("### {} ({}件)\n\n", kw, list.len()));
            for (id, nm, desc) in list {
                md.push_str(&format!("- `[{}]` **{}**: {}\n", id, nm, desc));
            }
            md.push('\n');
        }
    }

    md.push_str("## 4. 空の実行プラン一覧\n\n");
    if empty_plans.is_empty() {
        md.push_str("なし\n\n");
    } else {
        for (kw, list) in &empty_plans {
            md.push_str(&format!("### {} ({}件)\n\n", kw, list.len()));
            for (id, nm, clause) in list {
                md.push_str(&format!(
                    "- `[{}]` **{}**: `{}`\n",
                    id,
                    nm,
                    clause.replace('\n', " / ")
                ));
            }
            md.push('\n');
        }
    }

    md.push_str("## 5. 未対応の条件文（`eval_cond_phrase` フォールバック疑い）\n\n");
    if unsupported_conds.is_empty() {
        md.push_str("なし\n\n");
    } else {
        for (id, nm, cond) in &unsupported_conds {
            md.push_str(&format!("- `[{}]` **{}**: `{}`\n", id, nm, cond));
        }
        md.push('\n');
    }

    md.push_str("## 6. 未対応のコスト句（`parse_clause_cost` 空）\n\n");
    if unsupported_costs.is_empty() {
        md.push_str("なし\n\n");
    } else {
        for (id, nm, cost) in &unsupported_costs {
            md.push_str(&format!("- `[{}]` **{}**: `{}`\n", id, nm, cost));
        }
        md.push('\n');
    }

    md.push_str("## 7. 未知の `【...】` タグ / `〚...〛` キーワード\n\n");
    md.push_str("### 未知 `【...】` タグ\n\n");
    for (tag, cards) in &unknown_tags {
        let sample: Vec<&str> = cards.iter().take(5).map(|s| s.as_str()).collect();
        md.push_str(&format!(
            "- `【{}】` ({}件): {}\n",
            tag,
            cards.len(),
            sample.join(", ")
        ));
    }
    md.push_str("\n### 未知 `〚...〛` キーワード\n\n");
    for (kw, cards) in &unknown_kws {
        let sample: Vec<&str> = cards.iter().take(5).map(|s| s.as_str()).collect();
        md.push_str(&format!(
            "- `〚{}〛` ({}件): {}\n",
            kw,
            cards.len(),
            sample.join(", ")
        ));
    }

    if let Some(parent) = Path::new(out_path).parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _ = fs::write(out_path, md);

    StaticAuditSummary {
        total_definitions,
        audited_definitions,
        excluded_parallel,
        missing_clause_count,
        empty_plan_count,
        unsupported_condition_count,
        unsupported_cost_count,
        unknown_tag_count,
        unknown_keyword_count,
        report_path: out_path.to_string(),
    }
}

// ─── 2. 共通リプレイフレーム生成（Canvas 検証器向け） ───────────────────────────

fn serialize_frame_card(engine: &MatchEngine, c: &CardInstance, owner_id: &str) -> Value {
    let def = engine.catalog.get(&c.definition_id);
    let name = def
        .and_then(|d| d.names.first().cloned())
        .unwrap_or_else(|| c.definition_id.clone());
    let lv = if matches!(c.zone, crate::models::Zone::HAND) {
        if let Some(d) = def {
            let cond_ctx = engine.build_cond_info(owner_id, Some(&c.instance_id), c.orientation, None);
            card_effective_level(d, &cond_ctx)
        } else {
            0
        }
    } else {
        def.map(|d| (d.level + c.temp_level_delta).max(0)).unwrap_or(0)
    };
    let ap = engine.get_effective_ap(owner_id, c);
    let lp = engine.get_effective_lp(owner_id, c);
    let orient = match c.orientation {
        CardOrientation::ACTIVE => "ACTIVE",
        CardOrientation::SLEEP => "SLEEP",
        CardOrientation::STUN => "STUN",
    };
    let set_cards: Vec<Value> = c
        .set_cards
        .iter()
        .map(|sc| {
            let sdef = engine.catalog.get(&sc.definition_id);
            json!({
                "instanceId": sc.instance_id,
                "definitionId": sc.definition_id,
                "name": sdef.and_then(|d| d.names.first().cloned()).unwrap_or_else(|| sc.definition_id.clone()),
                "faceUp": sc.face_up,
                "mainPath": sdef.and_then(|d| d.main_path.clone()),
            })
        })
        .collect();

    json!({
        "instanceId": c.instance_id,
        "definitionId": c.definition_id,
        "name": name,
        "cardType": def.map(|d| format!("{:?}", d.card_type)).unwrap_or_else(|| "CHARACTER".to_string()),
        "colors": def.map(|d| d.colors.clone()).unwrap_or_default(),
        "level": lv,
        "ap": ap,
        "lp": lp,
        "orientation": orient,
        "faceUp": c.face_up,
        "enteredTurn": c.entered_turn,
        "description": def.map(|d| d.description.clone()).unwrap_or_default(),
        "mainPath": def.and_then(|d| d.main_path.clone()),
        "mainThumb": def.and_then(|d| d.main_thumb.clone()),
        "setCards": set_cards,
    })
}

fn serialize_frame_player(engine: &MatchEngine, pid: &str) -> Value {
    let Some(ps) = engine.players.get(pid) else {
        return json!({});
    };
    let case_phase = match ps.case_phase {
        CasePhase::INTRO => "INTRO",
        CasePhase::RESOLUTION => "RESOLUTION",
    };
    json!({
        "playerId": pid,
        "isFirstPlayer": ps.is_first_player,
        "casePhase": case_phase,
        "fileCount": ps.effective_file_count(),
        "deckCount": ps.deck.len(),
        "hand": ps.hand.iter().map(|c| serialize_frame_card(engine, c, pid)).collect::<Vec<_>>(),
        "field": ps.field.iter().map(|c| serialize_frame_card(engine, c, pid)).collect::<Vec<_>>(),
        "file": ps.file.iter().map(|c| serialize_frame_card(engine, c, pid)).collect::<Vec<_>>(),
        "evidence": ps.evidence.iter().map(|c| serialize_frame_card(engine, c, pid)).collect::<Vec<_>>(),
        "remove": ps.remove.iter().map(|c| serialize_frame_card(engine, c, pid)).collect::<Vec<_>>(),
        "partner": ps.partner.as_ref().map(|c| serialize_frame_card(engine, c, pid)),
        "case": ps.r#case.as_ref().map(|c| serialize_frame_card(engine, c, pid)),
    })
}

pub fn build_replay_frame(
    engine: &MatchEngine,
    step_idx: usize,
    action_summary: Option<&str>,
    anomaly: Option<Value>,
    new_logs: &[String],
) -> Value {
    let p1_key = if engine.players.contains_key("player1") {
        "player1"
    } else {
        "p1"
    };
    let p2_key = if engine.players.contains_key("player2") {
        "player2"
    } else {
        "p2"
    };
    let total_cards = count_all_cards(engine);
    json!({
        "type": "state",
        "step": step_idx,
        "turn": engine.turn,
        "revision": engine.revision,
        "phase": format!("{:?}", engine.phase),
        "turnPlayerId": engine.turn_player_id,
        "winnerId": engine.winner_id,
        "finishReason": engine.finish_reason,
        "totalCards": total_cards,
        "action": action_summary,
        "logs": new_logs,
        "anomaly": anomaly,
        "p1": serialize_frame_player(engine, p1_key),
        "p2": serialize_frame_player(engine, p2_key),
    })
}

/// JSONL イベント列を Canvas リプレイ検証器用のフレーム一覧へ展開する
pub fn replay_events_to_frames(catalog: &CardCatalog, events: &[Value]) -> Value {
    let embedded_frames: Vec<Value> = events
        .iter()
        .filter(|e| e.get("type").and_then(|v| v.as_str()) == Some("state"))
        .cloned()
        .collect();
    let start_ev = events
        .iter()
        .find(|e| e.get("type").and_then(|v| v.as_str()) == Some("match_start"));
    let anomaly_ev = events
        .iter()
        .find(|e| e.get("type").and_then(|v| v.as_str()) == Some("anomaly"))
        .cloned();

    if !embedded_frames.is_empty() {
        return json!({
            "matchId": start_ev.and_then(|s| s.get("matchId").cloned()),
            "seed": start_ev.and_then(|s| s.get("seed").cloned()),
            "frameCount": embedded_frames.len(),
            "anomaly": anomaly_ev,
            "frames": embedded_frames,
        });
    }

    let Some(start) = start_ev else {
        return json!({
            "error": "match_start イベントが見つかりません",
            "frameCount": 0,
            "frames": [],
        });
    };

    let seed = start.get("seed").and_then(|v| v.as_u64()).unwrap_or(0);
    let Ok(p1_deck) = serde_json::from_value::<DeckDefinition>(
        start.get("p1Deck").cloned().unwrap_or(Value::Null),
    ) else {
        return json!({"error": "p1Deck のデシリアライズに失敗", "frameCount": 0, "frames": []});
    };
    let Ok(p2_deck) = serde_json::from_value::<DeckDefinition>(
        start.get("p2Deck").cloned().unwrap_or(Value::Null),
    ) else {
        return json!({"error": "p2Deck のデシリアライズに失敗", "frameCount": 0, "frames": []});
    };

    let mut engine = MatchEngine::new_with_seed(catalog.clone(), seed);
    engine.add_player("player1", &p1_deck);
    engine.add_player("player2", &p2_deck);
    engine.start_match();

    let mut frames = Vec::new();
    let mut prev_log_len = engine.logs.len();
    frames.push(build_replay_frame(
        &engine,
        0,
        Some("MATCH_START"),
        None,
        &engine.logs,
    ));

    let mut step = 0usize;
    for ev in events {
        if ev.get("type").and_then(|v| v.as_str()) != Some("decision") {
            continue;
        }
        step += 1;
        let pid = ev.get("playerId").and_then(|v| v.as_str()).unwrap_or("player1");
        let kind = ev.get("kind").and_then(|v| v.as_str()).unwrap_or("");
        let ans = json!({ "value": ev.get("answer").cloned().unwrap_or(Value::Null) });
        let summary = format!("{} [{}] {}", pid, kind, ans["value"]);
        match engine.submit_decision(pid, &ans) {
            Ok(()) => {
                let new_logs = if engine.logs.len() > prev_log_len {
                    engine.logs[prev_log_len..].to_vec()
                } else {
                    vec![]
                };
                prev_log_len = engine.logs.len();
                frames.push(build_replay_frame(
                    &engine,
                    step,
                    Some(&summary),
                    None,
                    &new_logs,
                ));
            }
            Err(err) => {
                let anom = json!({
                    "kind": "REPLAY_SUBMIT_ERROR",
                    "detail": err,
                    "turn": engine.turn,
                    "step": step,
                });
                frames.push(build_replay_frame(
                    &engine,
                    step,
                    Some(&summary),
                    Some(anom),
                    &[],
                ));
                break;
            }
        }
    }

    json!({
        "matchId": start.get("matchId").cloned(),
        "seed": seed,
        "frameCount": frames.len(),
        "anomaly": anomaly_ev,
        "frames": frames,
    })
}

// ─── 3. 不変条件ファジング & 異常カード統計 ───────────────────────────────────

#[derive(Debug, Clone, Serialize)]
pub struct FuzzAnomalyRecord {
    pub match_idx: usize,
    pub seed: u64,
    pub kind: String,
    pub turn: i32,
    pub step: usize,
    pub phase: String,
    pub detail: String,
    pub replay_file: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct FuzzSummary {
    pub num_matches: usize,
    pub finished_matches: usize,
    pub anomalies: usize,
    pub total_defs_covered_in_decks: usize,
    pub total_defs_played: usize,
    pub total_defs_triggered: usize,
    pub report_path: String,
}

fn count_cards_recursive(c: &CardInstance, seen: &mut HashSet<String>) -> usize {
    seen.insert(c.instance_id.clone());
    let mut n = 1;
    for sc in &c.set_cards {
        n += count_cards_recursive(sc, seen);
    }
    n
}

fn count_all_cards(engine: &MatchEngine) -> usize {
    let mut seen = HashSet::new();
    let mut total = 0usize;
    for ps in engine.players.values() {
        for c in ps
            .deck
            .iter()
            .chain(ps.hand.iter())
            .chain(ps.field.iter())
            .chain(ps.file.iter())
            .chain(ps.evidence.iter())
            .chain(ps.remove.iter())
            .chain(ps.extra_partners.iter())
            .chain(ps.partner.iter())
            .chain(ps.r#case.iter())
        {
            total += count_cards_recursive(c, &mut seen);
        }
    }
    total
}

fn check_step_invariants(engine: &MatchEngine, expected_total: usize) -> Option<(String, String)> {
    let mut seen = HashSet::new();
    let mut total = 0usize;
    for (pid, ps) in &engine.players {
        for c in ps
            .deck
            .iter()
            .chain(ps.hand.iter())
            .chain(ps.field.iter())
            .chain(ps.file.iter())
            .chain(ps.evidence.iter())
            .chain(ps.remove.iter())
            .chain(ps.extra_partners.iter())
            .chain(ps.partner.iter())
            .chain(ps.r#case.iter())
        {
            total += count_cards_recursive(c, &mut seen);
        }
        for fc in &ps.field {
            let ap = engine.get_effective_ap(pid, fc);
            let lp = engine.get_effective_lp(pid, fc);
            if ap < 0 || lp < 0 {
                return Some((
                    "NEGATIVE_STAT".to_string(),
                    format!("pid={} card={}({}) ap={} lp={}", pid, fc.instance_id, fc.definition_id, ap, lp),
                ));
            }
        }
        for hc in &ps.hand {
            if let Some(def) = engine.catalog.get(&hc.definition_id) {
                let ctx = engine.build_cond_info(pid, Some(&hc.instance_id), hc.orientation, None);
                let lv = card_effective_level(def, &ctx);
                if lv < 0 {
                    return Some((
                        "NEGATIVE_LEVEL".to_string(),
                        format!("pid={} hand card={} lv={}", pid, hc.definition_id, lv),
                    ));
                }
            }
        }
    }
    if total != expected_total {
        return Some((
            "CARD_COUNT_MISMATCH".to_string(),
            format!("expected={} actual={}", expected_total, total),
        ));
    }
    if seen.len() != total {
        return Some((
            "DUPLICATE_INSTANCE_ID".to_string(),
            format!("unique={} total={}", seen.len(), total),
        ));
    }
    if engine.turn < 0 || engine.revision < 0 {
        return Some((
            "NEGATIVE_COUNTER".to_string(),
            format!("turn={} rev={}", engine.turn, engine.revision),
        ));
    }
    None
}

fn build_balanced_random_deck(
    catalog: &CardCatalog,
    rng: &mut StdRng,
    usage_counts: &mut HashMap<String, usize>,
) -> DeckDefinition {
    let mut cases: Vec<&CardDefinition> = catalog
        .definitions
        .values()
        .filter(|d| d.card_type == CardType::CASE && !d.colors.is_empty() && !d.definition_id.ends_with('P'))
        .collect();
    cases.sort_by_key(|d| (usage_counts.get(&d.definition_id).copied().unwrap_or(0), d.definition_id.clone()));
    let top_k_case = cases.len().min(8).max(1);
    let case_def = cases[..top_k_case].choose(rng).copied().expect("case card must exist");
    *usage_counts.entry(case_def.definition_id.clone()).or_insert(0) += 1;

    let mut partners: Vec<&CardDefinition> = catalog
        .definitions
        .values()
        .filter(|d| {
            d.card_type == CardType::PARTNER
                && !d.definition_id.ends_with('P')
                && d.colors.iter().any(|c| case_def.colors.contains(c))
        })
        .collect();
    if partners.is_empty() {
        partners = catalog
            .definitions
            .values()
            .filter(|d| d.card_type == CardType::PARTNER && !d.definition_id.ends_with('P'))
            .collect();
    }
    partners.sort_by_key(|d| (usage_counts.get(&d.definition_id).copied().unwrap_or(0), d.definition_id.clone()));
    let top_k_p = partners.len().min(6).max(1);
    let partner_def = partners[..top_k_p].choose(rng).copied().expect("partner card must exist");
    *usage_counts.entry(partner_def.definition_id.clone()).or_insert(0) += 1;

    let mut pool: Vec<&CardDefinition> = catalog
        .definitions
        .values()
        .filter(|d| {
            (d.card_type == CardType::CHARACTER || d.card_type == CardType::EVENT)
                && !d.definition_id.ends_with('P')
                && (d.colors.is_empty() || d.colors.iter().any(|c| case_def.colors.contains(c)))
        })
        .collect();
    pool.shuffle(rng);
    // 投入回数が少ないカードを優先しつつランダム性を維持
    pool.sort_by_key(|d| usage_counts.get(&d.definition_id).copied().unwrap_or(0) / 2);

    let mut counts: HashMap<String, i32> = HashMap::new();
    let mut main_deck: Vec<DeckCardItem> = Vec::new();
    let mut total = 0usize;

    for def in pool.iter().cycle() {
        if total >= 40 {
            break;
        }
        let key = if def.canonical_id.is_empty() {
            def.definition_id.clone()
        } else {
            def.canonical_id.clone()
        };
        let cur = counts.get(&key).copied().unwrap_or(0);
        if cur >= 3 {
            continue;
        }
        counts.insert(key, cur + 1);
        *usage_counts.entry(def.definition_id.clone()).or_insert(0) += 1;
        if let Some(existing) = main_deck.iter_mut().find(|x| x.definition_id == def.definition_id) {
            existing.count += 1;
        } else {
            main_deck.push(DeckCardItem {
                definition_id: def.definition_id.clone(),
                count: 1,
            });
        }
        total += 1;
    }

    DeckDefinition {
        deck_id: None,
        deck_name: Some("fuzz_balanced".to_string()),
        catalog_version: None,
        partner_id: partner_def.definition_id.clone(),
        case_id: case_def.definition_id.clone(),
        main_deck,
    }
}

#[derive(Default)]
struct CardStats {
    deck_matches: usize,
    wins: usize,
    losses: usize,
    played_count: usize,
    trigger_count: usize,
}

struct SingleFuzzOutcome {
    finished: bool,
    turns: i32,
    p1_defs: HashSet<String>,
    p2_defs: HashSet<String>,
    winner_is_p1: Option<bool>,
    played_counts: HashMap<String, usize>,
    trigger_counts: HashMap<String, usize>,
    anomaly: Option<FuzzAnomalyRecord>,
    replay_lines: Vec<String>,
}

fn run_single_fuzz_match(
    catalog: &CardCatalog,
    match_idx: usize,
    seed: u64,
    d1: DeckDefinition,
    d2: DeckDefinition,
) -> SingleFuzzOutcome {
    let mut p1_defs = HashSet::new();
    p1_defs.insert(d1.partner_id.clone());
    p1_defs.insert(d1.case_id.clone());
    for item in &d1.main_deck {
        p1_defs.insert(item.definition_id.clone());
    }
    let mut p2_defs = HashSet::new();
    p2_defs.insert(d2.partner_id.clone());
    p2_defs.insert(d2.case_id.clone());
    for item in &d2.main_deck {
        p2_defs.insert(item.definition_id.clone());
    }

    let d1_c = d1.clone();
    let d2_c = d2.clone();
    let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
        let mut engine = MatchEngine::new_with_seed(catalog.clone(), seed);
        engine.add_player("p1", &d1_c);
        engine.add_player("p2", &d2_c);
        engine.start_match();

        let expected_total = count_all_cards(&engine);
        let a1 = RandomAgent::with_difficulty("p1", CpuDifficulty::Hard);
        let a2 = RandomAgent::with_difficulty("p2", CpuDifficulty::Normal);

        let match_id = format!("fuzz_{}_{}", match_idx, seed);
        let mut replay_lines = Vec::new();
        replay_lines.push(
            json!({
                "type": "match_start",
                "matchId": match_id,
                "seed": seed,
                "p2IsCpu": true,
                "timestamp": 0,
                "p1Deck": d1_c,
                "p2Deck": d2_c,
            })
            .to_string(),
        );
        let mut prev_log_len = engine.logs.len();
        replay_lines.push(
            build_replay_frame(&engine, 0, Some("MATCH_START"), None, &engine.logs).to_string(),
        );

        let mut played_counts: HashMap<String, usize> = HashMap::new();
        let mut last_state_key = (-1i32, -1i32);
        let mut same_state_streak = 0usize;
        let mut anomaly: Option<FuzzAnomalyRecord> = None;

        for step in 1..=400usize {
            if engine.phase == MatchPhase::FINISHED || engine.winner_id.is_some() {
                break;
            }
            if let Some((akind, adetail)) = check_step_invariants(&engine, expected_total) {
                let anom_json = json!({"kind": akind, "detail": adetail, "turn": engine.turn, "step": step});
                replay_lines.push(build_replay_frame(&engine, step, Some("INVARIANT_FAIL"), Some(anom_json), &[]).to_string());
                anomaly = Some(FuzzAnomalyRecord {
                    match_idx,
                    seed,
                    kind: akind,
                    turn: engine.turn,
                    step,
                    phase: format!("{:?}", engine.phase),
                    detail: adetail,
                    replay_file: None,
                });
                break;
            }
            let Some(dec) = engine.pending_decision.clone() else {
                let adetail = format!("pending_decision is None while phase={:?}", engine.phase);
                let anom_json = json!({"kind": "NO_PENDING_DECISION", "detail": adetail, "turn": engine.turn, "step": step});
                replay_lines.push(build_replay_frame(&engine, step, Some("NO_PENDING_DECISION"), Some(anom_json), &[]).to_string());
                anomaly = Some(FuzzAnomalyRecord {
                    match_idx,
                    seed,
                    kind: "NO_PENDING_DECISION".to_string(),
                    turn: engine.turn,
                    step,
                    phase: format!("{:?}", engine.phase),
                    detail: adetail,
                    replay_file: None,
                });
                break;
            };

            let state_key = (engine.turn, engine.revision);
            if state_key == last_state_key {
                same_state_streak += 1;
                if same_state_streak >= 6 {
                    let adetail = format!("stuck at turn={} rev={} kind={}", engine.turn, engine.revision, dec["kind"]);
                    let anom_json = json!({"kind": "INFINITE_LOOP", "detail": adetail, "turn": engine.turn, "step": step});
                    replay_lines.push(build_replay_frame(&engine, step, Some("INFINITE_LOOP"), Some(anom_json), &[]).to_string());
                    anomaly = Some(FuzzAnomalyRecord {
                        match_idx,
                        seed,
                        kind: "INFINITE_LOOP".to_string(),
                        turn: engine.turn,
                        step,
                        phase: format!("{:?}", engine.phase),
                        detail: adetail,
                        replay_file: None,
                    });
                    break;
                }
            } else {
                last_state_key = state_key;
                same_state_streak = 1;
            }

            let kind_str = dec.get("kind").and_then(|v| v.as_str()).unwrap_or("");
            if kind_str == "mainAction" {
                for pid in ["p1", "p2"] {
                    if let Some(ps) = engine.players.get(pid) {
                        if ps.field.len() > 5 {
                            let adetail = format!("pid={} field.len()={} > 5", pid, ps.field.len());
                            let anom_json = json!({"kind": "FIELD_OVER_5", "detail": adetail, "turn": engine.turn, "step": step});
                            replay_lines.push(build_replay_frame(&engine, step, Some("FIELD_OVER_5"), Some(anom_json), &[]).to_string());
                            anomaly = Some(FuzzAnomalyRecord {
                                match_idx,
                                seed,
                                kind: "FIELD_OVER_5".to_string(),
                                turn: engine.turn,
                                step,
                                phase: format!("{:?}", engine.phase),
                                detail: adetail,
                                replay_file: None,
                            });
                            break;
                        }
                    }
                }
                if anomaly.is_some() {
                    break;
                }
            }

            let pid = dec.get("playerId").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let ans = if pid == "p1" {
                a1.choose_action_with_engine(&engine, &dec)
            } else {
                a2.choose_action_with_engine(&engine, &dec)
            };

            // 手札プレイ統計
            let played_cid = if kind_str == "mainAction" && ans.pointer("/value/type").and_then(|v| v.as_str()) == Some("HAND_PLAY") {
                ans.pointer("/value/cardId").and_then(|v| v.as_str())
            } else if kind_str == "hintPlay" {
                ans.pointer("/value/cardId").and_then(|v| v.as_str())
            } else {
                None
            };
            if let Some(cid) = played_cid {
                if let Some(def_id) = engine.players.get(&pid).and_then(|ps| ps.hand.iter().find(|c| c.instance_id == cid)).map(|c| c.definition_id.clone()) {
                    *played_counts.entry(def_id).or_insert(0) += 1;
                }
            }

            let summary = format!("{} [{}] {}", pid, kind_str, ans["value"]);
            replay_lines.push(
                json!({
                    "type": "decision",
                    "eventSeq": step,
                    "matchId": match_id,
                    "playerId": pid,
                    "kind": kind_str,
                    "turn": engine.turn,
                    "revision": engine.revision,
                    "phase": format!("{:?}", engine.phase),
                    "answer": ans["value"],
                })
                .to_string(),
            );

            match engine.submit_decision(&pid, &ans) {
                Ok(()) => {
                    let new_logs = if engine.logs.len() > prev_log_len {
                        engine.logs[prev_log_len..].to_vec()
                    } else {
                        vec![]
                    };
                    prev_log_len = engine.logs.len();
                    replay_lines.push(build_replay_frame(&engine, step, Some(&summary), None, &new_logs).to_string());
                }
                Err(err) => {
                    let adetail = format!("submit_decision error: {} (kind={}, ans={})", err, kind_str, ans["value"]);
                    let anom_json = json!({"kind": "SUBMIT_ERROR", "detail": adetail, "turn": engine.turn, "step": step});
                    replay_lines.push(build_replay_frame(&engine, step, Some(&summary), Some(anom_json), &[]).to_string());
                    anomaly = Some(FuzzAnomalyRecord {
                        match_idx,
                        seed,
                        kind: "SUBMIT_ERROR".to_string(),
                        turn: engine.turn,
                        step,
                        phase: format!("{:?}", engine.phase),
                        detail: adetail,
                        replay_file: None,
                    });
                    break;
                }
            }
        }

        if anomaly.is_none() && engine.phase != MatchPhase::FINISHED && engine.winner_id.is_none() {
            let adetail = format!("exceeded 400 steps at turn={} phase={:?}", engine.turn, engine.phase);
            let anom_json = json!({"kind": "MAX_STEPS_EXCEEDED", "detail": adetail, "turn": engine.turn, "step": 400});
            replay_lines.push(build_replay_frame(&engine, 400, Some("MAX_STEPS_EXCEEDED"), Some(anom_json), &[]).to_string());
            anomaly = Some(FuzzAnomalyRecord {
                match_idx,
                seed,
                kind: "MAX_STEPS_EXCEEDED".to_string(),
                turn: engine.turn,
                step: 400,
                phase: format!("{:?}", engine.phase),
                detail: adetail,
                replay_file: None,
            });
        }

        if let Some(ref anom) = anomaly {
            replay_lines.push(
                json!({
                    "type": "anomaly",
                    "kind": anom.kind,
                    "turn": anom.turn,
                    "step": anom.step,
                    "phase": anom.phase,
                    "detail": anom.detail,
                })
                .to_string(),
            );
        }

        // ログから効果発動カウント抽出（`(B01001)` 等を含む効果/宣言/誘発/ヒラメキログ）
        let mut trigger_counts: HashMap<String, usize> = HashMap::new();
        for line in &engine.logs {
            if !(line.contains("効果") || line.contains("宣言") || line.contains("誘発") || line.contains("ヒラメキ") || line.contains("カットイン") || line.contains("変装")) {
                continue;
            }
            for token in extract_bracket_tokens(line, '(', ')') {
                if catalog.definitions.contains_key(token) {
                    *trigger_counts.entry(token.to_string()).or_insert(0) += 1;
                }
            }
        }

        let finished = engine.phase == MatchPhase::FINISHED || engine.winner_id.is_some();
        let winner_is_p1 = engine.winner_id.as_deref().map(|w| w == "p1");
        let lines_out = if anomaly.is_some() { replay_lines } else { vec![] };
        (finished, engine.turn, winner_is_p1, played_counts, trigger_counts, anomaly, lines_out)
    }));

    match res {
        Ok((finished, turns, winner_is_p1, played_counts, trigger_counts, anomaly, replay_lines)) => {
            SingleFuzzOutcome {
                finished,
                turns,
                p1_defs,
                p2_defs,
                winner_is_p1,
                played_counts,
                trigger_counts,
                anomaly,
                replay_lines,
            }
        }
        Err(_) => SingleFuzzOutcome {
            finished: false,
            turns: 0,
            p1_defs,
            p2_defs,
            winner_is_p1: None,
            played_counts: HashMap::new(),
            trigger_counts: HashMap::new(),
            anomaly: Some(FuzzAnomalyRecord {
                match_idx,
                seed,
                kind: "PANIC".to_string(),
                turn: 0,
                step: 0,
                phase: "PANIC".to_string(),
                detail: "Rust panic caught inside match loop".to_string(),
                replay_file: None,
            }),
            replay_lines: vec![json!({
                "type": "match_start",
                "matchId": format!("fuzz_{}_{}", match_idx, seed),
                "seed": seed,
                "p2IsCpu": true,
                "timestamp": 0,
                "p1Deck": d1,
                "p2Deck": d2,
            })
            .to_string()],
        },
    }
}

/// 偏りのないランダムデッキによる不変条件ファジング＆カード別統計レポート出力
pub fn run_invariant_fuzz(
    catalog: &CardCatalog,
    num_matches: usize,
    base_seed: u64,
    out_path: &str,
) -> FuzzSummary {
    let t_start = std::time::Instant::now();
    let mut usage_counts: HashMap<String, usize> = HashMap::new();
    let mut deck_pairs: Vec<(usize, u64, DeckDefinition, DeckDefinition)> = Vec::with_capacity(num_matches);
    for idx in 0..num_matches {
        let seed = base_seed.wrapping_add(idx as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xC09A_0000_0000_0000;
        let mut rng = StdRng::seed_from_u64(seed);
        let d1 = build_balanced_random_deck(catalog, &mut rng, &mut usage_counts);
        let d2 = build_balanced_random_deck(catalog, &mut rng, &mut usage_counts);
        deck_pairs.push((idx, seed, d1, d2));
    }

    let n_threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).min(num_matches.max(1));
    let chunk_size = (deck_pairs.len() + n_threads - 1) / n_threads.max(1);
    let progress = AtomicUsize::new(0);

    let mut outcomes = Vec::with_capacity(num_matches);
    std::thread::scope(|s| {
        let mut handles = Vec::new();
        for chunk in deck_pairs.chunks(chunk_size.max(1)) {
            let prog_ref = &progress;
            handles.push(s.spawn(move || {
                let mut local = Vec::with_capacity(chunk.len());
                for (idx, seed, d1, d2) in chunk {
                    let o = run_single_fuzz_match(catalog, *idx, *seed, d1.clone(), d2.clone());
                    let done = prog_ref.fetch_add(1, Ordering::Relaxed) + 1;
                    if done % 500 == 0 || done == num_matches {
                        println!("  [Fuzz] {}/{} 試合完了...", done, num_matches);
                    }
                    local.push(o);
                }
                local
            }));
        }
        for h in handles {
            if let Ok(mut rows) = h.join() {
                outcomes.append(&mut rows);
            }
        }
    });

    let mut finished_matches = 0usize;
    let mut turn_sum = 0i64;
    let mut anomaly_records: Vec<FuzzAnomalyRecord> = Vec::new();
    let mut saved_per_kind: HashMap<String, usize> = HashMap::new();
    let mut total_saved = 0usize;
    let mut card_stats: HashMap<String, CardStats> = HashMap::new();

    for mut o in outcomes {
        if o.finished {
            finished_matches += 1;
        }
        turn_sum += o.turns as i64;
        for id in &o.p1_defs {
            let st = card_stats.entry(id.clone()).or_default();
            st.deck_matches += 1;
            if o.winner_is_p1 == Some(true) {
                st.wins += 1;
            } else if o.winner_is_p1 == Some(false) {
                st.losses += 1;
            }
        }
        for id in &o.p2_defs {
            let st = card_stats.entry(id.clone()).or_default();
            st.deck_matches += 1;
            if o.winner_is_p1 == Some(false) {
                st.wins += 1;
            } else if o.winner_is_p1 == Some(true) {
                st.losses += 1;
            }
        }
        for (id, cnt) in o.played_counts {
            card_stats.entry(id).or_default().played_count += cnt;
        }
        for (id, cnt) in o.trigger_counts {
            card_stats.entry(id).or_default().trigger_count += cnt;
        }
        if let Some(ref mut anom) = o.anomaly {
            let kind_cnt = saved_per_kind.entry(anom.kind.clone()).or_insert(0);
            if *kind_cnt < 8 && total_saved < 30 && !o.replay_lines.is_empty() {
                *kind_cnt += 1;
                total_saved += 1;
                let fname = format!("fuzz_{}_{}.jsonl", anom.kind.to_lowercase(), anom.seed);
                let fpath = Path::new("logs/replays").join(&fname);
                let _ = fs::create_dir_all("logs/replays");
                if fs::write(&fpath, o.replay_lines.join("\n") + "\n").is_ok() {
                    anom.replay_file = Some(format!("logs/replays/{}", fname));
                }
            }
            anomaly_records.push(anom.clone());
        }
    }

    let non_parallel_defs: Vec<&CardDefinition> = catalog
        .definitions
        .values()
        .filter(|d| !d.definition_id.ends_with('P'))
        .collect();
    let total_non_parallel = non_parallel_defs.len();
    let total_defs_covered_in_decks = non_parallel_defs
        .iter()
        .filter(|d| card_stats.get(&d.definition_id).map(|s| s.deck_matches > 0).unwrap_or(false))
        .count();
    let total_defs_played = non_parallel_defs
        .iter()
        .filter(|d| card_stats.get(&d.definition_id).map(|s| s.played_count > 0).unwrap_or(false))
        .count();
    let total_defs_triggered = non_parallel_defs
        .iter()
        .filter(|d| card_stats.get(&d.definition_id).map(|s| s.trigger_count > 0).unwrap_or(false))
        .count();

    let mut kind_counts: BTreeMap<String, usize> = BTreeMap::new();
    for a in &anomaly_records {
        *kind_counts.entry(a.kind.clone()).or_insert(0) += 1;
    }

    // 勝率ランキング用
    let mut winrate_rows: Vec<(f64, usize, usize, usize, &CardDefinition)> = non_parallel_defs
        .iter()
        .filter_map(|d| {
            let st = card_stats.get(&d.definition_id)?;
            let dec_games = st.wins + st.losses;
            if dec_games < 15 {
                return None;
            }
            let wr = st.wins as f64 / dec_games as f64;
            Some((wr, st.wins, st.losses, st.played_count, *d))
        })
        .collect();
    winrate_rows.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));

    let mut low_trigger_cards: Vec<(usize, usize, &CardDefinition)> = non_parallel_defs
        .iter()
        .filter_map(|d| {
            if d.description.trim().is_empty() {
                return None;
            }
            let st = card_stats.get(&d.definition_id)?;
            if st.deck_matches >= 10 && st.played_count >= 3 && st.trigger_count == 0 {
                Some((st.deck_matches, st.played_count, *d))
            } else {
                None
            }
        })
        .collect();
    low_trigger_cards.sort_by(|a, b| b.1.cmp(&a.1));

    let elapsed = t_start.elapsed().as_secs_f64();
    let mut md = String::new();
    md.push_str("# 不変条件ファジング & カード異常統計レポート\n\n");
    md.push_str(&format!(
        "- 実行試合数: **{}** 試合（完走: {} 試合 / {:.1}%、平均ターン: {:.1}、所要時間: {:.2}秒）\n",
        num_matches,
        finished_matches,
        (finished_matches as f64 / num_matches.max(1) as f64) * 100.0,
        turn_sum as f64 / num_matches.max(1) as f64,
        elapsed
    ));
    md.push_str(&format!(
        "- カバレッジ（通常版 {} 種中）: デッキ投入 **{}** ({:.1}%) / 実プレイ **{}** ({:.1}%) / 効果ログ発動 **{}**\n",
        total_non_parallel,
        total_defs_covered_in_decks,
        (total_defs_covered_in_decks as f64 / total_non_parallel.max(1) as f64) * 100.0,
        total_defs_played,
        (total_defs_played as f64 / total_non_parallel.max(1) as f64) * 100.0,
        total_defs_triggered
    ));
    md.push_str(&format!("- 検出された異常・クラッシュ総数: **{}** 件\n\n", anomaly_records.len()));

    md.push_str("## 1. 異常種別サマリー\n\n");
    if kind_counts.is_empty() {
        md.push_str("異常は検出されませんでした。\n\n");
    } else {
        md.push_str("| 異常種別 | 件数 |\n| :--- | ---: |\n");
        for (k, v) in &kind_counts {
            md.push_str(&format!("| `{}` | {} |\n", k, v));
        }
        md.push('\n');
    }

    md.push_str("## 2. 検出された異常事例（最大50件）\n\n");
    if anomaly_records.is_empty() {
        md.push_str("なし\n\n");
    } else {
        for a in anomaly_records.iter().take(50) {
            md.push_str(&format!(
                "- `[{}]` match={} seed=`{}` T{} step={} ({}): {} {}\n",
                a.kind,
                a.match_idx,
                a.seed,
                a.turn,
                a.step,
                a.phase,
                a.detail,
                a.replay_file
                    .as_ref()
                    .map(|f| format!("-> `{}`", f))
                    .unwrap_or_default()
            ));
        }
        md.push('\n');
    }

    md.push_str("## 3. 極端に勝率が高いカード TOP 30（15試合以上投入）\n\n");
    md.push_str("| 順位 | ID | カード名 | 勝率 | 勝-敗 | プレイ回数 |\n");
    md.push_str("| ---: | :--- | :--- | ---: | :---: | ---: |\n");
    for (idx, (wr, w, l, pc, d)) in winrate_rows.iter().take(30).enumerate() {
        let nm = d.names.first().map(|s| s.as_str()).unwrap_or(&d.definition_id);
        md.push_str(&format!(
            "| {} | `{}` | {} | {:.1}% | {}-{} | {} |\n",
            idx + 1,
            d.definition_id,
            nm,
            wr * 100.0,
            w,
            l,
            pc
        ));
    }
    md.push('\n');

    md.push_str("## 4. 極端に勝率が低いカード TOP 20（15試合以上投入）\n\n");
    md.push_str("| 順位 | ID | カード名 | 勝率 | 勝-敗 | プレイ回数 |\n");
    md.push_str("| ---: | :--- | :--- | ---: | :---: | ---: |\n");
    for (idx, (wr, w, l, pc, d)) in winrate_rows.iter().rev().take(20).enumerate() {
        let nm = d.names.first().map(|s| s.as_str()).unwrap_or(&d.definition_id);
        md.push_str(&format!(
            "| {} | `{}` | {} | {:.1}% | {}-{} | {} |\n",
            idx + 1,
            d.definition_id,
            nm,
            wr * 100.0,
            w,
            l,
            pc
        ));
    }
    md.push('\n');

    md.push_str("## 5. 効果テキストあり & プレイ実績ありだが効果ログ発動 0 回のカード（上位40件）\n\n");
    if low_trigger_cards.is_empty() {
        md.push_str("なし\n\n");
    } else {
        for (dm, pc, d) in low_trigger_cards.iter().take(40) {
            let nm = d.names.first().map(|s| s.as_str()).unwrap_or(&d.definition_id);
            md.push_str(&format!(
                "- `[{}]` **{}** (投入 {} 試合 / プレイ {} 回): {}\n",
                d.definition_id,
                nm,
                dm,
                pc,
                d.description.replace('\n', " / ")
            ));
        }
    }

    if let Some(parent) = Path::new(out_path).parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _ = fs::write(out_path, md);

    FuzzSummary {
        num_matches,
        finished_matches,
        anomalies: anomaly_records.len(),
        total_defs_covered_in_decks,
        total_defs_played,
        total_defs_triggered,
        report_path: out_path.to_string(),
    }
}
