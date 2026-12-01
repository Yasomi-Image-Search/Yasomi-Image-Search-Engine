use yasomi_engine::{CancellationToken, Engine, SearchRequest, providers};
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("providers") {
        println!("{}", serde_json::to_string_pretty(&providers::registry())?);
        return Ok(());
    }
    if args.len() < 2 {
        eprintln!(
            "Usage: yasomi providers | yasomi PROVIDER QUERY [--include-unrated]\nLive requests are opt-in. Safe-only is the default."
        );
        return Ok(());
    }
    let request = SearchRequest {
        protocol_version: 1,
        providers: args[0].split(',').map(str::to_owned).collect(),
        query: args[1].clone(),
        page: 1,
        safe_only: !args.iter().any(|a| a == "--include-unrated"),
        excluded_tags: vec![],
    };
    let response = Engine::new()?
        .search(request, CancellationToken::new())
        .await?;
    println!("{}", serde_json::to_string_pretty(&response)?);
    if !response.errors.is_empty() {
        std::process::exit(1);
    }
    Ok(())
}
