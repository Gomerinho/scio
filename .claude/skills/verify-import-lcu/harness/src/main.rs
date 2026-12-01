mod explore;
mod world;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::exit;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;
use std::{env, fs, thread};

use explore::{Best, Request, Scenario, Tally, execute, explore, scenarios};
use serde_json::Value;

struct Finding {
    id: String,
    titre: String,
    sigs: BTreeMap<String, usize>,
}

fn die(msg: &str) -> ! {
    eprintln!("harnais inutilisable : {msg}");
    exit(2)
}

fn load_baseline(path: &Path) -> Vec<Finding> {
    let raw = fs::read_to_string(path)
        .unwrap_or_else(|e| die(&format!("baseline illisible ({}) : {e}", path.display())));
    let value: Value = serde_json::from_str(&raw)
        .unwrap_or_else(|e| die(&format!("baseline JSON invalide : {e}")));
    let Some(entries) = value.as_array() else {
        die("la baseline doit être un tableau")
    };
    entries
        .iter()
        .map(|entry| {
            let text = |key: &str| entry[key].as_str().map(str::to_owned);
            let (Some(id), Some(titre), Some(sigs)) =
                (text("id"), text("titre"), entry["signatures"].as_object())
            else {
                die("entrée de baseline sans id, titre ou signatures")
            };
            let sigs = sigs
                .iter()
                .map(|(s, c)| {
                    let count = c.as_u64().and_then(|c| usize::try_from(c).ok());
                    (
                        s.clone(),
                        count.unwrap_or_else(|| die("compte de signature invalide")),
                    )
                })
                .collect();
            Finding { id, titre, sigs }
        })
        .collect()
}

fn run_all(scns: &[Scenario], lock: &Path) -> Tally {
    let next = AtomicUsize::new(0);
    let threads = thread::available_parallelism().map_or(1, usize::from);
    let tallies: Vec<Tally> = thread::scope(|scope| {
        let handles: Vec<_> = (0..threads)
            .map(|_| {
                scope.spawn(|| {
                    let mut tally = Tally::default();
                    loop {
                        let idx = next.fetch_add(1, Ordering::Relaxed);
                        let Some(scn) = scns.get(idx) else { break };
                        explore(idx, scn, lock, &mut tally);
                    }
                    tally
                })
            })
            .collect();
        handles
            .into_iter()
            .map(|h| {
                h.join()
                    .unwrap_or_else(|_| die("thread d'exploration paniqué"))
            })
            .collect()
    });
    tallies.into_iter().fold(Tally::default(), |mut acc, t| {
        acc.merge(t);
        acc
    })
}

fn narrate(scns: &[Scenario], lock: &Path, sig: &str, best: Best) {
    let (n_events, _, idx, events) = best;
    let scn = &scns[idx];
    let o = execute(scn, events, lock, true);
    println!("  Contre-exemple pour « {sig} » ({n_events} événement(s), monde n°{idx}) :");
    println!(
        "    1. État initial du client : {}. Scio lance : {}.",
        scn.world.describe(matches!(
            scn.request,
            Request::Runes(..) | Request::InvalidRunes(_)
        )),
        scn.label
    );
    let mut step = 1;
    let rule = sig.split(' ').next().unwrap_or_default();
    let marker = format!("VIOLATION {rule}");
    let mut broken = false;
    for line in o.w.log.iter().flatten() {
        if broken && line.starts_with("Import n°") {
            break;
        }
        broken |= line.starts_with(&marker);
        if line.starts_with("  ") {
            println!("       - {}", line.trim_start());
        } else {
            step += 1;
            println!("    {step}. {line}");
        }
    }
}

fn print_counters(scns: &[Scenario], t: &Tally) {
    let count = |f: fn(&Request) -> bool| scns.iter().filter(|s| f(&s.request)).count();
    println!(
        "Mondes explorés : {} scénarios (monde x requête)",
        scns.len()
    );
    println!(
        "  runes valides {}, runes invalides {}, item sets valides {}, item sets invalides {}, sorts valides {}, sorts invalides {}",
        count(|r| matches!(r, Request::Runes(..))),
        count(|r| matches!(r, Request::InvalidRunes(_))),
        count(|r| matches!(r, Request::Sets(_))),
        count(|r| matches!(r, Request::InvalidSets(_))),
        count(|r| matches!(r, Request::Spells(_))),
        count(|r| matches!(r, Request::InvalidSpells(_)))
    );
    println!(
        "Compteurs : {} exécutions, {} requêtes HTTP, {} créations et {} réécritures de pages Scio, {} PUT d'item sets, imports Ok {} / Err {} / interrompus {}",
        t.runs, t.requests, t.page_posts, t.page_rewrites, t.puts, t.ok, t.err, t.interrupted
    );
}

