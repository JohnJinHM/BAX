//! Explicit offline validation. Input is exported read-only by scripts/audit-cooldowns.py.
use super::*;
use std::{
    env,
    fs::File,
    io::{BufRead, BufReader, BufWriter, Write},
};

#[test]
#[ignore = "requires a local archive export"]
fn replay_archive() -> Result<(), Box<dyn std::error::Error>> {
    let input = BufReader::new(File::open(env::var("BAX_CD_REPLAY_INPUT")?)?);
    let mut output = BufWriter::new(File::create(env::var("BAX_CD_REPLAY_OUTPUT")?)?);
    let catalog = HashMap::new();
    let mut elapsed = std::time::Duration::ZERO;
    let mut analyzed = 0;
    for line in input.lines() {
        let (mid, supported, disconnected, info): (MatchId, bool, Option<PlayerId>, MatchInfo) =
            serde_json::from_str(&line?)?;
        let Some(mut f) = Facts::ranked(&info, &catalog) else {
            continue;
        };
        if let Some(id) = disconnected {
            f.local_disconnect(id);
        }
        if supported {
            let started = std::time::Instant::now();
            let hits = crate::cooldowns::analyze(&info);
            elapsed += started.elapsed();
            analyzed += 1;
            f.apply_cooldowns(hits);
        }
        let players:Vec<_>=f.players.iter().map(|(id,s)|serde_json::json!({
            "player":id,"hit":s.cooldown,"detail":s.cooldown.as_ref().map(|h|h.detail()),
            "sideSkipped":f.players.values().any(|p|p.team==s.team && (p.disconnected || p.transferred)),
            "scoreExceeded":f.excess(s).is_some(),"scoreCaveat":f.score_caveat(*id,s)
        })).collect();
        serde_json::to_writer(
            &mut output,
            &serde_json::json!({"match":mid,"supported":supported,"players":players}),
        )?;
        writeln!(output)?;
    }
    eprintln!(
        "Cooldown analysis: {analyzed} matches in {elapsed:.2?} (excluding JSON, SQL and I/O)"
    );
    Ok(())
}
