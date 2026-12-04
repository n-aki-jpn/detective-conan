use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

mod agent;
mod audit_and_fuzz;
mod catalog;
mod effects;
mod engine;
mod handlers;
mod logging;
mod models;
mod observation;
mod official_deck;
mod official_deck_parser;
mod rate_limiter;
mod room;
mod user;
#[cfg(test)]
mod tests;
use room::{MatchManager, SharedState};

/// カレントディレクトリの `.env` ファイルがあれば環境変数として読み込む（外部クレート不要）
fn load_dotenv_if_present() {
    let Ok(content) = std::fs::read_to_string(".env") else {
        return;
    };
    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let line = line.strip_prefix("export ").unwrap_or(line).trim();
        if let Some((k, v)) = line.split_once('=') {
            let key = k.trim();
            let mut val = v.trim();
            if (val.starts_with('"') && val.ends_with('"'))
                || (val.starts_with('\'') && val.ends_with('\''))
            {
                val = &val[1..val.len() - 1];
            }
            if !key.is_empty() && std::env::var_os(key).is_none() {
                std::env::set_var(key, val);
            }
        }
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    load_dotenv_if_present();
    tracing_subscriber::fmt::init();

    if let Ok(url) = std::env::var("GAS_LOG_WEBHOOK_URL") {
        if !url.trim().is_empty() {
            println!("📡 GAS_LOG_WEBHOOK_URL が設定されています（試合完了時のWebhook送信有効）");
        } else {
            println!("ℹ️ GAS_LOG_WEBHOOK_URL が空です（ローカルファイル logs/ 及び標準出力のみ記録）");
        }
    } else {
        println!("ℹ️ GAS_LOG_WEBHOOK_URL 未設定（ローカルファイル logs/ 及び標準出力のみ記録）");
    }

    let args: Vec<String> = std::env::args().collect();
    let mgr = MatchManager::new().expect("MatchManager 初期化に失敗しました");

    if args.get(1).map(|s| s.as_str()) == Some("train") {
        let generations: usize = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(10);
        let games_per_gen: usize = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(20);
        let p1_deck = if let Some(path) = args.get(4) {
            match MatchManager::load_deck(&PathBuf::from(path)) {
                Ok(d) => {
                    println!(
                        "📘 P1デッキを読み込みました: {} ({})",
                        d.deck_name.as_deref().unwrap_or("名称未設定"),
                        path
                    );
                    d
                }
                Err(e) => {
                    eprintln!("❌ P1デッキの読み込みに失敗しました ({}): {}", path, e);
                    return Err(e);
                }
            }
        } else {
            mgr.deck_def.clone()
        };
        let p2_deck = if let Some(path) = args.get(5) {
            match MatchManager::load_deck(&PathBuf::from(path)) {
                Ok(d) => {
                    println!(
                        "📕 P2(環境)デッキを読み込みました: {} ({})",
                        d.deck_name.as_deref().unwrap_or("名称未設定"),
                        path
                    );
                    d
                }
                Err(e) => {
                    eprintln!("❌ P2デッキの読み込みに失敗しました ({}): {}", path, e);
                    return Err(e);
                }
            }
        } else {
            p1_deck.clone()
        };
        agent::train_cpu_self_play(
            &mgr.catalog,
            &p1_deck,
            &p2_deck,
            generations,
            games_per_gen,
            "data/cpu_weights.json",
        );
        return Ok(());
    }

    if args.get(1).map(|s| s.as_str()) == Some("simulate") {
        // 固定シード・シミュレーション:
        //   simulate [games] [seed] [p1_deck_path] [p2_deck_path]
        // 同一引数なら結果が完全に再現される（回帰テスト・バランス調整用）
        let games: usize = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(100);
        let seed: u64 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(0);
        let p1_deck = if let Some(path) = args.get(4) {
            match MatchManager::load_deck(&PathBuf::from(path)) {
                Ok(d) => d,
                Err(e) => {
                    eprintln!("❌ P1デッキの読み込みに失敗しました ({}): {}", path, e);
                    return Err(e);
                }
            }
        } else {
            mgr.deck_def.clone()
        };
        let p2_deck = if let Some(path) = args.get(5) {
            match MatchManager::load_deck(&PathBuf::from(path)) {
                Ok(d) => d,
                Err(e) => {
                    eprintln!("❌ P2デッキの読み込みに失敗しました ({}): {}", path, e);
                    return Err(e);
                }
            }
        } else {
            p1_deck.clone()
        };
        let w = agent::CpuWeights::load_or_default("data/cpu_weights.json");
        let summary = agent::run_fixed_seed_simulation(
            &mgr.catalog,
            &p1_deck,
            &p2_deck,
            &w,
            &w,
            games,
            seed,
        );
        println!("{}", serde_json::to_string_pretty(&summary).unwrap());
        return Ok(());
    }

    if args.get(1).map(|s| s.as_str()) == Some("bench") {
        let pairs_per_matchup: usize = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(2);
        let seed: u64 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(42);
        let mut decks: Vec<(String, models::DeckDefinition)> = Vec::new();
        if let Ok(entries) = std::fs::read_dir("data/dummy/decks") {
            let mut paths: Vec<PathBuf> = entries
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.extension().and_then(|x| x.to_str()) == Some("json"))
                .collect();
            paths.sort();
            for p in paths {
                if let Ok(d) = MatchManager::load_deck(&p) {
                    let name = p
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or("deck")
                        .to_string();
                    decks.push((name, d));
                }
            }
        }
        if decks.is_empty() {
            decks.push(("default".to_string(), mgr.deck_def.clone()));
        }
        let w = agent::CpuWeights::load_or_default("data/cpu_weights.json");
        let report = agent::run_autoresearch_benchmark(
            &mgr.catalog,
            &decks,
            pairs_per_matchup,
            seed,
            &w,
        );
        println!("{}", serde_json::to_string_pretty(&report).unwrap());
        return Ok(());
    }

    if args.get(1).map(|s| s.as_str()) == Some("train-multi") {
        let generations: usize = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(20);
        let pairs_per_gen: usize = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(12);
        let save_path = args
            .get(4)
            .map(|s| s.as_str())
            .unwrap_or("data/cpu_weights.json");
        let mut decks: Vec<(String, models::DeckDefinition)> = Vec::new();
        if let Ok(entries) = std::fs::read_dir("data/dummy/decks") {
            let mut paths: Vec<PathBuf> = entries
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.extension().and_then(|x| x.to_str()) == Some("json"))
                .collect();
            paths.sort();
            for p in paths {
                if let Ok(d) = MatchManager::load_deck(&p) {
                    let name = p
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or("deck")
                        .to_string();
                    decks.push((name, d));
                }
            }
        }
        if decks.is_empty() {
            decks.push(("default".to_string(), mgr.deck_def.clone()));
        }
        agent::train_cpu_multi_deck(&mgr.catalog, &decks, generations, pairs_per_gen, save_path);
        return Ok(());
    }

    if args.get(1).map(|s| s.as_str()) == Some("audit-cards") {
        let out_path = args.get(2).map(|s| s.as_str()).unwrap_or("reports/card_audit.md");
        let summary = audit_and_fuzz::run_static_card_audit(&mgr.catalog, out_path);
        println!("{}", serde_json::to_string_pretty(&summary).unwrap());
        return Ok(());
    }

    if args.get(1).map(|s| s.as_str()) == Some("fuzz") {
        let num_matches: usize = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(1000);
        let base_seed: u64 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(1000);
        let out_path = args.get(4).map(|s| s.as_str()).unwrap_or("reports/fuzz_report.md");
        let summary = audit_and_fuzz::run_invariant_fuzz(&mgr.catalog, num_matches, base_seed, out_path);
        println!("{}", serde_json::to_string_pretty(&summary).unwrap());
        return Ok(());
    }

    let shared_state: SharedState = Arc::new(Mutex::new(mgr));

    let static_dir = PathBuf::from("src/conan_engine/web/static");

    let app = handlers::build_app_router(shared_state, static_dir);

    let port: u16 = std::env::args()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(8000);

    let addr = SocketAddr::from(([0, 0, 0, 0], port));
    println!("🚀 Detective Conan TCG Server (Rust) running at http://0.0.0.0:{port}");
    println!("📝 ログ出力先: 標準出力 / logs/all_rooms.log / logs/matches.jsonl / GET /api/logs");
    println!(
        "♻️ ログローテーション: 1ファイル上限 {}MB / バックアップ保持数 {} 世代（LOG_MAX_BYTES / LOG_KEEP で調整可）",
        logging::max_bytes() / (1024 * 1024),
        logging::keep_count()
    );
    println!("📲 スマホから接続する場合: 同じWi-Fiに接続し http://<このPCのIPアドレス>:{port} をブラウザで開いてください");

    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await?;

    Ok(())
}