struct Diff<'a> {
    new: Vec<(&'a String, usize)>,
    changed: Vec<(&'a String, usize, usize)>,
    gone: Vec<(&'a String, &'a Finding)>,
}

fn diff<'a>(found: &'a BTreeMap<String, (usize, Best)>, baseline: &'a [Finding]) -> Diff<'a> {
    let known: BTreeMap<&String, (&Finding, usize)> = baseline
        .iter()
        .flat_map(|f| f.sigs.iter().map(move |(s, c)| (s, (f, *c))))
        .collect();
    let new = found
        .iter()
        .filter(|(s, _)| !known.contains_key(s))
        .map(|(s, v)| (s, v.0))
        .collect();
    let changed = found
        .iter()
        .filter_map(|(s, v)| {
            known
                .get(s)
                .filter(|(_, c)| *c != v.0)
                .map(|(_, c)| (s, *c, v.0))
        })
        .collect();
    let gone = known
        .iter()
        .filter(|(s, _)| !found.contains_key(**s))
        .map(|(s, (f, _))| (*s, *f))
        .collect();
    Diff { new, changed, gone }
}

fn report(scns: &[Scenario], lock: &Path, t: &Tally, baseline: &[Finding], all: bool) -> i32 {
    let d = diff(&t.sigs, baseline);
    if !d.new.is_empty() {
        println!("\nNOUVELLES VIOLATIONS ({} signatures) :", d.new.len());
        for (sig, count) in &d.new {
            println!("- {sig} : {count} exécutions minimales");
            narrate(scns, lock, sig, t.sigs[*sig].1);
        }
    }
    for (sig, old, new) in &d.changed {
        println!("\nCOMPTE MODIFIÉ : {sig} : baseline {old}, mesuré {new}");
    }
    for (sig, finding) in &d.gone {
        println!(
            "\nSIGNATURE DISPARUE : {sig} (constat {} « {} »)",
            finding.id, finding.titre
        );
    }
    println!("\nConstats connus :");
    for f in baseline {
        let present: Vec<&String> = f.sigs.keys().filter(|s| t.sigs.contains_key(*s)).collect();
        let runs: usize = present.iter().map(|s| t.sigs[*s].0).sum();
        println!(
            "- {} « {} » : {}/{} signatures présentes, {runs} exécutions minimales",
            f.id,
            f.titre,
            present.len(),
            f.sigs.len()
        );
        if all {
            for sig in present {
                narrate(scns, lock, sig, t.sigs[sig].1);
            }
        } else if let Some(&sig) = present.iter().min_by_key(|s| t.sigs[**s].1) {
            narrate(scns, lock, sig, t.sigs[sig].1);
        }
    }
    println!("\n== Résumé machine ==");
    for (sig, count) in &d.new {
        println!("NOUVELLE\t{sig}\t{count}");
    }
    for (sig, old, new) in &d.changed {
        println!("CHANGEE\t{sig}\t{old}\t{new}");
    }
    for (sig, f) in &d.gone {
        println!("DISPARUE\t{}\t{sig}", f.id);
    }
    for f in baseline {
        let any = f.sigs.keys().any(|s| t.sigs.contains_key(s));
        println!(
            "CONSTAT\t{}\t{}",
            f.id,
            if any { "present" } else { "absent" }
        );
    }
    let identical = d.new.is_empty() && d.changed.is_empty() && d.gone.is_empty();
    match (identical, t.sigs.is_empty()) {
        (true, true) => 0,
        (true, false) => 3,
        _ => 1,
    }
}

fn main() {
    let started = Instant::now();
    let args: Vec<String> = env::args().skip(1).collect();
    let flag = |name: &str| args.iter().any(|a| a == name);
    let baseline_path = args
        .iter()
        .position(|a| a == "--baseline")
        .and_then(|i| args.get(i + 1))
        .map_or_else(|| PathBuf::from("known-findings.json"), PathBuf::from);
    let baseline = load_baseline(&baseline_path);

    let lock = env::temp_dir().join(format!("verify-import-lcu-{}.lock", std::process::id()));
    fs::write(&lock, "LeagueClient:1:51111:secret:https")
        .unwrap_or_else(|e| die(&format!("lockfile temporaire : {e}")));
    let scns = scenarios();
    let tally = run_all(&scns, &lock);

    if flag("--dump-baseline") {
        let map: serde_json::Map<String, Value> = tally
            .sigs
            .iter()
            .map(|(s, v)| (s.clone(), Value::from(v.0)))
            .collect();
        println!("{}", serde_json::to_string_pretty(&map).unwrap_or_default());
        let _ = fs::remove_file(&lock);
        return;
    }

    println!("Vérification de l'import LCU (code réel de scio-core, client LoL simulé)");
    print_counters(&scns, &tally);
    let mut unusable = Vec::new();
    if tally.unknown {
        unusable.push(String::from(
            "endpoint inconnu : Scio a appelé une route que le client simulé ne connaît pas",
        ));
    }
    if let Some((idx, msg)) = &tally.v0 {
        unusable.push(format!("V0 en échec (monde n°{idx}) : {msg}"));
    }
    if tally.page_posts == 0 || tally.page_rewrites == 0 || tally.puts == 0 {
        unusable.push(String::from(
            "non-vacuité : aucune création de page, réécriture de page Scio ou PUT de sets observé",
        ));
    }
    for msg in &unusable {
        println!("GARDE-FOU : {msg}");
    }
    let code = report(&scns, &lock, &tally, &baseline, flag("--all"));
    let _ = fs::remove_file(&lock);
    eprintln!("durée : {:.1} s", started.elapsed().as_secs_f64());
    let new_violation = tally
        .sigs
        .keys()
        .any(|s| !baseline.iter().any(|f| f.sigs.contains_key(s)));
    exit(if unusable.is_empty() || new_violation {
        code
    } else {
        2
    });
}
