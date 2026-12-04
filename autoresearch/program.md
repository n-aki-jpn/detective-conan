# Game Autoresearch 契約書 (Detective Conan TCG CPU AI)

本ファイルは `gameautoresearch.github.io` の自律研究ループ（固定ベンチマーク・契約書・Keep/Discard の Git ratchet）を名探偵コナンTCG の CPU AI 強化に適用するためのルールを定義します。

## 1. スコープと不変ハーネス
- **最適化対象（Editable）**:
  - `conan_server/src/agent.rs`（探索アルゴリズム・盤面評価関数・戦術判断）
  - `data/cpu_weights.json`（Tapered Evaluation 重みパラメータ）
- **編集禁止（Immutable Harness）**:
  - ルールエンジン（`conan_server/src/engine/`、`conan_server/src/effects/`）のゲームルールロジック
  - ベンチマークの評価対象デッキ（`data/dummy/decks/*.json` の 6 種公式プリセット）・シード・凍結ベースライン定義

## 2. 評価指標と制約
- **主指標**: 凍結ベースライン（初期 `Strongest` ヒューリスティック・探索なし・初期デフォルト重み）に対する先後入替ペア対戦での **勝率 (`win_rate`)** および **Elo 差 (`elo_diff`)**
- **副指標**: 1 試合平均の証拠差 (`avg_ev_diff`)、GSPRT 対数尤度比 (`gsprt_llr`)
- **速度制約（Cloudflare Workers CPU 予算）**:
  - 1 意思決定あたりの平均思考時間 `avg_decision_ms < 2.0ms`（リリースビルド・実戦ベンチマーク上）
  - Wasm 環境（`#[cfg(target_arch = "wasm32")]`）では `worker::Date::now().as_millis()` による 8ms 時間ガードを必須とする

## 3. Keep / Discard 基準
1. `cargo check --manifest-path conan_server/Cargo.toml --target wasm32-unknown-unknown --lib` がエラー 0 で通ること
2. `cargo test --manifest-path conan_server/Cargo.toml` の全テストがパスすること
3. `avg_decision_ms < 2.0ms` を満たすこと
4. 固定シード・マルチデッキベンチマークで現在のベストより勝率 / Elo が向上した場合のみ **Keep**、悪化または不変の場合は元の実装へ戻して **Discard** とし、結果を `autoresearch/results.tsv` に記録する
